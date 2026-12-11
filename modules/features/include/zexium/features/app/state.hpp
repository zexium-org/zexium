#pragma once
#include <string>

namespace zexium::Features::App {

/// ルート機能の状態。子機能（launcher、project、settings …）は P6 以降で追加する（PLAN §6）。
struct State {
    bool started = false;

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string { return std::string{"started="} + (started ? "true" : "false"); }
};

} // namespace zexium::Features::App
