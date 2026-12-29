//! cxx 境界（段2）。FFmpeg 直叩きは C++23 側 `cpp/ffmpeg_core.cc` が担い、
//! Rust 側は値型と不透明所有型（`DecoderCore` 等）のみを受け渡す。

#[cxx::bridge(namespace = "zexium::ffmpeg")]
pub(crate) mod ffi {
    struct IndexEntry {
        pts: i64,
        dts: i64,
        is_key: bool,
    }

    struct IndexData {
        entries: Vec<IndexEntry>,
        prev_keyframe: Vec<i64>,
        gop_end: Vec<i64>,
    }

    struct ColorMeta {
        matrix: u32,
        range: u32,
        unknown_colorspace: bool,
        unknown_range: bool,
    }

    /// コーデック種別ごとの HW デバイスタイプ優先順（hw_device の設定写し）。
    struct CodecPriority {
        kind: String,
        order: Vec<String>,
    }

    /// open_decoder へ渡す設定一式。優先順・除外・SW 強制は
    /// Rust 側ストア（hw_device.rs）のスナップショット。
    struct OpenConfig {
        priority_global: Vec<String>,
        priority_per_codec: Vec<CodecPriority>,
        force_sw_kinds: Vec<String>,
        excluded_device_types: Vec<i32>,
        vaapi_render_node: String,
        thread_cap: i32,
        extra_hw_frames: i32,
    }

    struct PlaneDesc {
        fd_index: usize,
        offset: u64,
        row_pitch: u64,
    }

    /// frame_convert 向け平面抽出結果。bytes は平面コピーの連結で、
    /// plane_offsets / plane_lengths / plane_strides が各平面を指す。
    /// kind: 0=なし（寸法0等） 1=P0xx 2=Yuv420p 3=Rgba 4=Bgra
    ///       -1=HW転送失敗 -2=未対応pixel_format。
    struct FrameExtract {
        kind: i32,
        width: u32,
        height: u32,
        bit_depth: u32,
        format: i32,
        colorspace: i32,
        color_range: i32,
        bytes: Vec<u8>,
        plane_offsets: Vec<usize>,
        plane_lengths: Vec<usize>,
        plane_strides: Vec<u32>,
    }

    struct EncoderOpenConfig {
        width: u32,
        height: u32,
        fps: u32,
        average_bitrate: u32,
        max_bitrate: u32,
        hw_encoder: bool,
    }

    /// kind: 0=成功 1=コンテナ 2=映像なし 3=コーデック非対応
    ///       4=デバイス不可 5=HWフレーム非対応。
    struct ProbeResult {
        kind: i32,
        width: u32,
        height: u32,
        codec_name: String,
        sw_format: i32,
    }

