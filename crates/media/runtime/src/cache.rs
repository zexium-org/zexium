//! メディアキャッシュ。
//!
//! ブランド `'d` の資源（転送側・テクスチャ）はプロセス全体の
//! 静的領域に置けないため、所有を2層に分ける。復号側はブランド
//! 無しで、ワーカーの別スレッドが所有する。
//!
//! - [`MediaCache<'d>`][]: ブランド内所有。描画器が持ち、フレーム取得は
//!   ここから行う。同じブランドでも描画器ごとに別キャッシュになる。
//! - [`global()`] の [`SharedCache`]: ブランド無し情報だけを持つ。
//!   メタ（寸法・fps・長さ）、音声、再描画通知、インスタンス解放の
//!   記録。デバイスを持たない層（ecs 等）はこちらだけを見る。
//!
//! 動画メタ取得はブランド無しで開いて行う。画像メタ取得は、共有側に
//! 登録された [`Runtime`] で使い捨てブランドを開いて行う。ブランド側
//! で開いた場合もメタを共有側へ書き戻す。

use super::worker::DecodeWorker;
use super::{MediaKind, detect_kind};

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use zexium_media_api::{AudioBuffer, Device, ImageSource, Queue, Runtime, Texture, VideoParts};

mod open;
mod video;

use open::{VideoMeta, decode_audio, open_image, open_video, open_video_excluding};
use open::{probe_image, probe_video};

struct VideoInstance<'d> {
    pending: Option<VideoParts<'d>>,
    worker: Option<DecodeWorker<'d>>,
    last_worker_error: Option<String>,
    /// 生成時点の解放記録の世代。これより新しい解放があれば作り直す。
    release_seq: u64,
}

impl VideoInstance<'_> {
    const fn new(release_seq: u64) -> Self {
        Self {
            pending: None,
            worker: None,
            last_worker_error: None,
            release_seq,
        }
    }
}

struct VideoEntry<'d> {
    generation: u64,
    pending: Option<VideoParts<'d>>,
    instances: HashMap<u64, VideoInstance<'d>>,
    plugin_id: String,
    failed_plugins: HashSet<String>,
}

struct ImageEntry<'d> {
    decoder: Box<dyn ImageSource<'d> + 'd>,
    texture: Option<Texture<'d>>,
}

enum PathEntry<'d> {
    Video(VideoEntry<'d>),
    Image(ImageEntry<'d>),
    Audio,
    Failed(String),
}

/// ブランド `'d` の内側で所有するキャッシュ。デバイスとキューは
/// 生成時のものを保持し、フレーム取得はそれで復号する。
pub struct MediaCache<'d> {
    device: Device<'d>,
    queue: Queue<'d>,
    entries: Mutex<HashMap<PathBuf, Arc<Mutex<PathEntry<'d>>>>>,
}

impl<'d> MediaCache<'d> {
    #[must_use]
    pub fn new(device: Device<'d>, queue: Queue<'d>) -> Self {
        global().install_runtime(device.runtime().clone());
        Self {
            device,
            queue,
            entries: Mutex::new(HashMap::new()),
        }
    }

    fn entry(&self, path: &Path) -> Arc<Mutex<PathEntry<'d>>> {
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
                Ok((parts, plugin_id)) => {
                    let meta = VideoMeta {
                        width: parts.decoder.width(),
                        height: parts.decoder.height(),
                        fps: parts.decoder.fps(),
                        total_frames: parts.decoder.total_frames(),
                    };
                    global().note_video_meta(path, meta);
                    PathEntry::Video(VideoEntry {
                        generation: 0,
                        pending: Some(parts),
                        instances: HashMap::new(),
                        plugin_id,
                        failed_plugins: HashSet::new(),
                    })
                }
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
            Some(MediaKind::Image) => match open_image(path, &self.device) {
                Ok(decoder) => {
                    global().note_image_meta(path, decoder.width(), decoder.height());
                    PathEntry::Image(ImageEntry {
                        decoder,
                        texture: None,
                    })
                }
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
            // 音声の実体は共有側が持つ。ここでは種別だけ記録する。
            Some(MediaKind::Audio) => PathEntry::Audio,
        };
        let arc = Arc::new(Mutex::new(built));
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(path.to_path_buf())
            .or_insert(arc)
            .clone()
    }

    fn entry_existing(&self, path: &Path) -> Option<Arc<Mutex<PathEntry<'d>>>> {
        let map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get(path).cloned()
    }
}

#[derive(Clone)]
enum SharedEntry {
    Video(VideoMeta),
    Image { width: u32, height: u32 },
    Audio(Arc<AudioBuffer>),
    Failed(String),
}

/// ブランド無し情報の共有キャッシュ。プロセスに1つ。
pub struct SharedCache {
    entries: Mutex<HashMap<PathBuf, SharedEntry>>,
    redraw: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    ready_generation: AtomicU64,
    runtime: OnceLock<Runtime>,
    releases: Mutex<HashMap<(PathBuf, u64), u64>>,
    release_seq: AtomicU64,
}

