#pragma once

#include <cstdint>
#include <memory>

#include "cpp/av.h"
#include "rust/cxx.h"

namespace zexium::ffmpeg {

struct EncoderSettings;

struct OutputDeleter {
    void operator()(AVFormatContext* p) const {
        if (p->pb != nullptr) {
            avio_closep(&p->pb);
        }
        avformat_free_context(p);
    }
};

// RGBA8 フレーム列を動画ファイルへ書く。呼び出しは単一スレッドから行う。
class VideoEncoder {
public:
    VideoEncoder(rust::Str path, const AVCodec* encoder, const EncoderSettings& settings);

    rust::String name() const;
    bool is_hardware() const;
    void encode(rust::Slice<const std::uint8_t> rgba);
    void finish();

private:
    void open_surfaces(const AVCodec* encoder, AVPixelFormat format);
    void send(const AVFrame* frame);

    std::unique_ptr<AVFormatContext, OutputDeleter> output_;
    Av<AVCodecContext> codec_;
    Av<SwsContext> scaler_;
    Av<AVFrame> frame_;
    Av<AVPacket> packet_;
    std::int64_t next_pts_ = 0;
};

// HW（settings.hardware）、SW（settings.software）の順に試し、最初に開けたものを返す。
std::unique_ptr<VideoEncoder> open_encoder(rust::Str path, const EncoderSettings& settings);

} // namespace zexium::ffmpeg
