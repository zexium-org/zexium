//! エフェクト・曲線・書き出しのプリセット。`settings/` に保存する。

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use zexium_actions::{EncoderBackendKind, ExportCodecKind, ExportSettings};
use zexium_foundation::types::Value;
use zexium_project::export::{
    EncoderBackend, ExportCodec, ExportPreset, load_export_presets, save_export_presets,
};

/// エフェクト id、プリセット名、パラメーターの値。
type Effects = BTreeMap<String, BTreeMap<String, HashMap<String, Value>>>;

/// プリセット名と、曲線の JSON。
type Curves = BTreeMap<String, String>;

pub(crate) struct Presets {
    dir: PathBuf,
    effects: Effects,
    curves: Curves,
    exports: Vec<ExportPreset>,
}

fn require_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("名前を入力してください".to_owned());
    }
    Ok(name)
}

fn read_json<T: Default + DeserializeOwned>(path: &Path) -> Result<T, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| e.to_string()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(err) => Err(err.to_string()),
    }
}

impl Presets {
    const EFFECTS: &str = "effect_presets.json";
    const CURVES: &str = "curve_presets.json";
    const EXPORTS: &str = "export_presets.npb";

    pub(crate) fn load(dir: PathBuf) -> Self {
        let report = |path: &Path, err: String| {
            eprintln!("[Zexium] {} を読めません: {err}", path.display());
        };
        let path = dir.join(Self::EFFECTS);
        let effects = read_json(&path).unwrap_or_else(|err| {
            report(&path, err);
            Effects::new()
        });
        let path = dir.join(Self::CURVES);
        let curves = read_json(&path).unwrap_or_else(|err| {
            report(&path, err);
            Curves::new()
        });
        let path = dir.join(Self::EXPORTS);
        let exports = load_export_presets(&path).unwrap_or_else(|err| {
            report(&path, err);
            Vec::new()
        });
        Self {
            dir,
            effects,
            curves,
            exports,
        }
    }

    pub(crate) fn effect_names(&self, effect_id: &str) -> impl Iterator<Item = &str> {
        self.effects
            .get(effect_id)
            .into_iter()
            .flat_map(BTreeMap::keys)
            .map(String::as_str)
    }

    pub(crate) fn effect(
        &self,
        effect_id: &str,
        name: &str,
    ) -> Result<&HashMap<String, Value>, String> {
        self.effects
            .get(effect_id)
            .and_then(|presets| presets.get(name))
            .ok_or_else(|| format!("プリセットがありません: {name}"))
    }

    /// 同じ名前は上書きする。
    pub(crate) fn save_effect(
        &mut self,
        effect_id: &str,
        name: &str,
        params: HashMap<String, Value>,
    ) -> Result<(), String> {
        let name = require_name(name)?.to_owned();
        self.effects
            .entry(effect_id.to_owned())
            .or_default()
            .insert(name, params);
        self.write_effects()
    }

    pub(crate) fn delete_effect(&mut self, effect_id: &str, name: &str) -> Result<(), String> {
        self.effects
            .get_mut(effect_id)
            .and_then(|presets| presets.remove(name))
            .ok_or_else(|| format!("プリセットがありません: {name}"))?;
        self.effects.retain(|_, presets| !presets.is_empty());
        self.write_effects()
    }

    fn write_effects(&self) -> Result<(), String> {
        self.write_json(Self::EFFECTS, &self.effects)
    }

    fn write_json(&self, file: &str, value: &impl Serialize) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
        std::fs::write(self.dir.join(file), text).map_err(|e| e.to_string())
    }

    pub(crate) fn curves(&self) -> impl Iterator<Item = (&str, &str)> {
        self.curves
            .iter()
            .map(|(name, curve)| (name.as_str(), curve.as_str()))
    }

    /// 同じ名前は上書きする。
    pub(crate) fn save_curve(&mut self, name: &str, curve: String) -> Result<(), String> {
        let name = require_name(name)?.to_owned();
        self.curves.insert(name, curve);
        self.write_json(Self::CURVES, &self.curves)
    }

    pub(crate) fn delete_curve(&mut self, name: &str) -> Result<(), String> {
        self.curves
            .remove(name)
            .ok_or_else(|| format!("プリセットがありません: {name}"))?;
        self.write_json(Self::CURVES, &self.curves)
    }

    pub(crate) fn exports(&self) -> impl Iterator<Item = (&str, ExportSettings)> {
        self.exports.iter().map(|preset| {
            let settings = ExportSettings {
                codec: match preset.codec {
                    ExportCodec::H264 => ExportCodecKind::H264,
                    ExportCodec::H265 => ExportCodecKind::H265,
                },
                backend: match preset.backend {
                    EncoderBackend::Auto => EncoderBackendKind::Auto,
                    EncoderBackend::GpuVideo => EncoderBackendKind::GpuVideo,
                    EncoderBackend::Gstreamer => EncoderBackendKind::Gstreamer,
                },
                average_bitrate: preset.average_bitrate,
                max_bitrate: preset.max_bitrate,
            };
            (preset.name.as_str(), settings)
        })
    }

    /// 同じ名前は上書きする。
    pub(crate) fn save_export(
        &mut self,
        name: &str,
        settings: ExportSettings,
    ) -> Result<(), String> {
        let name = require_name(name)?;
        let preset = ExportPreset {
            name: name.to_owned(),
            codec: codec(settings.codec),
            backend: backend(settings.backend),
            average_bitrate: settings.average_bitrate,
            max_bitrate: settings.max_bitrate,
            container_ext: "mp4".to_owned(),
        };
        match self.exports.iter_mut().find(|p| p.name == name) {
            Some(existing) => *existing = preset,
            None => self.exports.push(preset),
        }
        save_export_presets(&self.dir.join(Self::EXPORTS), &self.exports)
    }

    pub(crate) fn delete_export(&mut self, name: &str) -> Result<(), String> {
        let before = self.exports.len();
        self.exports.retain(|p| p.name != name);
        if self.exports.len() == before {
            return Err(format!("プリセットがありません: {name}"));
        }
        save_export_presets(&self.dir.join(Self::EXPORTS), &self.exports)
    }
}

pub(crate) const fn codec(kind: ExportCodecKind) -> ExportCodec {
    match kind {
        ExportCodecKind::H264 => ExportCodec::H264,
        ExportCodecKind::H265 => ExportCodec::H265,
    }
}

pub(crate) const fn backend(kind: EncoderBackendKind) -> EncoderBackend {
    match kind {
        EncoderBackendKind::Auto => EncoderBackend::Auto,
        EncoderBackendKind::GpuVideo => EncoderBackend::GpuVideo,
        EncoderBackendKind::Gstreamer => EncoderBackend::Gstreamer,
    }
}
