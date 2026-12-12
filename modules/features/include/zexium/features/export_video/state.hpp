#pragma once
#include <optional>
#include <string>
#include <zexium/clients/encoder_client.hpp>

namespace zexium::Features::ExportVideo {

/// 直近の書き出しの結末。次の書き出し開始で消える。
struct Outcome {
    enum class Kind { succeeded, cancelled, failed };
    Kind kind = Kind::succeeded;
    /// failed のとき、失敗の種類。それ以外は std::nullopt。
    std::optional<Clients::ExportError::Kind> failure{};
    std::string detail{};

    friend auto operator==(const Outcome &, const Outcome &) -> bool = default;
};

struct State {
    bool isExporting = false;
    int doneFrames = 0;
    int totalFrames = 0;
    std::optional<Outcome> outcome{};

    friend auto operator==(const State &, const State &) -> bool = default;
    [[nodiscard]] auto describe() const -> std::string {
        return std::string{"exporting="} + (isExporting ? "true" : "false") + " done=" + std::to_string(doneFrames) + "/" + std::to_string(totalFrames) + " outcome=" + (outcome ? std::to_string(static_cast<int>(outcome->kind)) : "none");
    }
};

} // namespace zexium::Features::ExportVideo
