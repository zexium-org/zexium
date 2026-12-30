#include "cpp/encoder.h"

#include <algorithm>
#include <cstdio>
#include <span>
#include <string>

#include "zexium-media-ffmpeg/src/bridge.rs.h"

namespace zexium::ffmpeg {
namespace {

constexpr int kHardware = AV_CODEC_CAP_HARDWARE | AV_CODEC_CAP_HYBRID;

std::span<const AVPixelFormat> pixel_formats(const AVCodec* encoder) {
    const void* list = nullptr;
    int count = 0;
    if (avcodec_get_supported_config(nullptr, encoder, AV_CODEC_CONFIG_PIX_FORMAT, 0, &list,
                                     &count) < 0 ||
        list == nullptr) {
        return {};
    }
    return {static_cast<const AVPixelFormat*>(list), static_cast<std::size_t>(count)};
}

} // namespace

VideoEncoder::VideoEncoder(rust::Str path, const AVCodec* encoder,
                           const EncoderSettings& settings)
    : codec_(check(avcodec_alloc_context3(encoder), "avcodec_alloc_context3")),
      frame_(check(av_frame_alloc(), "av_frame_alloc")),
      packet_(check(av_packet_alloc(), "av_packet_alloc")) {
    const std::string file(path);
    AVFormatContext* output = nullptr;
    check(avformat_alloc_output_context2(&output, nullptr, nullptr, file.c_str()),
          "出力形式を決められない");
    output_.reset(output);

    const int fps = static_cast<int>(std::max(settings.fps, 1u));
    codec_->width = static_cast<int>(settings.width);
    codec_->height = static_cast<int>(settings.height);
    codec_->time_base = {1, fps};
    codec_->framerate = {fps, 1};
    codec_->bit_rate = settings.average_bitrate;
    codec_->rc_max_rate = settings.max_bitrate;
    codec_->rc_buffer_size = static_cast<int>(settings.max_bitrate * 2);
    codec_->gop_size = fps * 2;
    codec_->colorspace = AVCOL_SPC_BT709;
    codec_->color_primaries = AVCOL_PRI_BT709;
    codec_->color_trc = AVCOL_TRC_BT709;
    codec_->color_range = AVCOL_RANGE_MPEG;
    if ((output->oformat->flags & AVFMT_GLOBALHEADER) != 0) {
        codec_->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    }

    // CPU フレームを受けるエンコーダは NV12 / YUV420P、面しか受けないもの（VAAPI 等）は面を使う。
    const auto formats = pixel_formats(encoder);
    const auto direct = std::ranges::find_if(formats, [](AVPixelFormat f) {
        return f == AV_PIX_FMT_NV12 || f == AV_PIX_FMT_YUV420P;
    });
    AVPixelFormat input = direct != formats.end() ? *direct : AV_PIX_FMT_YUV420P;
    codec_->pix_fmt = input;
    if (direct == formats.end() && !formats.empty()) {
        input = AV_PIX_FMT_NV12;
        open_surfaces(encoder, formats.front());
    }
    check(avcodec_open2(codec_.get(), encoder, nullptr), "エンコーダを開けない");

    frame_->format = input;
    frame_->width = codec_->width;
    frame_->height = codec_->height;
    check(av_frame_get_buffer(frame_.get(), 0), "av_frame_get_buffer");
    scaler_ = check(sws_getContext(codec_->width, codec_->height, AV_PIX_FMT_RGBA, codec_->width,
                                   codec_->height, input, SWS_BILINEAR, nullptr, nullptr, nullptr),
                    "sws_getContext");
    sws_setColorspaceDetails(scaler_.get(), sws_getCoefficients(SWS_CS_DEFAULT), 1,
                             sws_getCoefficients(SWS_CS_ITU709), 0, 0, 1 << 16, 1 << 16);

    AVStream* stream = avformat_new_stream(output, nullptr);
    if (stream == nullptr) {
        throw std::runtime_error("avformat_new_stream に失敗");
    }
    stream->time_base = codec_->time_base;
    check(avcodec_parameters_from_context(stream->codecpar, codec_.get()), "コーデック設定");
    // コーデックを開けた後でファイルを作る。失敗した候補はファイルを残さない。
    check(avio_open(&output->pb, file.c_str(), AVIO_FLAG_WRITE), "出力ファイルを開けない");
    check(avformat_write_header(output, nullptr), "ヘッダを書けない");
}

void VideoEncoder::open_surfaces(const AVCodec* encoder, AVPixelFormat format) {
    const AVCodecHWConfig* config = nullptr;
    for (int i = 0; (config = avcodec_get_hw_config(encoder, i)) != nullptr; ++i) {
        if (config->pix_fmt == format) {
            break;
        }
    }
    if (config == nullptr) {
        throw std::runtime_error("未対応の入力形式");
    }
    AVBufferRef* device = nullptr;
    check(av_hwdevice_ctx_create(&device, config->device_type, nullptr, nullptr, 0),
          "HW デバイスを開けない");
    const Av<AVBufferRef> owned_device(device);
    Av<AVBufferRef> frames = check(av_hwframe_ctx_alloc(device), "av_hwframe_ctx_alloc");
    // data は AVHWFramesContext（FFmpeg の公開契約）。frames が寿命を持つ。
    auto* context = reinterpret_cast<AVHWFramesContext*>(frames->data);
    context->format = format;
    context->sw_format = AV_PIX_FMT_NV12;
    context->width = codec_->width;
    context->height = codec_->height;
    context->initial_pool_size = 8;
    check(av_hwframe_ctx_init(frames.get()), "HW フレームを確保できない");
    codec_->pix_fmt = format;
    codec_->hw_frames_ctx = frames.release();
}

rust::String VideoEncoder::name() const { return codec_->codec->name; }

bool VideoEncoder::is_hardware() const {
    return (codec_->codec->capabilities & kHardware) != 0;
}

void VideoEncoder::send(const AVFrame* frame) {
    check(avcodec_send_frame(codec_.get(), frame), "フレームを送れない");
    for (;;) {
        const int received = avcodec_receive_packet(codec_.get(), packet_.get());
        if (received == AVERROR(EAGAIN) || received == AVERROR_EOF) {
            return;
        }
        check(received, "エンコード失敗");
        packet_->stream_index = 0;
        // 未設定の場合、mp4 の編集リストが最終フレームを再生範囲から除外する。
        packet_->duration = 1;
        av_packet_rescale_ts(packet_.get(), codec_->time_base, output_->streams[0]->time_base);
        check(av_interleaved_write_frame(output_.get(), packet_.get()), "書き込み失敗");
    }
}

void VideoEncoder::encode(rust::Slice<const std::uint8_t> rgba) {
    const std::size_t row = static_cast<std::size_t>(codec_->width) * 4;
    if (rgba.size() != row * static_cast<std::size_t>(codec_->height)) {
        throw std::runtime_error("フレームの大きさが不一致");
    }
    check(av_frame_make_writable(frame_.get()), "av_frame_make_writable");
    const std::uint8_t* source[4] = {rgba.data()};
    const int stride[4] = {static_cast<int>(row)};
    sws_scale(scaler_.get(), source, stride, 0, codec_->height, frame_->data, frame_->linesize);
    frame_->pts = next_pts_++;
    if (codec_->hw_frames_ctx == nullptr) {
        send(frame_.get());
        return;
    }
    const Av<AVFrame> surface = check(av_frame_alloc(), "av_frame_alloc");
    check(av_hwframe_get_buffer(codec_->hw_frames_ctx, surface.get(), 0), "HW フレーム確保");
    check(av_hwframe_transfer_data(surface.get(), frame_.get(), 0), "GPU へ転送できない");
    surface->pts = frame_->pts;
    send(surface.get());
}

void VideoEncoder::finish() {
    send(nullptr);
    check(av_write_trailer(output_.get()), "終端を書けない");
}

std::unique_ptr<VideoEncoder> open_encoder(rust::Str path, const EncoderSettings& settings) {
    const AVCodecID id = settings.hevc ? AV_CODEC_ID_HEVC : AV_CODEC_ID_H264;
    std::string errors = "使えるエンコーダがない";
    for (const bool hardware : {true, false}) {
        if (hardware ? !settings.hardware : !settings.software) {
            continue;
        }
        void* state = nullptr;
        while (const AVCodec* encoder = av_codec_iterate(&state)) {
            if (encoder->id != id || av_codec_is_encoder(encoder) == 0 ||
                ((encoder->capabilities & kHardware) != 0) != hardware) {
                continue;
            }
            try {
                return std::make_unique<VideoEncoder>(path, encoder, settings);
            } catch (const std::runtime_error& error) {
                std::fprintf(stderr, "[encoder] %s: %s\n", encoder->name, error.what());
                errors += std::string(" / ") + encoder->name + ": " + error.what();
            }
        }
    }
    throw std::runtime_error(errors);
}

} // namespace zexium::ffmpeg
