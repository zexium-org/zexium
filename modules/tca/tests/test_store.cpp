#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include "app_feature.hpp"
#include <chrono>
#include <doctest/doctest.h>
#include <zexium/tca/store.hpp>
#include <zexium/tca/testing/test_scheduler.hpp>

using namespace zexium::Tca;
using namespace zexium::Tca::Sample;
using namespace zexium::Tca::Testing;
using namespace std::chrono_literals;

namespace {
using CounterStore = Store<CounterFeature>;

auto makeCounterStore(TestScheduler &scheduler) -> std::unique_ptr<CounterStore> { return std::make_unique<CounterStore>(CounterFeature::State{}, CounterFeature{}, testDependencies(), scheduler.executor()); }
} // namespace

TEST_CASE("send reduces synchronously") {
    TestScheduler scheduler;
    const auto store = makeCounterStore(scheduler);
    store->send(CounterFeature::IncrementButtonTapped{});
    store->send(CounterFeature::IncrementButtonTapped{});
    store->send(CounterFeature::DecrementButtonTapped{});
    CHECK(store->state().count == 1);
}

TEST_CASE("effect actions return to the store through the executor") {
    TestScheduler scheduler;
    const auto store = makeCounterStore(scheduler);
    store->send(CounterFeature::FactButtonTapped{});
    CHECK(store->state().isFactLoading);
    scheduler.runPending();
    CHECK_FALSE(store->state().isFactLoading);
    CHECK(store->state().fact == "fact 0");
}

TEST_CASE("timer effect repeats until cancelled") {
    TestScheduler scheduler;
    const auto store = makeCounterStore(scheduler);
    store->send(CounterFeature::TimerToggled{});
    scheduler.advance(3s);
    CHECK(store->state().count == 3);
    store->send(CounterFeature::TimerToggled{});
    scheduler.advance(3s);
    CHECK(store->state().count == 3);
}

TEST_CASE("observe notifies only when the projection changes") {
    TestScheduler scheduler;
    const auto store = makeCounterStore(scheduler);
    int calls = 0;
    int last = -1;
    auto subscription = store->observe([](const CounterFeature::State &state) { return state.count; },
                                       [&](const int &count) {
                                           ++calls;
                                           last = count;
                                       });
    store->send(CounterFeature::IncrementButtonTapped{});
    CHECK(calls == 1);
    CHECK(last == 1);
    store->send(CounterFeature::FactButtonTapped{});
    CHECK(calls == 1);
    subscription.reset();
    store->send(CounterFeature::IncrementButtonTapped{});
    CHECK(calls == 1);
}

TEST_CASE("destroying a subscription after the store is safe") {
    TestScheduler scheduler;
    Subscription subscription;
    {
        const auto store = makeCounterStore(scheduler);
        subscription = store->observe([](const CounterFeature::State &state) { return state.count; }, [](const int &) {});
    }
    subscription.reset();
    CHECK(true);
}

TEST_CASE("send from an observer is queued and processed in order") {
    TestScheduler scheduler;
    const auto store = makeCounterStore(scheduler);
    const auto subscription = store->observe([](const CounterFeature::State &state) { return state.count; },
                                             [&](const int &count) {
                                                 if (count == 1)
                                                     store->send(CounterFeature::IncrementButtonTapped{});
                                             });
    store->send(CounterFeature::IncrementButtonTapped{});
    CHECK(store->state().count == 2);
}

TEST_CASE("scoped store reads, sends and observes through the parent") {
    TestScheduler scheduler;
    Store<AppReducer> store(AppFeature::State{}, AppFeature::makeReducer(), testDependencies(), scheduler.executor());
    const auto counter = store.scope<CounterFeature::Action>(&AppFeature::State::counter);
    int calls = 0;
    const auto subscription = counter.observe([](const CounterFeature::State &state) { return state.count; }, [&](const int &) { ++calls; });
    counter.send(CounterFeature::IncrementButtonTapped{});
    CHECK(counter.state().count == 1);
    CHECK(store.state().counterActionCount == 1);
    CHECK(calls == 1);
}

TEST_CASE("destroying the store cancels pending effects") {
    TestScheduler scheduler;
    {
        const auto store = makeCounterStore(scheduler);
        store->send(CounterFeature::TimerToggled{});
        store->send(CounterFeature::FactButtonTapped{});
    }
    scheduler.advance(10s);
    CHECK(scheduler.now() == 10s);
}
