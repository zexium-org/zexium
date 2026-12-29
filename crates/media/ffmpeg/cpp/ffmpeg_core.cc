#include "cpp/ffmpeg_core.h"

#include <algorithm>
#include <cerrno>
#include <cinttypes>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <optional>
#include <ranges>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#if defined(__linux__)
#include <unistd.h>
#endif

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavcodec/packet.h>
#include <libavformat/avformat.h>
#include <libavutil/buffer.h>
#include <libavutil/dict.h>
#include <libavutil/error.h>
#include <libavutil/frame.h>
#include <libavutil/hwcontext.h>
#if defined(__linux__)
#include <libavutil/hwcontext_drm.h>
#endif
#include <libavutil/pixdesc.h>
#include <libavutil/pixfmt.h>
#include <libswscale/swscale.h>
}

#include "neo-media-ffmpeg/src/bridge.rs.h"

namespace zexium::ffmpeg {
namespace {

struct PacketDeleter {
    void operator()(AVPacket* pkt) const { av_packet_free(&pkt); }
};
using PacketPtr = std::unique_ptr<AVPacket, PacketDeleter>;

IndexData finalize_index(rust::Vec<IndexEntry> entries) {
    std::ranges::stable_sort(entries, {}, [](const IndexEntry& e) {
        return e.pts != AV_NOPTS_VALUE ? e.pts : e.dts;
    });

    const auto n = static_cast<std::int64_t>(entries.size());
    rust::Vec<std::int64_t> prev_keyframe;
    prev_keyframe.reserve(entries.size());
    std::int64_t last_key = 0;
    for (std::int64_t i = 0; i < n; ++i) {
        if (entries[static_cast<std::size_t>(i)].is_key) {
            last_key = i;
        }
        prev_keyframe.push_back(last_key);
    }

    rust::Vec<std::int64_t> gop_end;
    for (std::int64_t i = 0; i < std::max<std::int64_t>(n, 1); ++i) {
        gop_end.push_back(0);
    }
    std::int64_t end = n - 1;
    for (std::int64_t i = n - 1; i >= 0; --i) {
        gop_end[static_cast<std::size_t>(i)] = end;
        if (i > 0 && entries[static_cast<std::size_t>(i)].is_key) {
            end = i - 1;
        }
    }

    if (entries.size() >= 2) {
        std::vector<std::int64_t> deltas;
        deltas.reserve(entries.size() - 1);
        for (std::size_t i = 1; i < entries.size(); ++i) {
            const std::int64_t delta = entries[i].pts - entries[i - 1].pts;
            if (delta > 0) {
                deltas.push_back(delta);
            }
        }
        std::ranges::sort(deltas);
        const std::int64_t typical_delta =
            deltas.empty() ? 1 : deltas[deltas.size() / 2];
        for (std::size_t i = 1; i < entries.size(); ++i) {
            const std::int64_t delta = entries[i].pts - entries[i - 1].pts;
            const std::int64_t threshold =
                typical_delta > INT64_MAX / 3 ? INT64_MAX : typical_delta * 3;
            if (delta <= 0 || delta > threshold) {
                std::fprintf(
                    stderr,
                    "[zexium-video-decoder][診断][index] PTS不連続検出 index=%zu "
                    "prev_index=%zu prev_pts=%" PRId64 " prev_is_key=%s "
                    "curr_pts=%" PRId64 " curr_is_key=%s delta=%" PRId64
                    " typical_delta=%" PRId64 "\n",
                    i, i - 1, entries[i - 1].pts,
                    entries[i - 1].is_key ? "true" : "false", entries[i].pts,
                    entries[i].is_key ? "true" : "false", delta,
                    typical_delta);
            }
        }
    }

    return IndexData{std::move(entries), std::move(prev_keyframe),
                     std::move(gop_end)};
}

rust::Vec<IndexEntry> entries_from_avstream(AVStream* stream,
                                            std::int32_t count) {
    rust::Vec<IndexEntry> entries;
    entries.reserve(static_cast<std::size_t>(count));
    for (std::int32_t i = 0; i < count; ++i) {
        const AVIndexEntry* entry = avformat_index_get_entry(stream, i);
        entries.push_back(IndexEntry{entry->timestamp, entry->timestamp,
                                     (entry->flags & AVINDEX_KEYFRAME) != 0});
    }
    return entries;
}

rust::Vec<IndexEntry> entries_by_scan(AVFormatContext* fmt_ctx,
                                      std::int32_t stream_index) {
    rust::Vec<IndexEntry> entries;
    PacketPtr pkt{av_packet_alloc()};
    if (!pkt) {
        return entries;
    }
    while (av_read_frame(fmt_ctx, pkt.get()) >= 0) {
        if (pkt->stream_index == stream_index) {
            entries.push_back(IndexEntry{pkt->pts, pkt->dts,
                                         (pkt->flags & AV_PKT_FLAG_KEY) != 0});
        }
        av_packet_unref(pkt.get());
    }
    return entries;
}

} // namespace

namespace {

IndexData build_index(AVFormatContext* fmt_ctx, std::int32_t stream_index) {
    AVStream* stream = fmt_ctx->streams[stream_index];
    const std::int32_t count = avformat_index_get_entries_count(stream);
    if (count > 0) {
        return finalize_index(entries_from_avstream(stream, count));
    }
    return finalize_index(entries_by_scan(fmt_ctx, stream_index));
}

} // namespace

std::int32_t averror_eagain() { return AVERROR(EAGAIN); }

std::int32_t averror_eof() { return AVERROR_EOF; }

bool ignore_send_packet_result(std::int32_t result) {
    return result >= 0 || result == AVERROR(EAGAIN) ||
           result == AVERROR_EOF || result == AVERROR_INVALIDDATA ||
           result == AVERROR(EINVAL);
}

std::int32_t codec_kind_index(std::int32_t codec_id) {
    switch (static_cast<AVCodecID>(codec_id)) {
    case AV_CODEC_ID_AV1:
        return 0;
    case AV_CODEC_ID_HEVC:
        return 1;
    case AV_CODEC_ID_H264:
        return 2;
    case AV_CODEC_ID_VP9:
        return 3;
    case AV_CODEC_ID_VP8:
        return 4;
    case AV_CODEC_ID_MPEG2VIDEO:
        return 5;
    case AV_CODEC_ID_MPEG4:
        return 6;
    case AV_CODEC_ID_VC1:
        return 7;
    default:
        return -1;
    }
}

std::int32_t av_pix_fmt_nv12() { return AV_PIX_FMT_NV12; }
std::int32_t av_pix_fmt_p010le() { return AV_PIX_FMT_P010LE; }

ColorMeta av_color_meta(std::int32_t colorspace, std::int32_t color_range) {
    ColorMeta meta{1, 0, false, false};
    switch (static_cast<AVColorSpace>(colorspace)) {
    case AVCOL_SPC_BT470BG:
    case AVCOL_SPC_SMPTE170M:
        meta.matrix = 0;
        break;
    case AVCOL_SPC_BT709:
    case AVCOL_SPC_RGB:
    case AVCOL_SPC_UNSPECIFIED:
        meta.matrix = 1;
        break;
    case AVCOL_SPC_BT2020_NCL:
    case AVCOL_SPC_BT2020_CL:
        meta.matrix = 2;
        break;
    default:
        meta.matrix = 1;
        meta.unknown_colorspace = true;
        break;
    }
    switch (static_cast<AVColorRange>(color_range)) {
    case AVCOL_RANGE_JPEG:
        meta.range = 1;
        break;
    case AVCOL_RANGE_MPEG:
    case AVCOL_RANGE_UNSPECIFIED:
        meta.range = 0;
        break;
    default:
        meta.range = 0;
        meta.unknown_range = true;
        break;
    }
    return meta;
}


// ── デコーダ本体（open/worker/hw_device の C++23 移植） ─────────

namespace {

constexpr const char* kCodecKindList[] = {"av1", "hevc", "h264", "vp9",
                                          "vp8", "mpeg2", "mpeg4", "vc1"};

std::string_view codec_kind_of(AVCodecID codec_id) {
    const std::int32_t index = codec_kind_index(static_cast<std::int32_t>(codec_id));
    if (index < 0) {
        return {};
    }
    return kCodecKindList[index];
}

std::vector<std::string> priority_for(const OpenConfig& config,
                                      std::string_view codec_kind) {
    if (!codec_kind.empty()) {
        for (const CodecPriority& entry : config.priority_per_codec) {
            if (std::string_view(entry.kind) == codec_kind) {
                return {entry.order.begin(), entry.order.end()};
            }
        }
    }
    return {config.priority_global.begin(), config.priority_global.end()};
}

bool force_sw_for(const OpenConfig& config, std::string_view codec_kind) {
    if (codec_kind.empty()) {
        return false;
    }
    return std::ranges::any_of(config.force_sw_kinds, [&](const rust::String& k) {
        return std::string_view(k) == codec_kind;
    });
}

// get_format コールバックが参照する HW pix_fmt。DecoderCore が所有する。
struct HwPixFmtBox {
    AVPixelFormat pix_fmt = AV_PIX_FMT_NONE;
};

AVPixelFormat hw_get_format(AVCodecContext* ctx, const AVPixelFormat* pixfmts) {
    const auto* box = static_cast<const HwPixFmtBox*>(ctx->opaque);
    const AVPixelFormat want = box != nullptr ? box->pix_fmt : AV_PIX_FMT_NONE;
    for (const AVPixelFormat* p = pixfmts; *p != AV_PIX_FMT_NONE; ++p) {
        if (*p == want) {
            return *p;
        }
    }
    return *pixfmts;
}

// get_format未設定（NULL）のままavcodec_open2すると、FFmpeg既定のget_format実装が
// pix_fmtsリスト中のhwaccel形式に対し自動でhwaccel初期化を試行してからsoftware側に
// フォールバックする。この自動試行そのものがドライバ層のクラッシュを誘発しうるため、
// hw_device_ctxを設定しない経路（SW強制／HW初期化失敗いずれも含む）では、hwaccelに
// 一切触れずリスト先頭の非hwaccelフォーマットを直接返す本関数をget_formatに設定する。
// pixfmtsはAV_PIX_FMT_NONE終端の配列であることをFFmpeg側が保証する。
AVPixelFormat sw_forced_get_format(AVCodecContext* /*ctx*/,
                                   const AVPixelFormat* pixfmts) {
    for (const AVPixelFormat* p = pixfmts; *p != AV_PIX_FMT_NONE; ++p) {
        const AVPixFmtDescriptor* desc = av_pix_fmt_desc_get(*p);
        if (desc != nullptr && (desc->flags & AV_PIX_FMT_FLAG_HWACCEL) == 0) {
            return *p;
        }
    }
    return *pixfmts;
}

std::optional<AVPixelFormat> resolve_hw_sw_format(AVPixelFormat stream_sw_format) {
    switch (stream_sw_format) {
    case AV_PIX_FMT_NV12:
    case AV_PIX_FMT_YUV420P:
    case AV_PIX_FMT_YUVJ420P:
    case AV_PIX_FMT_YUV420P10LE:
        return AV_PIX_FMT_P010LE;
    case AV_PIX_FMT_YUV420P12LE:
        return AV_PIX_FMT_P012LE;
    case AV_PIX_FMT_P010LE:
    case AV_PIX_FMT_P012LE:
    case AV_PIX_FMT_P016LE:
    case AV_PIX_FMT_RGB0:
    case AV_PIX_FMT_BGR0:
        return stream_sw_format;
    default:
        return std::nullopt;
    }
}

// codecのhw configを列挙し、優先順位に最も早く一致するrank（小さいほど優先）を返す。
// method対象はAV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTXのみ。このmethodは
// get_format+hw_device_ctx方式によるhwaccel/software両対応を意味し、hw専用
// ラッパー実装（例: h264_cuvid、method=AV_CODEC_HW_CONFIG_METHOD_INTERNAL）は
// このmethodを広告しないため候補から自然に除外される。
std::optional<std::size_t> hw_config_priority_rank(
    const AVCodec* codec, const std::vector<std::string>& priority) {
    std::optional<std::size_t> best;
    for (int i = 0;; ++i) {
        const AVCodecHWConfig* config = avcodec_get_hw_config(codec, i);
        if (config == nullptr) {
            break;
        }
        if ((config->methods & AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX) == 0) {
            continue;
        }
        const char* name = av_hwdevice_get_type_name(config->device_type);
        if (name == nullptr) {
            continue;
        }
        const auto it = std::ranges::find(priority, std::string_view(name));
        if (it == priority.end()) {
            continue;
        }
        const auto rank = static_cast<std::size_t>(it - priority.begin());
        best = best.has_value() ? std::min(*best, rank) : rank;
    }
    return best;
}

// codec_idに対応する全デコーダ実装（例: AV1のnative実装とlibdav1d）を走査し、
// 優先順位に最も早く一致するhw configを持つ実装を選ぶ。一致する実装が存在しない
// 場合はavcodec_find_decoder(codec_id)にフォールバックする。戻り値がNULLになるのは
// 対応デコーダが存在しない場合のみ。
const AVCodec* find_decoder_for_codec_id(AVCodecID codec_id,
                                         const OpenConfig& config) {
    const std::vector<std::string> priority =
        priority_for(config, codec_kind_of(codec_id));
    const AVCodec* best = nullptr;
    std::optional<std::size_t> best_rank;
    void* iter_state = nullptr;
    while (const AVCodec* codec = av_codec_iterate(&iter_state)) {
        if (codec->id != codec_id || av_codec_is_decoder(codec) == 0) {
            continue;
        }
        const std::optional<std::size_t> rank =
            hw_config_priority_rank(codec, priority);
        if (!rank.has_value()) {
            continue;
        }
        if (!best_rank.has_value() || *rank < *best_rank) {
            best = codec;
            best_rank = rank;
        }
    }
    return best != nullptr ? best : avcodec_find_decoder(codec_id);
}

std::vector<AVHWDeviceType> available_hw_device_types(
    const std::vector<std::string>& priority) {
    std::vector<AVHWDeviceType> found;
    for (AVHWDeviceType t = av_hwdevice_iterate_types(AV_HWDEVICE_TYPE_NONE);
         t != AV_HWDEVICE_TYPE_NONE; t = av_hwdevice_iterate_types(t)) {
        found.push_back(t);
    }
    std::vector<AVHWDeviceType> ordered;
    for (const std::string& name : priority) {
        const AVHWDeviceType device_type = av_hwdevice_find_type_by_name(name.c_str());
        if (device_type != AV_HWDEVICE_TYPE_NONE &&
            std::ranges::contains(found, device_type)) {
            ordered.push_back(device_type);
        }
    }
    for (const AVHWDeviceType t : found) {
        if (!std::ranges::contains(ordered, t)) {
            ordered.push_back(t);
        }
    }
    return ordered;
}

bool config_supports_sw_format(AVBufferRef* hw_device_ctx,
                               const AVCodecHWConfig* config,
                               AVPixelFormat stream_sw_format) {
    const std::optional<AVPixelFormat> target =
        resolve_hw_sw_format(stream_sw_format);
    if (!target.has_value()) {
        std::fprintf(stderr,
                     "[zexium-video-decoder][diag] resolve_hw_sw_format失敗 "
                     "stream_sw_format=%d\n",
                     static_cast<int>(stream_sw_format));
        return false;
    }
    std::fprintf(stderr,
                 "[zexium-video-decoder][diag] config_supports_sw_format開始 "
                 "config_pix_fmt=%d want_sw_format=%d\n",
                 static_cast<int>(config->pix_fmt), static_cast<int>(*target));

    AVHWFramesConstraints* constraints =
        av_hwdevice_get_hwframe_constraints(hw_device_ctx, nullptr);
    if (constraints == nullptr) {
        std::fprintf(stderr,
                     "[zexium-video-decoder][diag] "
                     "av_hwdevice_get_hwframe_constraints=NULL(制約問い合わせ失敗) "
                     "config_pix_fmt=%d → 非対応扱いとしてフォールバック\n",
                     static_cast<int>(config->pix_fmt));
        return false;
    }
    bool supported = true;
    if (constraints->valid_sw_formats != nullptr) {
        supported = false;
        std::fprintf(stderr, "[zexium-video-decoder][diag] valid_sw_formats=[");
        for (const AVPixelFormat* p = constraints->valid_sw_formats;
             *p != AV_PIX_FMT_NONE; ++p) {
            std::fprintf(stderr, "%d ", static_cast<int>(*p));
            if (*p == *target) {
                supported = true;
                break;
            }
        }
        std::fprintf(stderr, "] want=%d found=%s\n", static_cast<int>(*target),
                     supported ? "true" : "false");
    }
    av_hwframe_constraints_free(&constraints);
    return supported;
}

struct HwDeviceResult {
    AVBufferRef* ctx = nullptr;
    AVPixelFormat pix_fmt = AV_PIX_FMT_NONE;
    AVHWDeviceType device_type = AV_HWDEVICE_TYPE_NONE;
};

std::optional<HwDeviceResult> try_init_hw_device(const AVCodec* codec,
                                                 AVPixelFormat stream_sw_format,
                                                 const OpenConfig& config) {
    const std::vector<std::string> priority =
        priority_for(config, codec_kind_of(codec->id));
    const std::vector<AVHWDeviceType> device_types =
        available_hw_device_types(priority);
    std::fprintf(stderr, "[zexium-video-decoder][diag] 検出HWデバイスタイプ=[");
    for (const AVHWDeviceType t : device_types) {
        std::fprintf(stderr, "%d ", static_cast<int>(t));
    }
    std::fprintf(stderr, "]\n");
    if (!config.excluded_device_types.empty()) {
        std::fprintf(stderr,
                     "[zexium-video-decoder][diag] poison済みのため除外する"
                     "device_type=[");
        for (const std::int32_t t : config.excluded_device_types) {
            std::fprintf(stderr, "%d ", t);
        }
        std::fprintf(stderr, "]\n");
    }
    const char* libva = std::getenv("LIBVA_DRIVER_NAME");
    const char* wayland = std::getenv("WAYLAND_DISPLAY");
    const char* display = std::getenv("DISPLAY");
    std::fprintf(stderr,
                 "[zexium-video-decoder][diag] env LIBVA_DRIVER_NAME=%s "
                 "WAYLAND_DISPLAY=%s DISPLAY=%s\n",
                 libva != nullptr ? libva : "(none)",
                 wayland != nullptr ? wayland : "(none)",
                 display != nullptr ? display : "(none)");
    const std::string vaapi_node_str(config.vaapi_render_node);
    std::fprintf(stderr, "[zexium-video-decoder][diag] vaapi_render_node=%s\n",
                 vaapi_node_str.empty() ? "(none)" : vaapi_node_str.c_str());

    for (const AVHWDeviceType device_type : device_types) {
        if (std::ranges::contains(config.excluded_device_types,
                                   static_cast<std::int32_t>(device_type))) {
            continue;
        }
        for (int i = 0;; ++i) {
            const AVCodecHWConfig* config_entry = avcodec_get_hw_config(codec, i);
            if (config_entry == nullptr) {
                break;
            }
            const bool matches_method =
                (config_entry->methods & AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX) != 0;
            if (!matches_method || config_entry->device_type != device_type) {
                continue;
            }
            const std::string vaapi_node(config.vaapi_render_node);
            const char* device_arg =
                device_type == AV_HWDEVICE_TYPE_VAAPI && !vaapi_node.empty()
                    ? vaapi_node.c_str()
                    : nullptr;
            AVBufferRef* hw_device_ctx = nullptr;
            const int ret = av_hwdevice_ctx_create(&hw_device_ctx, device_type,
                                                   device_arg, nullptr, 0);
            std::fprintf(stderr,
                         "[zexium-video-decoder][diag] av_hwdevice_ctx_create "
                         "device_type=%d ret=%d\n",
                         static_cast<int>(device_type), ret);
            if (ret != 0) {
                continue;
            }
            if (config_supports_sw_format(hw_device_ctx, config_entry,
                                          stream_sw_format)) {
                return HwDeviceResult{hw_device_ctx, config_entry->pix_fmt,
                                      device_type};
            }
            av_buffer_unref(&hw_device_ctx);
        }
    }
    std::fprintf(stderr,
                 "[zexium-video-decoder][diag] try_init_hw_device全候補探索終了、"
                 "HW初期化失敗\n");
    return std::nullopt;
}

} // namespace

struct DecoderCore {
    AVFormatContext* fmt_ctx = nullptr;
    AVCodecContext* dec_ctx = nullptr;
    AVBufferRef* hw_device_ctx = nullptr;
    std::unique_ptr<HwPixFmtBox> hw_pix_fmt_box;
    std::int32_t stream_index = -1;
    double fps = 30.0;
    std::uint32_t width = 0;
    std::uint32_t height = 0;
    std::int32_t hw_device_type = 0;
    bool hw_poisoned = false;
    std::string error;
    std::optional<IndexData> index;

