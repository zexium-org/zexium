#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <chrono>
#include <doctest/doctest.h>
#include <memory>
#include <variant>
#include <vector>
#include <zexium/tca/action_path.hpp>
#include <zexium/tca/effect_runner.hpp>
#include <zexium/tca/testing/test_scheduler.hpp>

using namespace zexium::Tca;
using namespace zexium::Tca::Testing;
using namespace std::chrono_literals;

namespace {
struct Ping {
    int value;
    auto operator==(const Ping &) const -> bool = default;
};
struct Pong {
    int value;
    auto operator==(const Pong &) const -> bool = default;
};
using Action = std::variant<Ping, Pong>;
using Inner = std::variant<Ping>;
using Outer = std::variant<Inner, Pong>;
using Fx = Effect<Action>;

enum class Id { first, second };
enum class OtherId { first };

struct Harness {
    TestScheduler scheduler;
    std::vector<Action> received;
    detail::EffectRunner<Action> runner{scheduler.executor(), [this](Action action) { received.push_back(std::move(action)); }};
};
} // namespace

TEST_CASE("none is empty and run is not") {
    CHECK(Fx::none().empty());
    CHECK_FALSE(Fx::send(Ping{1}).empty());
}

TEST_CASE("run delivers through send and leaves nothing in flight") {
    Harness h;
    h.runner.start(Fx::run([](Send<Action> send) { send(Ping{1}); }));
    h.scheduler.runPending();
    CHECK(h.received == std::vector<Action>{Ping{1}});
    CHECK(h.runner.inFlight() == 0);
}

TEST_CASE("merge runs every effect") {
    Harness h;
    h.runner.start(Fx::merge(Fx::send(Ping{1}), Fx::send(Pong{2})));
    h.scheduler.runPending();
    CHECK(h.received == std::vector<Action>{Ping{1}, Pong{2}});
}

TEST_CASE("concatenate starts the next effect after the previous one completes") {
    Harness h;
    h.runner.start(Fx::concatenate(Fx::after(100ms, Ping{1}), Fx::send(Pong{2})));
    h.scheduler.runPending();
    CHECK(h.received.empty());
    h.scheduler.advance(100ms);
    CHECK(h.received == std::vector<Action>{Ping{1}, Pong{2}});
    CHECK(h.runner.inFlight() == 0);
}

TEST_CASE("cancelInFlight replaces the pending effect with the same id") {
    Harness h;
    h.runner.start(Fx::after(100ms, Ping{1}).cancellable(Id::first, true));
    h.runner.start(Fx::after(100ms, Ping{2}).cancellable(Id::first, true));
    h.scheduler.advance(100ms);
    CHECK(h.received == std::vector<Action>{Ping{2}});
    CHECK(h.runner.inFlight() == 0);
}

TEST_CASE("without cancelInFlight both effects with the same id run") {
    Harness h;
    h.runner.start(Fx::after(100ms, Ping{1}).cancellable(Id::first));
    h.runner.start(Fx::after(100ms, Ping{2}).cancellable(Id::first));
    h.scheduler.advance(100ms);
    CHECK(h.received.size() == 2);
}

TEST_CASE("cancel stops a pending effect") {
    Harness h;
    h.runner.start(Fx::after(100ms, Ping{1}).cancellable(Id::first));
    h.runner.start(Fx::cancel(Id::first));
    h.scheduler.advance(100ms);
    CHECK(h.received.empty());
    CHECK(h.runner.inFlight() == 0);
}

TEST_CASE("cancel of one id leaves other ids running") {
    Harness h;
    h.runner.start(Fx::after(100ms, Ping{1}).cancellable(Id::first));
    h.runner.start(Fx::after(100ms, Ping{2}).cancellable(Id::second));
    h.runner.start(Fx::cancel(Id::first));
    h.scheduler.advance(100ms);
    CHECK(h.received == std::vector<Action>{Ping{2}});
}

TEST_CASE("cancel keys of different enum types never collide") {
    CHECK(CancelKey{Id::first} == CancelKey{Id::first});
    CHECK(CancelKey{Id::first} != CancelKey{Id::second});
    CHECK(CancelKey{Id::first} != CancelKey{OtherId::first});
}

TEST_CASE("cancellable on a concatenation stops the remaining steps") {
    Harness h;
    h.runner.start(Fx::concatenate(Fx::after(100ms, Ping{1}), Fx::after(100ms, Ping{2})).cancellable(Id::first));
    h.scheduler.advance(100ms);
    CHECK(h.received == std::vector<Action>{Ping{1}});
    h.runner.start(Fx::cancel(Id::first));
    h.scheduler.advance(100ms);
    CHECK(h.received == std::vector<Action>{Ping{1}});
    CHECK(h.runner.inFlight() == 0);
}

TEST_CASE("map lifts a child effect into the parent action") {
    TestScheduler scheduler;
    std::vector<Outer> received;
    detail::EffectRunner<Outer> runner{scheduler.executor(), [&](Outer action) { received.push_back(std::move(action)); }};
    runner.start(Effect<Inner>::send(Ping{3}).map<Outer>(EmbedAction<Outer, Inner>{}));
    scheduler.runPending();
    REQUIRE(received.size() == 1);
    REQUIRE(std::holds_alternative<Inner>(received.front()));
    CHECK(std::get<Ping>(std::get<Inner>(received.front())).value == 3);
}

TEST_CASE("map applies to delayed and cancellable effects") {
    TestScheduler scheduler;
    std::vector<Outer> received;
    detail::EffectRunner<Outer> runner{scheduler.executor(), [&](Outer action) { received.push_back(std::move(action)); }};
    runner.start(Effect<Inner>::after(50ms, Ping{4}).cancellable(Id::first).map<Outer>(EmbedAction<Outer, Inner>{}));
    runner.start(Effect<Outer>::cancel(Id::first));
    scheduler.advance(50ms);
    CHECK(received.empty());
}

TEST_CASE("destroying the runner drops pending deliveries safely") {
    TestScheduler scheduler;
    std::vector<Action> received;
    auto runner = std::make_unique<detail::EffectRunner<Action>>(scheduler.executor(), [&](Action action) { received.push_back(std::move(action)); });
    runner->start(Fx::after(100ms, Ping{1}));
    runner->start(Fx::run([](Send<Action> send) { send(Pong{1}); }));
    runner.reset();
    scheduler.advance(1s);
    CHECK(received.empty());
}
