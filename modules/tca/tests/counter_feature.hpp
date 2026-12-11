#pragma once
#include <chrono>
#include <functional>
#include <string>
#include <utility>
#include <variant>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/reducer.hpp>

namespace zexium::Tca::Sample {

template <class... Ts> struct Overloaded : Ts... {
    using Ts::operator()...;
};
template <class... Ts> Overloaded(Ts...) -> Overloaded<Ts...>;

/// 数値の豆知識を取得する Client。
struct NumberFactClient {
    std::function<std::string(int)> fetch;
};

struct CounterFeature {
    struct State {
        int count = 0;
        bool isTimerRunning = false;
        bool isFactLoading = false;
        std::string fact;
        auto operator==(const State &) const -> bool = default;
        [[nodiscard]] auto describe() const -> std::string { return "count=" + std::to_string(count) + " timer=" + (isTimerRunning ? "on" : "off") + " loading=" + (isFactLoading ? "yes" : "no") + " fact='" + fact + "'"; }
    };

    struct IncrementButtonTapped {
        auto operator==(const IncrementButtonTapped &) const -> bool = default;
    };
    struct DecrementButtonTapped {
        auto operator==(const DecrementButtonTapped &) const -> bool = default;
    };
    struct FactButtonTapped {
        auto operator==(const FactButtonTapped &) const -> bool = default;
    };
    struct FactResponse {
        std::string fact;
        auto operator==(const FactResponse &) const -> bool = default;
    };
    struct TimerToggled {
        auto operator==(const TimerToggled &) const -> bool = default;
    };
    struct TimerTicked {
        auto operator==(const TimerTicked &) const -> bool = default;
    };
    struct DebouncedIncrementTapped {
        auto operator==(const DebouncedIncrementTapped &) const -> bool = default;
    };
    struct DebounceElapsed {
        auto operator==(const DebounceElapsed &) const -> bool = default;
    };
    using Action = std::variant<IncrementButtonTapped, DecrementButtonTapped, FactButtonTapped, FactResponse, TimerToggled, TimerTicked, DebouncedIncrementTapped, DebounceElapsed>;

    enum class CancelId { timer, fact, debounce };

    [[nodiscard]] auto reduce(State &state, Action action, const Dependencies &dependencies) const noexcept -> Effect<Action> {
        return std::visit(Overloaded{[&](const IncrementButtonTapped &) -> Effect<Action> {
                                         ++state.count;
                                         return Effect<Action>::none();
                                     },
                                     [&](const DecrementButtonTapped &) -> Effect<Action> {
                                         --state.count;
                                         return Effect<Action>::none();
                                     },
                                     [&](const FactButtonTapped &) -> Effect<Action> {
                                         state.isFactLoading = true;
                                         return Effect<Action>::run([client = dependencies.get<NumberFactClient>(), count = state.count](Send<Action> send) { send(FactResponse{client.fetch(count)}); }).cancellable(CancelId::fact, true);
                                     },
                                     [&](const FactResponse &response) -> Effect<Action> {
                                         state.isFactLoading = false;
                                         state.fact = response.fact;
                                         return Effect<Action>::none();
                                     },
                                     [&](const TimerToggled &) -> Effect<Action> {
                                         state.isTimerRunning = !state.isTimerRunning;
                                         return state.isTimerRunning ? scheduleTick() : Effect<Action>::cancel(CancelId::timer);
                                     },
                                     [&](const TimerTicked &) -> Effect<Action> {
                                         if (!state.isTimerRunning)
                                             return Effect<Action>::none();
                                         ++state.count;
                                         return scheduleTick();
                                     },
                                     [&](const DebouncedIncrementTapped &) -> Effect<Action> { return Effect<Action>::after(std::chrono::milliseconds{300}, DebounceElapsed{}).cancellable(CancelId::debounce, true); },
                                     [&](const DebounceElapsed &) -> Effect<Action> {
                                         ++state.count;
                                         return Effect<Action>::none();
                                     }},
                          action);
    }

  private:
    [[nodiscard]] static auto scheduleTick() -> Effect<Action> { return Effect<Action>::after(std::chrono::seconds{1}, TimerTicked{}).cancellable(CancelId::timer, true); }
};

/// count 件目の豆知識を "fact <count>" で返すテスト値。
[[nodiscard]] inline auto testDependencies() -> Dependencies {
    return Dependencies{}.with(NumberFactClient{[](int number) { return "fact " + std::to_string(number); }});
}

} // namespace zexium::Tca::Sample
