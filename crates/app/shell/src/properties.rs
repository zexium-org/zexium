//! 選択中のオブジェクトの値を編集するパネル。

use std::collections::HashSet;

use contixion::widget::ScrollHost;
use contixion::widgets::ScrollViewState;
use contixion::widgets::view::View;
use zexium_actions::TrackRef;
use zexium_ecs::EcsWorld;
use zexium_foundation::track::Track;
use zexium_foundation::types::{Keyframe, Value};
use zexium_infra::localization::tr;
use zexium_shared_abi::COLOR_SUFFIXES;

use crate::app::Slot;
use crate::color::Hsv;
use crate::control::{Painter, Target};
use crate::curve::CurveEditor;
use crate::style::Rect;
use crate::surface::Part;

mod curve;
mod effects;
mod rows;
#[cfg(test)]
mod tests;
mod tracks;
mod write;

use effects::spec;
use write::static_value;
pub use write::{number_actions, set_actions};

const ROW: f32 = 24.0;
const GAP: f32 = 3.0;
const PAD: f32 = 8.0;
const NAME_W: f32 = 112.0;
const HEADER: f32 = 26.0;
const TRACK_H: f32 = 14.0;
/// 本文の欄の高さ。
const BODY_H: f32 = 96.0;
const CODE_H: f32 = 320.0;
/// contixion の彩度と明度の面の高さ。
const PICKER_H: f32 = 192.0;
const BLEND_MODES: [&str; 9] = [
    "Normal",
    "Add",
    "Multiply",
    "Screen",
    "Overlay",
    "Darken",
    "Lighten",
    "Difference",
    "Exclusion",
];

/// パネルが編集する値の所在。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Param {
    /// 中間点を持てる値。
    Track(TrackRef),
    /// 色。指すのは R チャンネルのトラック。
    Color(TrackRef),
    Group {
        id: usize,
        key: &'static str,
    },
    ClipTarget {
        id: usize,
        key: &'static str,
    },
    Blend(usize),
    Parent(usize),
    /// トラックマットの型にするオブジェクト。
    Matte(usize),
    MatteMode(usize),
    /// 優先順の書体名。`,` 区切り。
    Fonts(usize),
    Freeze(usize),
    /// 素材ファイルの場所。
    MediaPath(usize),
    SceneTarget(usize),
    Remap {
        id: usize,
        frame: i32,
    },
    /// テキストの本文。
    Body(usize),
    /// 中間点を持たないエフェクトの値。`path` はファイルの場所。
    Effect {
        id: usize,
        index: usize,
        key: String,
        path: bool,
    },
    EffectEnabled {
        id: usize,
        index: usize,
    },
    PluginBypass {
        id: usize,
        index: usize,
    },
    Plugin {
        id: usize,
        index: usize,
        param: u32,
    },
}

