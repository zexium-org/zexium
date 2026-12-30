//! cxx 境界。FFmpeg の呼び出しは全て C++ 側（`cpp/`）にある。C++ の例外は `Result` になる。

#[cxx::bridge(namespace = "zexium::ffmpeg")]
pub(crate) mod ffi {
    /// 現在フレームの寸法と色。
    struct FrameInfo {
        width: u32,
        height: u32,
        /// `true` は P010、`false` は NV12。
        ten_bit: bool,
        /// 0=BT601 1=BT709 2=BT2020。
        color_matrix: u32,
        full_range: bool,
        /// HW 面を共有ハンドルで受け渡せる。
        shareable: bool,
    }

    #[cfg(target_os = "linux")]
    struct PlaneDesc {
        fd_index: usize,
        offset: u64,
        row_pitch: u64,
    }

    #[cfg(target_os = "linux")]
    struct DmaBuf {
        fds: Vec<i32>,
        modifier: u64,
        planes: Vec<PlaneDesc>,
    }

    /// `handle` は共有 NT ハンドル、寸法は面全体のもの。
    #[cfg(target_os = "windows")]
    struct SharedSurface {
        handle: usize,
        width: u32,
        height: u32,
    }

    struct EncoderSettings {
        width: u32,
        height: u32,
        fps: u32,
        average_bitrate: u32,
        max_bitrate: u32,
        hevc: bool,
        hardware: bool,
        software: bool,
    }

    unsafe extern "C++" {
        include!("cpp/decoder.h");
        include!("cpp/encoder.h");

        type VideoDecoder;
        fn open_decoder(path: &str) -> Result<UniquePtr<VideoDecoder>>;
        fn width(self: &VideoDecoder) -> u32;
        fn height(self: &VideoDecoder) -> u32;
        fn fps(self: &VideoDecoder) -> f64;
        fn frame_count(self: &VideoDecoder) -> i64;
        fn keyframes(self: &VideoDecoder) -> Vec<i64>;
        fn decode(self: Pin<&mut VideoDecoder>, index: i64) -> Result<FrameInfo>;
        fn copy_pixels(self: Pin<&mut VideoDecoder>, out: &mut [u8]) -> Result<()>;
        #[cfg(target_os = "linux")]
        fn dma_buf(self: &VideoDecoder) -> Result<DmaBuf>;
        #[cfg(target_os = "macos")]
        fn io_surface(self: &VideoDecoder) -> Result<usize>;
        #[cfg(target_os = "windows")]
        fn shared_surface(self: Pin<&mut VideoDecoder>) -> Result<SharedSurface>;

        type VideoEncoder;
        fn open_encoder(path: &str, settings: &EncoderSettings) -> Result<UniquePtr<VideoEncoder>>;
        fn name(self: &VideoEncoder) -> String;
        fn is_hardware(self: &VideoEncoder) -> bool;
        fn encode(self: Pin<&mut VideoEncoder>, rgba: &[u8]) -> Result<()>;
        fn finish(self: Pin<&mut VideoEncoder>) -> Result<()>;
    }
}
