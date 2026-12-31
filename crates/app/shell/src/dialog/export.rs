//! 書き出しの欄と、そのプリセット。

use zexium_actions::{
    AnyAction, EncoderBackendKind, ExportCodecKind, ExportSettings, SessionAction, SettingsAction,
};
use zexium_session::Workspace;

use super::open::{export_presets, preset_choice};
use super::{Dialog, FieldValue};

pub(super) const PRESET: usize = 0;
pub const OUTPUT: usize = 1;
const CODEC: usize = 2;
const BACKEND: usize = 3;
const AVERAGE: usize = 4;
const MAX: usize = 5;
const START: usize = 6;
const END: usize = 7;
const NAME: usize = 8;

const CODECS: [ExportCodecKind; 2] = [ExportCodecKind::H264, ExportCodecKind::H265];
const BACKENDS: [EncoderBackendKind; 3] = [
    EncoderBackendKind::Auto,
    EncoderBackendKind::GpuVideo,
    EncoderBackendKind::Gstreamer,
];

impl Dialog {
    fn export_settings(&self) -> ExportSettings {
        ExportSettings {
            codec: *CODECS.get(self.selected(CODEC)).unwrap_or(&CODECS[0]),
            backend: *BACKENDS.get(self.selected(BACKEND)).unwrap_or(&BACKENDS[0]),
            average_bitrate: self.unsigned(AVERAGE) * 1000,
            max_bitrate: self.unsigned(MAX) * 1000,
        }
    }

    pub(super) fn enqueue(&self, output_path: String) -> SessionAction {
        let settings = self.export_settings();
        SessionAction::EnqueueExport {
            output_path,
            codec: settings.codec,
            backend: settings.backend,
            average_bitrate: settings.average_bitrate,
            max_bitrate: settings.max_bitrate,
            start_frame: self.integer(START),
            end_frame: self.integer(END),
        }
    }

    /// `selected` 番目のプリセットの値を欄へ写す。0 は指定なし。
    pub(super) fn apply_preset(&mut self, selected: usize) {
        let Some((name, settings)) = selected
            .checked_sub(1)
            .and_then(|index| self.presets.get(index))
            .cloned()
        else {
            return;
        };
        let position = |found: Option<usize>| found.unwrap_or_default();
        let codec = position(CODECS.iter().position(|&c| c == settings.codec));
        let backend = position(BACKENDS.iter().position(|&b| b == settings.backend));
        for (index, value) in [(CODEC, codec), (BACKEND, backend)] {
            if let Some(FieldValue::Choice(choice)) =
                self.fields.get_mut(index).map(|f| &mut f.value)
            {
                choice.selected = value;
            }
        }
        for (index, bitrate) in [
            (AVERAGE, settings.average_bitrate),
            (MAX, settings.max_bitrate),
        ] {
            if let Some(FieldValue::Number(spec)) = self.fields.get_mut(index).map(|f| &mut f.value)
            {
                spec.value = f64::from(bitrate / 1000);
            }
        }
        if let Some(FieldValue::Text(text)) = self.fields.get_mut(NAME).map(|f| &mut f.value) {
            *text = name;
        }
    }

    /// 選んでいるプリセットがあるか。
    pub(super) fn preset_selected(&self) -> bool {
        self.selected(PRESET) > 0
    }

    /// 入力した名前で現在の値を保存する編集。
    pub(crate) fn save_export_preset(&self) -> AnyAction {
        AnyAction::Settings(SettingsAction::SaveExportPreset {
            name: self.string(NAME),
            settings: self.export_settings(),
        })
    }

    /// 選んでいるプリセットを削除する編集。
    pub(crate) fn delete_export_preset(&self) -> Option<AnyAction> {
        let (name, _) = self
            .selected(PRESET)
            .checked_sub(1)
            .and_then(|index| self.presets.get(index))?;
        Some(AnyAction::Settings(SettingsAction::DeleteExportPreset {
            name: name.clone(),
        }))
    }

    /// プリセットの一覧を読み直し、`NAME` の欄の名前を選ぶ。
    pub(crate) fn reload_presets(&mut self, workspace: &Workspace) {
        self.presets = export_presets(workspace);
        let name = self.string(NAME);
        let selected = self
            .presets
            .iter()
            .position(|(preset, _)| *preset == name)
            .map_or(0, |index| index + 1);
        if let Some(field) = self.fields.get_mut(PRESET) {
            *field = preset_choice(&self.presets, selected);
        }
    }
}
