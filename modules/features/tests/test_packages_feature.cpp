#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "storage_probe.hpp"
#include <doctest/doctest.h>
#include <expected>
#include <zexium/core/version.hpp>
#include <zexium/features/packages/feature.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium;
using namespace zexium::Features::Packages;
using Clients::InstalledPackage;
using Clients::PackageEntry;
using Clients::PackageError;
using Features::Testing::Failures;
using Harness = Tca::Testing::TestStore<Feature>;

namespace {

[[nodiscard]] auto entry(std::string id, std::string indexVersion, std::string feedVersion = {}) -> PackageEntry {
    return PackageEntry{
        .id = id, .displayName = "Name " + id, .type = "effect", .description = {}, .author = {}, .releaseFeed = "https://example.org/o/r/releases.atom", .repositoryUrl = {}, .indexVersion = std::move(indexVersion), .feedVersion = std::move(feedVersion)};
}

[[nodiscard]] auto package(std::string id, std::string installed, std::string latest) -> Package {
    return Package{
        .id = id, .displayName = "Name " + id, .type = "effect", .description = {}, .author = {}, .releaseFeed = "https://example.org/o/r/releases.atom", .repositoryUrl = {}, .installedVersion = std::move(installed), .latestVersion = std::move(latest)};
}

[[nodiscard]] auto networkError() -> PackageError { return PackageError{PackageError::Kind::network, "offline"}; }

[[nodiscard]] auto dependencies(Clients::PackageClient client) -> Tca::Dependencies { return Tca::Dependencies{}.with(std::move(client)); }

[[nodiscard]] auto stateWith(std::vector<Package> packages) -> State {
    State state;
    state.packages = std::move(packages);
    return state;
}

} // namespace

TEST_CASE("compareVersions orders numeric and textual parts") {
    CHECK(compareVersions("1.2.3", "1.2.3") == 0);
    CHECK(compareVersions("v1.2.3", "1.2.3") == 0);
    CHECK(compareVersions("1.10.0", "1.9.0") > 0);
    CHECK(compareVersions("1.2", "1.2.1") < 0);
    CHECK(compareVersions("1.2.1", "1.2") > 0);
    CHECK(compareVersions("1.0.beta", "1.0.alpha") > 0);
}

TEST_CASE("hasUpdate requires an installed and a newer latest version") {
    CHECK(hasUpdate(package("a", "1.0.0", "1.1.0")));
    CHECK_FALSE(hasUpdate(package("a", "1.1.0", "1.1.0")));
    CHECK_FALSE(hasUpdate(package("a", "", "1.1.0")));
    CHECK_FALSE(hasUpdate(package("a", "1.0.0", "")));
}

TEST_CASE("searchPackages matches display name or id ignoring ASCII case") {
    const State state = stateWith({package("org.a.one", "", ""), package("org.b.two", "", "")});
    CHECK(searchPackages(state, "").size() == 2);
    CHECK(searchPackages(state, "NAME ORG.A").size() == 1);
    CHECK(searchPackages(state, "ORG.B").size() == 1);
    CHECK(searchPackages(state, "zzz").empty());
}

