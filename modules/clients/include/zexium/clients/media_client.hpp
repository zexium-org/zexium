#pragma once
#include <cstdint>
#include <expected>
#include <functional>
#include <string>
#include <string_view>
#include <zexium/clients/unimplemented.hpp>

namespace zexium::Clients {

/// メディアファイルの静的情報。デコード済みデータは含めない（PLAN T11）。
struct MediaInfo {
    bool hasVideo = false;
    bool hasAudio = false;
    int width = 0;
    int height = 0;
    double framesPerSecond = 0.0;
    double durationSeconds = 0.0;
    int sampleRate = 0;
    int channels = 0;
    std::string videoCodec;
    std::string audioCodec;

    friend auto operator==(const MediaInfo &, const MediaInfo &) -> bool = default;
};

struct MediaError {
    enum class Kind { notFound, unsupported, ioFailed };
    Kind kind;
    std::string detail;

    friend auto operator==(const MediaError &, const MediaError &) -> bool = default;
};

/// メディア調査 Client。probe はブロックする。補助スレッドから呼ぶ。
struct MediaClient {
    using Probe = std::function<std::expected<MediaInfo, MediaError>(std::string_view path)>;

    Probe probe;

    [[nodiscard]] static auto testValue() -> MediaClient { return MediaClient{.probe = unimplemented<Probe>("MediaClient.probe")}; }
};

} // namespace zexium::Clients