impl SharedCache {
    fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            redraw: Mutex::new(None),
            ready_generation: AtomicU64::new(0),
            runtime: OnceLock::new(),
            releases: Mutex::new(HashMap::new()),
            release_seq: AtomicU64::new(0),
        }
    }

    /// メタ取得に使うランタイムを登録する。最初の1つだけ有効。
    pub fn install_runtime(&self, runtime: Runtime) {
        let _ = self.runtime.set(runtime);
    }

    pub fn ready_generation(&self) -> u64 {
        self.ready_generation.load(Ordering::Acquire)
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

    /// フレームが用意できた（または続きの復号が要る）ことを知らせる。
    pub(crate) fn notify_frame_ready(&self) {
        self.ready_generation.fetch_add(1, Ordering::AcqRel);
        (self.redraw_handle())();
    }

    /// インスタンス解放を記録する。ブランド側キャッシュは次回その
    /// インスタンスへ触れた時点で作り直す。触れなければ、その
    /// キャッシュが破棄されるまで保持される。
    pub fn release_instance(&self, path: &Path, instance_key: u64) {
        let seq = self.release_seq.fetch_add(1, Ordering::AcqRel) + 1;
        self.releases
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert((path.to_path_buf(), instance_key), seq);
    }

    pub(crate) fn release_seq(&self, path: &Path, instance_key: u64) -> u64 {
        self.releases
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&(path.to_path_buf(), instance_key))
            .copied()
            .unwrap_or(0)
    }

    fn note_video_meta(&self, path: &Path, meta: VideoMeta) {
        let mut map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match map.get(path) {
            Some(SharedEntry::Video(_) | SharedEntry::Audio(_)) => {}
            _ => {
                map.insert(path.to_path_buf(), SharedEntry::Video(meta));
            }
        }
    }

    fn note_image_meta(&self, path: &Path, width: u32, height: u32) {
        let mut map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match map.get(path) {
            Some(SharedEntry::Image { .. } | SharedEntry::Audio(_)) => {}
            _ => {
                map.insert(path.to_path_buf(), SharedEntry::Image { width, height });
            }
        }
    }

    /// 共有エントリを用意する。ランタイム未登録でメタ取得できない
    /// 場合は一時的な失敗として返し、記録しない。
    ///
    /// # Errors
    ///
    /// ファイルを開けない、解析できない、またはランタイム未登録の場合。
    fn shared_entry(&self, path: &Path) -> Result<SharedEntry, String> {
        {
            let map = self
                .entries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(existing) = map.get(path) {
                return Ok(existing.clone());
            }
        }
        let built = match detect_kind(path) {
            None => SharedEntry::Failed(t!(
                "未対応の拡張子（対応デコーダプラグイン未検出）: %{arg0}",
                arg0 = format!("{}", path.display())
            )),
            Some(MediaKind::Video) => match probe_video(path) {
                Ok(meta) => SharedEntry::Video(meta),
                Err(err) => SharedEntry::Failed(err),
            },
            Some(MediaKind::Image) => {
                let Some(runtime) = self.runtime.get() else {
                    return Err(format!(
                        "GPUランタイム未登録のためメタを取得できません: {}",
                        path.display()
                    ));
                };
                match probe_image(path, runtime) {
                    Ok((width, height)) => SharedEntry::Image { width, height },
                    Err(err) => SharedEntry::Failed(err),
                }
            }
            Some(MediaKind::Audio) => match decode_audio(path) {
                Ok(buf) => SharedEntry::Audio(Arc::new(buf)),
                Err(err) => SharedEntry::Failed(err),
            },
        };
        let mut map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(map.entry(path.to_path_buf()).or_insert(built).clone())
    }

    /// # Errors
    ///
    /// ファイルを開けない、または解析できない場合。
    pub fn dimensions(&self, path: &Path) -> Result<(u32, u32), String> {
        match self.shared_entry(path)? {
            SharedEntry::Video(meta) => Ok((meta.width, meta.height)),
            SharedEntry::Image { width, height } => Ok((width, height)),
            SharedEntry::Audio(_) => Err(t!(
                "音声ファイルに映像寸法は存在しません: %{arg0}",
                arg0 = format!("{}", path.display())
            )),
            SharedEntry::Failed(err) => Err(err),
        }
    }

    /// # Errors
    ///
    /// ファイルを開けない、または解析できない場合。
    pub fn source_fps(&self, path: &Path) -> Result<f64, String> {
        match self.shared_entry(path)? {
            SharedEntry::Video(meta) => Ok(meta.fps),
            SharedEntry::Image { .. } => Ok(0.0),
            SharedEntry::Audio(_) => Err(t!(
                "音声ファイルにFPSは存在しません: %{arg0}",
                arg0 = format!("{}", path.display())
            )),
            SharedEntry::Failed(err) => Err(err),
        }
    }

    /// 動画と音声の秒数。静止画と、開けない素材は `None`。
    pub fn duration(&self, path: &Path) -> Option<f64> {
        let (frames, rate) = match self.shared_entry(path).ok()? {
            SharedEntry::Video(meta) => (u64::try_from(meta.total_frames).ok()?, meta.fps),
            SharedEntry::Audio(buffer) => (
                u64::try_from(buffer.frame_count()).ok()?,
                f64::from(buffer.sample_rate),
            ),
            SharedEntry::Image { .. } | SharedEntry::Failed(_) => return None,
        };
        (frames > 0 && rate > 0.0).then(|| zexium_shared_abi::num::wide(frames) / rate)
    }

    /// # Errors
    ///
    /// 音声のデコードに失敗した場合。
    pub fn audio(&self, path: &Path) -> Result<Arc<AudioBuffer>, String> {
        let entry = {
            let map = self
                .entries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.get(path).cloned()
        }
        .ok_or_else(|| {
            t!(
                "メディアがまだロードされていません: %{arg0}",
                arg0 = format!("{}", path.display())
            )
        })?;
        match entry {
            SharedEntry::Audio(buffer) => Ok(buffer),
            SharedEntry::Failed(err) => Err(err),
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
        let _ = self.shared_entry(path);
        self.audio(path)
    }
}

static GLOBAL: OnceLock<SharedCache> = OnceLock::new();

pub fn global() -> &'static SharedCache {
    GLOBAL.get_or_init(SharedCache::new)
}
