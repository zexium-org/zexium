#pragma once
#include <variant>

namespace zexium::Features::Mods {

/// UI の準備完了後に Mod の読み込みが要求された。開始済みなら無視する。
struct StartRequested {
    int hookIntervalMs = 16;
    friend auto operator==(const StartRequested &, const StartRequested &) -> bool = default;
};
/// Mod の読み込みと初期化が完了した。
struct Started {
    friend auto operator==(const Started &, const Started &) -> bool = default;
};
struct HookIntervalChanged {
    int hookIntervalMs = 16;
    friend auto operator==(const HookIntervalChanged &, const HookIntervalChanged &) -> bool = default;
};
/// Mod の実行停止が要求された。フック周期の計時を止め、再度の開始を許す。
struct StopRequested {
    friend auto operator==(const StopRequested &, const StopRequested &) -> bool = default;
};
/// フック周期が満了した。
struct HookTicked {
    friend auto operator==(const HookTicked &, const HookTicked &) -> bool = default;
};

using Action = std::variant<StartRequested, Started, HookIntervalChanged, StopRequested, HookTicked>;

} // namespace zexium::Features::Mods