    DecoderCore() = default;
    DecoderCore(const DecoderCore&) = delete;
    DecoderCore& operator=(const DecoderCore&) = delete;

    ~DecoderCore() {
        if (hw_poisoned) {
            std::fprintf(stderr,
                         "[zexium-video-decoder][診断][hw_poisoned] "
                         "dec_ctx/hw_device_ctx解放省略（ドライバクラッシュ回避、"
                         "意図的リーク）\n");
            if (fmt_ctx != nullptr) {
                avformat_close_input(&fmt_ctx);
            }
            // dec_ctx / hw_device_ctx / hw_pix_fmt_box は意図的にリークする。
            (void)hw_pix_fmt_box.release();
            return;
        }
        if (dec_ctx != nullptr) {
            avcodec_free_context(&dec_ctx);
        }
        if (fmt_ctx != nullptr) {
            avformat_close_input(&fmt_ctx);
        }
        if (hw_device_ctx != nullptr) {
            av_buffer_unref(&hw_device_ctx);
        }
    }
};

struct PacketCore {
    // kind: 0=映像パケット 1=EOF 2=他ストリーム（破棄済み）。
    std::int32_t kind = 1;
    AVPacket* packet = nullptr;

    PacketCore() = default;
    PacketCore(const PacketCore&) = delete;
    PacketCore& operator=(const PacketCore&) = delete;
    ~PacketCore() {
        if (packet != nullptr) {
            av_packet_free(&packet);
        }
    }
};

struct FrameCore {
    AVFrame* frame = av_frame_alloc();

