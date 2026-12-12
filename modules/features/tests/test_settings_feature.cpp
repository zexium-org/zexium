#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "storage_probe.hpp"
#include <cstdint>
#include <doctest/doctest.h>
#include <zexium/features/settings/feature.hpp>
#include <zexium/tca/store.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium;
using namespace zexium::Features::Settings;
using Clients::SettingObject;
using Clients::SettingValue;
using Features::Testing::Failures;
using Features::Testing::StorageProbe;
using Harness = Tca::Testing::TestStore<Feature>;

namespace {

[[nodiscard]] auto integer(std::int64_t value) -> SettingValue { return SettingValue{value}; }

[[nodiscard]] auto baseState() -> State {
    State state;
    Clients::set(state.values, "undoCount", integer(32));
    Clients::set(state.values, "theme", SettingValue{std::string{"Dark"}});
    return state;
}

[[nodiscard]] auto dependencies(StorageProbe &probe) -> Tca::Dependencies { return Tca::Dependencies{}.with(probe.client()); }

} // namespace

TEST_CASE("valueChanged stores the value and saves once") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{baseState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{ValueChanged{"undoCount", integer(64)}}, [](State &expected) {
            Clients::set(expected.values, "undoCount", integer(64));
            expected.savePhase = SavePhase::inFlight;
        });
        store.receive(Action{SaveFinished{}}, [](State &expected) { expected.savePhase = SavePhase::idle; });
    }
    CHECK(failures.messages.empty());
    REQUIRE(probe.saved.size() == 1);
    CHECK(*Clients::find(probe.saved.front(), "undoCount") == integer(64));
}

TEST_CASE("valueChanged with an unchanged value does nothing") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{baseState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{ValueChanged{"undoCount", integer(32)}});
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.empty());
}

TEST_CASE("runtime keys update the state without saving") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{baseState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{ValueChanged{"_runtime_projectSampleRate", integer(44100)}}, [](State &expected) { Clients::set(expected.values, "_runtime_projectSampleRate", integer(44100)); });
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.empty());
}

TEST_CASE("saves requested while a save is in flight are coalesced into one with the latest values") {
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    Tca::Store<Feature> store{baseState(), Feature{}, dependencies(probe), scheduler.executor()};
    store.send(Action{ValueChanged{"undoCount", integer(40)}});
    store.send(Action{ValueChanged{"undoCount", integer(50)}});
    store.send(Action{ValueChanged{"undoCount", integer(60)}});
    CHECK(store.state().savePhase == SavePhase::inFlightWithPending);
    scheduler.runPending();
    CHECK(store.state().savePhase == SavePhase::idle);
    REQUIRE(probe.saved.size() == 2);
    CHECK(*Clients::find(probe.saved.front(), "undoCount") == integer(40));
    CHECK(*Clients::find(probe.saved.back(), "undoCount") == integer(60));
}

TEST_CASE("a failed save is recorded and cleared by the next successful save") {
    Failures failures;
    StorageProbe probe;
    probe.failing = true;
    Tca::Testing::TestScheduler scheduler;
    const Clients::SettingsStorageError diskFull{.kind = Clients::SettingsStorageError::Kind::ioFailed, .detail = "disk full"};
    {
        Harness store{baseState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{ValueChanged{"undoCount", integer(1)}}, [](State &expected) {
            Clients::set(expected.values, "undoCount", integer(1));
            expected.savePhase = SavePhase::inFlight;
        });
        store.receive(Action{SaveFailed{diskFull}}, [&diskFull](State &expected) {
            expected.savePhase = SavePhase::idle;
            expected.failure = diskFull;
        });
        probe.failing = false;
        store.send(Action{ValueChanged{"undoCount", integer(2)}}, [](State &expected) {
            Clients::set(expected.values, "undoCount", integer(2));
            expected.savePhase = SavePhase::inFlight;
        });
        store.receive(Action{SaveFinished{}}, [](State &expected) {
            expected.savePhase = SavePhase::idle;
            expected.failure.reset();
        });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("draftApplied overwrites changed keys, skips runtime keys and saves once") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    SettingObject draft = baseState().values;
    Clients::set(draft, "undoCount", integer(99));
    Clients::set(draft, "_runtime_projectSampleRate", integer(1));
    {
        Harness store{baseState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{DraftApplied{draft}}, [](State &expected) {
            Clients::set(expected.values, "undoCount", integer(99));
            expected.savePhase = SavePhase::inFlight;
        });
        store.receive(Action{SaveFinished{}}, [](State &expected) { expected.savePhase = SavePhase::idle; });
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.size() == 1);
}

TEST_CASE("draftApplied without changes does not save") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{baseState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{DraftApplied{baseState().values}});
    }
    CHECK(failures.messages.empty());
    CHECK(probe.saved.empty());
}

TEST_CASE("windowGeometryRecorded is stored in the legacy format and read back") {
    Failures failures;
    StorageProbe probe;
    Tca::Testing::TestScheduler scheduler;
    const WindowGeometry geometry{.x = 10, .y = 20, .width = 600, .height = 500, .maximized = true};
    {
        Harness store{baseState(), Feature{}, dependencies(probe), scheduler, failures.handler()};
        store.send(Action{WindowGeometryRecorded{"systemSettings", geometry}}, [&geometry](State &expected) {
            Clients::set(expected.values, "windowGeometry_systemSettings", SettingValue{encodeWindowGeometry(geometry)});
            expected.savePhase = SavePhase::inFlight;
        });
        store.receive(Action{SaveFinished{}}, [](State &expected) { expected.savePhase = SavePhase::idle; });
        CHECK(windowGeometry(store.state(), "systemSettings") == geometry);
        CHECK_FALSE(windowGeometry(store.state(), "about").has_value());
    }
    CHECK(failures.messages.empty());
}
