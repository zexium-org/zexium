#pragma once
#include <zexium/features/mods/action.hpp>
#include <zexium/features/mods/state.hpp>
#include <zexium/tca/dependencies.hpp>
#include <zexium/tca/effect.hpp>

namespace zexium::Features::Mods {

/// Mod の起動とフック周期の Reducer。スクリプト実行は ScriptClient を Scheduler::post でメインスレッドへ戻して呼ぶ。実装は src/mods/mods_feature.cpp。
struct Feature {
    using State = Mods::State;
    using Action = Mods::Action;

    [[nodiscard]] auto reduce(State &state, Action action, const Tca::Dependencies &dependencies) const noexcept -> Tca::Effect<Action>;
};

} // namespace zexium::Features::Mods
