use super::worker::DecodeWorker;
use super::{MediaKind, detect_kind};

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use zexium_media_api::{AudioBuffer, ImageSource, Texture, VideoSource};

mod open;
mod video;

use open::{decode_audio, open_image, open_video, open_video_excluding};

struct VideoInstance {
    pending_decoder: Option<Box<dyn VideoSource>>,
    worker: Option<DecodeWorker>,
    last_worker_error: Option<String>,
}

impl VideoInstance {
    fn new() -> Self {
        Self {
            pending_decoder: None,
            worker: None,
            last_worker_error: None,
        }
    }
}

struct VideoEntry {
    generation: u64,
    width: u32,
    height: u32,
    fps: f64,
    total_frames: i64,
    pending_decoder: Option<Box<dyn VideoSource>>,
    instances: HashMap<u64, VideoInstance>,
    plugin_id: String,
    failed_plugins: HashSet<String>,
}

struct ImageEntry {
    decoder: Box<dyn ImageSource>,
    texture: Option<Texture>,
}

enum PathEntry {
    Video(VideoEntry),
    Image(ImageEntry),
    Audio(Arc<AudioBuffer>),
    Failed(String),
}

pub struct MediaCache {
    entries: Mutex<HashMap<PathBuf, Arc<Mutex<PathEntry>>>>,
    redraw: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    ready_generation: std::sync::atomic::AtomicU64,
}

