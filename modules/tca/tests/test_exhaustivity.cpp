#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "counter_feature.hpp"
#include <chrono>
#include <doctest/doctest.h>
#include <string>
#include <vector>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium::Tca;
using namespace zexium::Tca::Sample;
using namespace zexium::Tca::Testing;
using namespace std::chrono_literals;

namespace {
struct Failures {
    std::vector<std::string> messages;
    [[nodiscard]] auto handler() {
        return [this](const std::string &message) { messages.push_back(message); };
    }
};
using Harness = TestStore<CounterFeature>;
using State = CounterFeature::State;
using Counter = CounterFeature;

auto contains(const std::string &text, const std::string &part) -> bool { return text.find(part) != std::string::npos; }
} // namespace

TEST_CASE("a matching expectation passes") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::IncrementButtonTapped{}, [](State &state) { state.count = 1; });
    store.finish();
    CHECK(failures.messages.empty());
    CHECK(store.state().count == 1);
}

TEST_CASE("a state change without expectation fails and reports the state") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::IncrementButtonTapped{});
    REQUIRE(failures.messages.size() == 1);
    CHECK(contains(failures.messages.front(), "count=1"));
}

TEST_CASE("a wrong expectation fails") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::IncrementButtonTapped{}, [](State &state) { state.count = 5; });
    CHECK(failures.messages.size() == 1);
}

TEST_CASE("receive handles an effect action") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::FactButtonTapped{}, [](State &state) { state.isFactLoading = true; });
    store.receive(Counter::FactResponse{"fact 0"}, [](State &state) {
        state.isFactLoading = false;
        state.fact = "fact 0";
    });
    store.finish();
    CHECK(failures.messages.empty());
}

TEST_CASE("an unreceived action fails at finish") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::FactButtonTapped{}, [](State &state) { state.isFactLoading = true; });
    store.finish();
    REQUIRE(failures.messages.size() == 1);
    CHECK(contains(failures.messages.front(), "not handled"));
}

TEST_CASE("receive of a different action fails") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::FactButtonTapped{}, [](State &state) { state.isFactLoading = true; });
    store.receive(Counter::DebounceElapsed{}, [](State &state) {
        state.isFactLoading = false;
        state.fact = "fact 0";
    });
    store.finish();
    CHECK(failures.messages.size() == 1);
}

TEST_CASE("receive without a pending action fails") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.receive(Counter::TimerTicked{});
    CHECK(failures.messages.size() == 1);
}

TEST_CASE("send while an action is pending fails") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::FactButtonTapped{}, [](State &state) { state.isFactLoading = true; });
    store.send(Counter::IncrementButtonTapped{}, [](State &state) { state.count = 1; });
    store.receive(Counter::FactResponse{"fact 0"}, [](State &state) {
        state.isFactLoading = false;
        state.fact = "fact 0";
    });
    store.finish();
    CHECK(failures.messages.size() == 1);
}

TEST_CASE("a running effect fails at finish") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::TimerToggled{}, [](State &state) { state.isTimerRunning = true; });
    store.finish();
    REQUIRE(failures.messages.size() == 1);
    CHECK(contains(failures.messages.front(), "still running"));
}

TEST_CASE("timer ticks are received after advancing time and stop after cancellation") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::TimerToggled{}, [](State &state) { state.isTimerRunning = true; });
    store.advance(1s);
    store.receive(Counter::TimerTicked{}, [](State &state) { state.count = 1; });
    store.advance(1s);
    store.receive(Counter::TimerTicked{}, [](State &state) { state.count = 2; });
    store.send(Counter::TimerToggled{}, [](State &state) { state.isTimerRunning = false; });
    store.advance(5s);
    store.finish();
    CHECK(failures.messages.empty());
    CHECK(store.state().count == 2);
}

TEST_CASE("debounce delivers only the last tap") {
    Failures failures;
    TestScheduler scheduler;
    Harness store(State{}, Counter{}, testDependencies(), scheduler, failures.handler());
    store.send(Counter::DebouncedIncrementTapped{});
    store.advance(100ms);
    store.send(Counter::DebouncedIncrementTapped{});
    store.advance(299ms);
    store.advance(1ms);
    store.receive(Counter::DebounceElapsed{}, [](State &state) { state.count = 1; });
    store.finish();
    CHECK(failures.messages.empty());
}