    FrameCore() = default;
    FrameCore(const FrameCore&) = delete;
    FrameCore& operator=(const FrameCore&) = delete;
    ~FrameCore() {
        if (frame != nullptr) {
            av_frame_free(&frame);
        }
    }
};

std::unique_ptr<DecoderCore> open_decoder(rust::Str path,
                                          const OpenConfig& config) {
    auto core = std::make_unique<DecoderCore>();
    const std::string path_str(path);
    if (path_str.find('\0') != std::string::npos) {
        core->error = "パスにNUL文字が含まれる";
        return core;
    }
    AVFormatContext* fmt_ctx = nullptr;
    if (avformat_open_input(&fmt_ctx, path_str.c_str(), nullptr, nullptr) != 0) {
        core->error = "avformat_open_input失敗: " + path_str;
        return core;
    }
    if (avformat_find_stream_info(fmt_ctx, nullptr) < 0) {
        avformat_close_input(&fmt_ctx);
        core->error = "avformat_find_stream_info失敗";
        return core;
    }
    const int stream_index = av_find_best_stream(
        fmt_ctx, AVMEDIA_TYPE_VIDEO, -1, -1, nullptr, 0);
    if (stream_index < 0) {
        avformat_close_input(&fmt_ctx);
        core->error = "映像ストリームが見つからない";
        return core;
    }
    AVStream* stream = fmt_ctx->streams[stream_index];
    double fps = static_cast<double>(stream->avg_frame_rate.num) /
                 std::max(stream->avg_frame_rate.den, 1);
    if (fps <= 0.0) {
        fps = static_cast<double>(stream->r_frame_rate.num) /
              std::max(stream->r_frame_rate.den, 1);
    }

    const AVCodec* codec =
        find_decoder_for_codec_id(stream->codecpar->codec_id, config);
    if (codec == nullptr) {
        avformat_close_input(&fmt_ctx);
        core->error = "対応デコーダなし";
        return core;
    }
    AVCodecContext* dec_ctx = avcodec_alloc_context3(codec);
    if (dec_ctx == nullptr) {
        avformat_close_input(&fmt_ctx);
        core->error = "avcodec_alloc_context3失敗";
        return core;
    }
    if (avcodec_parameters_to_context(dec_ctx, stream->codecpar) < 0) {
        avcodec_free_context(&dec_ctx);
        avformat_close_input(&fmt_ctx);
        core->error = "avcodec_parameters_to_context失敗";
        return core;
    }

    const auto stream_sw_format =
        static_cast<AVPixelFormat>(stream->codecpar->format);
    const std::string_view codec_kind = codec_kind_of(stream->codecpar->codec_id);
    const std::optional<HwDeviceResult> hw_result =
        force_sw_for(config, codec_kind)
            ? std::nullopt
            : try_init_hw_device(codec, stream_sw_format, config);

    if (hw_result.has_value()) {
        core->hw_device_ctx = hw_result->ctx;
        core->hw_device_type = static_cast<std::int32_t>(hw_result->device_type);
        core->hw_pix_fmt_box =
            std::make_unique<HwPixFmtBox>(HwPixFmtBox{hw_result->pix_fmt});
        dec_ctx->opaque = core->hw_pix_fmt_box.get();
        dec_ctx->get_format = hw_get_format;
        dec_ctx->hw_device_ctx = av_buffer_ref(core->hw_device_ctx);
        dec_ctx->extra_hw_frames = config.extra_hw_frames;
    } else {
        const int capabilities = codec->capabilities;
        const int thread_cap = std::max(config.thread_cap, 1);
        if ((capabilities & AV_CODEC_CAP_FRAME_THREADS) != 0) {
            dec_ctx->thread_type = FF_THREAD_FRAME;
            dec_ctx->thread_count = thread_cap;
        } else if ((capabilities & AV_CODEC_CAP_SLICE_THREADS) != 0) {
            dec_ctx->thread_type = FF_THREAD_SLICE;
            dec_ctx->thread_count = thread_cap;
        }
        dec_ctx->get_format = sw_forced_get_format;
    }

    if (avcodec_open2(dec_ctx, codec, nullptr) != 0) {
        // core のデストラクタが hw_device_ctx を解放する。dec/fmt は未移管。
        avcodec_free_context(&dec_ctx);
        avformat_close_input(&fmt_ctx);
        core->error = "avcodec_open2失敗";
        return core;
    }

    core->fmt_ctx = fmt_ctx;
    core->dec_ctx = dec_ctx;
    core->stream_index = stream_index;
    core->fps = fps > 0.0 ? fps : 30.0;
    core->width = static_cast<std::uint32_t>(std::max(dec_ctx->width, 0));
    core->height = static_cast<std::uint32_t>(std::max(dec_ctx->height, 0));

    if (av_seek_frame(fmt_ctx, stream_index, 0, AVSEEK_FLAG_BACKWARD) < 0) {
        av_seek_frame(fmt_ctx, -1, 0, AVSEEK_FLAG_BACKWARD);
    }
    core->index = build_index(fmt_ctx, stream_index);
    if (av_seek_frame(fmt_ctx, stream_index, 0, AVSEEK_FLAG_BACKWARD) < 0) {
        av_seek_frame(fmt_ctx, -1, 0, AVSEEK_FLAG_BACKWARD);
    }
    avcodec_flush_buffers(dec_ctx);
    return core;
}

rust::String decoder_error(const DecoderCore& core) {
    return rust::String(core.error);
}
std::int32_t decoder_stream_index(const DecoderCore& core) {
    return core.stream_index;
}
double decoder_fps(const DecoderCore& core) { return core.fps; }
std::uint32_t decoder_width(const DecoderCore& core) { return core.width; }
std::uint32_t decoder_height(const DecoderCore& core) { return core.height; }
bool decoder_has_hw_device(const DecoderCore& core) {
    return core.hw_device_ctx != nullptr;
}
std::int32_t decoder_hw_pix_fmt(const DecoderCore& core) {
    return core.hw_pix_fmt_box != nullptr
               ? static_cast<std::int32_t>(core.hw_pix_fmt_box->pix_fmt)
               : static_cast<std::int32_t>(AV_PIX_FMT_NONE);
}
std::int32_t decoder_hw_device_type(const DecoderCore& core) {
    return core.hw_device_type;
}

IndexData decoder_take_index(DecoderCore& core) {
    IndexData data = std::move(*core.index);
    core.index.reset();
    return data;
}

void decoder_set_hw_poisoned(DecoderCore& core, bool poisoned) {
    core.hw_poisoned = poisoned;
}

namespace {

// ISOBMFF av1Cのバイトレイアウト: byte0=marker+version, byte1=seq_profile/seq_level_idx_0,
// byte2=フラグ群, byte3=予約+initial_presentation_delay, byte4以降=configOBUs
// (sequence_header_obuを含む生OBU列)。AV1 Codec Configuration Box (av1C) 仕様上固定。
constexpr std::size_t kAv1cConfigObusOffset = 4;

// avcodec_flush_buffers()はFFmpegネイティブAV1デコーダの内部sequence header状態を破棄する。
// MKV/MP4のAV1格納形式 (av1C) はsequence header OBUをextradataに一度だけ格納し、
// GOPごとに再送しないため、flush後最初のkeyframeパケットだけではデコーダが
// sequence headerを再取得できず「No sequence header available」で失敗し続ける。
// dec_ctx.extradata中のconfigOBUs (sequence header OBUを含む) のみを合成パケットとして
// send_packetすることで、実データを変更せずデコーダ内部状態のみを復元する。
// codec_idがAV1以外の場合、およびextradataがkAv1cConfigObusOffset以下の場合は何もしない。
void resend_av1_sequence_header_if_needed(AVCodecContext* dec_ctx) {
    if (dec_ctx->codec_id != AV_CODEC_ID_AV1) {
        return;
    }
    const std::uint8_t* extradata = dec_ctx->extradata;
    const auto extradata_size =
        static_cast<std::size_t>(std::max(dec_ctx->extradata_size, 0));
    if (extradata == nullptr || extradata_size <= kAv1cConfigObusOffset) {
        return;
    }
    const std::size_t obu_len = extradata_size - kAv1cConfigObusOffset;
    AVPacket* pkt = av_packet_alloc();
    if (pkt == nullptr) {
        return;
    }
    if (av_new_packet(pkt, static_cast<int>(obu_len)) < 0) {
        av_packet_free(&pkt);
        return;
    }
    std::memcpy(pkt->data, extradata + kAv1cConfigObusOffset, obu_len);
    avcodec_send_packet(dec_ctx, pkt);
    av_packet_free(&pkt);
}

} // namespace

void decoder_seek_to_keyframe(DecoderCore& core, std::int64_t seek_pts) {
    core.dec_ctx->skip_loop_filter = AVDISCARD_NONREF;
    if (avformat_seek_file(core.fmt_ctx, core.stream_index, INT64_MIN, seek_pts,
                           seek_pts, AVSEEK_FLAG_BACKWARD) < 0) {
        av_seek_frame(core.fmt_ctx, core.stream_index, seek_pts,
                      AVSEEK_FLAG_BACKWARD);
    }
    avcodec_flush_buffers(core.dec_ctx);
    resend_av1_sequence_header_if_needed(core.dec_ctx);
}

std::int32_t decoder_send_packet(DecoderCore& core, PacketCore& packet) {
    return avcodec_send_packet(core.dec_ctx, packet.packet);
}

std::int32_t decoder_send_eof(DecoderCore& core) {
    return avcodec_send_packet(core.dec_ctx, nullptr);
}

std::int32_t decoder_receive_frame(DecoderCore& core, FrameCore& frame) {
    return avcodec_receive_frame(core.dec_ctx, frame.frame);
}

std::unique_ptr<PacketCore> decoder_read_packet(DecoderCore& core) {
    auto packet = std::make_unique<PacketCore>();
    AVPacket* pkt = av_packet_alloc();
    if (pkt == nullptr || av_read_frame(core.fmt_ctx, pkt) < 0) {
        if (pkt != nullptr) {
            av_packet_free(&pkt);
        }
        packet->kind = 1;
        return packet;
    }
    if (pkt->stream_index != core.stream_index) {
        av_packet_free(&pkt);
        packet->kind = 2;
        return packet;
    }
    packet->kind = 0;
    packet->packet = pkt;
    return packet;
}

std::int32_t packet_kind(const PacketCore& packet) { return packet.kind; }

std::unique_ptr<FrameCore> new_frame() { return std::make_unique<FrameCore>(); }

std::int64_t frame_pts(const FrameCore& frame) {
    return frame.frame->pts != AV_NOPTS_VALUE ? frame.frame->pts
                                              : frame.frame->pkt_dts;
}

std::int32_t frame_format(const FrameCore& frame) {
    return frame.frame != nullptr ? frame.frame->format
                                  : static_cast<std::int32_t>(AV_PIX_FMT_NONE);
}

// ── フレーム平面抽出（frame_convert の FFmpeg 部分） ───────────
// kind: 0=なし 1=P0xx 2=Yuv420p 3=Rgba 4=Bgra
//       -1=HW転送失敗 -2=未対応pixel_format。
FrameExtract extract_frame(const FrameCore& frame_core, bool is_hw) {
    FrameExtract out{};
    out.kind = 0;
    out.width = 0;
    out.height = 0;
    out.bit_depth = 0;
    out.format = static_cast<std::int32_t>(AV_PIX_FMT_NONE);
    out.colorspace = 0;
    out.color_range = 0;
    AVFrame* av_frame = frame_core.frame;
    if (av_frame == nullptr) {
        return out;
    }

    std::unique_ptr<FrameCore> owned_sw;
    AVFrame* src = av_frame;
    if (is_hw) {
        owned_sw = std::make_unique<FrameCore>();
        if (owned_sw->frame == nullptr ||
            av_hwframe_transfer_data(owned_sw->frame, av_frame, 0) < 0) {
            out.kind = -1;
            return out;
        }
        src = owned_sw->frame;
    }

    const auto width = static_cast<std::uint32_t>(std::max(src->width, 0));
    const auto height = static_cast<std::uint32_t>(std::max(src->height, 0));
    if (width == 0 || height == 0) {
        return out;
    }
    AVPixelFormat format = static_cast<AVPixelFormat>(src->format);
    if (format == AV_PIX_FMT_YUVJ420P) {
        format = AV_PIX_FMT_YUV420P;
    }
    out.width = width;
    out.height = height;
    out.format = static_cast<std::int32_t>(format);
    out.colorspace = static_cast<std::int32_t>(src->colorspace);
    out.color_range = static_cast<std::int32_t>(src->color_range);

    const auto append_plane = [&out, src](int index, std::uint32_t rows) {
        const auto stride =
            static_cast<std::uint32_t>(std::max(src->linesize[index], 0));
        const std::size_t byte_len =
            static_cast<std::size_t>(stride) * rows;
        out.plane_offsets.push_back(out.bytes.size());
        out.plane_lengths.push_back(byte_len);
        out.plane_strides.push_back(stride);
        if (byte_len == 0) {
            return;
        }
        if (src->data[index] == nullptr) {
            // 従来は未定義動作。ゼロ埋めで平面形状だけ保つ。
            out.bytes.reserve(out.bytes.size() + byte_len);
            for (std::size_t i = 0; i < byte_len; ++i) {
                out.bytes.push_back(0);
            }
            return;
        }
        out.bytes.reserve(out.bytes.size() + byte_len);
        for (std::size_t i = 0; i < byte_len; ++i) {
            out.bytes.push_back(src->data[index][i]);
        }
    };
    const std::uint32_t chroma_height = (height + 1) / 2;

    switch (format) {
    case AV_PIX_FMT_NV12:
        out.kind = 1;
        out.bit_depth = 8;
        append_plane(0, height);
        append_plane(1, chroma_height);
        break;
    case AV_PIX_FMT_P010LE:
    case AV_PIX_FMT_P012LE:
    case AV_PIX_FMT_P016LE:
        out.kind = 1;
        out.bit_depth = format == AV_PIX_FMT_P010LE   ? 10
                        : format == AV_PIX_FMT_P012LE ? 12
                                                      : 16;
        append_plane(0, height);
        append_plane(1, chroma_height);
        break;
    case AV_PIX_FMT_YUV420P:
        out.kind = 2;
        append_plane(0, height);
        append_plane(1, chroma_height);
        append_plane(2, chroma_height);
        break;
    case AV_PIX_FMT_RGBA:
    case AV_PIX_FMT_RGB0:
        out.kind = 3;
        append_plane(0, height);
        break;
    case AV_PIX_FMT_BGR0:
        out.kind = 4;
        append_plane(0, height);
        break;
    default:
        out.kind = -2;
        break;
    }
    return out;
}

// ── エンコーダ（encoder の C++23 移植） ────────────────────────

namespace {

AVPixelFormat pick_encoder_pix_fmt(const AVCodecContext* enc_ctx,
                                   const AVCodec* codec) {
    const void* out_ptr = nullptr;
    int out_num = 0;
    const int ret = avcodec_get_supported_config(
        enc_ctx, codec, AV_CODEC_CONFIG_PIX_FORMAT, 0, &out_ptr, &out_num);
    if (ret < 0 || out_ptr == nullptr || out_num <= 0) {
        return AV_PIX_FMT_YUV420P;
    }
    const auto* list = static_cast<const AVPixelFormat*>(out_ptr);
    for (int i = 0; i < out_num; ++i) {
        if (list[i] == AV_PIX_FMT_YUV420P || list[i] == AV_PIX_FMT_NV12) {
            return list[i];
        }
    }
    return list[0];
}

} // namespace

struct EncoderCore {
    AVFormatContext* fmt_ctx = nullptr;
    AVCodecContext* enc_ctx = nullptr;
    SwsContext* sws_ctx = nullptr;
    AVFrame* frame = nullptr;
    AVPacket* packet = nullptr;
    std::int32_t stream_index = 0;
    AVRational time_base{1, 30};
    std::int64_t next_pts = 0;
    std::uint32_t width = 0;
    std::uint32_t height = 0;
    bool output_opened = false;
    std::string error;

