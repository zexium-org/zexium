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