impl MediaCache {
    fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            redraw: Mutex::new(None),
            ready_generation: std::sync::atomic::AtomicU64::new(0),
        }
    }

    pub fn ready_generation(&self) -> u64 {
        self.ready_generation
            .load(std::sync::atomic::Ordering::Acquire)
    }

    fn bump_ready_generation(&self) {
        self.ready_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }

    fn redraw_handle(&self) -> Arc<dyn Fn() + Send + Sync> {
        self.redraw
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .unwrap_or_else(|| Arc::new(|| {}))
    }

    pub fn set_redraw_handle(&self, handle: Arc<dyn Fn() + Send + Sync>) {
        *self
            .redraw
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(handle);
    }

    fn frame_ready_notifier(&self) -> Arc<dyn Fn() + Send + Sync> {
        let redraw = self.redraw_handle();
        Arc::new(move || {
            global().bump_ready_generation();
            redraw();
        })
    }

    fn entry(&self, path: &Path) -> Arc<Mutex<PathEntry>> {
        {
            let map = self
                .entries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(existing) = map.get(path) {
                return existing.clone();
            }
        }
        eprintln!(
            "{}",
            t!(
                "[media-cache] 新規load: %{arg0}",
                arg0 = format!("{}", path.display())
            )
        );
        let built = match detect_kind(path) {
            None => {
                let err = t!(
                    "未対応の拡張子（対応デコーダプラグイン未検出）: %{arg0}",
                    arg0 = format!("{}", path.display())
                );
                eprintln!("{}", t!("[media-cache] %{arg0}", arg0 = err));
                PathEntry::Failed(err)
            }
            Some(MediaKind::Video) => match open_video(path) {
                Ok((decoder, plugin_id)) => PathEntry::Video(VideoEntry {
                    width: decoder.width(),
                    height: decoder.height(),
                    fps: decoder.fps(),
                    total_frames: decoder.total_frames(),
                    generation: 0,
                    pending_decoder: Some(decoder),
                    instances: HashMap::new(),
                    plugin_id,
                    failed_plugins: HashSet::new(),
                }),
                Err(err) => {
                    eprintln!(
                        "{}",
                        t!(
                            "[media-cache] load失敗: %{arg0} 理由=%{arg1}",
                            arg0 = format!("{}", path.display()),
                            arg1 = err
                        )
                    );
                    PathEntry::Failed(err)
                }
            },
            Some(MediaKind::Image) => match open_image(path) {
                Ok(decoder) => PathEntry::Image(ImageEntry {
                    decoder,
                    texture: None,
                }),
                Err(err) => {
                    eprintln!(
                        "{}",
                        t!(
                            "[media-cache] load失敗: %{arg0} 理由=%{arg1}",
                            arg0 = format!("{}", path.display()),
                            arg1 = err
                        )
                    );
                    PathEntry::Failed(err)
                }
            },
            Some(MediaKind::Audio) => match decode_audio(path) {
                Ok(buf) => PathEntry::Audio(Arc::new(buf)),
                Err(err) => {
                    eprintln!(
                        "{}",
                        t!(
                            "[media-cache] load失敗: %{arg0} 理由=%{arg1}",
                            arg0 = format!("{}", path.display()),
                            arg1 = err
                        )
                    );
                    PathEntry::Failed(err)
                }
            },
        };
        let arc = Arc::new(Mutex::new(built));
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(path.to_path_buf())
            .or_insert(arc)
            .clone()
    }

    fn entry_existing(&self, path: &Path) -> Option<Arc<Mutex<PathEntry>>> {
        let map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get(path).cloned()
    }

    /// # Errors
    ///
    /// ファイルを開けない、または解析できない場合。
    pub fn dimensions(&self, path: &Path) -> Result<(u32, u32), String> {
        let entry = self.entry(path);
        let guard = entry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match &*guard {
            PathEntry::Video(video) => Ok((video.width, video.height)),
            PathEntry::Image(image) => Ok((image.decoder.width(), image.decoder.height())),
            PathEntry::Audio(_) => Err(t!(
                "音声ファイルに映像寸法は存在しません: %{arg0}",
                arg0 = format!("{}", path.display())
            )),
            PathEntry::Failed(err) => Err(err.clone()),
        }
    }

    /// # Errors
    ///
    /// ファイルを開けない、または解析できない場合。
    pub fn source_fps(&self, path: &Path) -> Result<f64, String> {
        let entry = self.entry(path);
        let guard = entry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        match &*guard {
            PathEntry::Video(video) => Ok(video.fps),
            PathEntry::Image(_) => Ok(0.0),
            PathEntry::Audio(_) => Err(t!(
                "音声ファイルにFPSは存在しません: %{arg0}",
                arg0 = format!("{}", path.display())
            )),
            PathEntry::Failed(err) => Err(err.clone()),
        }
    }

    /// 動画と音声の秒数。静止画と、開けない素材は `None`。
    pub fn duration(&self, path: &Path) -> Option<f64> {
        let entry = self.entry(path);
        let guard = entry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (frames, rate) = match &*guard {
            PathEntry::Video(video) => (u64::try_from(video.total_frames).ok()?, video.fps),
            PathEntry::Audio(buffer) => (
                u64::try_from(buffer.frame_count()).ok()?,
                f64::from(buffer.sample_rate),
            ),
            PathEntry::Image(_) | PathEntry::Failed(_) => return None,
        };
        drop(guard);
        (frames > 0 && rate > 0.0).then(|| zexium_shared_abi::num::wide(frames) / rate)
    }

    /// # Errors
    ///
    /// 音声のデコードに失敗した場合。
    pub fn audio(&self, path: &Path) -> Result<Arc<AudioBuffer>, String> {
        let entry = self.entry_existing(path).ok_or_else(|| {
            t!(
                "メディアがまだロードされていません: %{arg0}",
                arg0 = format!("{}", path.display())
            )
        })?;
        let guard = entry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match &*guard {
            PathEntry::Audio(buffer) => Ok(buffer.clone()),
            PathEntry::Failed(err) => Err(err.clone()),
            _ => Err(t!(
                "音声トラックが見つかりません: %{arg0}",
                arg0 = format!("{}", path.display())
            )),
        }
    }

    /// # Errors
    ///
    /// 音声のデコードに失敗した場合。
    pub fn load_audio(&self, path: &Path) -> Result<Arc<AudioBuffer>, String> {
        let _ = self.entry(path);
        self.audio(path)
    }
}

static GLOBAL: OnceLock<MediaCache> = OnceLock::new();

pub fn global() -> &'static MediaCache {
    GLOBAL.get_or_init(MediaCache::new)
}