    EncoderCore() = default;
    EncoderCore(const EncoderCore&) = delete;
    EncoderCore& operator=(const EncoderCore&) = delete;
    ~EncoderCore() {
        if (packet != nullptr) {
            av_packet_free(&packet);
        }
        if (sws_ctx != nullptr) {
            sws_freeContext(sws_ctx);
        }
        if (frame != nullptr) {
            av_frame_free(&frame);
        }
        if (enc_ctx != nullptr) {
            avcodec_free_context(&enc_ctx);
        }
        if (fmt_ctx != nullptr) {
            if (output_opened) {
                avio_closep(&fmt_ctx->pb);
            }
            avformat_free_context(fmt_ctx);
        }
    }

    // 空文字列なら成功。
    std::string drain_packets() {
        for (;;) {
            const int ret = avcodec_receive_packet(enc_ctx, packet);
            if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF) {
                break;
            }
            if (ret < 0) {
                return "avcodec_receive_packet失敗(code=" +
                       std::to_string(ret) + ")";
            }
            packet->stream_index = stream_index;
            av_packet_rescale_ts(
                packet, time_base,
                fmt_ctx->streams[stream_index]->time_base);
            const int write_ret = av_interleaved_write_frame(fmt_ctx, packet);
            av_packet_unref(packet);
            if (write_ret < 0) {
                return "av_interleaved_write_frame失敗(code=" +
                       std::to_string(write_ret) + ")";
            }
        }
        return {};
    }

