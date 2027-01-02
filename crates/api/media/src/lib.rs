//! media境界。復号と GPU 転送を分ける。
//!
//! - [`VideoDecoder`][]: ブランド無し。別スレッドで復号し、
//!   [`DecodedFrame`]（CPU 平面画素または外部ハンドル）を返す。
//! - [`FrameUploader`][]: ブランド `'d` の内側。復号済みフレームを
//!   ngpu の RGBA テクスチャへ転送する。
//!
//! 復号が固まっても転送側（表示スレッド）は固まらない。逆に、
//! HW 面のように次の復号で再利用される資源は [`DecodedFrame::gated`]
//! の解放通知で、転送完了まで次の復号を止める。

pub use ngpu::api::device::{Device, Queue, Runtime};
pub use ngpu::api::resource::ExternalHandle;
pub use ngpu::api::video::VideoFormat;
/// kind消去済みテクスチャ。ブランド`'d`は消去しない。
pub type Texture<'d> = ngpu::api::resource::Texture<'d, ngpu::api::resource::AnyTextureKind>;

pub const DEFAULT_DECODE_CACHE_BYTES: i64 = 512 * 1024 * 1024;

pub const VIDEO_TEXTURE_POOL_CAPACITY: usize = 32;

/// フレーム/メタ取得の唯一の待機上限。呼び出し階層のどの層でも
/// この1定数のみを参照する。値の重複定義は禁止。
pub const DECODE_WATCHDOG_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(5_000);

/// 復号済みフレームの実体。ブランド資源を含まないため、復号
/// スレッドから転送側へそのまま渡せる。
pub enum DecodedPayload {
    /// CPU 上の平面画素（NV12 / P010）。`pixels` は輝度平面の後に
    /// 色差平面が続く詰めた配置。
    Planar {
        format: VideoFormat,
        width: u32,
        height: u32,
        /// 色行列ID: 0=BT601, 1=BT709, 2=BT2020。
        color_matrix: u32,
        full_range: bool,
        pixels: Vec<u8>,
    },
    /// HW デコード面の外部ハンドル。面全体は `surface`、出力は
    /// 左上の `size`。ハンドル自体は所有を表すが、面の再利用は
    /// デコーダ側が握るため、通常は [`DecodedFrame::gated`] で返す。
    Imported {
        format: VideoFormat,
        surface: [u32; 2],
        size: [u32; 2],
        /// 色行列ID: 0=BT601, 1=BT709, 2=BT2020。
        color_matrix: u32,
        full_range: bool,
        handle: ExternalHandle,
    },
}

/// 復号済みフレーム。破棄が解放通知になる。
pub struct DecodedFrame {
    pub payload: DecodedPayload,
    /// 破棄時に受信側へ通知する。転送が終わるまでフレームを
    /// 保持すれば、デコーダは面を再利用しない。
    _release: Option<std::sync::mpsc::Sender<()>>,
}

impl DecodedFrame {
    #[must_use]
    pub const fn new(payload: DecodedPayload) -> Self {
        Self {
            payload,
            _release: None,
        }
    }

    /// 解放通知付きフレームと、その受信側。受信側はフレームの
    /// 破棄（転送完了または破棄）で通知を受け、次の復号へ進める。
    #[must_use]
    pub fn gated(payload: DecodedPayload) -> (Self, std::sync::mpsc::Receiver<()>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (
            Self {
                payload,
                _release: Some(tx),
            },
            rx,
        )
    }
}

/// ブランド無しの動画デコーダ。別スレッドへ渡して復号だけを行う。
pub trait VideoDecoder: Send {
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    fn fps(&self) -> f64;
    fn total_frames(&self) -> i64;
    /// 単独で復号できるフレームの番号。昇順。
    fn keyframes(&self) -> Vec<i64>;
    /// 前回返したフレームの解放を待つ。[`Self::decode`] の前に
    /// 呼ぶ。待機は復号時間に数えないため、watchdog の対象外。
    fn wait_released(&mut self) {}
    /// `index` 番目のフレームを復号する。GPU 転送は行わない。
    /// `allow_zero_copy` が偽なら外部ハンドルで返してはならない
    /// （転送側で import に失敗した後の切り替え）。
    ///
    /// # Errors
    ///
    /// デコードに失敗した場合。
    fn decode(&mut self, index: i64, allow_zero_copy: bool) -> Result<DecodedFrame, String>;
}

/// 転送の失敗。import 失敗だけは、ゼロコピーを切って同じコマを
/// 復号し直せば回復できるため区別する。
#[derive(Debug)]
pub enum UploadError {
    ImportFailed(String),
    Failed(String),
}