impl Param {
    /// 複数行の欄が属するオブジェクト。
    pub(crate) const fn area_object(&self) -> Option<usize> {
        match self {
            Self::Body(id) | Self::Effect { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// 複数行の欄の現在の本文。
    pub(crate) fn area_value(&self, world: &EcsWorld) -> Option<String> {
        match self {
            Self::Body(id) => world.get_text(*id).map(|text| text.text),
            Self::Effect { id, index, key, .. } => {
                let effect = world.effect_stack_of(*id).into_iter().nth(*index)?;
                match &effect.params.get(key)?.static_value {
                    Value::Text(text) => Some(text.clone()),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// 複数行の欄の高さ。
    pub(crate) const fn area_height(&self) -> f32 {
        match self {
            Self::Body(_) => BODY_H,
            _ => CODE_H,
        }
    }

    /// 文字入力を数として読む値か。
    pub(crate) const fn is_numeric(&self) -> bool {
        !matches!(
            self,
            Self::Fonts(_)
                | Self::MediaPath(_)
                | Self::Body(_)
                | Self::Effect { .. }
                | Self::Color(_)
        )
    }
}

pub fn object_track(id: usize, key: &str) -> TrackRef {
    TrackRef::Object {
        id,
        key: key.to_owned(),
    }
}

/// 色の R チャンネルのトラックから、R, G, B, A の 4 本を作る。
fn channels(red: &TrackRef) -> [TrackRef; 4] {
    COLOR_SUFFIXES.map(|suffix| {
        let mut track = red.clone();
        let (TrackRef::Object { key, .. } | TrackRef::Effect { key, .. }) = &mut track;
        let base = key.strip_suffix(COLOR_SUFFIXES[0]).unwrap_or(key);
        *key = format!("{base}{suffix}");
        track
    })
}

/// 区間の開始色と、補間があれば終了色。
fn color_ends(world: &EcsWorld, red: &TrackRef) -> Option<([f32; 4], Option<[f32; 4]>)> {
    let [r, g, b, a] = channels(red).map(|track| ends(world, &track));
    let (r, g, b, a) = (r?, g?, b?, a?);
    let start = [r.0, g.0, b.0, a.0];
    let end = r.1.map(|to| {
        [
            to,
            g.1.unwrap_or(g.0),
            b.1.unwrap_or(b.0),
            a.1.unwrap_or(a.0),
        ]
    });
    Some((start, end))
}

const fn owner(target: &TrackRef) -> usize {
    match target {
        TrackRef::Object { id, .. } | TrackRef::Effect { id, .. } => *id,
    }
}

pub fn keys(world: &EcsWorld, target: &TrackRef) -> Vec<Keyframe> {
    match target {
        TrackRef::Object { id, key } => world.get_keyframes(*id, key),
        TrackRef::Effect { id, index, key } => world.get_effect_keyframes(*id, *index, key),
    }
}

/// オブジェクトの (開始, 終了) フレーム。
pub fn span(world: &EcsWorld, id: usize) -> Option<(i32, i32)> {
    let id = i32::try_from(id).ok()?;
    world
        .get_timeline_objects()
        .iter()
        .find(|object| object.id == id)
        .map(|object| (object.start_frame, object.end_frame))
}

/// `frame` を含む区間の始点の添字。
pub fn section(keys: &Vec<Keyframe>, frame: i32) -> usize {
    keys.locate(frame).map_or(0, |location| location.section)
}

/// 現在の区間の開始値と、補間があれば終了値。
pub fn ends(world: &EcsWorld, target: &TrackRef) -> Option<(f32, Option<f32>)> {
    let keys = keys(world, target);
    let at = section(&keys, world.current_frame());
    match keys.get(at) {
        Some(key) => Some((key.value, keys.get(at + 1).map(|next| next.value))),
        None => Some((static_value(world, target)?, None)),
    }
}

pub const fn zexium_easing_id() -> &'static str {
    "zexium-easing-standard"
}

pub use curve::{APPLY_MODES, JOINTS, function_names};

/// パネルの表示状態。
#[derive(Default)]
pub struct Properties {
    pub(crate) scroll: ScrollViewState,
    closed: HashSet<String>,
    picker: Option<OpenColor>,
}

/// 開いている色の選択欄。
#[derive(Debug, Clone)]
struct OpenColor {
    red: TrackRef,
    end: bool,
    hsv: Hsv,
}

impl Properties {
    pub(crate) fn toggle(&mut self, section: String) {
        if !self.closed.remove(&section) {
            self.closed.insert(section);
        }
    }

    /// 同じ欄なら閉じ、別の欄なら開き直す。
    pub(crate) fn toggle_color(&mut self, red: TrackRef, end: bool) {
        let open = self
            .picker
            .as_ref()
            .is_some_and(|open| open.red == red && open.end == end);
        self.picker = (!open).then(|| OpenColor {
            red,
            end,
            hsv: Hsv::default(),
        });
    }

    /// 選んだ HSV を覚える。灰色では色相を色から戻せないため。
    pub(crate) const fn pick(&mut self, hsv: Hsv) {
        if let Some(open) = &mut self.picker {
            open.hsv = hsv;
        }
    }

    pub(crate) fn view(
        &mut self,
        painter: &mut Painter,
        world: &EcsWorld,
        curve: Option<(&CurveEditor, &[(String, String)])>,
        [x, y, w, h]: Rect,
    ) -> View {
        let style = painter.style;
        let body_tag = painter.surface.tag(Part::PropertiesBody);
        let mut rows = Rows {
            lines: Vec::new(),
            painter,
            world,
            closed: &self.closed,
            picker: &mut self.picker,
            width: PAD.mul_add(-2.0, w),
        };
        let mut ids: Vec<usize> = world.selected_ids().iter().copied().collect();
        ids.sort_unstable();
        match ids.as_slice() {
            _ if curve.is_some() => {
                if let Some((editor, presets)) = &curve {
                    rows.curve(editor, presets);
                }
            }
            [] => rows.caption(tr("オブジェクトを選択してください")),
            [id] => rows.object(*id),
            many => rows.caption(format!("{} {}", many.len(), tr("個のオブジェクトを選択中"))),
        }
        let content = View::column()
            .width(w)
            .gap(GAP)
            .pad_all(PAD)
            .with_all(rows.lines)
            .target(body_tag);
        let host = ScrollHost::embedded(Slot::PropertiesScroll);
        let scroll = self
            .scroll
            .view_with(style.theme, style.scale, [w, h], content, |part| {
                host.tag(part)
            });
        View::boxed()
            .size(w, h)
            .fill(style.panel())
            .with(scroll)
            .at(x, y)
    }
}

/// 縦に積む行。
struct Rows<'a, 'p> {
    painter: &'a mut Painter<'p>,
    world: &'a EcsWorld,
    closed: &'a HashSet<String>,
    picker: &'a mut Option<OpenColor>,
    lines: Vec<View>,
    width: f32,
}

const fn param(param: Param) -> Target {
    Target::Param { param, end: false }
}