    std::string send_frame_and_drain(AVFrame* send_frame) {
        const int ret = avcodec_send_frame(enc_ctx, send_frame);
        if (ret < 0) {
            return "avcodec_send_frame失敗(code=" + std::to_string(ret) + ")";
        }
        return drain_packets();
    }
};

std::unique_ptr<EncoderCore> open_encoder(rust::Str path,
                                          rust::Str encoder_name,
                                          const EncoderOpenConfig& config) {
    auto core = std::make_unique<EncoderCore>();
    const std::string name(encoder_name);
    const std::string path_str(path);
    if (name.find('\0') != std::string::npos ||
        path_str.find('\0') != std::string::npos) {
        core->error = "パスまたはエンコーダ名にNUL文字が含まれる";
        return core;
    }
    const AVCodec* codec = avcodec_find_encoder_by_name(name.c_str());
    if (codec == nullptr) {
        core->error = "エンコーダ" + name + "未検出";
        return core;
    }
    if (avformat_alloc_output_context2(&core->fmt_ctx, nullptr, nullptr,
                                       path_str.c_str()) < 0 ||
        core->fmt_ctx == nullptr) {
        core->error = "avformat_alloc_output_context2失敗";
        return core;
    }
    AVStream* stream = avformat_new_stream(core->fmt_ctx, nullptr);
    if (stream == nullptr) {
        core->error = "avformat_new_stream失敗";
        return core;
    }
    core->stream_index = stream->index;
    core->enc_ctx = avcodec_alloc_context3(codec);
    if (core->enc_ctx == nullptr) {
        core->error = "avcodec_alloc_context3失敗";
        return core;
    }
    const auto fps = static_cast<std::int32_t>(std::max(config.fps, 1u));
    core->time_base = AVRational{1, fps};
    core->width = config.width;
    core->height = config.height;
    AVCodecContext* enc = core->enc_ctx;
    enc->width = static_cast<int>(config.width);
    enc->height = static_cast<int>(config.height);
    enc->time_base = core->time_base;
    enc->framerate = AVRational{fps, 1};
    enc->bit_rate = static_cast<std::int64_t>(config.average_bitrate);
    enc->rc_max_rate = static_cast<std::int64_t>(config.max_bitrate);
    enc->rc_buffer_size = static_cast<int>(config.max_bitrate * 2);
    enc->gop_size = fps * 2;
    enc->pix_fmt = pick_encoder_pix_fmt(enc, codec);
    if ((core->fmt_ctx->oformat->flags & AVFMT_GLOBALHEADER) != 0) {
        enc->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    }
    AVDictionary* opts = nullptr;
    if (config.hw_encoder) {
        av_dict_set(&opts, "rc", "vbr", 0);
    } else {
        av_dict_set(&opts, "preset", "medium", 0);
    }
    const int open_result = avcodec_open2(enc, codec, &opts);
    av_dict_free(&opts);
    if (open_result < 0) {
        core->error =
            "avcodec_open2失敗(code=" + std::to_string(open_result) + ")";
        return core;
    }
    if (avcodec_parameters_from_context(stream->codecpar, enc) < 0) {
        core->error = "avcodec_parameters_from_context失敗";
        return core;
    }
    stream->time_base = core->time_base;
    if ((core->fmt_ctx->oformat->flags & AVFMT_NOFILE) == 0) {
        if (avio_open(&core->fmt_ctx->pb, path_str.c_str(), AVIO_FLAG_WRITE) <
            0) {
            core->error = "avio_open失敗";
            return core;
        }
        core->output_opened = true;
    }
    if (avformat_write_header(core->fmt_ctx, nullptr) < 0) {
        core->error = "avformat_write_header失敗";
        return core;
    }
    core->frame = av_frame_alloc();
    if (core->frame == nullptr) {
        core->error = "av_frame_alloc失敗";
        return core;
    }
    core->frame->format = enc->pix_fmt;
    core->frame->width = static_cast<int>(config.width);
    core->frame->height = static_cast<int>(config.height);
    if (av_frame_get_buffer(core->frame, 32) < 0) {
        core->error = "av_frame_get_buffer失敗";
        return core;
    }
    core->sws_ctx = sws_getContext(
        static_cast<int>(config.width), static_cast<int>(config.height),
        AV_PIX_FMT_RGBA, static_cast<int>(config.width),
        static_cast<int>(config.height), enc->pix_fmt, SWS_BILINEAR, nullptr,
        nullptr, nullptr);
    if (core->sws_ctx == nullptr) {
        core->error = "sws_getContext失敗";
        return core;
    }
    core->packet = av_packet_alloc();
    if (core->packet == nullptr) {
        core->error = "av_packet_alloc失敗";
        return core;
    }
    return core;
}

