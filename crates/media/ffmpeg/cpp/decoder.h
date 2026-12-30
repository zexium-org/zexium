#pragma once

#include <cstdint>
#include <memory>
#include <vector>

#include "cpp/av.h"
#include "rust/cxx.h"

namespace zexium::ffmpeg {

struct FrameInfo;
struct DmaBuf;

struct FormatDeleter {
    void operator()(AVFormatContext* p) const { avformat_close_input(&p); }
};

// 映像を番号で取り出す。呼び出しは単一スレッドから行う。
class VideoDecoder {
public:
    explicit VideoDecoder(rust::Str path);

    std::uint32_t width() const;
    std::uint32_t height() const;
    double fps() const;
    std::int64_t frame_count() const;

    // `index` 番目のフレームを現在フレームにする。HW で失敗した場合は SW で開き直す。
    FrameInfo decode(std::int64_t index);
    // 現在フレームを NV12（10bit 超は P010）で詰めて書く。
    void copy_pixels(rust::Slice<std::uint8_t> out);
#if defined(__linux__)
    // 現在フレーム（VAAPI 面）の dma-buf。fd の所有権は呼び出し側へ移る。
    DmaBuf dma_buf() const;
#elif defined(__APPLE__)
    // 現在フレームの IOSurface。次の decode まで有効。
    std::size_t io_surface() const;
#endif

private:
    void scan();
    void open_codec(bool hardware);
    void seek_to(std::int64_t target);
    bool receive();

    std::unique_ptr<AVFormatContext, FormatDeleter> format_;
    Av<AVCodecContext> codec_;
    Av<AVPacket> packet_;
    Av<AVFrame> current_;
    Av<AVFrame> next_;
    Av<SwsContext> scaler_;
    // 表示順の pts と、そのうちキーフレームのもの。
    std::vector<std::int64_t> pts_;
    std::vector<std::int64_t> keys_;
    int stream_ = 0;
    bool hardware_ = false;
    bool has_frame_ = false;
};

std::unique_ptr<VideoDecoder> open_decoder(rust::Str path);

} // namespace zexium::ffmpeg
