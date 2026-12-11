#pragma once
#include <zexium/features/app/action.hpp>
#include <zexium/features/app/state.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Features::App {

/// ルート Reducer（PLAN T6）。実装は src/app/app_feature.cpp。
struct Feature {
    using State = App::State;
    using Action = App::Action;

    [[nodiscard]] auto reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action>;
};

} // namespace zexium::Features::App
