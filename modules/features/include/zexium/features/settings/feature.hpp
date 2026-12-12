#pragma once
#include <zexium/features/settings/action.hpp>
#include <zexium/features/settings/state.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Features::Settings {

/// 設定の Reducer。永続化は SettingsStorageClient（Dependencies）経由の Effect のみ。実装は src/settings/settings_feature.cpp。
struct Feature {
    using State = Settings::State;
    using Action = Settings::Action;

    [[nodiscard]] auto reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action>;
};

} // namespace zexium::Features::Settings
