use prost::Message;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// 書き出しがホスト（アプリ側セッション管理）へ要求する操作。
/// project層がapp層を参照しないための境界で、実装はapp側が持つ。
pub trait ExportHost: Send + Sync {
    /// 指定ディレクトリのプロジェクトセッションをアクティブにする。
    ///
    /// # Errors
    ///
    /// ディレクトリのプロジェクトを開けない場合。
    fn activate_session(&self, dir: &Path) -> Result<(), String>;
    /// アクティブプロジェクトの (width, height, fps) を返す。
    fn project_format(&self) -> (u32, u32, u32);
    /// 指定フレームを描画し、RGBA8ピクセル列を返す。
    ///
    /// # Errors
    ///
    /// フレームを描画できないか、読み戻せない場合。
    fn render_frame_rgba8(&self, frame: i32, width: u32, height: u32) -> Result<Vec<u8>, String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportCodec {
    H264,
    H265,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncoderBackend {
    Auto,
    GpuVideo,
    Gstreamer,
}

pub struct ExportJob {
    pub output_path: PathBuf,
    pub codec: ExportCodec,
    pub backend: EncoderBackend,
    pub average_bitrate: u32,
    pub max_bitrate: u32,
    pub start_frame: i32,
    pub end_frame: i32,
    pub progress: Option<Box<dyn FnMut(i32, i32) + Send>>,
    pub cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

#[derive(Clone, Debug)]
pub struct ExportPreset {
    pub name: String,
    pub codec: ExportCodec,
    pub backend: EncoderBackend,
    pub average_bitrate: u32,
    pub max_bitrate: u32,
    pub container_ext: String,
}

#[must_use]
pub fn default_export_presets() -> Vec<ExportPreset> {
    vec![
        ExportPreset {
            name: "H.264 標準 (MP4)".into(),
            codec: ExportCodec::H264,
            backend: EncoderBackend::Auto,
            average_bitrate: 8_000_000,
            max_bitrate: 12_000_000,
            container_ext: "mp4".into(),
        },
        ExportPreset {
            name: "H.265 標準 (MP4)".into(),
            codec: ExportCodec::H265,
            backend: EncoderBackend::Auto,
            average_bitrate: 6_000_000,
            max_bitrate: 10_000_000,
            container_ext: "mp4".into(),
        },
    ]
}

impl From<&ExportPreset> for zexium_schema::ExportPreset {
    fn from(value: &ExportPreset) -> Self {
        Self {
            name: value.name.clone(),
            codec: match value.codec {
                ExportCodec::H264 => zexium_schema::ExportCodec::H264 as i32,
                ExportCodec::H265 => zexium_schema::ExportCodec::H265 as i32,
            },
            backend: match value.backend {
                EncoderBackend::Auto => zexium_schema::EncoderBackend::Auto as i32,
                EncoderBackend::GpuVideo => zexium_schema::EncoderBackend::GpuVideo as i32,
                EncoderBackend::Gstreamer => zexium_schema::EncoderBackend::Gstreamer as i32,
            },
            average_bitrate: value.average_bitrate,
            max_bitrate: value.max_bitrate,
            container_ext: value.container_ext.clone(),
        }
    }
}

impl TryFrom<zexium_schema::ExportPreset> for ExportPreset {
    type Error = String;

    fn try_from(value: zexium_schema::ExportPreset) -> Result<Self, Self::Error> {
        let name = value.name.clone();
        let container_ext = value.container_ext.clone();
        Ok(Self {
            name,
            codec: match value.codec() {
                zexium_schema::ExportCodec::H264 => ExportCodec::H264,
                zexium_schema::ExportCodec::H265 => ExportCodec::H265,
            },
            backend: match value.backend() {
                zexium_schema::EncoderBackend::Auto => EncoderBackend::Auto,
                zexium_schema::EncoderBackend::GpuVideo => EncoderBackend::GpuVideo,
                zexium_schema::EncoderBackend::Gstreamer => EncoderBackend::Gstreamer,
            },
            average_bitrate: value.average_bitrate,
            max_bitrate: value.max_bitrate,
            container_ext,
        })
    }
}

/// `path` の書き出しプリセット。ファイルが無ければ既定の一覧。
///
/// # Errors
/// ファイルがあるのに読めない場合。
pub fn load_export_presets(path: &Path) -> Result<Vec<ExportPreset>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(default_export_presets());
        }
        Err(err) => return Err(err.to_string()),
    };
    zexium_schema::ExportPresetFile::decode(bytes.as_slice())
        .map_err(|e| e.to_string())?
        .presets
        .into_iter()
        .map(ExportPreset::try_from)
        .collect()
}

/// # Errors
/// 書き込めない場合。
pub fn save_export_presets(path: &Path, presets: &[ExportPreset]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file = zexium_schema::ExportPresetFile {
        presets: presets
            .iter()
            .map(zexium_schema::ExportPreset::from)
            .collect(),
    };
    std::fs::write(path, file.encode_to_vec()).map_err(|e| e.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueState {
    Idle,
    Running,
    CancelRequested,
    Completed,
}

pub struct QueuedJob {
    pub job: ExportJob,
    pub project_dir: PathBuf,
    pub id: u64,
}
pub struct JobHandle {
    pub id: u64,
    pub cancel: Arc<std::sync::atomic::AtomicBool>,
}

struct QueueInner {
    jobs: VecDeque<QueuedJob>,
    current: Option<JobHandle>,
    state: QueueState,
    next_id: u64,
}

/// 状態の更新は各操作の中で完結するため、他スレッドの panic 後も続けて使える。
fn lock(inner: &Mutex<QueueInner>) -> MutexGuard<'_, QueueInner> {
    inner.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone)]
