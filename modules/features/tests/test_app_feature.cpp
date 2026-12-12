#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "storage_probe.hpp"
#include <cstdint>
#include <doctest/doctest.h>
#include <string>
#include <utility>
#include <zexium/core/version.hpp>
#include <zexium/features/app/feature.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium;
using namespace zexium::Features::App;
using Clients::SettingObject;
using Clients::SettingValue;
using Features::Testing::Failures;
using Features::Testing::StorageProbe;
using Harness = Tca::Testing::TestStore<Feature>;
namespace Settings = Features::Settings;
namespace SystemSettings = Features::SystemSettings;
namespace About = Features::About;

namespace {

[[nodiscard]] auto integer(std::int64_t value) -> SettingValue { return SettingValue{value}; }

[[nodiscard]] auto startedState() -> State {
    State state{.started = true};
    Clients::set(state.settings.values, "undoCount", integer(32));
    return state;
}

[[nodiscard]] auto withEditor(SettingObject draft) -> State {
    State state = startedState();
    state.destination = SystemSettings::State{.draft = std::move(draft)};
    return state;
}

template <class C> [[nodiscard]] auto systemSettingsAction(C child) -> Action { return Action{std::in_place_type<SystemSettings::Action>, SystemSettings::Action{std::move(child)}}; }
template <class C> [[nodiscard]] auto aboutAction(C child) -> Action { return Action{std::in_place_type<About::Action>, About::Action{std::move(child)}}; }
template <class C> [[nodiscard]] auto settingsAction(C child) -> Action { return Action{std::in_place_type<Settings::Action>, Settings::Action{std::move(child)}}; }

[[nodiscard]] auto draftWithUndoCount(std::int64_t count) -> SettingObject {
    SettingObject draft;
    Clients::set(draft, "undoCount", integer(count));
    return draft;
}

[[nodiscard]] auto dependencies(StorageProbe &probe) -> Tca::Dependencies { return Tca::Dependencies{}.with(probe.client()); }

} // namespace

TEST_CASE("appStarted marks the app as started and is idempotent") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{AppStarted{}}, [](State &expected) { expected.started = true; });
        store.send(Action{AppStarted{}});
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("aboutMenuTapped presents the about screen with the build version and closeTapped dismisses it") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{startedState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{AboutMenuTapped{}}, [](State &expected) { expected.destination = About::State{.version = zexium::VERSION_STRING, .codename = zexium::VERSION_CODENAME}; });
        CHECK(kindOf(store.state().destination) == DestinationKind::about);
        store.send(aboutAction(About::CloseTapped{}), [](State &expected) { expected.destination.reset(); });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("systemSettingsMenuTapped presents the editor seeded with the current settings") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{startedState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{SystemSettingsMenuTapped{}}, [](State &expected) { expected.destination = SystemSettings::State{.draft = expected.settings.values}; });
        CHECK(kindOf(store.state().destination) == DestinationKind::systemSettings);
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("draft edits do not touch the committed settings") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{withEditor(startedState().settings.values), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(systemSettingsAction(SystemSettings::DraftValueChanged{"undoCount", integer(64)}), [](State &expected) { expected.destination = SystemSettings::State{.draft = draftWithUndoCount(64)}; });
        CHECK(*Clients::find(store.state().settings.values, "undoCount") == integer(32));
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.empty());
}

TEST_CASE("applyTapped commits the draft, saves it and keeps the editor open") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{withEditor(draftWithUndoCount(64)), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(systemSettingsAction(SystemSettings::ApplyTapped{}), [](State &expected) {
            Clients::set(expected.settings.values, "undoCount", integer(64));
            expected.settings.savePhase = Settings::SavePhase::inFlight;
        });
        store.receive(settingsAction(Settings::SaveFinished{}), [](State &expected) { expected.settings.savePhase = Settings::SavePhase::idle; });
        CHECK(kindOf(store.state().destination) == DestinationKind::systemSettings);
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.size() == 1);
}

TEST_CASE("okTapped commits the draft and dismisses the editor") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{withEditor(draftWithUndoCount(64)), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(systemSettingsAction(SystemSettings::OkTapped{}), [](State &expected) {
            Clients::set(expected.settings.values, "undoCount", integer(64));
            expected.settings.savePhase = Settings::SavePhase::inFlight;
            expected.destination.reset();
        });
        store.receive(settingsAction(Settings::SaveFinished{}), [](State &expected) { expected.settings.savePhase = Settings::SavePhase::idle; });
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.size() == 1);
}

TEST_CASE("closeTapped and destinationDismissed discard the draft without saving") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{withEditor(draftWithUndoCount(64)), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(systemSettingsAction(SystemSettings::CloseTapped{}), [](State &expected) { expected.destination.reset(); });
        store.send(Action{SystemSettingsMenuTapped{}}, [](State &expected) { expected.destination = SystemSettings::State{.draft = expected.settings.values}; });
        store.send(Action{DestinationDismissed{}}, [](State &expected) { expected.destination.reset(); });
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.empty());
}

