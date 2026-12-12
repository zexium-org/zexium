#pragma once
#include <cstdint>
#include <expected>
#include <functional>
#include <string>
#include <zexium/clients/unimplemented.hpp>

namespace zexium::Clients {

/// 動画書き出しの要求。endFrame が負ならタイムライン末尾まで。
struct ExportRequest {
    int width = 1920;
    int height = 1080;
    int fpsNumerator = 60000;
    int fpsDenominator = 1000;
    std::int64_t bitrate = 15'000'000;
    int crf = -1;
    std::string codec = "h264_vaapi";
    std::string audioCodec = "aac";
    std::int64_t audioBitrate = 192'000;
    std::string outputUrl;
    int startFrame = 0;
    int endFrame = -1;

    friend auto operator==(const ExportRequest &, const ExportRequest &) -> bool = default;
};

/// 書き出しの進捗。totalFrames は書き出し開始時に確定する。
struct ExportProgress {
    int doneFrames = 0;
    int totalFrames = 0;

    friend auto operator==(const ExportProgress &, const ExportProgress &) -> bool = default;
};

struct ExportError {
    enum class Kind { encoderInitFailed, rendererInitFailed, frameRenderFailed, cancelled };
    Kind kind;
    std::string detail;

    friend auto operator==(const ExportError &, const ExportError &) -> bool = default;
};

/// 動画書き出し Client。run はブロックする。補助スレッド（Effect::run）から呼ぶ。
/// run は cancelled() を各フレームで確認し、真なら ExportError::Kind::cancelled を返す。
struct EncoderClient {
    using Progress = std::function<void(ExportProgress)>;
    using Cancelled = std::function<bool()>;
    using Run = std::function<std::expected<void, ExportError>(const ExportRequest &, const Progress &, const Cancelled &)>;

    Run run;

    [[nodiscard]] static auto testValue() -> EncoderClient { return EncoderClient{.run = unimplemented<Run>("EncoderClient.run")}; }
};

} // namespace zexium::Clients
