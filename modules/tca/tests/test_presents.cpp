#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <doctest/doctest.h>
#include <optional>
#include <string>
#include <variant>
#include <vector>
#include <zexium/tca/reducers.hpp>
#include <zexium/tca/testing/test_store.hpp>

using namespace zexium::Tca;
using namespace zexium::Tca::Testing;

namespace {

struct Alpha {
    struct State {
        int value = 0;
        auto operator==(const State &) const -> bool = default;
    };
    struct Incremented {
        auto operator==(const Incremented &) const -> bool = default;
    };
    using Action = std::variant<Incremented>;
    [[nodiscard]] auto reduce(State &state, Action, const Dependencies &) const noexcept -> Effect<Action> {
        ++state.value;
        return Effect<Action>::none();
    }
};

struct Beta {
    struct State {
        std::string text;
        auto operator==(const State &) const -> bool = default;
    };
    struct Renamed {
        std::string text;
        auto operator==(const Renamed &) const -> bool = default;
    };
    using Action = std::variant<Renamed>;
    [[nodiscard]] auto reduce(State &state, Action action, const Dependencies &) const noexcept -> Effect<Action> {
        state.text = std::get<Renamed>(action).text;
        return Effect<Action>::none();
    }
};

struct Host {
    using Destination = std::variant<Alpha::State, Beta::State>;
    struct State {
        std::optional<Destination> destination;
        auto operator==(const State &) const -> bool = default;
    };
    struct Opened {
        Destination destination;
        auto operator==(const Opened &) const -> bool = default;
    };
    using Action = std::variant<Opened, Alpha::Action, Beta::Action>;

    [[nodiscard]] static auto makeReducer() {
        return combine(presents<Action>(&State::destination, Alpha{}), presents<Action>(&State::destination, Beta{}), reduce<State, Action>([](State &state, Action action, const Dependencies &) -> Effect<Action> {
                           if (const auto *opened = std::get_if<Opened>(&action))
                               state.destination = opened->destination;
                           return Effect<Action>::none();
                       }));
    }
};

using HostReducer = decltype(Host::makeReducer());

struct Failures {
    std::vector<std::string> messages;
    [[nodiscard]] auto handler() {
        return [this](const std::string &message) { messages.push_back(message); };
    }
};

[[nodiscard]] auto alphaAction() -> Host::Action { return Host::Action{std::in_place_type<Alpha::Action>, Alpha::Action{Alpha::Incremented{}}}; }
[[nodiscard]] auto betaAction(std::string text) -> Host::Action { return Host::Action{std::in_place_type<Beta::Action>, Beta::Action{Beta::Renamed{std::move(text)}}}; }

} // namespace

TEST_CASE("presents ignores child actions while nothing is presented") {
    Failures failures;
    TestScheduler scheduler;
    {
        TestStore<HostReducer> store{Host::State{}, Host::makeReducer(), Dependencies{}, scheduler, failures.handler()};
        store.send(alphaAction());
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("presents reduces the child that is presented") {
    Failures failures;
    TestScheduler scheduler;
    {
        TestStore<HostReducer> store{Host::State{}, Host::makeReducer(), Dependencies{}, scheduler, failures.handler()};
        store.send(Host::Action{Host::Opened{Alpha::State{}}}, [](Host::State &expected) { expected.destination = Alpha::State{}; });
        store.send(alphaAction(), [](Host::State &expected) { expected.destination = Alpha::State{.value = 1}; });
    }
    CHECK(failures.messages.empty());
}

TEST_CASE("presents ignores actions of a child that is not presented") {
    Failures failures;
    TestScheduler scheduler;
    {
        TestStore<HostReducer> store{Host::State{.destination = Host::Destination{Beta::State{"a"}}}, Host::makeReducer(), Dependencies{}, scheduler, failures.handler()};
        store.send(alphaAction());
        store.send(betaAction("b"), [](Host::State &expected) { expected.destination = Beta::State{"b"}; });
    }
    CHECK(failures.messages.empty());
}
