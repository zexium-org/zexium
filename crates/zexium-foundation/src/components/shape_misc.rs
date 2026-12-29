use super::param_access::ParamAccess;
use crate::track::Track;
use serde::{Deserialize, Serialize};
use shipyard::Component;
use std::collections::HashMap;

/// 図形固有の値のキーと既定値。`ShapeParams::figure_params` の並び。
pub const FIGURE_PARAMS: [(&str, f32); 26] = [
    ("aspect", 0.0),
    ("corner_radius", 0.0),
    ("inflation", 50.0),
    ("central_angle", 270.0),
    ("dent", 30.0),
    ("superformula_m", 4.0),
    ("superformula_n", 2.5),
    ("density", 40.0),
    ("line_length", 85.0),
    ("line_thickness", 0.0),
    ("center_width", 10.0),
    ("speed", 25.0),
    ("bar_length", 100.0),
    ("bar_thickness", 50.0),
    ("show_cut_line", 0.0),
    ("round_target", 0.0),
    ("central_base", 0.0),
    ("bar_type", 0.0),
    ("start_x", -100.0),
    ("start_y", 0.0),
    ("end_x", 100.0),
    ("end_y", 0.0),
    ("length_rate", 100.0),
    ("dash_length", 0.0),
    ("dash_gap", 6.0),
    ("cap", 0.0),
];

#[derive(Clone, Copy, Debug, Component, Serialize, Deserialize)]
pub struct ShapeParams {
    pub sides: u32,
    pub fill_color: [f32; 4],
    pub stroke_color: [f32; 4],
    pub stroke_width: f32,
    pub extrude_depth: f32,
    /// 図形の種類。0 は `sides` 角の多角形。
    pub figure: u8,
    pub figure_params: [f32; FIGURE_PARAMS.len()],
}

impl From<&ShapeParams> for zexium_schema::ShapeParams {
    fn from(value: &ShapeParams) -> Self {
        Self {
            sides: value.sides,
            fill_color: value.fill_color.to_vec(),
            stroke_color: value.stroke_color.to_vec(),
            stroke_width: value.stroke_width,
            extrude_depth: value.extrude_depth,
            figure: u32::from(value.figure),
            figure_params: value.figure_params.to_vec(),
        }
    }
}

impl TryFrom<&zexium_schema::ShapeParams> for ShapeParams {
    type Error = String;

    fn try_from(value: &zexium_schema::ShapeParams) -> Result<Self, Self::Error> {
        let mut fill_color = [0.0; 4];
        for (idx, v) in value.fill_color.iter().take(4).enumerate() {
            if let Some(slot) = fill_color.get_mut(idx) {
                *slot = *v;
            }
        }
        let mut stroke_color = [0.0; 4];
        for (idx, v) in value.stroke_color.iter().take(4).enumerate() {
            if let Some(slot) = stroke_color.get_mut(idx) {
                *slot = *v;
            }
        }
        // 図形の値を持たない保存データは既定値で補う。
        let mut figure_params = FIGURE_PARAMS.map(|(_, default)| default);
        for (slot, value) in figure_params.iter_mut().zip(&value.figure_params) {
            *slot = *value;
        }
        Ok(Self {
            figure: u8::try_from(value.figure).map_err(|_| "図形の種類が範囲外".to_string())?,
            figure_params,
            sides: value.sides,
            fill_color,
            stroke_color,
            stroke_width: value.stroke_width,
            extrude_depth: value.extrude_depth,
        })
    }
}

impl Default for ShapeParams {
    fn default() -> Self {
        Self {
            sides: 4,
            fill_color: [1.0, 1.0, 1.0, 1.0],
            stroke_color: [0.0, 0.0, 0.0, 0.0],
            stroke_width: 0.0,
            extrude_depth: 0.0,
            figure: 0,
            figure_params: FIGURE_PARAMS.map(|(_, default)| default),
        }
    }
}