    unsafe extern "C++" {
        include!("cpp/ffmpeg_core.h");

        fn averror_eagain() -> i32;
        fn averror_eof() -> i32;
        fn ignore_send_packet_result(result: i32) -> bool;

        fn codec_kind_index(codec_id: i32) -> i32;

        fn av_pix_fmt_nv12() -> i32;
        fn av_pix_fmt_p010le() -> i32;

        fn av_color_meta(colorspace: i32, color_range: i32) -> ColorMeta;

        // ── デコーダ本体（open/worker/hw_device） ──────────────
        type DecoderCore;

        /// 失敗時も非 null で返り、`decoder_error` に理由を持つ。
        fn open_decoder(path: &str, config: &OpenConfig) -> UniquePtr<DecoderCore>;
        fn decoder_error(core: &DecoderCore) -> String;
        fn decoder_stream_index(core: &DecoderCore) -> i32;
        fn decoder_fps(core: &DecoderCore) -> f64;
        fn decoder_width(core: &DecoderCore) -> u32;
        fn decoder_height(core: &DecoderCore) -> u32;
        fn decoder_has_hw_device(core: &DecoderCore) -> bool;
        fn decoder_hw_pix_fmt(core: &DecoderCore) -> i32;
        fn decoder_hw_device_type(core: &DecoderCore) -> i32;
        /// open 時に構築したフレームインデックスを取り出す（1 回のみ）。
        fn decoder_take_index(core: Pin<&mut DecoderCore>) -> IndexData;
        /// hw_poisoned 時は dec/hw を意図的にリークして fmt のみ閉じる。
        fn decoder_set_hw_poisoned(core: Pin<&mut DecoderCore>, poisoned: bool);
        /// キーフレームへシークし flush＋AV1 sequence header 再送まで行う。
        fn decoder_seek_to_keyframe(core: Pin<&mut DecoderCore>, seek_pts: i64);
        fn decoder_send_packet(core: Pin<&mut DecoderCore>, packet: Pin<&mut PacketCore>) -> i32;
        fn decoder_send_eof(core: Pin<&mut DecoderCore>) -> i32;
        fn decoder_receive_frame(core: Pin<&mut DecoderCore>, frame: Pin<&mut FrameCore>) -> i32;
        /// 次パケットを読む。kind: 0=映像パケット 1=EOF 2=他ストリーム（破棄済み）。
        fn decoder_read_packet(core: Pin<&mut DecoderCore>) -> UniquePtr<PacketCore>;

        type PacketCore;
        fn packet_kind(packet: &PacketCore) -> i32;

        type FrameCore;
        fn new_frame() -> UniquePtr<FrameCore>;
        /// pts（無ければ pkt_dts）。
        fn frame_pts(frame: &FrameCore) -> i64;
        fn frame_format(frame: &FrameCore) -> i32;
        /// HW面は呼び出し側のexport失敗後に is_hw=true で渡され、
        /// CPU転送してから平面を抽出する。
        fn extract_frame(frame: &FrameCore, is_hw: bool) -> FrameExtract;

        // ── エンコーダ（encoder） ─────────────────────────────
        type EncoderCore;

        /// 失敗時も非 null で返り、`encoder_error` に理由を持つ。
        fn open_encoder(
            path: &str,
            encoder_name: &str,
            config: &EncoderOpenConfig,
        ) -> UniquePtr<EncoderCore>;
        fn encoder_error(core: &EncoderCore) -> String;
        /// 空文字列なら成功、そうでなければエラー文。
        fn encoder_encode_rgba8(core: Pin<&mut EncoderCore>, rgba: &[u8]) -> String;
        /// flush＋trailer。空文字列なら成功。
        fn encoder_finish(core: Pin<&mut EncoderCore>) -> String;

        // ── probe（旧 neo-media-support） ─────────────────────
        fn probe_media(path: &str) -> ProbeResult;

        // ── HW 面 export（hw_export） ─────────────────────────
        type HwExport;

        /// 非対応 backend・失敗時は kind=0 の空 export を返す。
        fn export_hw_surface(frame: &FrameCore) -> UniquePtr<HwExport>;
        /// 0=なし 1=dma-buf 2=Win32 shared 3=IOSurface。
        fn hw_export_kind(export: &HwExport) -> i32;
        fn hw_export_sw_format(export: &HwExport) -> i32;
        fn hw_export_colorspace(export: &HwExport) -> i32;
        fn hw_export_color_range(export: &HwExport) -> i32;
        fn hw_export_width(export: &HwExport) -> u32;
        fn hw_export_height(export: &HwExport) -> u32;
        fn hw_export_modifier(export: &HwExport) -> u64;
        /// dup 済み fd 群。所有権は呼び出し側へ移る（1 回のみ呼ぶこと）。
        fn hw_export_take_fds(export: Pin<&mut HwExport>) -> Vec<i32>;
        fn hw_export_planes(export: &HwExport) -> Vec<PlaneDesc>;
        fn hw_export_native_handle(export: &HwExport) -> usize;
    }
}