pub struct RenderQueue {
    inner: Arc<Mutex<QueueInner>>,
}

impl RenderQueue {
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(QueueInner {
                jobs: VecDeque::new(),
                current: None,
                state: QueueState::Idle,
                next_id: 1,
            })),
        }
    }
    #[must_use]
    pub fn enqueue(&self, mut job: ExportJob, project_dir: PathBuf) -> u64 {
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        job.cancel = Some(cancel);
        let mut q = lock(&self.inner);
        let id = q.next_id;
        q.next_id = q.next_id.saturating_add(1);
        q.jobs.push_back(QueuedJob {
            job,
            project_dir,
            id,
        });
        id
    }
    #[must_use]
    pub fn pending_count(&self) -> usize {
        lock(&self.inner).jobs.len()
    }
    #[must_use]
    pub fn state(&self) -> QueueState {
        lock(&self.inner).state
    }
    pub fn cancel_current(&self) {
        let mut q = lock(&self.inner);
        if let Some(h) = &q.current {
            eprintln!("[Zexium][export] キャンセル要求 job_id={}", h.id);
            h.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            q.state = QueueState::CancelRequested;
        }
    }
    /// キューが空になるまで現在のスレッドで書き出す。実行中なら何もしない。
    ///
    /// ホスト実装はブランド資源を持つため `Arc<dyn ExportHost>`
    /// （暗黙に `'static`）では受けられない。別スレッドで回す場合は
    /// 呼び出し側がスレッドを生成し、その内側でブランドを開いて
    /// ホストを作り、ここへ渡す。
    pub fn drain(&self, host: &dyn ExportHost) {
        {
            let mut q = lock(&self.inner);
            if q.state == QueueState::Running || q.state == QueueState::CancelRequested {
                return;
            }
            // 最初のジョブを取り出す前に実行中へ倒し、二重の drain を防ぐ。
            q.state = QueueState::Running;
        }
        loop {
            let next = {
                let mut q = lock(&self.inner);
                let Some(mut item) = q.jobs.pop_front() else {
                    q.state = QueueState::Completed;
                    q.current = None;
                    break;
                };
                let cancel = item.job.cancel.get_or_insert_default().clone();
                q.current = Some(JobHandle {
                    id: item.id,
                    cancel,
                });
                q.state = QueueState::Running;
                item
            };
            if let Err(error) = host.activate_session(&next.project_dir) {
                eprintln!("[Zexium][export] キュージョブをスキップ: {error}");
                lock(&self.inner).current = None;
                continue;
            }
            let _ = run(host, next.job);
            lock(&self.inner).current = None;
        }
    }
}

impl Default for RenderQueue {
    fn default() -> Self {
        Self::new()
    }
}

/// # Errors
///
/// フレーム範囲が不正な場合、出力先を作れない場合、描画かエンコードに失敗した場合。
pub fn run(host: &dyn ExportHost, mut job: ExportJob) -> Result<(), String> {
    if job.end_frame < job.start_frame {
        return Err(format!(
            "終了フレーム({})が開始フレーム({})より前です",
            job.end_frame, job.start_frame
        ));
    }
    if let Some(parent) = job.output_path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let is_canceled = |job: &ExportJob| {
        job.cancel
            .as_ref()
            .is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed))
    };
    if is_canceled(&job) {
        return Err("キャンセル済み".to_owned());
    }

    let (width, height, fps) = host.project_format();

    let encoder_codec = match job.codec {
        ExportCodec::H264 => zexium_media_ffmpeg::EncoderCodec::H264,
        ExportCodec::H265 => zexium_media_ffmpeg::EncoderCodec::H265,
    };
    let encoder_backend = match job.backend {
        EncoderBackend::Auto => zexium_media_ffmpeg::EncoderBackend::Auto,
        EncoderBackend::GpuVideo => zexium_media_ffmpeg::EncoderBackend::Hardware,
        EncoderBackend::Gstreamer => zexium_media_ffmpeg::EncoderBackend::Software,
    };
    let mut encoder = zexium_media_ffmpeg::VideoEncoder::open(
        &job.output_path,
        zexium_media_ffmpeg::EncoderConfig {
            width,
            height,
            fps,
            average_bitrate: job.average_bitrate,
            max_bitrate: job.max_bitrate,
            codec: encoder_codec,
            backend: encoder_backend,
        },
    )?;
    eprintln!(
        "[Zexium][export] エンコーダ選択: {} (HW={})",
        encoder.name(),
        encoder.is_hardware()
    );

    for frame in job.start_frame..=job.end_frame {
        if is_canceled(&job) {
            return Err("キャンセルされました".to_owned());
        }
        let rgba8 = host.render_frame_rgba8(frame, width, height)?;
        encoder
            .encode_rgba8(&rgba8)
            .map_err(|e| format!("エンコード失敗(frame={frame}): {e}"))?;
        if let Some(progress) = &mut job.progress {
            progress(frame, job.end_frame);
        }
    }

    encoder.finish()
}