rust::String encoder_error(const EncoderCore& core) {
    return rust::String(core.error);
}

rust::String encoder_encode_rgba8(EncoderCore& core,
                                  rust::Slice<const std::uint8_t> rgba) {
    if (av_frame_make_writable(core.frame) < 0) {
        return rust::String("av_frame_make_writable失敗");
    }
    const std::uint8_t* src_slices[4] = {rgba.data(), nullptr, nullptr,
                                         nullptr};
    const int src_stride[4] = {static_cast<int>(core.width) * 4, 0, 0, 0};
    sws_scale(core.sws_ctx, src_slices, src_stride, 0,
              static_cast<int>(core.height), core.frame->data,
              core.frame->linesize);
    core.frame->pts = core.next_pts;
    ++core.next_pts;
    return rust::String(core.send_frame_and_drain(core.frame));
}

rust::String encoder_finish(EncoderCore& core) {
    const std::string err = core.send_frame_and_drain(nullptr);
    if (!err.empty()) {
        return rust::String(err);
    }
    if (av_write_trailer(core.fmt_ctx) < 0) {
        return rust::String("av_write_trailer失敗");
    }
    return rust::String();
}

// ── probe（旧 neo-media-support の C++23 移植） ─────────────────

namespace {

// 旧 support 側の写像（decoder 側 resolve_hw_sw_format とは別物）。
std::optional<AVPixelFormat> probe_resolve_hw_sw_format(
    AVPixelFormat stream_sw_format) {
    switch (stream_sw_format) {
    case AV_PIX_FMT_NV12:
    case AV_PIX_FMT_YUV420P:
    case AV_PIX_FMT_YUVJ420P:
        return AV_PIX_FMT_NV12;
    case AV_PIX_FMT_YUV420P10LE:
        return AV_PIX_FMT_P010LE;
    case AV_PIX_FMT_YUV420P12LE:
        return AV_PIX_FMT_P012LE;
    case AV_PIX_FMT_P010LE:
    case AV_PIX_FMT_P012LE:
    case AV_PIX_FMT_P016LE:
    case AV_PIX_FMT_RGB0:
    case AV_PIX_FMT_BGR0:
        return stream_sw_format;
    default:
        return std::nullopt;
    }
}

} // namespace

