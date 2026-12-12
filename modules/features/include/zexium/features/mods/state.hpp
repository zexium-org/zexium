#pragma once
#include <string>

namespace zexium::Features::Mods {

enum class Phase { notStarted, starting, running };

struct State {
    Phase phase = Phase::notStarted;
    /// フック呼び出しの周期（ミリ秒）。1 以上。
    int hookIntervalMs = 16;

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string { return "phase=" + std::to_string(static_cast<int>(phase)) + " interval=" + std::to_string(hookIntervalMs); }
};

} // namespace zexium::Features::Mods
