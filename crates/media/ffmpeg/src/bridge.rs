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

    #[cfg(target_os = "linux")]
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

        fn av_pix_fmt_nv12() -> i32;
        fn av_pix_fmt_p010le() -> i32;

        fn av_color_meta(colorspace: i32, color_range: i32) -> ColorMeta;

        // ── デコーダ本体（open/worker/hw_device） ──────────────
        type DecoderCore;

        /// 失敗時も非 null で返り、`decoder_error` に理由を持つ。
        fn open_decoder(path: &str, config: &OpenConfig) -> UniquePtr<DecoderCore>;
        fn decoder_error(core: &DecoderCore) -> String;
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
        fn hw_export_kind(surface: &HwExport) -> i32;
        fn hw_export_sw_format(surface: &HwExport) -> i32;
        fn hw_export_colorspace(surface: &HwExport) -> i32;
        fn hw_export_color_range(surface: &HwExport) -> i32;
        fn hw_export_width(surface: &HwExport) -> u32;
        fn hw_export_height(surface: &HwExport) -> u32;
        #[cfg(target_os = "linux")]
        fn hw_export_modifier(surface: &HwExport) -> u64;
        /// dup 済み fd 群。所有権は呼び出し側へ移る（1 回のみ呼ぶこと）。
        #[cfg(target_os = "linux")]
        fn hw_export_take_fds(surface: Pin<&mut HwExport>) -> Vec<i32>;
        #[cfg(target_os = "linux")]
        fn hw_export_planes(surface: &HwExport) -> Vec<PlaneDesc>;
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        fn hw_export_native_handle(surface: &HwExport) -> usize;
    }
}

// SAFETY: DecoderCore の FFmpeg コンテキストはスレッド親和性を持たない。
// 所有者は `Mutex` 内の `UniquePtr` のみであり、全アクセスはロックで直列化される。
unsafe impl Send for ffi::DecoderCore {}

// SAFETY: HwExport は AVFrame 参照と fd の単独所有者であり、スレッド親和性を持たない。
// `UniquePtr` ごと移動するため、複数スレッドからの同時アクセスは発生しない。
unsafe impl Send for ffi::HwExport {}

#[cfg(test)]
mod tests {
    use super::ffi;
    use crate::{EncoderBackend, EncoderCodec, EncoderConfig, ProbeFailure, VideoEncoder, probe};
    use std::path::{Path, PathBuf};

    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 48;
    const FRAME_COUNT: usize = 10;

    struct TempVideo(PathBuf);

    impl TempVideo {
        fn new(name: &str) -> Self {
            let file = format!("zexium-ffi-{}-{name}.mp4", std::process::id());
            Self(std::env::temp_dir().join(file))
        }
    }

    impl Drop for TempVideo {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn software_config() -> ffi::OpenConfig {
        ffi::OpenConfig {
            priority_global: Vec::new(),
            priority_per_codec: Vec::new(),
            force_sw_kinds: vec!["h264".to_owned()],
            excluded_device_types: Vec::new(),
            vaapi_render_node: String::new(),
            thread_cap: 1,
            extra_hw_frames: 0,
        }
    }

    fn encode_gray(path: &Path) -> Result<(), String> {
        let config = EncoderConfig {
            width: WIDTH,
            height: HEIGHT,
            fps: 30,
            average_bitrate: 500_000,
            max_bitrate: 1_000_000,
            codec: EncoderCodec::H264,
            backend: EncoderBackend::Software,
        };
        let mut encoder = VideoEncoder::open(path, config)?;
        let frame = [128, 128, 128, 255].repeat((WIDTH * HEIGHT) as usize);
        for _ in 0..FRAME_COUNT {
            encoder.encode_rgba8(&frame)?;
        }
        encoder.finish()
    }

    /// 次の復号フレームを `frame` へ受け取る。終端で `false`。
    fn receive(
        decoder: &mut cxx::UniquePtr<ffi::DecoderCore>,
        frame: &mut cxx::UniquePtr<ffi::FrameCore>,
    ) -> bool {
        loop {
            let result = ffi::decoder_receive_frame(decoder.pin_mut(), frame.pin_mut());
            if result == ffi::averror_eof() {
                return false;
            }
            if result != ffi::averror_eagain() {
                assert_eq!(result, 0);
                return true;
            }
            let mut packet = ffi::decoder_read_packet(decoder.pin_mut());
            let sent = match ffi::packet_kind(&packet) {
                0 => ffi::decoder_send_packet(decoder.pin_mut(), packet.pin_mut()),
                1 => ffi::decoder_send_eof(decoder.pin_mut()),
                _ => 0,
            };
            assert_eq!(sent, 0);
        }
    }

    #[test]
    fn encoded_frames_survive_decode_roundtrip() {
        let video = TempVideo::new("roundtrip");
        encode_gray(&video.0).expect("encode");

        let mut decoder = ffi::open_decoder(&video.0.to_string_lossy(), &software_config());
        assert_eq!(ffi::decoder_error(&decoder), "");
        assert_eq!(ffi::decoder_width(&decoder), WIDTH);
        assert_eq!(ffi::decoder_height(&decoder), HEIGHT);
        assert!(!ffi::decoder_has_hw_device(&decoder));
        let index = ffi::decoder_take_index(decoder.pin_mut());
        assert_eq!(index.entries.len(), FRAME_COUNT);
        assert!(index.entries[0].is_key);

        let mut frame = ffi::new_frame();
        let mut decoded = 0;
        while receive(&mut decoder, &mut frame) {
            let planes = ffi::extract_frame(&frame, false);
            assert_eq!((planes.width, planes.height), (WIDTH, HEIGHT));
            let luma = planes.bytes[planes.plane_offsets[0]];
            assert!((120..=132).contains(&luma), "luma={luma}");
            decoded += 1;
        }
        assert_eq!(decoded, FRAME_COUNT);
    }

    #[test]
    fn missing_file_reports_error_without_null() {
        let missing = "/nonexistent/zexium.mp4";
        let decoder = ffi::open_decoder(missing, &software_config());
        assert!(!decoder.is_null());
        assert!(!ffi::decoder_error(&decoder).is_empty());
        assert_eq!(
            probe(Path::new(missing)).err(),
            Some(ProbeFailure::ContainerOpenFailed)
        );
    }

    #[test]
    fn software_frame_has_no_hw_export() {
        let export = ffi::export_hw_surface(&ffi::new_frame());
        assert_eq!(ffi::hw_export_kind(&export), 0);
    }
}