TEST_CASE("cache load resolves versions against installed packages and the feed") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        auto client = Clients::PackageClient::testValue();
        client.loadCache = [] {
            return Clients::PackageClient::Result<std::pair<std::vector<PackageEntry>, std::vector<InstalledPackage>>>{std::pair{std::vector{entry("a", "1.0.0", "v1.2.0"), entry("b", "2.0.0")}, std::vector{InstalledPackage{"a", "1.0.0"}}}};
        };
        Harness store{State{}, Feature{}, dependencies(std::move(client)), scheduler, failures.handler()};
        store.send(Action{CacheLoadRequested{}});
        store.receive(Action{CacheLoaded{{entry("a", "1.0.0", "v1.2.0"), entry("b", "2.0.0")}, {InstalledPackage{"a", "1.0.0"}}}}, [](State &expected) {
            expected.installed = {InstalledPackage{"a", "1.0.0"}};
            expected.packages = {package("a", "1.0.0", "1.2.0"), package("b", "", "2.0.0")};
            expected.hasUpdatesAvailable = true;
            expected.status = Status::loadedFromCache;
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("the app package is always installed at the running version and never older") {
    State state;
    Tca::Testing::TestScheduler scheduler;
    Failures failures;
    {
        Harness store{state, Feature{}, dependencies(Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(Action{CacheLoaded{{entry(std::string{kAppPackageId}, "0.0.0")}, {}}}, [](State &expected) {
            expected.packages = {package(std::string{kAppPackageId}, zexium::VERSION_STRING, zexium::VERSION_STRING)};
            expected.status = Status::loadedFromCache;
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("refresh fetches every repository and settles") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        auto client = Clients::PackageClient::testValue();
        client.loadInstalled = [] { return Clients::PackageClient::Result<std::vector<InstalledPackage>>{std::vector{InstalledPackage{"a", "1.0.0"}}}; };
        client.fetchRepository = [](const std::string &url) -> Clients::PackageClient::Result<std::vector<PackageEntry>> {
            if (url == "https://ok")
                return std::vector{entry("a", "1.1.0")};
            return std::unexpected{networkError()};
        };
        Harness store{stateWith({package("stale", "", "")}), Feature{}, dependencies(std::move(client)), scheduler, failures.handler()};
        store.send(Action{RefreshRequested{{"https://ok", "https://down"}}}, [](State &expected) {
            expected.packages.clear();
            expected.isBusy = true;
            expected.status = Status::syncing;
            expected.repositoriesTotal = 2;
        });
        store.receive(Action{InstalledLoaded{{InstalledPackage{"a", "1.0.0"}}}}, [](State &expected) { expected.installed = {InstalledPackage{"a", "1.0.0"}}; });
        store.receive(Action{RepositoryFetched{{entry("a", "1.1.0")}}}, [](State &expected) {
            expected.packages = {package("a", "1.0.0", "1.1.0")};
            expected.repositoriesDone = 1;
            expected.progress = 0.5;
        });
        store.receive(Action{RepositoryFetchFailed{"https://down", networkError()}}, [](State &expected) {
            expected.repositoriesDone = 2;
            expected.progress = 1.0;
        });
        store.receive(Action{RefreshFinished{}}, [](State &expected) {
            expected.isBusy = false;
            expected.status = Status::synced;
            expected.hasUpdatesAvailable = true;
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("refresh with no repositories clears the list and stays idle; refresh while busy is ignored") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{stateWith({package("a", "", "")}), Feature{}, dependencies(Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(Action{RefreshRequested{{}}}, [](State &expected) {
            expected.packages.clear();
            expected.status = Status::syncing;
        });
    }
    {
        State busy;
        busy.isBusy = true;
        Harness store{busy, Feature{}, dependencies(Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(Action{RefreshRequested{{"https://ok"}}});
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("assets are fetched from the repository derived from the release feed") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        std::string requested;
        auto client = Clients::PackageClient::testValue();
        client.fetchRelease = [&requested](const std::string &url) -> Clients::PackageClient::Result<Clients::ReleaseInfo> {
            requested = url;
            return Clients::ReleaseInfo{.author = "alice", .body = std::string(250, 'x'), .assets = {Clients::PackageAsset{"a.zip", 10, "https://dl/a.zip"}}};
        };
        Harness store{stateWith({package("a", "", "1.0.0")}), Feature{}, dependencies(std::move(client)), scheduler, failures.handler()};
        store.send(Action{AssetsRequested{"a"}}, [](State &expected) {
            expected.isBusy = true;
            expected.status = Status::searchingAssets;
            expected.statusSubject = "a";
        });
        store.receive(Action{ReleaseFetched{"a", Clients::ReleaseInfo{.author = "alice", .body = std::string(250, 'x'), .assets = {Clients::PackageAsset{"a.zip", 10, "https://dl/a.zip"}}}}}, [](State &expected) {
            expected.isBusy = false;
            expected.packages.front().author = "alice";
            expected.packages.front().description = std::string(200, 'x') + "...";
            expected.assetChoice = AssetChoice{.packageId = "a", .assets = {Clients::PackageAsset{"a.zip", 10, "https://dl/a.zip"}}};
        });
        CHECK(requested == "https://example.org/o/r");
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("asset lookup failures are recorded without starting work") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{stateWith({Package{.id = "noRepo"}}), Feature{}, dependencies(Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(Action{AssetsRequested{"missing"}}, [](State &expected) { expected.failure = Failure{.kind = Failure::Kind::packageNotFound, .clientKind = std::nullopt, .detail = "missing"}; });
        store.send(Action{AssetsRequested{"noRepo"}}, [](State &expected) { expected.failure = Failure{.kind = Failure::Kind::unidentifiableRepository, .clientKind = std::nullopt, .detail = {}}; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("a release without assets is a failure; a client error ends the operation") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        State busy = stateWith({package("a", "", "1.0.0")});
        busy.isBusy = true;
        Harness store{busy, Feature{}, dependencies(Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(Action{ReleaseFetched{"a", Clients::ReleaseInfo{}}}, [](State &expected) {
            expected.isBusy = false;
            expected.failure = Failure{.kind = Failure::Kind::noAssets, .clientKind = std::nullopt, .detail = {}};
        });
        store.send(Action{ReleaseFetchFailed{networkError()}}, [](State &expected) { expected.failure = Failure{.kind = Failure::Kind::client, .clientKind = PackageError::Kind::network, .detail = "offline"}; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("install records the version and recomputes the update flag") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        auto client = Clients::PackageClient::testValue();
        client.install = [](const std::string &, const std::string &, const std::string &) -> Clients::PackageClient::Result<void> { return {}; };
        Harness store{stateWith({package("a", "", "1.0.0")}), Feature{}, dependencies(std::move(client)), scheduler, failures.handler()};
        store.send(Action{InstallTapped{"a", "https://dl/a.zip"}}, [](State &expected) {
            expected.isBusy = true;
            expected.status = Status::installing;
            expected.statusSubject = "a";
        });
        store.receive(Action{InstallFinished{"a", "1.0.0", "https://dl/a.zip"}}, [](State &expected) {
            expected.isBusy = false;
            expected.progress = 1.0;
            expected.status = Status::installed;
            expected.installed = {InstalledPackage{"a", "1.0.0"}};
            expected.packages.front().installedVersion = "1.0.0";
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("installing the app package yields a self update instead of a record") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        State busy = stateWith({package(std::string{kAppPackageId}, "0.0.0", "9.9.9")});
        busy.isBusy = true;
        Harness store{busy, Feature{}, dependencies(Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(Action{InstallFinished{std::string{kAppPackageId}, "9.9.9", "https://dl/app"}}, [](State &expected) {
            expected.isBusy = false;
            expected.progress = 1.0;
            expected.status = Status::selfUpdateReady;
            expected.selfUpdate = SelfUpdate{.version = "9.9.9", .downloadUrl = "https://dl/app"};
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("install guards: busy, unknown package, missing asset url") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        State busy = stateWith({package("a", "", "1.0.0")});
        busy.isBusy = true;
        Harness store{busy, Feature{}, dependencies(Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(Action{InstallTapped{"a", "https://dl"}});
    }
    {
        Harness store{stateWith({package("a", "", "1.0.0")}), Feature{}, dependencies(Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(Action{InstallTapped{"zzz", "https://dl"}}, [](State &expected) { expected.failure = Failure{.kind = Failure::Kind::packageNotFound, .clientKind = std::nullopt, .detail = "zzz"}; });
        store.send(Action{InstallTapped{"a", ""}}, [](State &expected) { expected.failure = Failure{.kind = Failure::Kind::missingAssetUrl, .clientKind = std::nullopt, .detail = {}}; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("remove clears the installed version; the app package cannot be removed") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        auto client = Clients::PackageClient::testValue();
        client.remove = [](const std::string &) -> Clients::PackageClient::Result<void> { return {}; };
        State initial = stateWith({package("a", "1.0.0", "1.0.0"), package(std::string{kAppPackageId}, "0.0.0", "0.0.0")});
        initial.installed = {InstalledPackage{"a", "1.0.0"}};
        Harness store{initial, Feature{}, dependencies(std::move(client)), scheduler, failures.handler()};
        store.send(Action{RemoveTapped{std::string{kAppPackageId}}});
        store.send(Action{RemoveTapped{"a"}}, [](State &expected) {
            expected.isBusy = true;
            expected.status = Status::removing;
            expected.statusSubject = "a";
        });
        store.receive(Action{RemoveFinished{"a"}}, [](State &expected) {
            expected.isBusy = false;
            expected.status = Status::removed;
            expected.installed.clear();
            expected.packages.front().installedVersion.clear();
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("upgrade installs every outdated package in order and stops at the first failure") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        auto client = Clients::PackageClient::testValue();
        client.install = [](const std::string &id, const std::string &, const std::string &) -> Clients::PackageClient::Result<void> {
            if (id == "bad")
                return std::unexpected{networkError()};
            return {};
        };
        Harness store{stateWith({package("a", "1.0.0", "2.0.0"), package("bad", "1.0.0", "2.0.0"), package("c", "1.0.0", "2.0.0"), package("fresh", "1.0.0", "1.0.0")}), Feature{}, dependencies(std::move(client)), scheduler, failures.handler()};
        store.send(Action{UpgradeAllTapped{}}, [](State &expected) {
            expected.isBusy = true;
            expected.status = Status::upgrading;
        });
        store.receive(Action{UpgradeStepFinished{"a", "2.0.0"}}, [](State &expected) {
            expected.installed = {InstalledPackage{"a", "2.0.0"}};
            expected.packages[0].installedVersion = "2.0.0";
            expected.statusSubject = "a";
        });
        store.receive(Action{UpgradeFailed{networkError()}}, [](State &expected) {
            expected.isBusy = false;
            expected.hasUpdatesAvailable = true;
            expected.failure = Failure{.kind = Failure::Kind::client, .clientKind = PackageError::Kind::network, .detail = "offline"};
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("upgrade with nothing outdated only reports status") {
    Failures failures;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{stateWith({package("a", "1.0.0", "1.0.0")}), Feature{}, dependencies(Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(Action{UpgradeAllTapped{}}, [](State &expected) { expected.status = Status::nothingToUpgrade; });
    }
    CHECK(failures.messages.empty());
}
