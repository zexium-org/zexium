#pragma once

#include <cstdint>
#include <memory>
#include <string>
#include <vector>

#include "rust/cxx.h"

struct AVBufferRef;
struct AVCodecContext;
struct AVFormatContext;
struct AVFrame;
struct AVPacket;
struct SwsContext;

namespace zexium::ffmpeg {

struct IndexEntry;
struct IndexData;
struct ColorMeta;
struct OpenConfig;
struct PlaneDesc;
struct FrameExtract;
struct EncoderOpenConfig;
struct ProbeResult;

struct HwPixFmtBox;

// 所有型。cxx の UniquePtr は完全型を要求するため、レイアウトのみここで定義する。
// FFmpeg 型は前方宣言に留め、解放処理は ffmpeg_core.cc に置く。
// 生ポインタは全て単独所有であり、コピー禁止とデストラクタにより解放は 1 回となる。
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
    std::unique_ptr<IndexData> index;

    DecoderCore();
    DecoderCore(const DecoderCore&) = delete;
    DecoderCore& operator=(const DecoderCore&) = delete;
    ~DecoderCore();
};

struct PacketCore {
    // kind: 0=映像パケット 1=EOF 2=他ストリーム（破棄済み）。
    std::int32_t kind = 1;
    AVPacket* packet = nullptr;

    PacketCore() = default;
    PacketCore(const PacketCore&) = delete;
    PacketCore& operator=(const PacketCore&) = delete;
    ~PacketCore();
};

struct FrameCore {
    AVFrame* frame;

    FrameCore();
    FrameCore(const FrameCore&) = delete;
    FrameCore& operator=(const FrameCore&) = delete;
    ~FrameCore();
};

struct EncoderCore {
    AVFormatContext* fmt_ctx = nullptr;
    AVCodecContext* enc_ctx = nullptr;
    SwsContext* sws_ctx = nullptr;
    AVFrame* frame = nullptr;
    AVPacket* packet = nullptr;
    std::int32_t stream_index = 0;
    std::int32_t fps = 30;
    std::int64_t next_pts = 0;
    std::uint32_t width = 0;
    std::uint32_t height = 0;
    bool output_opened = false;
    std::string error;

    EncoderCore() = default;
    EncoderCore(const EncoderCore&) = delete;
    EncoderCore& operator=(const EncoderCore&) = delete;
    ~EncoderCore();

    // 空文字列なら成功。
    std::string drain_packets();
    std::string send_frame_and_drain(AVFrame* send_frame);
};

struct HwExport {
    // 0=なし 1=dma-buf 2=Win32 shared 3=IOSurface。
    std::int32_t kind = 0;
    // AV_PIX_FMT_NONE。
    std::int32_t sw_format = -1;
    std::int32_t colorspace = 0;
    std::int32_t color_range = 0;
    std::uint32_t width = 0;
    std::uint32_t height = 0;
    std::uint64_t modifier = 0;
    std::vector<std::int32_t> fds;
#if defined(__linux__)
    std::vector<PlaneDesc> planes;
#endif
    std::uintptr_t native_handle = 0;
    // HW面をimport完了まで生かす AVFrame 参照（clone＋map 先）。
    std::unique_ptr<FrameCore> keepalive;
    std::unique_ptr<FrameCore> mapped;

    HwExport();
    HwExport(const HwExport&) = delete;
    HwExport& operator=(const HwExport&) = delete;
    ~HwExport();
};

std::int32_t averror_eagain();
std::int32_t averror_eof();
bool ignore_send_packet_result(std::int32_t result);

std::int32_t av_pix_fmt_nv12();
std::int32_t av_pix_fmt_p010le();

ColorMeta av_color_meta(std::int32_t colorspace, std::int32_t color_range);

// ── デコーダ本体（open/worker/hw_device） ──────────────────────
// 失敗時も非 null で返り、decoder_error に理由を持つ。
std::unique_ptr<DecoderCore> open_decoder(rust::Str path,
                                          const OpenConfig& config);
rust::String decoder_error(const DecoderCore& core);
double decoder_fps(const DecoderCore& core);
std::uint32_t decoder_width(const DecoderCore& core);
std::uint32_t decoder_height(const DecoderCore& core);
bool decoder_has_hw_device(const DecoderCore& core);
std::int32_t decoder_hw_pix_fmt(const DecoderCore& core);
std::int32_t decoder_hw_device_type(const DecoderCore& core);
IndexData decoder_take_index(DecoderCore& core);
void decoder_set_hw_poisoned(DecoderCore& core, bool poisoned);
void decoder_seek_to_keyframe(DecoderCore& core, std::int64_t seek_pts);
std::int32_t decoder_send_packet(DecoderCore& core, PacketCore& packet);
std::int32_t decoder_send_eof(DecoderCore& core);
std::int32_t decoder_receive_frame(DecoderCore& core, FrameCore& frame);
// kind: 0=映像パケット 1=EOF 2=他ストリーム（破棄済み）。
std::unique_ptr<PacketCore> decoder_read_packet(DecoderCore& core);
std::int32_t packet_kind(const PacketCore& packet);

std::unique_ptr<FrameCore> new_frame();
std::int64_t frame_pts(const FrameCore& frame);
std::int32_t frame_format(const FrameCore& frame);
// HW面は呼び出し側のexport失敗後に is_hw=true で渡され、
// CPU転送してから平面を抽出する。
FrameExtract extract_frame(const FrameCore& frame, bool is_hw);

// ── エンコーダ（encoder） ─────────────────────────────────────
// 失敗時も非 null で返り、encoder_error に理由を持つ。
std::unique_ptr<EncoderCore> open_encoder(rust::Str path,
                                          rust::Str encoder_name,
                                          const EncoderOpenConfig& config);
rust::String encoder_error(const EncoderCore& core);
// 空文字列なら成功、そうでなければエラー文。
rust::String encoder_encode_rgba8(EncoderCore& core,
                                  rust::Slice<const std::uint8_t> rgba);
// flush＋trailer。空文字列なら成功。
rust::String encoder_finish(EncoderCore& core);

// ── probe（旧 neo-media-support） ─────────────────────────────
ProbeResult probe_media(rust::Str path);

// ── HW 面 export（hw_export） ─────────────────────────────────
// 非対応 backend・失敗時は kind=0 の空 export を返す。
std::unique_ptr<HwExport> export_hw_surface(const FrameCore& frame_core);
// 0=なし 1=dma-buf 2=Win32 shared 3=IOSurface。
std::int32_t hw_export_kind(const HwExport& exp);
std::int32_t hw_export_sw_format(const HwExport& exp);
std::int32_t hw_export_colorspace(const HwExport& exp);
std::int32_t hw_export_color_range(const HwExport& exp);
std::uint32_t hw_export_width(const HwExport& exp);
std::uint32_t hw_export_height(const HwExport& exp);
#if defined(__linux__)
std::uint64_t hw_export_modifier(const HwExport& exp);
// dup 済み fd 群。所有権は呼び出し側へ移る（1 回のみ呼ぶこと）。
rust::Vec<std::int32_t> hw_export_take_fds(HwExport& exp);
rust::Vec<PlaneDesc> hw_export_planes(const HwExport& exp);
#endif
std::uintptr_t hw_export_native_handle(const HwExport& exp);

} // namespace zexium::ffmpeg
