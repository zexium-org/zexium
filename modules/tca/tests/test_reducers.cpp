#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "app_feature.hpp"
#include <chrono>
#include <doctest/doctest.h>
#include <string>
#include <vector>
#include <zexium/tca/store.hpp>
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
using AppHarness = TestStore<AppReducer>;
using Counter = CounterFeature;
} // namespace

TEST_CASE("scope routes child actions and the parent logic observes them") {
    Failures failures;
    TestScheduler scheduler;
    AppHarness store(AppFeature::State{}, AppFeature::makeReducer(), testDependencies(), scheduler, failures.handler());
    store.send(counterAction(Counter::IncrementButtonTapped{}), [](AppFeature::State &state) {
        state.counter.count = 1;
        state.counterActionCount = 1;
    });
    store.finish();
    CHECK(failures.messages.empty());
}

TEST_CASE("ifLet ignores child actions while the child state is absent") {
    Failures failures;
    TestScheduler scheduler;
    AppHarness store(AppFeature::State{}, AppFeature::makeReducer(), testDependencies(), scheduler, failures.handler());
    store.send(labelAction(LabelFeature::TextChanged{"x"}));
    store.finish();
    CHECK(failures.messages.empty());
    CHECK_FALSE(store.state().label.has_value());
}

TEST_CASE("ifLet reduces once the child state exists") {
    Failures failures;
    TestScheduler scheduler;
    AppHarness store(AppFeature::State{}, AppFeature::makeReducer(), testDependencies(), scheduler, failures.handler());
    store.send(AppFeature::ShowLabelTapped{}, [](AppFeature::State &state) { state.label = LabelFeature::State{"hello"}; });
    store.send(labelAction(LabelFeature::TextChanged{"changed"}), [](AppFeature::State &state) { state.label = LabelFeature::State{"changed"}; });
    store.send(AppFeature::HideLabelTapped{}, [](AppFeature::State &state) { state.label.reset(); });
    store.finish();
    CHECK(failures.messages.empty());
}

TEST_CASE("combined reducers lift child effects into the parent action") {
    Failures failures;
    TestScheduler scheduler;
    AppHarness store(AppFeature::State{}, AppFeature::makeReducer(), testDependencies(), scheduler, failures.handler());
    store.send(counterAction(Counter::FactButtonTapped{}), [](AppFeature::State &state) {
        state.counter.isFactLoading = true;
        state.counterActionCount = 1;
    });
    store.receive(counterAction(Counter::FactResponse{"fact 0"}), [](AppFeature::State &state) {
        state.counter.isFactLoading = false;
        state.counter.fact = "fact 0";
        state.counterActionCount = 2;
    });
    store.finish();
    CHECK(failures.messages.empty());
}

TEST_CASE("cancel ids keep their identity across embedding") {
    Failures failures;
    TestScheduler scheduler;
    AppHarness store(AppFeature::State{}, AppFeature::makeReducer(), testDependencies(), scheduler, failures.handler());
    store.send(counterAction(Counter::TimerToggled{}), [](AppFeature::State &state) {
        state.counter.isTimerRunning = true;
        state.counterActionCount = 1;
    });
    store.send(counterAction(Counter::TimerToggled{}), [](AppFeature::State &state) {
        state.counter.isTimerRunning = false;
        state.counterActionCount = 2;
    });
    store.advance(5s);
    store.finish();
    CHECK(failures.messages.empty());
}

TEST_CASE("reduce builds a reducer from a function") {
    using State = Counter::State;
    using Action = Counter::Action;
    auto reducer = reduce<State, Action>([](State &state, Action, const Dependencies &) -> Effect<Action> {
        state.count += 10;
        return Effect<Action>::none();
    });
    TestScheduler scheduler;
    Store<decltype(reducer)> store(State{}, std::move(reducer), Dependencies{}, scheduler.executor());
    store.send(Counter::IncrementButtonTapped{});
    CHECK(store.state().count == 10);
}
