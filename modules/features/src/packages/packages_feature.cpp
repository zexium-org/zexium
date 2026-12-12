#include <algorithm>
#include <optional>
#include <string>
#include <utility>
#include <variant>
#include <vector>
#include <zexium/clients/package_client.hpp>
#include <zexium/core/version.hpp>
#include <zexium/features/packages/feature.hpp>
#include <zexium/tca/overloaded.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Features::Packages {

static_assert(Tca::Reducer<Feature>);

namespace {

using Effect = Tca::Effect<Action>;
using Clients::PackageError;

constexpr std::size_t kDescriptionLimit = 200;

[[nodiscard]] auto isApp(std::string_view id) -> bool { return id == kAppPackageId; }

[[nodiscard]] auto withoutPrefix(std::string version) -> std::string {
    if (version.starts_with('v'))
        version.erase(0, 1);
    return version;
}

/// アプリ自身の最新版は、実行中の版より古くならない。
[[nodiscard]] auto clampAppVersion(std::string latest) -> std::string { return compareVersions(latest, zexium::VERSION_STRING) <= 0 ? std::string{zexium::VERSION_STRING} : latest; }

[[nodiscard]] auto installedVersionOf(const std::vector<Clients::InstalledPackage> &installed, const std::string &id) -> std::string {
    if (isApp(id))
        return zexium::VERSION_STRING;
    const auto entry = std::ranges::find(installed, id, &Clients::InstalledPackage::id);
    return entry == installed.end() ? std::string{} : entry->version;
}

/// 索引の 1 件から表示用パッケージを組み立てる。リリースフィードの版は索引の版より優先する。
[[nodiscard]] auto resolve(const Clients::PackageEntry &entry, const std::vector<Clients::InstalledPackage> &installed) -> Package {
    std::string latest = entry.indexVersion;
    if (!entry.feedVersion.empty())
        latest = withoutPrefix(entry.feedVersion);
    if (isApp(entry.id) && !latest.empty())
        latest = clampAppVersion(std::move(latest));
    return Package{.id = entry.id,
                   .displayName = entry.displayName,
                   .type = entry.type,
                   .description = entry.description,
                   .author = entry.author,
                   .releaseFeed = entry.releaseFeed,
                   .repositoryUrl = entry.repositoryUrl,
                   .installedVersion = installedVersionOf(installed, entry.id),
                   .latestVersion = std::move(latest)};
}

[[nodiscard]] auto findPackage(State &state, std::string_view id) -> Package * {
    const auto entry = std::ranges::find(state.packages, id, &Package::id);
    return entry == state.packages.end() ? nullptr : &*entry;
}

void refreshUpdateFlag(State &state) { state.hasUpdatesAvailable = std::ranges::any_of(state.packages, hasUpdate); }

void setStatus(State &state, Status status, std::string subject = {}) {
    state.status = status;
    state.statusSubject = std::move(subject);
}

void fail(State &state, Failure::Kind kind, std::string detail = {}) { state.failure = Failure{.kind = kind, .clientKind = std::nullopt, .detail = std::move(detail)}; }

void failClient(State &state, PackageError error) { state.failure = Failure{.kind = Failure::Kind::client, .clientKind = error.kind, .detail = std::move(error.detail)}; }

/// リポジトリ URL。パッケージ自身の指定が無ければ、リリースフィード URL の "/releases" より前を使う。
[[nodiscard]] auto repositoryUrlOf(const Package &package) -> std::string {
    if (!package.repositoryUrl.empty())
        return package.repositoryUrl;
    const std::size_t releases = package.releaseFeed.find("/releases");
    return releases == std::string::npos ? std::string{} : package.releaseFeed.substr(0, releases);
}

/// UTF-8 の先頭 limit 文字（コードポイント）。超過したら末尾に "..." を付ける。前後の空白は除く。
[[nodiscard]] auto summarize(const std::string &body) -> std::string {
    std::size_t end = 0;
    std::size_t characters = 0;
    while (end < body.size() && characters < kDescriptionLimit) {
        ++end;
        while (end < body.size() && (static_cast<unsigned char>(body[end]) & 0xC0U) == 0x80U)
            ++end;
        ++characters;
    }
    const bool truncated = end < body.size();
    std::string text = body.substr(0, end);
    const std::size_t first = text.find_first_not_of(" \t\r\n");
    const std::size_t last = text.find_last_not_of(" \t\r\n");
    text = first == std::string::npos ? std::string{} : text.substr(first, last - first + 1);
    return truncated ? text + "..." : text;
}

[[nodiscard]] auto loadCacheEffect(const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([client = dependencies.get<Clients::PackageClient>()](Tca::Send<Action> send) {
        auto result = client.loadCache();
        if (result)
            send(Action{CacheLoaded{std::move(result->first), std::move(result->second)}});
        else
            send(Action{CacheLoadFailed{std::move(result).error()}});
    });
}

/// 索引を順に取得する。全件の処理後に RefreshFinished を送る。
[[nodiscard]] auto refreshEffect(std::vector<std::string> repositories, const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([client = dependencies.get<Clients::PackageClient>(), repositories = std::move(repositories)](Tca::Send<Action> send) {
        if (auto installed = client.loadInstalled())
            send(Action{InstalledLoaded{*std::move(installed)}});
        for (const std::string &url : repositories) {
            if (send.cancelled())
                return;
            auto result = client.fetchRepository(url);
            if (result)
                send(Action{RepositoryFetched{*std::move(result)}});
            else
                send(Action{RepositoryFetchFailed{url, std::move(result).error()}});
        }
        send(Action{RefreshFinished{}});
    });
}

[[nodiscard]] auto releaseEffect(std::string packageId, std::string repositoryUrl, const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([client = dependencies.get<Clients::PackageClient>(), packageId = std::move(packageId), repositoryUrl = std::move(repositoryUrl)](Tca::Send<Action> send) {
        auto result = client.fetchRelease(repositoryUrl);
        if (result)
            send(Action{ReleaseFetched{packageId, *std::move(result)}});
        else
            send(Action{ReleaseFetchFailed{std::move(result).error()}});
    });
}

[[nodiscard]] auto installEffect(std::string packageId, std::string version, std::string assetUrl, const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([client = dependencies.get<Clients::PackageClient>(), packageId = std::move(packageId), version = std::move(version), assetUrl = std::move(assetUrl)](Tca::Send<Action> send) {
        auto result = client.install(packageId, version, assetUrl);
        if (result)
            send(Action{InstallFinished{packageId, version, assetUrl}});
        else
            send(Action{InstallFailed{std::move(result).error()}});
    });
}

[[nodiscard]] auto removeEffect(std::string packageId, const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([client = dependencies.get<Clients::PackageClient>(), packageId = std::move(packageId)](Tca::Send<Action> send) {
        auto result = client.remove(packageId);
        if (result)
            send(Action{RemoveFinished{packageId}});
        else
            send(Action{RemoveFailed{std::move(result).error()}});
    });
}

/// 更新対象を 1 件ずつ導入する。最初の失敗で止める。
[[nodiscard]] auto upgradeEffect(std::vector<Clients::InstalledPackage> targets, const Tca::Dependencies &dependencies) -> Effect {
    return Effect::run([client = dependencies.get<Clients::PackageClient>(), targets = std::move(targets)](Tca::Send<Action> send) {
        for (const auto &target : targets) {
            if (send.cancelled())
                return;
            auto result = client.install(target.id, target.version, std::string{});
            if (!result) {
                send(Action{UpgradeFailed{std::move(result).error()}});
                return;
            }
            send(Action{UpgradeStepFinished{target.id, target.version}});
        }
        send(Action{UpgradeFinished{}});
    });
}

void beginOperation(State &state, Status status, std::string subject) {
    state.isBusy = true;
    state.failure.reset();
    state.assetChoice.reset();
    state.selfUpdate.reset();
    setStatus(state, status, std::move(subject));
}

[[nodiscard]] auto requestRefresh(State &state, std::vector<std::string> repositories, const Tca::Dependencies &dependencies) -> Effect {
    if (state.isBusy)
        return Effect::none();
    beginOperation(state, Status::syncing, {});
    state.packages.clear();
    state.progress = 0.0;
    state.repositoriesTotal = static_cast<int>(repositories.size());
    state.repositoriesDone = 0;
    if (repositories.empty()) {
        state.isBusy = false;
        return Effect::none();
    }
    return refreshEffect(std::move(repositories), dependencies);
}

void advanceRefresh(State &state) {
    ++state.repositoriesDone;
    state.progress = state.repositoriesTotal > 0 ? static_cast<double>(state.repositoriesDone) / state.repositoriesTotal : 1.0;
}

[[nodiscard]] auto requestAssets(State &state, const std::string &id, const Tca::Dependencies &dependencies) -> Effect {
    if (state.isBusy)
        return Effect::none();
    state.failure.reset();
    const Package *package = findPackage(state, id);
    if (package == nullptr) {
        fail(state, Failure::Kind::packageNotFound, id);
        return Effect::none();
    }
    std::string repository = repositoryUrlOf(*package);
    if (repository.empty()) {
        fail(state, Failure::Kind::unidentifiableRepository);
        return Effect::none();
    }
    beginOperation(state, Status::searchingAssets, id);
    return releaseEffect(id, std::move(repository), dependencies);
}

void applyRelease(State &state, const std::string &id, Clients::ReleaseInfo release) {
    state.isBusy = false;
    if (Package *package = findPackage(state, id)) {
        if (!release.author.empty())
            package->author = release.author;
        if (!release.body.empty())
            package->description = summarize(release.body);
    }
    if (release.assets.empty())
        fail(state, Failure::Kind::noAssets);
    else
        state.assetChoice = AssetChoice{.packageId = id, .assets = std::move(release.assets)};
}

[[nodiscard]] auto requestInstall(State &state, InstallTapped tapped, const Tca::Dependencies &dependencies) -> Effect {
    if (state.isBusy)
        return Effect::none();
    state.failure.reset();
    const Package *package = findPackage(state, tapped.packageId);
    if (package == nullptr) {
        fail(state, Failure::Kind::packageNotFound, tapped.packageId);
        return Effect::none();
    }
    if (tapped.assetUrl.empty()) {
        fail(state, Failure::Kind::missingAssetUrl);
        return Effect::none();
    }
    std::string version = package->latestVersion;
    beginOperation(state, Status::installing, tapped.packageId);
    state.progress = 0.0;
    return installEffect(std::move(tapped.packageId), std::move(version), std::move(tapped.assetUrl), dependencies);
}

void recordInstalled(State &state, const std::string &id, const std::string &version) {
    if (const auto entry = std::ranges::find(state.installed, id, &Clients::InstalledPackage::id); entry != state.installed.end())
        entry->version = version;
    else
        state.installed.push_back(Clients::InstalledPackage{.id = id, .version = version});
    if (Package *package = findPackage(state, id))
        package->installedVersion = version;
}

void applyInstalled(State &state, InstallFinished finished) {
    state.isBusy = false;
    state.progress = 1.0;
    if (isApp(finished.packageId)) {
        state.selfUpdate = SelfUpdate{.version = std::move(finished.version), .downloadUrl = std::move(finished.assetUrl)};
        setStatus(state, Status::selfUpdateReady);
        return;
    }
    recordInstalled(state, finished.packageId, finished.version);
    setStatus(state, Status::installed, std::move(finished.packageId));
    refreshUpdateFlag(state);
}

[[nodiscard]] auto requestRemove(State &state, std::string id, const Tca::Dependencies &dependencies) -> Effect {
    if (state.isBusy || isApp(id))
        return Effect::none();
    beginOperation(state, Status::removing, id);
    return removeEffect(std::move(id), dependencies);
}

void applyRemoved(State &state, const std::string &id) {
    std::erase_if(state.installed, [&](const Clients::InstalledPackage &entry) { return entry.id == id; });
    if (Package *package = findPackage(state, id))
        package->installedVersion.clear();
    state.isBusy = false;
    setStatus(state, Status::removed, id);
    refreshUpdateFlag(state);
}

[[nodiscard]] auto requestUpgrade(State &state, const Tca::Dependencies &dependencies) -> Effect {
    if (state.isBusy)
        return Effect::none();
    std::vector<Clients::InstalledPackage> targets;
    for (const Package &package : state.packages)
        if (hasUpdate(package))
            targets.push_back(Clients::InstalledPackage{.id = package.id, .version = package.latestVersion});
    if (targets.empty()) {
        setStatus(state, Status::nothingToUpgrade);
        return Effect::none();
    }
    beginOperation(state, Status::upgrading, {});
    return upgradeEffect(std::move(targets), dependencies);
}

} // namespace