impl std::fmt::Display for UploadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ImportFailed(msg) | Self::Failed(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for UploadError {}

/// ブランド `'d` の内側で復号済みフレームを RGBA テクスチャへ
/// 転送する。復号は行わない。
pub trait FrameUploader<'d>: Send {
    /// # Errors
    ///
    /// GPU への転送に失敗した場合。外部ハンドルの import 失敗は
    /// [`UploadError::ImportFailed`]。
    fn upload(
        &mut self,
        frame: &DecodedFrame,
        device: &Device<'d>,
        queue: &Queue<'d>,
    ) -> Result<Texture<'d>, UploadError>;
}

/// 動画1本分の復号側と転送側。開く操作にデバイスは要らない。
pub struct VideoParts<'d> {
    pub decoder: Box<dyn VideoDecoder>,
    pub uploader: Box<dyn FrameUploader<'d> + 'd>,
}

pub trait ImageSource<'d>: Send {
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    /// # Errors
    /// GPU のテクスチャを作れない場合。
    fn texture(&self, device: &Device<'d>, queue: &Queue<'d>) -> Result<Texture<'d>, String>;
}

pub struct AudioBuffer {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl AudioBuffer {
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.samples.len() / self.channels.max(1) as usize
    }

    #[must_use]
    pub fn range(&self, start_sample: usize, sample_count: usize) -> &[f32] {
        let channels = self.channels.max(1) as usize;
        let start = start_sample
            .saturating_mul(channels)
            .min(self.samples.len());
        let end = (start_sample + sample_count)
            .saturating_mul(channels)
            .min(self.samples.len());
        self.samples.get(start..end).unwrap_or_default()
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MediaKind {
    Video = 0,
    Image = 1,
    Audio = 2,
}

#[repr(C)]
pub struct MediaMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: MediaKind,
    pub extensions_ptr: *const &'static str,
    pub extensions_len: usize,
}
unsafe impl Send for MediaMeta {}
unsafe impl Sync for MediaMeta {}

/// 復号側はブランド無し、転送側だけがブランド `'d` を持つ。
/// 開く操作自体にデバイスは要らず、`_brand` は転送側のブランドを
/// 固定するためだけのトークン。
pub type OpenVideoFn = for<'d> fn(
    path: &std::path::Path,
    _brand: std::marker::PhantomData<&'d ()>,
) -> Result<VideoParts<'d>, String>;
pub type OpenImageFn = for<'d> fn(
    path: &std::path::Path,
    device: &Device<'d>,
) -> Result<Box<dyn ImageSource<'d> + 'd>, String>;
pub type DecodeAudioFn = fn(path: &std::path::Path) -> Result<AudioBuffer, String>;

pub struct MediaVTable {
    pub meta: fn() -> &'static MediaMeta,
    pub open_video: Option<OpenVideoFn>,
    pub open_image: Option<OpenImageFn>,
    pub decode_audio: Option<DecodeAudioFn>,
}

pub const ENTRY_SYMBOL: &[u8] = b"zexium_media_entry\0";
pub type EntryFn = unsafe extern "C" fn() -> *const MediaVTable;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VideoCodec {
    H264 = 0,
    H265 = 1,
}

#[derive(Clone, Copy, Debug)]
pub struct EncodeParameters {
    pub width: u32,
    pub height: u32,
    pub framerate: f64,
    pub average_bitrate: u32,
    pub max_bitrate: u32,
    pub keyframe_interval: u32,
}

pub struct EncodedChunk {
    pub data: Vec<u8>,
    pub pts: i64,
    pub keyframe: bool,
}

pub trait VideoEncoder<'d>: Send {
    /// # Errors
    ///
    /// エンコードに失敗した場合。
    fn encode_rgba(
        &mut self,
        rgba: &Texture<'d>,
        device: &Device<'d>,
        queue: &Queue<'d>,
        pts: i64,
        force_keyframe: bool,
    ) -> Result<Vec<EncodedChunk>, String>;
    /// # Errors
    ///
    /// エンコーダの終端処理に失敗した場合。
    fn flush(&mut self) -> Result<Vec<EncodedChunk>, String>;
}

#[repr(C)]
pub struct EncoderMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub codec: VideoCodec,
    pub hardware: bool,
}
unsafe impl Send for EncoderMeta {}
unsafe impl Sync for EncoderMeta {}

pub type CreateEncoderFn = for<'d> fn(
    EncodeParameters,
    device: &Device<'d>,
) -> Result<Box<dyn VideoEncoder<'d> + 'd>, String>;

pub struct EncoderVTable {
    pub meta: fn() -> &'static EncoderMeta,
    pub create: CreateEncoderFn,
}
unsafe impl Send for EncoderVTable {}
unsafe impl Sync for EncoderVTable {}
