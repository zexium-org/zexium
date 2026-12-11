#pragma once
#include "counter_feature.hpp"
#include <optional>
#include <string>
#include <utility>
#include <variant>
#include <zexium/tca/reducers.hpp>

namespace zexium::Tca::Sample {

struct LabelFeature {
    struct State {
        std::string text;
        auto operator==(const State &) const -> bool = default;
    };
    struct TextChanged {
        std::string text;
        auto operator==(const TextChanged &) const -> bool = default;
    };
    using Action = std::variant<TextChanged>;

    [[nodiscard]] auto reduce(State &state, Action action, const Dependencies &) const noexcept -> Effect<Action> {
        state.text = std::get<TextChanged>(action).text;
        return Effect<Action>::none();
    }
};

struct AppFeature {
    struct ShowLabelTapped {
        auto operator==(const ShowLabelTapped &) const -> bool = default;
    };
    struct HideLabelTapped {
        auto operator==(const HideLabelTapped &) const -> bool = default;
    };
    struct State {
        CounterFeature::State counter;
        std::optional<LabelFeature::State> label;
        int counterActionCount = 0;
        auto operator==(const State &) const -> bool = default;
    };
    using Action = std::variant<CounterFeature::Action, LabelFeature::Action, ShowLabelTapped, HideLabelTapped>;

    [[nodiscard]] static auto makeReducer() {
        return combine(scope<Action>(&State::counter, CounterFeature{}), ifLet<Action>(&State::label, LabelFeature{}), reduce<State, Action>([](State &state, Action action, const Dependencies &) -> Effect<Action> {
                           if (std::holds_alternative<CounterFeature::Action>(action))
                               ++state.counterActionCount;
                           else if (std::holds_alternative<ShowLabelTapped>(action))
                               state.label = LabelFeature::State{"hello"};
                           else if (std::holds_alternative<HideLabelTapped>(action))
                               state.label.reset();
                           return Effect<Action>::none();
                       }));
    }
};

using AppReducer = decltype(AppFeature::makeReducer());

template <class C> [[nodiscard]] auto counterAction(C child) -> AppFeature::Action { return AppFeature::Action{std::in_place_type<CounterFeature::Action>, CounterFeature::Action{std::move(child)}}; }
template <class C> [[nodiscard]] auto labelAction(C child) -> AppFeature::Action { return AppFeature::Action{std::in_place_type<LabelFeature::Action>, LabelFeature::Action{std::move(child)}}; }

} // namespace zexium::Tca::Sample
