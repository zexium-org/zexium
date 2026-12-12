extern "C" {
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/rational.h>
}
#include <cerrno>
#include <memory>
#include <string>
#include <zexium/live/media/media_probe.hpp>

namespace zexium::LiveMedia {

namespace {

using Clients::MediaError;
using Clients::MediaInfo;

/// AVFormatContext の所有。avformat_close_input が解放と null 化を行う。
struct FormatContextCloser {
    void operator()(AVFormatContext *context) const noexcept { avformat_close_input(&context); }
};
using FormatContext = std::unique_ptr<AVFormatContext, FormatContextCloser>;

[[nodiscard]] auto errorText(int code) -> std::string {
    char buffer[AV_ERROR_MAX_STRING_SIZE] = {};
    av_strerror(code, buffer, sizeof(buffer));
    return buffer;
}

[[nodiscard]] auto errorKind(int code) -> MediaError::Kind {
    if (code == AVERROR(ENOENT))
        return MediaError::Kind::notFound;
    if (code == AVERROR_INVALIDDATA || code == AVERROR_DEMUXER_NOT_FOUND)
        return MediaError::Kind::unsupported;
    return MediaError::Kind::ioFailed;
}

[[nodiscard]] auto codecName(const AVCodecParameters &parameters) -> std::string {
    const char *name = avcodec_get_name(parameters.codec_id);
    return name != nullptr ? name : std::string{};
}

void fillVideo(MediaInfo &info, const AVStream &stream) {
    info.hasVideo = true;
    info.width = stream.codecpar->width;
    info.height = stream.codecpar->height;
    const AVRational rate = stream.avg_frame_rate.num > 0 ? stream.avg_frame_rate : stream.r_frame_rate;
    info.framesPerSecond = rate.den > 0 ? av_q2d(rate) : 0.0;
    info.videoCodec = codecName(*stream.codecpar);
}

void fillAudio(MediaInfo &info, const AVStream &stream) {
    info.hasAudio = true;
    info.sampleRate = stream.codecpar->sample_rate;
    info.channels = stream.codecpar->ch_layout.nb_channels;
    info.audioCodec = codecName(*stream.codecpar);
}

} // namespace

auto makeMediaClient() -> Clients::MediaClient {
    return Clients::MediaClient{.probe = [](std::string_view path) -> std::expected<MediaInfo, MediaError> {
        const std::string file{path};
        AVFormatContext *raw = nullptr;
        if (const int code = avformat_open_input(&raw, file.c_str(), nullptr, nullptr); code < 0)
            return std::unexpected{MediaError{errorKind(code), errorText(code)}};
        const FormatContext context{raw};
        if (const int code = avformat_find_stream_info(context.get(), nullptr); code < 0)
            return std::unexpected{MediaError{errorKind(code), errorText(code)}};

        MediaInfo info;
        if (context->duration != AV_NOPTS_VALUE)
            info.durationSeconds = static_cast<double>(context->duration) / AV_TIME_BASE;
        for (unsigned index = 0; index < context->nb_streams; ++index) {
            const AVStream &stream = *context->streams[index];
            if (stream.codecpar->codec_type == AVMEDIA_TYPE_VIDEO && !info.hasVideo)
                fillVideo(info, stream);
            else if (stream.codecpar->codec_type == AVMEDIA_TYPE_AUDIO && !info.hasAudio)
                fillAudio(info, stream);
        }
        if (!info.hasVideo && !info.hasAudio)
            return std::unexpected{MediaError{MediaError::Kind::unsupported, "no audio or video stream"}};
        return info;
    }};
}

} // namespace zexium::LiveMedia