// kind: 0=成功 1=コンテナ 2=映像なし 3=コーデック非対応
//       4=デバイス不可 5=HWフレーム非対応。
ProbeResult probe_media(rust::Str path) {
    ProbeResult out{};
    out.kind = 1;
    out.width = 0;
    out.height = 0;
    out.sw_format = static_cast<std::int32_t>(AV_PIX_FMT_NONE);
    const std::string path_str(path);
    if (path_str.find('\0') != std::string::npos) {
        return out;
    }
    AVFormatContext* fmt_ctx = nullptr;
    if (avformat_open_input(&fmt_ctx, path_str.c_str(), nullptr, nullptr) !=
        0) {
        return out;
    }
    if (avformat_find_stream_info(fmt_ctx, nullptr) < 0) {
        avformat_close_input(&fmt_ctx);
        return out;
    }
    const int stream_index =
        av_find_best_stream(fmt_ctx, AVMEDIA_TYPE_VIDEO, -1, -1, nullptr, 0);
    if (stream_index < 0) {
        avformat_close_input(&fmt_ctx);
        out.kind = 2;
        return out;
    }
    const AVCodecParameters* codecpar =
        fmt_ctx->streams[stream_index]->codecpar;
    out.width = static_cast<std::uint32_t>(std::max(codecpar->width, 0));
    out.height = static_cast<std::uint32_t>(std::max(codecpar->height, 0));
    const auto stream_sw_format =
        static_cast<AVPixelFormat>(codecpar->format);
    out.sw_format = static_cast<std::int32_t>(stream_sw_format);
    const AVCodec* codec = avcodec_find_decoder(codecpar->codec_id);
    if (codec == nullptr) {
        avformat_close_input(&fmt_ctx);
        out.kind = 3;
        return out;
    }
    out.codec_name = rust::String(codec->name != nullptr ? codec->name : "");
    AVBufferRef* hw_device_ctx = nullptr;
    const int ret = av_hwdevice_ctx_create(
        &hw_device_ctx, AV_HWDEVICE_TYPE_VAAPI, nullptr, nullptr, 0);
    if (ret < 0 || hw_device_ctx == nullptr) {
        avformat_close_input(&fmt_ctx);
        out.kind = 4;
        return out;
    }
    const std::optional<AVPixelFormat> sw_format =
        probe_resolve_hw_sw_format(stream_sw_format);
    if (!sw_format.has_value()) {
        av_buffer_unref(&hw_device_ctx);
        avformat_close_input(&fmt_ctx);
        out.kind = 5;
        return out;
    }
    AVBufferRef* frames_ref = av_hwframe_ctx_alloc(hw_device_ctx);
    if (frames_ref == nullptr) {
        av_buffer_unref(&hw_device_ctx);
        avformat_close_input(&fmt_ctx);
        out.kind = 5;
        return out;
    }
    auto* frames_ctx =
        reinterpret_cast<AVHWFramesContext*>(frames_ref->data);
    frames_ctx->format = AV_PIX_FMT_VAAPI;
    frames_ctx->sw_format = *sw_format;
    frames_ctx->width = static_cast<int>(out.width);
    frames_ctx->height = static_cast<int>(out.height);
    frames_ctx->initial_pool_size = 4;
    const int init_ret = av_hwframe_ctx_init(frames_ref);
    av_buffer_unref(&frames_ref);
    av_buffer_unref(&hw_device_ctx);
    avformat_close_input(&fmt_ctx);
    out.kind = init_ret != 0 ? 5 : 0;
    return out;
}

// ── HW 面 export（hw_export の C++23 移植） ────────────────────
// 対応: Linux VAAPI/DRM（av_hwframe_map→DRM PRIME dma-buf）、
// Windows D3D11VA（IDXGIResource::GetSharedHandle、slice 0のみ）、
// macOS VideoToolbox（CVPixelBuffer→IOSurface）。
// 非対応backend（CUDA/QSV/D3D12VA等）・export失敗時は kind=0 を返し、
// 呼び出し側が av_hwframe_transfer_data のCPU転送へフォールバックする。
// 実機でのゼロコピー成功は未検証（ephekta import自体が実機未検証）。

struct HwExport {
    // 0=なし 1=dma-buf 2=Win32 shared 3=IOSurface。
    std::int32_t kind = 0;
    std::int32_t sw_format = static_cast<std::int32_t>(AV_PIX_FMT_NONE);
    std::int32_t colorspace = 0;
    std::int32_t color_range = 0;
    std::uint32_t width = 0;
    std::uint32_t height = 0;
    std::uint64_t modifier = 0;
    std::vector<std::int32_t> fds;
    std::vector<PlaneDesc> planes;
    std::uintptr_t native_handle = 0;
    // HW面をimport完了まで生かす AVFrame 参照（clone＋map 先）。
    std::unique_ptr<FrameCore> keepalive;
    std::unique_ptr<FrameCore> mapped;

    HwExport() = default;
    HwExport(const HwExport&) = delete;
    HwExport& operator=(const HwExport&) = delete;
    ~HwExport() {
#if defined(__linux__)
        for (const std::int32_t fd : fds) {
            if (fd >= 0) {
                ::close(fd);
            }
        }
#endif
    }
};

