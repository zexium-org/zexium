use super::worker::DecodeWorker;
use super::{MediaKind, detect_kind};

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use zexium_media_api::{AudioBuffer, ImageSource, MediaFrame, VideoSource};

mod open;
mod video;

use open::{decode_audio, open_image, open_video, open_video_excluding};

struct TextureLru {
    map: HashMap<i64, MediaFrame>,
    order: VecDeque<i64>,
    capacity: usize,
}

impl TextureLru {
    fn new(capacity: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            capacity,
        }
    }

    fn get(&self, index: i64) -> Option<MediaFrame> {
        self.map.get(&index).cloned()
    }

    fn put(&mut self, index: i64, texture: MediaFrame) {
        if self.map.contains_key(&index) {
            return;
        }
        self.map.insert(index, texture);
        self.order.push_back(index);
        while self.order.len() > self.capacity
            && let Some(evicted) = self.order.pop_front()
        {
            self.map.remove(&evicted);
        }
    }
}

struct VideoInstance {
    pending_decoder: Option<Box<dyn VideoSource>>,
    worker: Option<DecodeWorker>,
    texture_cache: TextureLru,
    last_index: Option<i64>,
    last_worker_error: Option<String>,
}

impl VideoInstance {
    fn new() -> Self {
        Self {
            pending_decoder: None,
            worker: None,
            texture_cache: TextureLru::new(super::worker::RING_CAPACITY),
            last_index: None,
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
    texture: Option<MediaFrame>,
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
            .unwrap()
            .clone()
            .unwrap_or_else(|| Arc::new(|| {}))
    }

    pub fn set_redraw_handle(&self, handle: Arc<dyn Fn() + Send + Sync>) {
        *self.redraw.lock().unwrap() = Some(handle);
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
            let map = self.entries.lock().unwrap();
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
                )
                .to_string();
                eprintln!("{}", t!("[media-cache] %{arg0}", arg0 = err.to_string()));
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
                            arg1 = err.to_string()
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
                            arg1 = err.to_string()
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
                            arg1 = err.to_string()
                        )
                    );
                    PathEntry::Failed(err)
                }
            },
        };
        let arc = Arc::new(Mutex::new(built));
        self.entries
            .lock()
            .unwrap()
            .entry(path.to_path_buf())
            .or_insert(arc)
            .clone()
    }

    fn entry_existing(&self, path: &Path) -> Option<Arc<Mutex<PathEntry>>> {
        let map = self.entries.lock().unwrap();
        map.get(path).cloned()
    }

    pub fn dimensions(&self, path: &Path) -> Result<(u32, u32), String> {
        let entry = self.entry(path);
        let guard = entry.lock().unwrap();
        match &*guard {
            PathEntry::Video(video) => Ok((video.width, video.height)),
            PathEntry::Image(image) => Ok((image.decoder.width(), image.decoder.height())),
            PathEntry::Audio(_) => Err(t!(
                "音声ファイルに映像寸法は存在しません: %{arg0}",
                arg0 = format!("{}", path.display())
            )
            .to_string()),
            PathEntry::Failed(err) => Err(err.clone()),
        }
    }

    pub fn source_fps(&self, path: &Path) -> Result<f64, String> {
        let entry = self.entry(path);
        let guard = entry.lock().unwrap();

        match &*guard {
            PathEntry::Video(video) => Ok(video.fps),
            PathEntry::Image(_) => Ok(0.0),
            PathEntry::Audio(_) => Err(t!(
                "音声ファイルにFPSは存在しません: %{arg0}",
                arg0 = format!("{}", path.display())
            )
            .to_string()),
            PathEntry::Failed(err) => Err(err.clone()),
        }
    }

    pub fn audio(&self, path: &Path) -> Result<Arc<AudioBuffer>, String> {
        let entry = self.entry_existing(path).ok_or_else(|| {
            t!(
                "メディアがまだロードされていません: %{arg0}",
                arg0 = format!("{}", path.display())
            )
            .to_string()
        })?;
        let guard = entry.lock().unwrap();
        match &*guard {
            PathEntry::Audio(buffer) => Ok(buffer.clone()),
            PathEntry::Failed(err) => Err(err.clone()),
            _ => Err(t!(
                "音声トラックが見つかりません: %{arg0}",
                arg0 = format!("{}", path.display())
            )
            .to_string()),
        }
    }

    pub fn load_audio(&self, path: &Path) -> Result<Arc<AudioBuffer>, String> {
        let _ = self.entry(path);
        self.audio(path)
    }
}

static GLOBAL: OnceLock<MediaCache> = OnceLock::new();

pub fn global() -> &'static MediaCache {
    GLOBAL.get_or_init(MediaCache::new)
}
