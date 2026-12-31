//! 同梱の拡張。

use std::path::Path;
use zexium_foundation::num;

use zexium_sdk::extension::{
    CommandDescriptor, EditSession, ExtensionContext, ExtensionMetadata, ExtensionPlugin,
    FileDropDescriptor, MenuItemDescriptor, MenuLocation, PanelDescriptor,
};

const ALIGN: &str = "quick_palette.align_selected";
const ADD_TEXT: &str = "quick_palette.add_text";
const RESET_OPACITY: &str = "quick_palette.reset_opacity";

/// 選択への一括操作。
pub struct QuickPalette;

impl ExtensionPlugin for QuickPalette {
    fn metadata(&self) -> ExtensionMetadata {
        ExtensionMetadata::new("zexium.builtin.quick_palette", "クイックパレット")
    }

    fn init(&mut self, ctx: &mut ExtensionContext) -> Result<(), String> {
        for (id, name) in [
            (ADD_TEXT, "テキストを追加"),
            (RESET_OPACITY, "不透明度を100%にする"),
            (ALIGN, "選択を詰めて並べる"),
        ] {
            ctx.register_command(CommandDescriptor {
                id: id.to_owned(),
                name: name.to_owned(),
                default_shortcut: None,
            });
        }
        ctx.register_panel(PanelDescriptor {
            id: "quick_palette".to_owned(),
            title: "クイックパレット".to_owned(),
            command_ids: [ADD_TEXT, RESET_OPACITY, ALIGN].map(str::to_owned).to_vec(),
        });
        ctx.register_menu(MenuItemDescriptor {
            location: MenuLocation::TimelineClip,
            label: "選択を詰めて並べる".to_owned(),
            command_id: ALIGN.to_owned(),
        });
        Ok(())
    }

    fn on_command(&mut self, command_id: &str, ctx: &mut ExtensionContext) -> Result<(), String> {
        let session = ctx
            .edit_session
            .as_deref_mut()
            .ok_or("プロジェクトが開かれていません")?;
        match command_id {
            ADD_TEXT => {
                let start = session.cursor_frame();
                session
                    .create_text_object("テキスト", 0, start, 90)
                    .map(drop)
            }
            RESET_OPACITY => selection(session)?
                .into_iter()
                .try_for_each(|id| session.set_param_float(id, None, "opacity", 1.0)),
            ALIGN => align(session),
            _ => Err(format!("未知のコマンド: {command_id}")),
        }
    }
}

fn selection(session: &dyn EditSession) -> Result<Vec<usize>, String> {
    let ids = session.selected_object_ids();
    if ids.is_empty() {
        return Err("オブジェクトが選択されていません".to_owned());
    }
    Ok(ids)
}

/// 選択を開始順に、前の終端へ詰める。
fn align(session: &mut dyn EditSession) -> Result<(), String> {
    let mut objects: Vec<_> = selection(session)?
        .into_iter()
        .filter_map(|id| session.get_object(id))
        .collect();
    objects.sort_by_key(|o| o.start_frame);
    let mut end = None;
    for object in objects {
        let start = end.unwrap_or(object.start_frame);
        if start != object.start_frame {
            session.move_object(object.id, object.layer, start)?;
        }
        end = Some(start + object.duration);
    }
    Ok(())
}

/// 四捨五入したフレーム数。範囲外は端へ寄せる。
fn frames(value: f64) -> i32 {
    num::round_i32(value)
}

struct Cue<'a> {
    start: f64,
    end: f64,
    lines: Vec<&'a str>,
}

/// SRT と `WebVTT` の字幕を読む。
fn cues(text: &str) -> Vec<Cue<'_>> {
    let mut cues: Vec<Cue> = Vec::new();
    let mut open = false;
    for line in text.lines().map(str::trim) {
        if let Some((start, end)) = line.split_once("-->") {
            let end = end.split_whitespace().next().unwrap_or_default();
            open = match (seconds(start.trim()), seconds(end)) {
                (Some(start), Some(end)) => {
                    cues.push(Cue {
                        start,
                        end,
                        lines: Vec::new(),
                    });
                    true
                }
                _ => false,
            };
        } else if line.is_empty() {
            open = false;
        } else if open && let Some(cue) = cues.last_mut() {
            cue.lines.push(line);
        }
    }
    cues.retain(|cue| !cue.lines.is_empty());
    cues
}

/// `時:分:秒` か `分:秒`。小数点は `,` と `.` を受ける。
fn seconds(time: &str) -> Option<f64> {
    time.split(':').try_fold(0.0, |total, part| {
        Some(f64::mul_add(
            total,
            60.0,
            part.replace(',', ".").parse::<f64>().ok()?,
        ))
    })
}

/// 字幕ファイルをテキストオブジェクトにする。
pub struct SubtitleImporter;

impl SubtitleImporter {
    fn import(
        path: &Path,
        layer: i32,
        frame: i32,
        session: &mut dyn EditSession,
    ) -> Result<usize, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let fps = f64::from(session.project_info().fps.max(1));
        let cues = cues(&text);
        for cue in &cues {
            let start = frames(cue.start * fps);
            let duration = frames((cue.end - cue.start) * fps).max(1);
            session.create_text_object(&cue.lines.join("\n"), layer, frame + start, duration)?;
        }
        Ok(cues.len())
    }
}

impl ExtensionPlugin for SubtitleImporter {
    fn metadata(&self) -> ExtensionMetadata {
        ExtensionMetadata::new("zexium.builtin.subtitle_importer", "字幕の読み込み")
    }

    fn init(&mut self, ctx: &mut ExtensionContext) -> Result<(), String> {
        ctx.register_file_drop(FileDropDescriptor {
            name: "字幕 (SRT / VTT)".to_owned(),
            file_extensions: vec!["srt".to_owned(), "vtt".to_owned()],
        });
        Ok(())
    }

    fn on_file_drop(
        &mut self,
        path: &str,
        layer: i32,
        frame: i32,
        ctx: &mut ExtensionContext,
    ) -> bool {
        let Some(session) = ctx.edit_session.as_deref_mut() else {
            return false;
        };
        let message = match Self::import(Path::new(path), layer, frame, session) {
            Ok(count) => format!("字幕を {count} 件追加しました"),
            Err(err) => format!("字幕を読み込めません: {err}"),
        };
        ctx.show_toast(message);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::cues;

    #[test]
    fn reads_srt_and_vtt_cues() {
        let text = "1\n00:00:01,500 --> 00:00:02,000\n一行目\n2024\n\nWEBVTT\n00:03.000 --> 00:04.000 align:start\n二つ目";
        let cues = cues(text);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues.first().unwrap().lines, ["一行目", "2024"]);
        assert!(
            (cues.first().unwrap().start - 1.5).abs() < 1e-9
                && (cues.get(1).unwrap().end - 4.0).abs() < 1e-9
        );
    }
}
