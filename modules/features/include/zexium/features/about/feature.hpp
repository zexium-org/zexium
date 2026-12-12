#pragma once
#include <zexium/features/about/action.hpp>
#include <zexium/features/about/state.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Features::About {

/// 状態を変更する Action を持たない Reducer。閉じる操作は親が処理する。実装は src/about/about_feature.cpp。
struct Feature {
    using State = About::State;
    using Action = About::Action;

    [[nodiscard]] auto reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action>;
};

} // namespace zexium::Features::About
