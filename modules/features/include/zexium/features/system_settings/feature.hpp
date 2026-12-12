#pragma once
#include <zexium/features/system_settings/action.hpp>
#include <zexium/features/system_settings/state.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Features::SystemSettings {

/// 編集中の設定（draft）を更新する Reducer。確定と破棄は親の責務（PLAN T6、親が子 Action を観測する）。実装は src/system_settings/system_settings_feature.cpp。
struct Feature {
    using State = SystemSettings::State;
    using Action = SystemSettings::Action;

    [[nodiscard]] auto reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action>;
};

} // namespace zexium::Features::SystemSettings
