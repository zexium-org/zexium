#include "cpp/decoder.h"

#include <algorithm>
#include <iterator>
#include <ranges>
#include <span>
#include <string>

#if defined(__linux__)
#include <fcntl.h>
#include <unistd.h>
extern "C" {
#include <libavutil/hwcontext_drm.h>
}
#elif defined(_WIN32)
// FFmpeg のヘッダが読む前に、C++ の連結で取り込む。
#include <d3d12.h>
extern "C" {
#include <libavutil/hwcontext_d3d12va.h>
}
#endif

#include "zexium-media-ffmpeg/src/bridge.rs.h"

namespace zexium::ffmpeg {
namespace {

// ゼロコピーで受け渡せる HW デコードの種類。
#if defined(__linux__)
constexpr AVHWDeviceType kNativeDevice = AV_HWDEVICE_TYPE_VAAPI;
#elif defined(__APPLE__)
constexpr AVHWDeviceType kNativeDevice = AV_HWDEVICE_TYPE_VIDEOTOOLBOX;
#else
constexpr AVHWDeviceType kNativeDevice = AV_HWDEVICE_TYPE_D3D12VA;
#endif

// 復号先の面を、描画側のデバイスから開けるように確保させる。
void make_shareable([[maybe_unused]] AVBufferRef* device) {
#if defined(_WIN32)
    // data は AVHWDeviceContext（FFmpeg の公開契約）。
    auto* context = reinterpret_cast<AVHWDeviceContext*>(device->data);
    if (context->type == AV_HWDEVICE_TYPE_D3D12VA) {
        static_cast<AVD3D12VADeviceContext*>(context->hwctx)->heap_flags = D3D12_HEAP_FLAG_SHARED;
    }
#endif
}

#if defined(_WIN32)
// D3D12 フレームの data[0] は AVD3D12VAFrame（FFmpeg の公開契約）。frame が寿命を持つ。
const AVD3D12VAFrame& d3d12_frame(const AVFrame* frame) {
    return *reinterpret_cast<const AVD3D12VAFrame*>(frame->data[0]);
}
#endif

// 現在フレームの面を、コピーせず描画側へ渡せる形か。
bool is_shareable_surface([[maybe_unused]] const AVFrame* frame) {
#if defined(__linux__)
    return frame->format == AV_PIX_FMT_VAAPI;
#elif defined(__APPLE__)
    return frame->format == AV_PIX_FMT_VIDEOTOOLBOX;
#elif defined(_WIN32)
    // テクスチャ配列（一部の GPU が要求する）は取り込めない。
    return frame->format == AV_PIX_FMT_D3D12 &&
           (d3d12_frame(frame).flags & AV_D3D12VA_FRAME_FLAG_TEXTURE_ARRAY) == 0;
#else
    return false;
#endif
}

// `codec` が使える HW デバイスを作る。ネイティブの種類を先に、次に FFmpeg の列挙順で試す。
Av<AVBufferRef> create_device(const AVCodec* codec) {
    for (const bool native : {true, false}) {
        for (int i = 0; const AVCodecHWConfig* config = avcodec_get_hw_config(codec, i); ++i) {
            AVBufferRef* device = nullptr;
            if ((config->methods & AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX) != 0 &&
                (config->device_type == kNativeDevice) == native &&
                av_hwdevice_ctx_create(&device, config->device_type, nullptr, nullptr, 0) >= 0) {
                make_shareable(device);
                return Av<AVBufferRef>(device);
            }
        }
    }
    return nullptr;
}

// HW 設定を持つ実装を選ぶ。AV1 の既定（libdav1d）は SW 専用のため。
const AVCodec* hardware_decoder(AVCodecID id) {
    void* state = nullptr;
    while (const AVCodec* codec = av_codec_iterate(&state)) {
        if (codec->id == id && av_codec_is_decoder(codec) != 0 &&
            avcodec_get_hw_config(codec, 0) != nullptr) {
            return codec;
        }
    }
    return nullptr;
}

bool is_surface(const AVFrame* frame) { return frame->hw_frames_ctx != nullptr; }

AVPixelFormat software_format(const AVFrame* frame) {
    if (is_surface(frame)) {
        // hw_frames_ctx->data は AVHWFramesContext（FFmpeg の公開契約）。
        return reinterpret_cast<const AVHWFramesContext*>(frame->hw_frames_ctx->data)->sw_format;
    }
    return static_cast<AVPixelFormat>(frame->format);
}

// 色行列の番号。0=BT601 1=BT709 2=BT2020。
std::uint32_t color_matrix(const AVFrame* frame) {
    const AVPixFmtDescriptor* desc = av_pix_fmt_desc_get(software_format(frame));
    // RGB は swscale が BT601 limited へ変換する。
    if (desc != nullptr && (desc->flags & AV_PIX_FMT_FLAG_RGB) != 0) {
        return 0;
    }
    switch (frame->colorspace) {
    case AVCOL_SPC_BT470BG:
    case AVCOL_SPC_SMPTE170M:
        return 0;
    case AVCOL_SPC_BT2020_NCL:
    case AVCOL_SPC_BT2020_CL:
        return 2;
    default:
        return 1;
    }
}

bool full_range(const AVFrame* frame) {
    return frame->color_range == AVCOL_RANGE_JPEG || software_format(frame) == AV_PIX_FMT_YUVJ420P;
}

} // namespace

VideoDecoder::VideoDecoder(rust::Str path)
    : packet_(check(av_packet_alloc(), "av_packet_alloc")),
      current_(check(av_frame_alloc(), "av_frame_alloc")),
      next_(check(av_frame_alloc(), "av_frame_alloc")) {
    AVFormatContext* format = nullptr;
    check(avformat_open_input(&format, std::string(path).c_str(), nullptr, nullptr),
          "ファイルを開けない");
    format_.reset(format);
    check(avformat_find_stream_info(format, nullptr), "ストリーム情報を読めない");
    stream_ = check(av_find_best_stream(format, AVMEDIA_TYPE_VIDEO, -1, -1, nullptr, 0),
                    "映像ストリームがない");
    scan();
    open_codec(true);
}

// 全パケットを走査し、フレーム番号と pts の対応を作る。可変フレームレートでも正確。
void VideoDecoder::scan() {
    for (unsigned i = 0; i < format_->nb_streams; ++i) {
        if (static_cast<int>(i) != stream_) {
            format_->streams[i]->discard = AVDISCARD_ALL;
        }
    }
    while (av_read_frame(format_.get(), packet_.get()) >= 0) {
        if (packet_->stream_index == stream_) {
            const std::int64_t pts = packet_->pts != AV_NOPTS_VALUE ? packet_->pts : packet_->dts;
            pts_.push_back(pts);
            if ((packet_->flags & AV_PKT_FLAG_KEY) != 0) {
                keys_.push_back(pts);
            }
        }
        av_packet_unref(packet_.get());
    }
    if (pts_.empty()) {
        throw std::runtime_error("映像フレームがない");
    }
    std::ranges::sort(pts_);
    std::ranges::sort(keys_);
}

void VideoDecoder::open_codec(bool hardware) {
    const AVCodecParameters* parameters = format_->streams[stream_]->codecpar;
    const AVCodec* codec = hardware ? hardware_decoder(parameters->codec_id) : nullptr;
    Av<AVBufferRef> device = codec != nullptr ? create_device(codec) : nullptr;
    hardware_ = device != nullptr;
    if (!hardware_) {
        codec = avcodec_find_decoder(parameters->codec_id);
    }
    if (codec == nullptr) {
        throw std::runtime_error("対応するデコーダがない");
    }
    codec_ = check(avcodec_alloc_context3(codec), "avcodec_alloc_context3");
    check(avcodec_parameters_to_context(codec_.get(), parameters), "コーデック設定");
    if (hardware_) {
        // 既定の get_format が、このデバイスに対応する HW 形式を選ぶ。
        codec_->hw_device_ctx = device.release();
        // current_ が面を 1 枚保持する。
        codec_->extra_hw_frames = 2;
    } else {
        codec_->thread_count = 0;
    }
    check(avcodec_open2(codec_.get(), codec, nullptr), "デコーダを開けない");
    has_frame_ = false;
}

std::uint32_t VideoDecoder::width() const {
    return static_cast<std::uint32_t>(format_->streams[stream_]->codecpar->width);
}

std::uint32_t VideoDecoder::height() const {
    return static_cast<std::uint32_t>(format_->streams[stream_]->codecpar->height);
}

double VideoDecoder::fps() const {
    const AVStream* stream = format_->streams[stream_];
    for (const AVRational rate : {stream->avg_frame_rate, stream->r_frame_rate}) {
        if (rate.num > 0 && rate.den > 0) {
            return av_q2d(rate);
        }
    }
    return 30.0;
}

std::int64_t VideoDecoder::frame_count() const { return static_cast<std::int64_t>(pts_.size()); }

rust::Vec<std::int64_t> VideoDecoder::keyframes() const {
    rust::Vec<std::int64_t> out;
    for (const std::int64_t key : keys_) {
        out.push_back(std::ranges::lower_bound(pts_, key) - pts_.begin());
    }
    return out;
}

// 次のフレームを current_ にする。終端は false で、current_ は最後のフレームのまま。
// `target` より前の非参照フレームは、表示も参照もされないため復号しない。
bool VideoDecoder::receive(std::int64_t target) {
    for (;;) {
        const int received = avcodec_receive_frame(codec_.get(), next_.get());
        if (received >= 0) {
            std::swap(current_, next_);
            has_frame_ = true;
            return true;
        }
        if (received == AVERROR_EOF) {
            return false;
        }
        if (received != AVERROR(EAGAIN)) {
            check(received, "デコード失敗");
        }
        if (av_read_frame(format_.get(), packet_.get()) < 0) {
            check(avcodec_send_packet(codec_.get(), nullptr), "デコーダの排出");
            continue;
        }
        codec_->skip_frame = packet_->pts != AV_NOPTS_VALUE && packet_->pts < target
                                 ? AVDISCARD_NONREF
                                 : AVDISCARD_DEFAULT;
        const int sent = packet_->stream_index == stream_
                             ? avcodec_send_packet(codec_.get(), packet_.get())
                             : 0;
        av_packet_unref(packet_.get());
        // 壊れたパケットは読み飛ばす。
        if (sent != AVERROR_INVALIDDATA) {
            check(sent, "パケットを送れない");
        }
    }
}

void VideoDecoder::seek_to(std::int64_t target) {
    // 対象以前で最も近いキーフレーム。
    const auto after = std::ranges::upper_bound(keys_, target);
    const std::int64_t key = after == keys_.begin() ? pts_.front() : *std::prev(after);
    // 現在位置から前進するだけで届く場合はシークしない。
    const bool forward = has_frame_ && current_->best_effort_timestamp <= target &&
                         current_->best_effort_timestamp >= key;
    if (!forward) {
        check(av_seek_frame(format_.get(), stream_, key, AVSEEK_FLAG_BACKWARD), "シーク失敗");
        avcodec_flush_buffers(codec_.get());
        // HEVC は flush 後も出力待ちのフレームを返すことがあるため、読み捨てる。
        while (avcodec_receive_frame(codec_.get(), next_.get()) >= 0) {
        }
        has_frame_ = false;
    }
    while (!has_frame_ || current_->best_effort_timestamp < target) {
        if (!receive(target)) {
            break;
        }
    }
    if (!has_frame_) {
        throw std::runtime_error("フレームを取得できない");
    }
}

FrameInfo VideoDecoder::decode(std::int64_t index) {
    const std::int64_t target = pts_[static_cast<std::size_t>(
        std::clamp<std::int64_t>(index, 0, frame_count() - 1))];
    try {
        seek_to(target);
    } catch (const std::runtime_error&) {
        if (!hardware_) {
            throw;
        }
        open_codec(false);
        seek_to(target);
    }
    const AVPixFmtDescriptor* desc = av_pix_fmt_desc_get(software_format(current_.get()));
    const AVPixelFormat format = software_format(current_.get());
    const bool shareable = is_surface(current_.get()) && is_shareable_surface(current_.get()) &&
                           (format == AV_PIX_FMT_NV12 || format == AV_PIX_FMT_P010);
    // NV12 / P010 は偶数寸法。奇数は右端・下端の 1px を落とす。
    return FrameInfo{static_cast<std::uint32_t>(current_->width & ~1),
                     static_cast<std::uint32_t>(current_->height & ~1),
                     desc != nullptr && desc->comp[0].depth > 8,
                     color_matrix(current_.get()),
                     full_range(current_.get()),
                     shareable};
}

void VideoDecoder::copy_pixels(rust::Slice<std::uint8_t> out) {
    const AVFrame* source = current_.get();
    Av<AVFrame> downloaded;
    if (is_surface(source)) {
        downloaded = check(av_frame_alloc(), "av_frame_alloc");
        check(av_hwframe_transfer_data(downloaded.get(), source, 0), "GPU から転送できない");
        source = downloaded.get();
    }
    const int width = current_->width & ~1;
    const int height = current_->height & ~1;
    const AVPixFmtDescriptor* desc =
        av_pix_fmt_desc_get(static_cast<AVPixelFormat>(source->format));
    const bool deep = desc != nullptr && desc->comp[0].depth > 8;
    const int row = width * (deep ? 2 : 1);
    if (out.size() != static_cast<std::size_t>(row) * static_cast<std::size_t>(height) * 3 / 2) {
        throw std::runtime_error("出力バッファの大きさが不一致");
    }
    const auto format = source->format == AV_PIX_FMT_YUVJ420P
                            ? AV_PIX_FMT_YUV420P
                            : static_cast<AVPixelFormat>(source->format);
    scaler_.reset(sws_getCachedContext(scaler_.release(), width, height, format, width, height,
                                       deep ? AV_PIX_FMT_P010 : AV_PIX_FMT_NV12, SWS_POINT,
                                       nullptr, nullptr, nullptr));
    if (scaler_ == nullptr) {
        throw std::runtime_error("未対応の画素形式");
    }
    if ((desc->flags & AV_PIX_FMT_FLAG_RGB) == 0) {
        // 画素形式だけを変え、色行列とレンジは変換しない。
        const int* matrix = sws_getCoefficients(SWS_CS_DEFAULT);
        const int range = full_range(current_.get()) ? 1 : 0;
        sws_setColorspaceDetails(scaler_.get(), matrix, range, matrix, range, 0, 1 << 16, 1 << 16);
    }
    std::uint8_t* planes[4] = {out.data(), out.data() + static_cast<std::size_t>(row) * height};
    const int strides[4] = {row, row};
    sws_scale(scaler_.get(), source->data, source->linesize, 0, height, planes, strides);
}

#if defined(__linux__)
DmaBuf VideoDecoder::dma_buf() const {
    Av<AVFrame> mapped = check(av_frame_alloc(), "av_frame_alloc");
    mapped->format = AV_PIX_FMT_DRM_PRIME;
    // VAAPI の map は面の復号完了を待つ。
    check(av_hwframe_map(mapped.get(), current_.get(), AV_HWFRAME_MAP_READ), "dma-buf 化できない");
    // DRM_PRIME の data[0] は AVDRMFrameDescriptor（FFmpeg の公開契約）。mapped が寿命を持つ。
    const auto& drm = *reinterpret_cast<const AVDRMFrameDescriptor*>(mapped->data[0]);
    DmaBuf out{};
    out.modifier = drm.objects[0].format_modifier;
    for (const AVDRMLayerDescriptor& layer : std::span(drm.layers, drm.nb_layers)) {
        for (const AVDRMPlaneDescriptor& plane : std::span(layer.planes, layer.nb_planes)) {
            out.planes.push_back(PlaneDesc{static_cast<std::size_t>(plane.object_index),
                                           static_cast<std::uint64_t>(plane.offset),
                                           static_cast<std::uint64_t>(plane.pitch)});
        }
    }
    for (const AVDRMObjectDescriptor& object : std::span(drm.objects, drm.nb_objects)) {
        // mapped の解放後も使うため複製する。複製は Rust 側の OwnedFd が閉じる。
        const int fd = ::fcntl(object.fd, F_DUPFD_CLOEXEC, 0);
        if (fd < 0 || object.format_modifier != out.modifier) {
            for (const int owned : out.fds) {
                ::close(owned);
            }
            if (fd >= 0) {
                ::close(fd);
            }
            throw std::runtime_error("dma-buf を複製できない");
        }
        out.fds.push_back(fd);
    }
    return out;
}
#elif defined(__APPLE__)
extern "C" void* CVPixelBufferGetIOSurface(void* pixel_buffer);

std::size_t VideoDecoder::io_surface() const {
    // VideoToolbox フレームの data[3] は CVPixelBufferRef。current_ が寿命を持つ。
    void* surface = CVPixelBufferGetIOSurface(current_->data[3]);
    if (surface == nullptr) {
        throw std::runtime_error("IOSurface を取得できない");
    }
    return reinterpret_cast<std::size_t>(surface);
}
#elif defined(_WIN32)
void HandleDeleter::operator()(void* handle) const { ::CloseHandle(handle); }

SharedSurface VideoDecoder::shared_surface() {
    const AVD3D12VAFrame& frame = d3d12_frame(current_.get());
    // 復号の完了を待つ。FFmpeg のフェンスは共有できないため、CPU で待つ。
    if (FAILED(frame.sync_ctx.fence->SetEventOnCompletion(frame.sync_ctx.fence_value, nullptr))) {
        throw std::runtime_error("復号の完了を待てない");
    }
    // hw_frames_ctx->data は AVHWFramesContext（FFmpeg の公開契約）。
    const auto* frames =
        reinterpret_cast<const AVHWFramesContext*>(current_->hw_frames_ctx->data);
    ID3D12Device* device =
        static_cast<const AVD3D12VADeviceContext*>(frames->device_ctx->hwctx)->device;
    HANDLE handle = nullptr;
    if (FAILED(device->CreateSharedHandle(frame.texture, nullptr, GENERIC_ALL, nullptr, &handle))) {
        throw std::runtime_error("復号先の面を共有できない");
    }
    shared_handle_.reset(handle);
    // 面の寸法は符号化単位に切り上げられ、表示寸法より大きいことがある。
    return SharedSurface{reinterpret_cast<std::size_t>(handle),
                         static_cast<std::uint32_t>(frames->width),
                         static_cast<std::uint32_t>(frames->height)};
}
#endif

std::unique_ptr<VideoDecoder> open_decoder(rust::Str path) {
    return std::make_unique<VideoDecoder>(path);
}

} // namespace zexium::ffmpeg