impl ParamAccess for ShapeParams {
    fn get_param(&self, key: &str) -> Option<f32> {
        Some(match key {
            "sides" => self.sides.to_string().parse().unwrap_or(f32::MAX),
            "extrude_depth" => self.extrude_depth,
            "stroke_width" => self.stroke_width,
            "fill_r" => self.fill_color[0],
            "fill_g" => self.fill_color[1],
            "fill_b" => self.fill_color[2],
            "fill_a" => self.fill_color[3],
            "figure" => f32::from(self.figure),
            _ => {
                return FIGURE_PARAMS
                    .iter()
                    .zip(self.figure_params)
                    .find_map(|(&(name, _), value)| (name == key).then_some(value));
            }
        })
    }
    fn set_param(&mut self, key: &str, value: f32) -> bool {
        match key {
            "sides" => {
                self.sides = value
                    .max(3.0)
                    .round()
                    .to_string()
                    .parse()
                    .unwrap_or(u32::MAX);
            }
            "extrude_depth" => self.extrude_depth = value.max(0.0),
            "stroke_width" => self.stroke_width = value.max(0.0),
            "fill_r" => self.fill_color[0] = value,
            "fill_g" => self.fill_color[1] = value,
            "fill_b" => self.fill_color[2] = value,
            "fill_a" => self.fill_color[3] = value,
            "figure" => {
                self.figure = value
                    .max(0.0)
                    .round()
                    .to_string()
                    .parse()
                    .unwrap_or(u8::MAX);
            }
            _ => {
                let slot = FIGURE_PARAMS
                    .iter()
                    .zip(&mut self.figure_params)
                    .find(|((name, _), _)| *name == key);
                let Some((_, slot)) = slot else {
                    return false;
                };
                *slot = value;
            }
        }
        true
    }
}

#[derive(Clone, Debug, Default, Component, Serialize, Deserialize)]
pub struct PluginParams(pub HashMap<String, f32>);

#[derive(Clone, Debug, Default, Component, Serialize, Deserialize)]
pub struct KeyframeTracks(pub HashMap<String, Vec<crate::types::Keyframe>>);

impl KeyframeTracks {
    pub fn set_keyframe(
        &mut self,
        key: &str,
        frame: i32,
        value: f32,
        engine_id: String,
        engine_payload: Vec<u8>,
    ) {
        let track = self.0.entry(key.to_owned()).or_default();
        if let Some(existing) = track.iter_mut().find(|k| k.frame == frame) {
            existing.value = value;
            existing.engine_id = engine_id;
            existing.engine_payload = engine_payload;
            existing.edit_seq = crate::types::next_edit_seq();
        } else {
            track.push(crate::types::Keyframe::new(
                frame,
                value,
                engine_id,
                engine_payload,
            ));
            track.sort_by_key(|k| k.frame);
        }
    }

    pub fn remove_keyframe(&mut self, key: &str, frame: i32) {
        if let Some(track) = self.0.get_mut(key)
            && let Some(index) = track.index_of(frame)
        {
            let _ = track.remove_point(index);
        }
    }

    pub fn move_keyframe(&mut self, key: &str, old_frame: i32, new_frame: i32) -> bool {
        let Some(track) = self.0.get_mut(key) else {
            return false;
        };
        let Some(index) = track.index_of(old_frame) else {
            return false;
        };
        track.move_point(index, new_frame) == Ok(new_frame)
    }

    pub fn seed_start(&mut self, key: &str, start: i32, value: f32) {
        self.0
            .entry(key.to_owned())
            .or_default()
            .seed_start(start, value);
    }

    /// 開始点のみのトラックは定数なので、静的値へ追従させる。
    pub fn sync_constants(&mut self, params: &impl ParamAccess) {
        for (key, track) in &mut self.0 {
            if let ([point], Some(value)) = (track.as_mut_slice(), params.get_param(key))
                && point.value != value
            {
                point.value = value;
                point.edit_seq = crate::types::next_edit_seq();
            }
        }
    }

    pub fn bind_range(&mut self, start: i32, end: i32) {
        for track in self.0.values_mut() {
            track.bind_range(start, end);
        }
    }

    pub fn shift(&mut self, delta: i32) {
        for track in self.0.values_mut() {
            track.shift(delta);
        }
    }

    pub fn split_at(
        &mut self,
        split_frame: i32,
        fallback_for: impl Fn(&str) -> Option<f32>,
    ) -> (KeyframeTracks, HashMap<String, f32>) {
        let mut second = HashMap::new();
        let mut evaluated = HashMap::new();
        for (key, track) in &mut self.0 {
            let fallback = fallback_for(key).unwrap_or(0.0);
            evaluated.insert(key.clone(), track.evaluate(split_frame, fallback));
            let tail = track.split_at_frame(split_frame, fallback);
            if !tail.is_empty() {
                second.insert(key.clone(), tail);
            }
        }
        (KeyframeTracks(second), evaluated)
    }

    pub fn apply(&self, target: &mut impl ParamAccess, frame: i32) {
        for (key, track) in &self.0 {
            let Some(fallback) = target.get_param(key) else {
                continue;
            };
            target.set_param(key, track.evaluate(frame, fallback));
        }
    }
}

#[derive(Clone, Debug, Component, Serialize, Deserialize)]
pub struct MediaSource {
    pub path: std::path::PathBuf,
    pub kind: zexium_media_runtime::MediaKind,
    pub trim_in_frame: i64,
}