namespace {

std::optional<std::int32_t> sw_format_of(const AVFrame* frame) {
    if (frame->hw_frames_ctx == nullptr ||
        frame->hw_frames_ctx->data == nullptr) {
        return std::nullopt;
    }
    const auto* ctx =
        reinterpret_cast<const AVHWFramesContext*>(frame->hw_frames_ctx->data);
    return static_cast<std::int32_t>(ctx->sw_format);
}

std::unique_ptr<FrameCore> clone_frame(const AVFrame* frame) {
    auto cloned = std::make_unique<FrameCore>();
    if (cloned->frame != nullptr) {
        av_frame_free(&cloned->frame);
    }
    cloned->frame = av_frame_clone(frame);
    if (cloned->frame == nullptr) {
        return nullptr;
    }
    return cloned;
}

#if defined(__linux__)
bool export_drm_prime(AVFrame* frame, HwExport& exp) {
    const std::optional<std::int32_t> sw_format = sw_format_of(frame);
    if (!sw_format.has_value() ||
        (*sw_format != AV_PIX_FMT_NV12 && *sw_format != AV_PIX_FMT_P010LE)) {
        return false;
    }
    auto mapped = std::make_unique<FrameCore>();
    if (mapped->frame == nullptr) {
        return false;
    }
    mapped->frame->format = AV_PIX_FMT_DRM_PRIME;
    if (av_hwframe_map(mapped->frame, frame, AV_HWFRAME_MAP_READ) < 0) {
        return false;
    }
    std::unique_ptr<FrameCore> keepalive = clone_frame(frame);
    if (keepalive == nullptr) {
        return false;
    }
    const auto* desc =
        reinterpret_cast<const AVDRMFrameDescriptor*>(mapped->frame->data[0]);
    if (desc->nb_objects <= 0 || desc->nb_objects > AV_DRM_MAX_PLANES ||
        desc->nb_layers <= 0 || desc->nb_layers > AV_DRM_MAX_PLANES) {
        return false;
    }
    const std::uint64_t modifier = desc->objects[0].format_modifier;
    std::vector<std::int32_t> fds;
    for (int i = 0; i < desc->nb_objects; ++i) {
        const AVDRMObjectDescriptor& object = desc->objects[i];
        if (object.fd < 0 || object.format_modifier != modifier) {
            for (const std::int32_t fd : fds) {
                ::close(fd);
            }
            return false;
        }
        // ngpuはimport時にdupするが、descriptor側fdの寿命はmapped
        // フレーム依存のため、こちらでもdupして所有する。
        const int dup_fd = ::dup(object.fd);
        if (dup_fd < 0) {
            for (const std::int32_t fd : fds) {
                ::close(fd);
            }
            return false;
        }
        fds.push_back(dup_fd);
    }
    std::vector<PlaneDesc> planes;
    for (int l = 0; l < desc->nb_layers; ++l) {
        const AVDRMLayerDescriptor& layer = desc->layers[l];
        if (layer.nb_planes <= 0 || layer.nb_planes > AV_DRM_MAX_PLANES) {
            for (const std::int32_t fd : fds) {
                ::close(fd);
            }
            return false;
        }
        for (int p = 0; p < layer.nb_planes; ++p) {
            const AVDRMPlaneDescriptor& plane = layer.planes[p];
            if (plane.object_index < 0 || plane.object_index >= desc->nb_objects ||
                plane.offset < 0 || plane.pitch <= 0) {
                for (const std::int32_t fd : fds) {
                    ::close(fd);
                }
                return false;
            }
            planes.push_back(PlaneDesc{static_cast<std::size_t>(plane.object_index),
                                       static_cast<std::uint64_t>(plane.offset),
                                       static_cast<std::uint64_t>(plane.pitch)});
        }
    }
    exp.kind = 1;
    exp.sw_format = *sw_format;
    exp.modifier = modifier;
    exp.fds = std::move(fds);
    exp.planes = std::move(planes);
    exp.keepalive = std::move(keepalive);
    exp.mapped = std::move(mapped);
    return true;
}
#endif // __linux__

#if defined(_WIN32)
bool export_d3d11(AVFrame* frame, HwExport& exp) {
    // data[0]=ID3D11Texture2D*, data[1]=array slice index。
    // shared handleはテクスチャ全体を指すためslice 0のみ対応。
    void* texture = frame->data[0];
    const auto slice = reinterpret_cast<std::uintptr_t>(frame->data[1]);
    if (texture == nullptr || slice != 0) {
        return false;
    }
    const std::optional<std::int32_t> sw_format = sw_format_of(frame);
    if (!sw_format.has_value() ||
        (*sw_format != AV_PIX_FMT_NV12 && *sw_format != AV_PIX_FMT_P010LE)) {
        return false;
    }
    struct Guid {
        std::uint32_t data1;
        std::uint16_t data2;
        std::uint16_t data3;
        std::uint8_t data4[8];
    };
    // IID_IDXGIResource
    constexpr Guid kIidIdxgiResource{0x035f3ab4, 0x482e, 0x4e50,
                                     {0xb4, 0x1f, 0x8a, 0x7f, 0x8b, 0xd8, 0x96, 0x0b}};
    using QueryInterfaceFn = long (*)(void*, const Guid*, void**);
    using ReleaseFn = unsigned long (*)(void*);
    using GetSharedHandleFn = long (*)(void*, void**);

    auto** vtable = *reinterpret_cast<void***>(texture);
    const auto query_interface =
        reinterpret_cast<QueryInterfaceFn>(vtable[0]);
    void* resource = nullptr;
    if (query_interface(texture, &kIidIdxgiResource, &resource) < 0 ||
        resource == nullptr) {
        return false;
    }
    auto** res_vtable = *reinterpret_cast<void***>(resource);
    // IDXGIResource::GetSharedHandle はvtable index 8
    // (IUnknown 0-2, IDXGIObject 3-6, IDXGIDeviceSubObject 7)。
    const auto get_shared_handle =
        reinterpret_cast<GetSharedHandleFn>(res_vtable[8]);
    const auto release = reinterpret_cast<ReleaseFn>(res_vtable[2]);
    void* handle = nullptr;
    const long hr = get_shared_handle(resource, &handle);
    release(resource);
    if (hr < 0 || handle == nullptr) {
        return false;
    }
    std::unique_ptr<FrameCore> keepalive = clone_frame(frame);
    if (keepalive == nullptr) {
        return false;
    }
    exp.kind = 2;
    exp.sw_format = *sw_format;
    exp.native_handle = reinterpret_cast<std::uintptr_t>(handle);
    exp.keepalive = std::move(keepalive);
    return true;
}
#endif // _WIN32

#if defined(__APPLE__)
extern "C" {
void* CVPixelBufferGetIOSurface(void* pixel_buffer);
std::uint32_t CVPixelBufferGetPixelFormatType(void* pixel_buffer);
}

bool export_videotoolbox(AVFrame* frame, HwExport& exp) {
    // data[3]=CVPixelBufferRef。
    void* pixel_buffer = frame->data[3];
    if (pixel_buffer == nullptr) {
        return false;
    }
    std::int32_t sw_format = AV_PIX_FMT_NONE;
    switch (CVPixelBufferGetPixelFormatType(pixel_buffer)) {
    case 0x34323076: // '420v' NV12 video range
    case 0x34323066: // '420f' NV12 full range
        sw_format = AV_PIX_FMT_NV12;
        break;
    case 0x78343230: // 'x420' P010
        sw_format = AV_PIX_FMT_P010LE;
        break;
    default:
        return false;
    }
    void* surface = CVPixelBufferGetIOSurface(pixel_buffer);
    if (surface == nullptr) {
        return false;
    }
    std::unique_ptr<FrameCore> keepalive = clone_frame(frame);
    if (keepalive == nullptr) {
        return false;
    }
    exp.kind = 3;
    exp.sw_format = sw_format;
    exp.native_handle = reinterpret_cast<std::uintptr_t>(surface);
    exp.keepalive = std::move(keepalive);
    return true;
}
#endif // __APPLE__

} // namespace

std::unique_ptr<HwExport> export_hw_surface(const FrameCore& frame_core) {
    auto exp = std::make_unique<HwExport>();
    AVFrame* frame = frame_core.frame;
    if (frame == nullptr) {
        return exp;
    }
    const auto width = static_cast<std::uint32_t>(std::max(frame->width, 0));
    const auto height = static_cast<std::uint32_t>(std::max(frame->height, 0));
    if (width == 0 || height == 0 || width % 2 != 0 || height % 2 != 0) {
        return exp;
    }
    exp->width = width;
    exp->height = height;
    exp->colorspace = static_cast<std::int32_t>(frame->colorspace);
    exp->color_range = static_cast<std::int32_t>(frame->color_range);
#if defined(__linux__)
    export_drm_prime(frame, *exp);
#elif defined(_WIN32)
    export_d3d11(frame, *exp);
#elif defined(__APPLE__)
    export_videotoolbox(frame, *exp);
#endif
    return exp;
}

std::int32_t hw_export_kind(const HwExport& exp) { return exp.kind; }
std::int32_t hw_export_sw_format(const HwExport& exp) { return exp.sw_format; }
std::int32_t hw_export_colorspace(const HwExport& exp) { return exp.colorspace; }
std::int32_t hw_export_color_range(const HwExport& exp) { return exp.color_range; }
std::uint32_t hw_export_width(const HwExport& exp) { return exp.width; }
std::uint32_t hw_export_height(const HwExport& exp) { return exp.height; }
std::uint64_t hw_export_modifier(const HwExport& exp) { return exp.modifier; }

rust::Vec<std::int32_t> hw_export_take_fds(HwExport& exp) {
    rust::Vec<std::int32_t> fds;
    fds.reserve(exp.fds.size());
    for (const std::int32_t fd : exp.fds) {
        fds.push_back(fd);
    }
    exp.fds.clear();
    return fds;
}

rust::Vec<PlaneDesc> hw_export_planes(const HwExport& exp) {
    rust::Vec<PlaneDesc> planes;
    planes.reserve(exp.planes.size());
    for (const PlaneDesc& plane : exp.planes) {
        planes.push_back(plane);
    }
    return planes;
}

std::uintptr_t hw_export_native_handle(const HwExport& exp) {
    return exp.native_handle;
}

} // namespace zexium::ffmpeg
