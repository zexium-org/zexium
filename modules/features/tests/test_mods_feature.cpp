#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "storage_probe.hpp"
#include <chrono>
#include <doctest/doctest.h>
#include <zexium/clients/scheduler.hpp>
#include <zexium/clients/script_client.hpp>
#include <zexium/features/mods/feature.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium;
using namespace zexium::Features::Mods;
using namespace std::chrono_literals;
using Features::Testing::Failures;
using Harness = Tca::Testing::TestStore<Feature>;

namespace {

struct ScriptProbe {
    int started = 0;
    int updated = 0;

    [[nodiscard]] auto client() -> Clients::ScriptClient {
        auto script = Clients::ScriptClient::testValue();
        script.start = [this] { ++started; };
        script.update = [this] { ++updated; };
        return script;
    }
};

[[nodiscard]] auto dependencies(ScriptProbe &probe, Tca::Testing::TestScheduler &scheduler) -> Tca::Dependencies { return Tca::Dependencies{}.with(probe.client()).with(scheduler.executor()); }

} // namespace

TEST_CASE("start loads mods once, then the hook runs every interval") {
    Failures failures;
    ScriptProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies(probe, scheduler), scheduler, failures.handler()};
        store.send(Action{StartRequested{10}}, [](State &expected) {
            expected.phase = Phase::starting;
            expected.hookIntervalMs = 10;
        });
        store.receive(Action{Started{}}, [](State &expected) { expected.phase = Phase::running; });
        CHECK(probe.started == 1);
        store.advance(10ms);
        store.receive(Action{HookTicked{}});
        CHECK(probe.updated == 1);
        store.advance(10ms);
        store.receive(Action{HookTicked{}});
        CHECK(probe.updated == 2);
        store.send(Action{StartRequested{5}});
        CHECK(probe.started == 1);
        store.send(Action{HookIntervalChanged{0}}, [](State &expected) { expected.hookIntervalMs = 1; });
        store.send(Action{StopRequested{}}, [](State &expected) { expected.phase = Phase::notStarted; });
        store.advance(10ms);
    }
    CHECK(probe.updated == 2);
    CHECK(failures.messages.empty());
}

TEST_CASE("hook ticks before start are ignored") {
    Failures failures;
    ScriptProbe probe;
    Tca::Testing::TestScheduler scheduler;
    {
        Harness store{State{}, Feature{}, dependencies(probe, scheduler), scheduler, failures.handler()};
        store.send(Action{HookTicked{}});
        store.send(Action{Started{}});
    }
    CHECK(probe.updated == 0);
    CHECK(failures.messages.empty());
}
