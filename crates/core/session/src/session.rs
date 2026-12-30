use std::path::{Path, PathBuf};

use zexium_actions::{EncoderBackendKind, ExportCodecKind, SessionAction};
use zexium_foundation::document::ObjectDoc;
use zexium_foundation::schema::decode_schema;
use zexium_project::export::{EncoderBackend, ExportCodec, ExportJob, QueueState};

use crate::Workspace;
use crate::project::Project;

impl Workspace {
    pub(crate) fn projects_dir(&self) -> PathBuf {
        self.data_dir.join("projects")
    }

    pub(crate) fn session(&mut self, action: SessionAction) -> Result<(), String> {
        match action {
            SessionAction::SwitchProjectTab { index } => {
                self.require_tab(index)?;
                self.active = index;
            }
            SessionAction::SwitchProjectTabRelative { delta } => {
                let len = self.projects.len();
                let distance = delta.unsigned_abs() as usize % len;
                let offset = if delta < 0 { len - distance } else { distance };
                self.active = (self.active + offset) % len;
            }
            SessionAction::CloseProjectTab { index } => {
                self.require_tab(index)?;
                if self.projects.len() == 1 {
                    return Err("最後のプロジェクトタブは閉じられません".to_owned());
                }
                self.projects.remove(index);
                if self.active > index || self.active == self.projects.len() {
                    self.active -= 1;
                }
            }
            SessionAction::OpenProject { dir } => self.open_project(Path::new(&dir))?,
            SessionAction::SaveProjectAs { name } => {
                let dir = self.projects_dir();
                self.active_mut().save_as(&dir, name)?;
            }
            SessionAction::SetClipboard { docs_json } => {
                self.clipboard = docs_json
                    .iter()
                    .map(|hex| decode_schema::<ObjectDoc>(&decode_hex(hex)?))
                    .collect::<Result<_, _>>()?;
            }
            SessionAction::ClearClipboard => self.clipboard.clear(),
            SessionAction::EnqueueExport {
                output_path,
                codec,
                backend,
                average_bitrate,
                max_bitrate,
                start_frame,
                end_frame,
            } => {
                if start_frame < 0 || end_frame < start_frame {
                    return Err(format!(
                        "書き出し範囲が不正です: {start_frame}..{end_frame}"
                    ));
                }
                let dir = self
                    .active()
                    .dir()
                    .ok_or("書き出し前にプロジェクトを保存してください")?;
                let job = ExportJob {
                    output_path: output_path.into(),
                    codec: match codec {
                        ExportCodecKind::H264 => ExportCodec::H264,
                        ExportCodecKind::H265 => ExportCodec::H265,
                    },
                    backend: match backend {
                        EncoderBackendKind::Auto => EncoderBackend::Auto,
                        EncoderBackendKind::GpuVideo => EncoderBackend::GpuVideo,
                        EncoderBackendKind::Gstreamer => EncoderBackend::Gstreamer,
                    },
                    average_bitrate,
                    max_bitrate,
                    start_frame,
                    end_frame,
                    progress: Some(self.export_progress.reporter()),
                    cancel: None,
                };
                self.exports.enqueue(job, dir);
            }
            SessionAction::BeginEditGroup => self.active_mut().begin_group(),
            SessionAction::EndEditGroup => {
                self.projects.iter_mut().for_each(Project::end_group);
            }
            SessionAction::SetPlaybackSpeed { percent } => self.playback.set_speed(percent),
            SessionAction::CancelExport => {
                if self.exports.state() != QueueState::Running {
                    return Err("実行中の書き出しがありません".to_owned());
                }
                self.exports.cancel_current();
            }
        }
        Ok(())
    }

    fn require_tab(&self, index: usize) -> Result<(), String> {
        if index < self.projects.len() {
            Ok(())
        } else {
            Err(format!("存在しないプロジェクトタブです: {index}"))
        }
    }

    fn open_project(&mut self, dir: &Path) -> Result<(), String> {
        let dir = dir
            .canonicalize()
            .map_err(|e| format!("プロジェクト読込失敗 {}: {e}", dir.display()))?;
        let opened = self.projects.iter().position(|project| {
            project
                .dir()
                .and_then(|open| open.canonicalize().ok())
                .as_ref()
                == Some(&dir)
        });
        if let Some(index) = opened {
            self.active = index;
            return Ok(());
        }
        self.projects.push(Project::open(&dir, &self.settings)?);
        self.active = self.projects.len() - 1;
        Ok(())
    }
}

fn decode_hex(hex: &str) -> Result<Vec<u8>, String> {
    let digits: Vec<u8> = hex
        .chars()
        .map(|c| c.to_digit(16).and_then(|digit| u8::try_from(digit).ok()))
        .collect::<Option<_>>()
        .ok_or("クリップボードの16進表現が不正です")?;
    let (pairs, []) = digits.as_chunks::<2>() else {
        return Err("クリップボードの16進長が不正です".to_owned());
    };
    Ok(pairs.iter().map(|[high, low]| high << 4 | low).collect())
}
