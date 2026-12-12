#include <QCoreApplication>
#include <optional>
#include <utility>
#include <zexium/features/app/package_repositories.hpp>
#include <zexium/features/packages/state.hpp>
#include <zexium/ui/bindings/packages_facade.hpp>

namespace zexium::UI {

namespace App = Features::App;
namespace Packages = Features::Packages;
using Clients::PackageError;

namespace {

/// 文言の翻訳コンテキストは旧 PackageManager のものを引き継ぐ（既存の翻訳を保つ）。
[[nodiscard]] auto translated(const char *source) -> QString { return QCoreApplication::translate("zexium::Core::PackageManager", source); }
[[nodiscard]] auto fromStd(const std::string &text) -> QString { return QString::fromStdString(text); }

[[nodiscard]] auto statusMessage(const Packages::State &state) -> QString {
    const auto subject = fromStd(state.statusSubject);
    using S = Packages::Status;
    switch (state.status) {
    case S::idle:
        return translated("待機中");
    case S::loadedFromCache:
        return translated("キャッシュからパッケージをロードしました（更新を確認するには「同期」を押してください）");
    case S::syncing:
        return translated("リポジトリを同期中...");
    case S::synced:
        return translated("同期完了");
    case S::searchingAssets:
        return translated("利用可能なファイルを検索中...");
    case S::installing:
        return translated("パッケージのインストール中: %1").arg(subject);
    case S::installed:
        return translated("インストール完了: %1").arg(subject);
    case S::selfUpdateReady:
        return translated("zexiumのアップデートがダウンロード可能です。再起動して適用してください。");
    case S::removing:
        return translated("パッケージを削除中: %1").arg(subject);
    case S::removed:
        return translated("削除完了: %1").arg(subject);
    case S::upgrading:
        return translated("パッケージをアップグレード中: %1").arg(subject);
    case S::nothingToUpgrade:
        return translated("アップグレード可能なパッケージはありません。");
    case S::upgraded:
        return translated("すべてのアップグレードが完了しました");
    }
    return {};
}

[[nodiscard]] auto clientMessage(const Packages::Failure &failure) -> QString {
    switch (failure.clientKind.value_or(PackageError::Kind::network)) {
    case PackageError::Kind::unsupportedHost:
        return translated("サポートされていないリポジトリホストです。");
    case PackageError::Kind::malformed:
        return translated("リポジトリURLの形式が正しくありません。");
    case PackageError::Kind::network:
    case PackageError::Kind::ioFailed:
        break;
    }
    return translated("リリース情報の取得に失敗しました (%1): %2").arg(QString::number(static_cast<int>(failure.clientKind.value_or(PackageError::Kind::network))), fromStd(failure.detail));
}

[[nodiscard]] auto failureMessage(const Packages::Failure &failure) -> QString {
    using K = Packages::Failure::Kind;
    switch (failure.kind) {
    case K::packageNotFound:
        return translated("パッケージが見つかりません: %1").arg(fromStd(failure.detail));
    case K::missingAssetUrl:
        return translated("ダウンロードURLが指定されていません。アセット情報を取得してください。");
    case K::unidentifiableRepository:
        return translated("パッケージのリポジトリURLを特定できません。");
    case K::noAssets:
        return translated("ダウンロード可能なファイルが見つかりませんでした。");
    case K::client:
        break;
    }
    return clientMessage(failure);
}

[[nodiscard]] auto toMap(const Packages::Package &package) -> QVariantMap {
    const auto latest = fromStd(package.latestVersion);
    return {{QStringLiteral("id"), fromStd(package.id)},
            {QStringLiteral("display_name"), fromStd(package.displayName)},
            {QStringLiteral("type"), fromStd(package.type)},
            {QStringLiteral("description"), fromStd(package.description)},
            {QStringLiteral("author"), fromStd(package.author)},
            {QStringLiteral("installed_version"), fromStd(package.installedVersion)},
            {QStringLiteral("latest_version"), latest},
            {QStringLiteral("version"), latest},
            {QStringLiteral("repository_url"), fromStd(package.repositoryUrl)},
            {QStringLiteral("release_feed"), fromStd(package.releaseFeed)}};
}

[[nodiscard]] auto toList(const std::vector<Packages::Package> &packages) -> QVariantList {
    QVariantList list;
    for (const auto &package : packages)
        list.append(toMap(package));
    return list;
}

} // namespace

PackagesFacade::PackagesFacade(Store store, QObject *parent) : StoreFacade(parent), m_store(std::move(store)) {
    retain(m_store.observe([](const App::State &state) { return App::packageRepositoryUrls(state.settings); }, [this](const auto &) { emit repositoriesChanged(); }));
    retain(m_store.observe([](const App::State &state) { return state.packages.isBusy; }, [this](bool) { emit isBusyChanged(); }));
    retain(m_store.observe([](const App::State &state) { return state.packages.packages; }, [this](const auto &) { emit packageListChanged(); }));
    retain(m_store.observe([](const App::State &state) { return std::pair{state.packages.status, state.packages.statusSubject}; }, [this](const auto &) { emit statusTextChanged(); }));
    retain(m_store.observe([](const App::State &state) { return state.packages.progress; }, [this](double) { emit progressChanged(); }));
    retain(m_store.observe([](const App::State &state) { return state.packages.hasUpdatesAvailable; }, [this](bool) { emit hasUpdatesAvailableChanged(); }));
    retain(m_store.observe([](const App::State &state) { return state.packages.failure; },
                           [this](const std::optional<Packages::Failure> &failure) {
                               if (failure)
                                   emit errorOccurred(failureMessage(*failure));
                           }));
    retain(m_store.observe([](const App::State &state) { return state.packages.assetChoice; },
                           [this](const std::optional<Packages::AssetChoice> &choice) {
                               if (!choice)
                                   return;
                               QVariantList assets;
                               for (const auto &asset : choice->assets)
                                   assets.append(QVariantMap{{QStringLiteral("name"), fromStd(asset.name)}, {QStringLiteral("size"), static_cast<qlonglong>(asset.size)}, {QStringLiteral("url"), fromStd(asset.url)}});
                               emit assetsReady(fromStd(choice->packageId), assets);
                           }));
    retain(m_store.observe([](const App::State &state) { return state.packages.selfUpdate; },
                           [this](const std::optional<Packages::SelfUpdate> &update) {
                               if (update)
                                   emit selfUpdateAvailable(fromStd(update->version), fromStd(update->downloadUrl));
                           }));
}

auto PackagesFacade::repositories() const -> QStringList {
    QStringList urls;
    for (const auto &url : App::packageRepositoryUrls(m_store.state().settings))
        urls.append(fromStd(url));
    return urls;
}
auto PackagesFacade::isBusy() const -> bool { return m_store.state().packages.isBusy; }
auto PackagesFacade::packageList() const -> QVariantList { return toList(m_store.state().packages.packages); }
auto PackagesFacade::statusText() const -> QString { return statusMessage(m_store.state().packages); }
auto PackagesFacade::progress() const -> double { return m_store.state().packages.progress; }
auto PackagesFacade::hasUpdatesAvailable() const -> bool { return m_store.state().packages.hasUpdatesAvailable; }

QVariantList PackagesFacade::searchPackages(const QString &query) const {
    QVariantList list;
    for (const auto *package : Packages::searchPackages(m_store.state().packages, query.toStdString()))
        list.append(toMap(*package));
    return list;
}

void PackagesFacade::addRepository(const QString &url) const { m_store.send(App::Action{Packages::Action{Packages::AddRepositoryTapped{url.toStdString()}}}); }
void PackagesFacade::removeRepository(const QString &url) const { m_store.send(App::Action{Packages::Action{Packages::RemoveRepositoryTapped{url.toStdString()}}}); }
void PackagesFacade::refreshRepositories() const { m_store.send(App::Action{Packages::Action{Packages::RefreshTapped{}}}); }
void PackagesFacade::upgradeAllPackages() const { m_store.send(App::Action{Packages::Action{Packages::UpgradeAllTapped{}}}); }
void PackagesFacade::installPackage(const QString &id, const QString &assetUrl) const { m_store.send(App::Action{Packages::Action{Packages::InstallTapped{id.toStdString(), assetUrl.toStdString()}}}); }
void PackagesFacade::removePackage(const QString &id) const { m_store.send(App::Action{Packages::Action{Packages::RemoveTapped{id.toStdString()}}}); }
void PackagesFacade::fetchAssets(const QString &id) const { m_store.send(App::Action{Packages::Action{Packages::AssetsRequested{id.toStdString()}}}); }

} // namespace zexium::UI