auto Feature::reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Effect {
    return std::visit(Tca::Overloaded{
                          [&](const CacheLoadRequested &) -> Effect { return loadCacheEffect(dependencies); },
                          [&](CacheLoaded loaded) -> Effect {
                              state.installed = std::move(loaded.installed);
                              state.packages.clear();
                              for (const auto &entry : loaded.entries)
                                  state.packages.push_back(resolve(entry, state.installed));
                              refreshUpdateFlag(state);
                              setStatus(state, Status::loadedFromCache);
                              return Effect::none();
                          },
                          [&](CacheLoadFailed failed) -> Effect {
                              failClient(state, std::move(failed.error));
                              return Effect::none();
                          },
                          [](const RefreshTapped &) -> Effect { return Effect::none(); },
                          [&](RefreshRequested requested) -> Effect { return requestRefresh(state, std::move(requested.repositories), dependencies); },
                          [&](InstalledLoaded loaded) -> Effect {
                              state.installed = std::move(loaded.installed);
                              return Effect::none();
                          },
                          [&](RepositoryFetched fetched) -> Effect {
                              for (const auto &entry : fetched.entries)
                                  state.packages.push_back(resolve(entry, state.installed));
                              advanceRefresh(state);
                              return Effect::none();
                          },
                          [&](const RepositoryFetchFailed &) -> Effect {
                              advanceRefresh(state);
                              return Effect::none();
                          },
                          [&](const RefreshFinished &) -> Effect {
                              state.isBusy = false;
                              state.progress = 1.0;
                              setStatus(state, Status::synced);
                              refreshUpdateFlag(state);
                              return Effect::none();
                          },
                          [](const AddRepositoryTapped &) -> Effect { return Effect::none(); },
                          [](const RemoveRepositoryTapped &) -> Effect { return Effect::none(); },
                          [&](const AssetsRequested &requested) -> Effect { return requestAssets(state, requested.packageId, dependencies); },
                          [&](ReleaseFetched fetched) -> Effect {
                              applyRelease(state, fetched.packageId, std::move(fetched.release));
                              return Effect::none();
                          },
                          [&](ReleaseFetchFailed failed) -> Effect {
                              state.isBusy = false;
                              failClient(state, std::move(failed.error));
                              return Effect::none();
                          },
                          [&](InstallTapped tapped) -> Effect { return requestInstall(state, std::move(tapped), dependencies); },
                          [&](InstallFinished finished) -> Effect {
                              applyInstalled(state, std::move(finished));
                              return Effect::none();
                          },
                          [&](InstallFailed failed) -> Effect {
                              state.isBusy = false;
                              failClient(state, std::move(failed.error));
                              return Effect::none();
                          },
                          [&](RemoveTapped tapped) -> Effect { return requestRemove(state, std::move(tapped.packageId), dependencies); },
                          [&](const RemoveFinished &finished) -> Effect {
                              applyRemoved(state, finished.packageId);
                              return Effect::none();
                          },
                          [&](RemoveFailed failed) -> Effect {
                              state.isBusy = false;
                              failClient(state, std::move(failed.error));
                              return Effect::none();
                          },
                          [&](const UpgradeAllTapped &) -> Effect { return requestUpgrade(state, dependencies); },
                          [&](const UpgradeStepFinished &finished) -> Effect {
                              recordInstalled(state, finished.packageId, finished.version);
                              setStatus(state, Status::upgrading, finished.packageId);
                              return Effect::none();
                          },
                          [&](const UpgradeFinished &) -> Effect {
                              state.isBusy = false;
                              setStatus(state, Status::upgraded);
                              refreshUpdateFlag(state);
                              return Effect::none();
                          },
                          [&](UpgradeFailed failed) -> Effect {
                              state.isBusy = false;
                              refreshUpdateFlag(state);
                              failClient(state, std::move(failed.error));
                              return Effect::none();
                          },
                      },
                      std::move(action));
}

} // namespace zexium::Features::Packages