TEST_CASE("reloadTapped resets the draft to the committed settings") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{withEditor(draftWithUndoCount(64)), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(systemSettingsAction(SystemSettings::ReloadTapped{}), [](State &expected) { expected.destination = SystemSettings::State{.draft = expected.settings.values}; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("editor actions are ignored while another screen is presented or nothing is presented") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{startedState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(systemSettingsAction(SystemSettings::OkTapped{}));
        store.send(Action{AboutMenuTapped{}}, [](State &expected) { expected.destination = About::State{.version = zexium::VERSION_STRING, .codename = zexium::VERSION_CODENAME}; });
        store.send(systemSettingsAction(SystemSettings::CloseTapped{}));
        store.send(systemSettingsAction(SystemSettings::DraftValueChanged{"undoCount", integer(1)}));
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.empty());
}

TEST_CASE("settings actions are routed to the settings reducer") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{startedState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(settingsAction(Settings::ValueChanged{"_runtime_projectSampleRate", integer(44100)}), [](State &expected) { Clients::set(expected.settings.values, "_runtime_projectSampleRate", integer(44100)); });
    }
    CHECK(failures.messages.empty());
}

namespace Packages = Features::Packages;

namespace {

template <class C> [[nodiscard]] auto packagesAction(C child) -> Action { return Action{std::in_place_type<Packages::Action>, Packages::Action{std::move(child)}}; }

[[nodiscard]] auto repositoryList(std::vector<std::string> urls) -> SettingValue {
    Clients::SettingArray array;
    for (auto &url : urls)
        array.emplace_back(std::move(url));
    return SettingValue{std::move(array)};
}

[[nodiscard]] auto stateWithRepositories(std::vector<std::string> urls) -> State {
    State state = startedState();
    Clients::set(state.settings.values, "packageRepositoryUrls", repositoryList(std::move(urls)));
    return state;
}

[[nodiscard]] auto packageDependencies(StorageProbe &probe, Clients::PackageClient client) -> Tca::Dependencies { return Tca::Dependencies{}.with(probe.client()).with(std::move(client)); }

} // namespace

TEST_CASE("addRepositoryTapped appends a new url to the settings and saves") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{stateWithRepositories({"https://a"}), Feature{}, packageDependencies(probe, Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(packagesAction(Packages::AddRepositoryTapped{"https://b"}), [](State &expected) {
            Clients::set(expected.settings.values, "packageRepositoryUrls", repositoryList({"https://a", "https://b"}));
            expected.settings.savePhase = Features::Settings::SavePhase::inFlight;
        });
        store.receive(settingsAction(Settings::SaveFinished{}), [](State &expected) { expected.settings.savePhase = Features::Settings::SavePhase::idle; });
        store.send(packagesAction(Packages::AddRepositoryTapped{"https://b"}));
        store.send(packagesAction(Packages::AddRepositoryTapped{""}));
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.size() == 1);
}

TEST_CASE("removeRepositoryTapped removes a known url and ignores an unknown one") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{stateWithRepositories({"https://a", "https://b"}), Feature{}, packageDependencies(probe, Clients::PackageClient::testValue()), scheduler, failures.handler()};
        store.send(packagesAction(Packages::RemoveRepositoryTapped{"https://zzz"}));
        store.send(packagesAction(Packages::RemoveRepositoryTapped{"https://a"}), [](State &expected) {
            Clients::set(expected.settings.values, "packageRepositoryUrls", repositoryList({"https://b"}));
            expected.settings.savePhase = Features::Settings::SavePhase::inFlight;
        });
        store.receive(settingsAction(Settings::SaveFinished{}), [](State &expected) { expected.settings.savePhase = Features::Settings::SavePhase::idle; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("refreshTapped syncs the repositories stored in the settings") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        auto client = Clients::PackageClient::testValue();
        client.loadInstalled = []() -> Clients::PackageClient::Result<std::vector<Clients::InstalledPackage>> { return std::unexpected{Clients::PackageError{Clients::PackageError::Kind::ioFailed, "none"}}; };
        client.fetchRepository = [](const std::string &) -> Clients::PackageClient::Result<std::vector<Clients::PackageEntry>> { return std::vector<Clients::PackageEntry>{}; };
        Harness store{stateWithRepositories({"https://a"}), Feature{}, packageDependencies(probe, std::move(client)), scheduler, failures.handler()};
        store.send(packagesAction(Packages::RefreshTapped{}), [](State &expected) {
            expected.packages.isBusy = true;
            expected.packages.status = Packages::Status::syncing;
            expected.packages.repositoriesTotal = 1;
        });
        store.receive(packagesAction(Packages::RepositoryFetched{}), [](State &expected) {
            expected.packages.repositoriesDone = 1;
            expected.packages.progress = 1.0;
        });
        store.receive(packagesAction(Packages::RefreshFinished{}), [](State &expected) {
            expected.packages.isBusy = false;
            expected.packages.status = Packages::Status::synced;
        });
    }
    CHECK(failures.messages.empty());
}
