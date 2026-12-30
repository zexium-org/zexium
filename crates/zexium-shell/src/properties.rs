//! 選択中のオブジェクトの値を編集するパネル。

use std::collections::HashSet;

use contixion::icons::IconName;
use contixion::widget::ScrollHost;
use contixion::widgets::ScrollViewState;
use contixion::widgets::view::View;
use zexium_actions::{AnyAction, EffectValue, PropertyAction, TrackRef};
use zexium_ecs::EcsWorld;
use zexium_ecs::components::ParamAccess;
use zexium_ecs::object_schema::{
    AUDIO_SCHEMA, CLIP_TARGET_SCHEMA, ColorParamSchema, GROUP_CONTROL_SCHEMA, ParamSchema,
    SHAPE_COLOR_SCHEMA, SHAPE_SCHEMA, TEXT_COLOR_SCHEMA, TEXT_SCHEMA, TRANSFORM_SCHEMA, is_visible,
    resolve_range,
};
use zexium_ecs::track::Track;
use zexium_ecs::types::{EffectInstance, Keyframe, Value};
use zexium_infra::localization::{effect_name, effect_param_label, tr};
use zexium_shared_abi::{COLOR_SUFFIXES, ParamKind, ParamRowOwned};

use crate::app::Slot;
use crate::color::{Hsv, from_hex, to_hex};
use crate::command::{Command, Pick};
use crate::control::{Choice, NumberSpec, Painter, Setting, Target};
use crate::dialog::DialogKind;
use crate::style::Rect;
use crate::surface::Part;
use crate::widgets::ColorDrag;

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
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Param {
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
    /// 優先順の書体名。`,` 区切り。
    Fonts(usize),
    Freeze(usize),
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
            Self::Fonts(_) | Self::Body(_) | Self::Effect { .. } | Self::Color(_)
        )
    }
}

pub(crate) fn object_track(id: usize, key: &str) -> TrackRef {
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

pub(crate) fn keys(world: &EcsWorld, target: &TrackRef) -> Vec<Keyframe> {
    match target {
        TrackRef::Object { id, key } => world.get_keyframes(*id, key),
        TrackRef::Effect { id, index, key } => world.get_effect_keyframes(*id, *index, key),
    }
}

/// 中間点を使わないときの値。
fn static_value(world: &EcsWorld, target: &TrackRef) -> Option<f32> {
    match target {
        TrackRef::Object { id, key } => world
            .get_transform(*id)
            .and_then(|p| p.get_param(key))
            .or_else(|| world.get_text(*id).and_then(|p| p.get_param(key)))
            .or_else(|| world.get_shape(*id).and_then(|p| p.get_param(key)))
            .or_else(|| world.get_audio_params(*id).and_then(|p| p.get_param(key))),
        TrackRef::Effect { id, index, key } => {
            match world
                .effect_stack_of(*id)
                .get(*index)?
                .params
                .get(key)?
                .static_value
            {
                Value::Number(value) => Some(value),
                _ => None,
            }
        }
    }
}

/// オブジェクトの (開始, 終了) フレーム。
pub(crate) fn span(world: &EcsWorld, id: usize) -> Option<(i32, i32)> {
    let id = i32::try_from(id).ok()?;
    world
        .get_timeline_objects()
        .iter()
        .find(|object| object.id == id)
        .map(|object| (object.start_frame, object.end_frame))
}

/// `frame` を含む区間の始点の添字。
pub(crate) fn section(keys: &Vec<Keyframe>, frame: i32) -> usize {
    keys.locate(frame).map_or(0, |location| location.section)
}

/// 現在の区間の開始値と、補間があれば終了値。
pub(crate) fn ends(world: &EcsWorld, target: &TrackRef) -> Option<(f32, Option<f32>)> {
    let keys = keys(world, target);
    let at = section(&keys, world.current_frame());
    match keys.get(at) {
        Some(key) => Some((key.value, keys.get(at + 1).map(|next| next.value))),
        None => Some((static_value(world, target)?, None)),
    }
}

/// `target` の区間の開始値 (`end` なら終了値) を `value` にする編集。
pub(crate) fn number_actions(
    world: &EcsWorld,
    target: &TrackRef,
    end: bool,
    value: f32,
) -> Vec<AnyAction> {
    let keys = keys(world, target);
    let at = section(&keys, world.current_frame());
    let set = |frame, engine_id: &str, payload: &[u8]| {
        AnyAction::Property(PropertyAction::SetKeyframe {
            target: target.clone(),
            frame,
            value,
            engine_id: engine_id.to_owned(),
            engine_payload: payload.to_vec(),
        })
    };
    if let Some(key) = keys.get(at + usize::from(end)) {
        return vec![set(key.frame, &key.engine_id, &key.engine_payload)];
    }
    if !end {
        return static_action(world, target, value).into_iter().collect();
    }
    let (Some((clip_start, clip_end)), Some(base_value)) =
        (span(world, owner(target)), static_value(world, target))
    else {
        return Vec::new();
    };
    let seed = keys.is_empty().then(|| {
        AnyAction::Property(PropertyAction::SeedKeyframeTrack {
            target: target.clone(),
            clip_start,
            base_value,
        })
    });
    seed.into_iter()
        .chain([set(clip_end, zexium_easing_id(), &[])])
        .collect()
}

pub(crate) const fn zexium_easing_id() -> &'static str {
    "zexium-easing-standard"
}

fn static_action(world: &EcsWorld, target: &TrackRef, value: f32) -> Option<AnyAction> {
    let action = match target.clone() {
        TrackRef::Effect { id, index, key } => PropertyAction::SetEffectParam {
            id,
            index,
            key,
            value: EffectValue::Number(value),
        },
        TrackRef::Object { id, key } => {
            let has = |found: Option<f32>| found.is_some();
            if has(world.get_transform(id).and_then(|p| p.get_param(&key))) {
                PropertyAction::SetTransformParam { id, key, value }
            } else if has(world.get_text(id).and_then(|p| p.get_param(&key))) {
                PropertyAction::SetTextParam { id, key, value }
            } else if has(world.get_shape(id).and_then(|p| p.get_param(&key))) {
                PropertyAction::SetShapeParam { id, key, value }
            } else {
                let mut audio = world.get_audio_params(id)?;
                match key.as_str() {
                    "volume" => audio.volume = value,
                    "pan" => audio.pan = value,
                    "mute" => audio.mute = value > 0.5,
                    _ => return None,
                }
                PropertyAction::SetAudioParams {
                    id,
                    volume: audio.volume,
                    pan: audio.pan,
                    mute: audio.mute,
                }
            }
        }
    };
    Some(AnyAction::Property(action))
}

/// `param` へ `setting` を入れる編集。
pub(crate) fn set_actions(
    world: &EcsWorld,
    param: &Param,
    end: bool,
    setting: Setting,
) -> Vec<AnyAction> {
    let number = match &setting {
        Setting::Number(value) => *value,
        Setting::Toggle(on) => f64::from(u8::from(*on)),
        Setting::Choice(index) => *index as f64,
        Setting::Text(_) | Setting::Color(_) => 0.0,
    };
    let value = number as f32;
    let action = match param.clone() {
        Param::Track(target) => return number_actions(world, &target, end, value),
        Param::Color(red) => {
            let color = match setting {
                Setting::Color(color) => Some(color),
                Setting::Text(text) => from_hex(&text),
                _ => None,
            };
            let Some(color) = color else {
                return Vec::new();
            };
            return channels(&red)
                .iter()
                .zip(color)
                .flat_map(|(track, value)| number_actions(world, track, end, value))
                .collect();
        }
        Param::Group { id, key } => PropertyAction::SetGroupControlParam {
            id,
            key: key.to_owned(),
            value,
        },
        Param::ClipTarget { id, key } => PropertyAction::SetClipTargetParam {
            id,
            key: key.to_owned(),
            value,
        },
        Param::Blend(id) => PropertyAction::SetBlendMode {
            id,
            mode: BLEND_MODES[(number as usize).min(BLEND_MODES.len() - 1)].to_owned(),
        },
        Param::Fonts(id) => {
            let Setting::Text(text) = setting else {
                return Vec::new();
            };
            PropertyAction::SetTextFontStack {
                id,
                stack: text
                    .split(',')
                    .map(|name| name.trim().to_owned())
                    .filter(|name| !name.is_empty())
                    .collect(),
            }
        }
        Param::Body(id) => {
            let (Setting::Text(text), Some(content)) = (setting, world.get_text(id)) else {
                return Vec::new();
            };
            PropertyAction::SetText {
                id,
                text,
                font_size: content.font_size,
            }
        }
        Param::Freeze(id) => PropertyAction::SetTimeRemap {
            id,
            freeze_frame: match setting {
                Setting::Toggle(true) => Some(world.current_frame()),
                Setting::Toggle(false) => None,
                _ => Some(number as i32),
            },
            keyframes: remap_keys(world, id),
        },
        Param::Remap { id, frame } => {
            let mut keyframes = remap_keys(world, id);
            match keyframes.iter_mut().find(|(at, _)| *at == frame) {
                Some(key) => key.1 = value,
                None => keyframes.push((frame, value)),
            }
            // 切り替えの解除は、その点の削除。
            if setting == Setting::Toggle(false) {
                keyframes.retain(|(at, _)| *at != frame);
            }
            PropertyAction::SetTimeRemap {
                id,
                freeze_frame: world.time_remap_of(id).freeze_frame,
                keyframes,
            }
        }
        Param::Effect {
            id,
            index,
            key,
            path,
        } => PropertyAction::SetEffectParam {
            id,
            index,
            key,
            value: match setting {
                Setting::Number(_) => EffectValue::Number(value),
                Setting::Toggle(on) => EffectValue::Bool(on),
                Setting::Choice(index) => EffectValue::Enum(index as u32),
                Setting::Text(text) if path => EffectValue::FilePath(text),
                Setting::Text(text) => EffectValue::Text(text),
                Setting::Color(_) => return Vec::new(),
            },
        },
        Param::EffectEnabled { id, index } => PropertyAction::SetEffectEnabled {
            id,
            index,
            enabled: setting == Setting::Toggle(true),
        },
        Param::PluginBypass { id, index } => PropertyAction::SetAudioPluginBypass {
            id,
            index,
            bypass: setting != Setting::Toggle(true),
        },
        Param::Plugin { id, index, param } => PropertyAction::SetAudioPluginParam {
            id,
            index,
            param_id: param,
            value: number,
        },
    };
    vec![AnyAction::Property(action)]
}

fn remap_keys(world: &EcsWorld, id: usize) -> Vec<(i32, f32)> {
    world
        .time_remap_of(id)
        .keyframes
        .iter()
        .map(|key| (key.frame, key.value))
        .collect()
}

/// パネルの表示状態。
#[derive(Default)]
pub(crate) struct Properties {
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
    pub(crate) fn pick(&mut self, hsv: Hsv) {
        if let Some(open) = &mut self.picker {
            open.hsv = hsv;
        }
    }

    pub(crate) fn view(
        &mut self,
        painter: &mut Painter,
        world: &EcsWorld,
        [x, y, w, h]: Rect,
    ) -> View {
        let style = painter.style;
        let body_tag = painter.surface.tag(Part::PropertiesBody);
        let mut rows = Rows {
            rows: Vec::new(),
            painter,
            world,
            closed: &self.closed,
            picker: &mut self.picker,
            width: w - PAD * 2.0,
        };
        let mut ids: Vec<usize> = world.selected_ids().iter().copied().collect();
        ids.sort_unstable();
        match ids.as_slice() {
            [] => rows.caption(tr("オブジェクトを選択してください")),
            [id] => rows.object(*id),
            many => rows.caption(format!("{} {}", many.len(), tr("個のオブジェクトを選択中"))),
        }
        let content = View::column()
            .width(w)
            .gap(GAP)
            .pad_all(PAD)
            .with_all(rows.rows)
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
    rows: Vec<View>,
    width: f32,
}

impl Rows<'_, '_> {
    fn row(&mut self, h: f32, build: impl FnOnce(&mut Painter, f32) -> View) {
        let row = build(self.painter, self.width);
        self.rows.push(View::boxed().size(self.width, h).with(row));
    }

    fn caption(&mut self, text: String) {
        self.row(ROW, |p, w| p.caption(text, [w, ROW]));
    }

    /// 見出し。開いていれば `true`。
    fn header(&mut self, key: &str, title: String) -> bool {
        let open = !self.closed.contains(key);
        self.row(HEADER, |p, w| {
            let style = p.style;
            let header = p.disclosure(key.to_owned(), title, open, style.text());
            View::row()
                .size(w, HEADER)
                .fill(style.raised())
                .radius(3.0)
                .align_center()
                .pad_x(6.0)
                .with(header)
        });
        open
    }

    fn labeled(&mut self, label: String, build: impl FnOnce(&mut Painter, [f32; 2]) -> View) {
        self.row(ROW, |p, w| {
            View::row()
                .size(w, ROW)
                .with(p.caption(label, [NAME_W, ROW]))
                .with(build(p, [w - NAME_W, ROW]))
        });
    }

    fn object(&mut self, id: usize) {
        let world = self.world;
        let project = world.get_project();
        let stage = [project.width as f32, project.height as f32];
        if world.get_transform(id).is_some() && self.header("transform", tr("変形")) {
            self.schema(id, TRANSFORM_SCHEMA, stage);
        }
        if let Some(text) = world.get_text(id)
            && self.header("text", tr("テキスト"))
        {
            let body = Param::Body(id);
            self.row(BODY_H, |p, w| {
                p.multiline(body, text.text.clone(), [w, BODY_H])
            });
            let fonts = text.font_family_stack.join(", ");
            self.labeled(tr("フォント"), |p, size| {
                p.text(param(Param::Fonts(id)), fonts, size)
            });
            self.schema(id, TEXT_SCHEMA, stage);
            self.colors(id, TEXT_COLOR_SCHEMA);
        }
        if world.get_shape(id).is_some() && self.header("shape", tr("図形")) {
            self.schema(id, SHAPE_SCHEMA, stage);
            self.colors(id, SHAPE_COLOR_SCHEMA);
        }
        if world.is_audio_object(id) && self.header("audio", tr("オーディオ")) {
            self.schema(id, AUDIO_SCHEMA, stage);
        }
        if let Some(control) = world.get_group_control(id)
            && self.header("group", tr("グループ制御"))
        {
            self.plain(GROUP_CONTROL_SCHEMA, stage, &control, |key| Param::Group {
                id,
                key,
            });
        }
        if !world.is_audio_object(id) && self.header("compositing", tr("合成")) {
            let mode = format!("{:?}", world.blend_mode_of(id));
            let choice = Choice {
                options: BLEND_MODES.map(tr).to_vec(),
                selected: BLEND_MODES
                    .iter()
                    .position(|name| *name == mode)
                    .unwrap_or(0),
            };
            self.labeled(tr("合成モード"), |p, size| {
                p.choice(param(Param::Blend(id)), choice, size)
            });
            let target = world.get_clip_target(id);
            let schema = if target.enabled {
                CLIP_TARGET_SCHEMA
            } else {
                &CLIP_TARGET_SCHEMA[..1]
            };
            self.plain(schema, stage, &target, |key| Param::ClipTarget { id, key });
        }
        if self.header("remap", tr("タイムリマップ")) {
            self.time_remap(id);
        }
        self.effects(id);
        if world.is_audio_object(id) {
            self.plugins(id);
        }
    }

    fn colors(&mut self, id: usize, schema: &[ColorParamSchema]) {
        for color in schema {
            self.color(object_track(id, color.keys[0]), tr(color.label));
        }
    }

    /// 開始色・名前 (イージング)・終了色の行。見本を押すと下へ選択欄が開く。
    fn color(&mut self, red: TrackRef, label: String) {
        let world = self.world;
        let Some((start, end)) = color_ends(world, &red) else {
            return;
        };
        self.row(ROW, |p, w| {
            let side = [(w - NAME_W) / 2.0 - 4.0, ROW];
            let pick = |end| Command::PickColor {
                target: red.clone(),
                end,
            };
            let from = p.swatch(start, pick(false), side);
            let to = p.swatch(end.unwrap_or(start), pick(true), side);
            let name = p.button(
                label,
                Command::EasingMenu(red.clone()),
                [NAME_W, ROW],
                end.is_some(),
            );
            View::row()
                .size(w, ROW)
                .gap(4.0)
                .with(from)
                .with(name)
                .with(to.opacity(if end.is_some() { 1.0 } else { 0.45 }))
        });
        let keys = keys(world, &red);
        if let (2.., Some(span)) = (keys.len(), span(world, owner(&red))) {
            self.track(&red, &keys, span);
        }
        let Some(open) = self.picker.as_mut().filter(|open| open.red == red) else {
            return;
        };
        let at_end = open.end;
        let color = if at_end { end.unwrap_or(start) } else { start };
        let [r, g, b, alpha] = color;
        open.hsv = open.hsv.matching([r, g, b]);
        let drag = ColorDrag {
            target: Target::Param {
                param: Param::Color(red.clone()),
                end: at_end,
            },
            hsv: open.hsv,
            alpha,
        };
        self.picker_rows(red, at_end, color, drag);
    }

    /// 彩度と明度の面、色相の帯、不透明度と 16 進表記。
    fn picker_rows(&mut self, red: TrackRef, end: bool, color: [f32; 4], drag: ColorDrag) {
        let area = drag.clone();
        self.row(PICKER_H, |p, _| p.color_area(area));
        self.row(ROW + GAP, |p, _| p.hue_slider(drag));
        let [_, _, _, alpha_track] = channels(&red);
        self.row(ROW, |p, w| {
            let half = [w / 2.0 - 2.0, ROW];
            let alpha = p.number(
                Target::Param {
                    param: Param::Track(alpha_track),
                    end,
                },
                spec(color[3], 0.0, 1.0, false),
                half,
            );
            let hex = p.text(
                Target::Param {
                    param: Param::Color(red),
                    end,
                },
                to_hex(color),
                half,
            );
            View::row().size(w, ROW).gap(4.0).with(alpha).with(hex)
        });
    }

    fn schema(&mut self, id: usize, schema: &[ParamSchema], stage: [f32; 2]) {
        let world = self.world;
        let value = |key: &str| ends(world, &object_track(id, key)).map_or(0.0, |(start, _)| start);
        for row in schema.iter().filter(|row| is_visible(row, value)) {
            let target = object_track(id, row.key);
            if row.kind == ParamKind::Float {
                let (min, max) = resolve_range(row.range, stage[0], stage[1]);
                self.animated(target, tr(row.label), min, max);
            } else if row.kind != ParamKind::Text {
                self.flat(row, stage, value(row.key), Param::Track(target));
            }
        }
    }

    /// 中間点を持たない値の一覧。
    fn plain(
        &mut self,
        schema: &[ParamSchema],
        stage: [f32; 2],
        params: &impl ParamAccess,
        make: impl Fn(&'static str) -> Param,
    ) {
        let value = |key: &str| params.get_param(key).unwrap_or(0.0);
        for row in schema.iter().filter(|row| is_visible(row, value)) {
            self.flat(row, stage, value(row.key), make(row.key));
        }
    }

    fn flat(&mut self, row: &ParamSchema, stage: [f32; 2], value: f32, to: Param) {
        let target = param(to);
        match row.kind {
            ParamKind::Bool | ParamKind::CheckSection => {
                self.labeled(tr(row.label), |p, size| p.toggle(target, value > 0.5, size));
            }
            ParamKind::Enum => {
                let choice = Choice {
                    options: row.enum_options.iter().map(|name| tr(name)).collect(),
                    selected: value.max(0.0) as usize,
                };
                self.labeled(tr(row.label), |p, size| p.choice(target, choice, size));
            }
            _ => {
                let (min, max) = resolve_range(row.range, stage[0], stage[1]);
                let whole = row.key.starts_with("layer_count") || row.key == "camera_target_layer";
                let spec = spec(value, min, max, whole);
                self.labeled(tr(row.label), |p, size| p.number(target, spec, size));
            }
        }
    }

    /// 開始値・名前 (イージング)・終了値の行と、中間点の帯。
    fn animated(&mut self, target: TrackRef, label: String, min: f32, max: f32) {
        let world = self.world;
        let Some((start, end)) = ends(world, &target) else {
            return;
        };
        self.row(ROW, |p, w| {
            let side = [(w - NAME_W) / 2.0 - 4.0, ROW];
            let field = |end| Target::Param {
                param: Param::Track(target.clone()),
                end,
            };
            let from = p.number(field(false), spec(start, min, max, false), side);
            let to = p.number(
                field(true),
                spec(end.unwrap_or(start), min, max, false),
                side,
            );
            let name = p.button(
                label,
                Command::EasingMenu(target.clone()),
                [NAME_W, ROW],
                end.is_some(),
            );
            View::row()
                .size(w, ROW)
                .gap(4.0)
                .with(from)
                .with(name)
                .with(to.opacity(if end.is_some() { 1.0 } else { 0.45 }))
        });
        let keys = keys(world, &target);
        if let (2.., Some(span)) = (keys.len(), span(world, owner(&target))) {
            self.track(&target, &keys, span);
        }
    }

    fn track(&mut self, target: &TrackRef, keys: &[Keyframe], span: (i32, i32)) {
        let frame = self.world.current_frame();
        self.row(TRACK_H, |p, w| {
            let style = p.style;
            let bar = [PAD, w - TRACK_H];
            let x = |frame: i32| {
                let ratio = (frame - span.0) as f32 / (span.1 - span.0).max(1) as f32;
                ratio.clamp(0.0, 1.0) * bar[1]
            };
            let track = View::boxed()
                .size(w, TRACK_H)
                .with(
                    View::boxed()
                        .size(bar[1], 2.0)
                        .fill(style.hover())
                        .at(TRACK_H / 2.0, TRACK_H / 2.0 - 1.0),
                )
                .with(
                    View::boxed()
                        .size(1.0, TRACK_H)
                        .fill(style.accent())
                        .at(x(frame) + TRACK_H / 2.0, 0.0),
                )
                .target(p.surface.tag(Part::Track {
                    target: target.clone(),
                    span,
                    bar,
                }));
            keys.iter().fold(track, |track, key| {
                track.with(
                    View::boxed()
                        .size(8.0, 8.0)
                        .radius(4.0)
                        .fill(style.text())
                        .at(x(key.frame) + TRACK_H / 2.0 - 4.0, 3.0)
                        .target(p.surface.tag(Part::Key {
                            target: target.clone(),
                            span,
                            bar,
                            frame: key.frame,
                        })),
                )
            })
        });
    }

    fn time_remap(&mut self, id: usize) {
        let remap = self.world.time_remap_of(id);
        let last = self.world.total_frames();
        let toggle = param(Param::Freeze(id));
        self.labeled(tr("フレームを固定"), |p, [w, h]| {
            let value = remap.freeze_frame.map(|frame| {
                p.number(
                    toggle.clone(),
                    NumberSpec::integer(frame.into(), 0, last.into()),
                    [w - h, h],
                )
            });
            View::row()
                .size(w, h)
                .with(p.toggle(toggle.clone(), remap.freeze_frame.is_some(), [w, h]))
                .with_all(value)
        });
        for key in &remap.keyframes {
            let target = param(Param::Remap {
                id,
                frame: key.frame,
            });
            let value = NumberSpec::integer(key.value as i64, 0, last.into());
            self.labeled(format!("{} f", key.frame), |p, [w, h]| {
                let remove = Command::Set(target.clone(), Setting::Toggle(false));
                View::row()
                    .size(w, h)
                    .with(p.number(target, value, [w - h, h]))
                    .with(p.icon(IconName::Delete, remove, [h, h], false))
            });
        }
        let frame = self.world.current_frame();
        let add = Command::Set(
            param(Param::Remap { id, frame }),
            Setting::Number(f64::from(frame)),
        );
        self.row(ROW, |p, w| {
            p.button(tr("現在位置に点を追加"), add, [w, ROW], false)
        });
    }

    /// 重ねた要素 (エフェクト・音声プラグイン) の見出し。開いていれば `true`。
    fn stacked(&mut self, name: String, enabled: bool, to: Param, menu: Command) -> bool {
        let section = format!("{menu:?}");
        let open = !self.closed.contains(&section);
        self.row(ROW, |p, w| {
            let style = p.style;
            let color = if enabled { style.text() } else { style.sub() };
            View::row()
                .size(w, ROW)
                .fill(style.raised())
                .radius(3.0)
                .align_center()
                .with(p.toggle(param(to), enabled, [ROW, ROW]))
                .with(
                    View::clip()
                        .size(w - ROW * 2.0, ROW)
                        .with(p.disclosure(section, name, open, color)),
                )
                .with(p.icon(IconName::More, menu, [ROW, ROW], false))
        });
        open
    }

    fn effects(&mut self, id: usize) {
        if !self.header("effects", tr("エフェクト")) {
            return;
        }
        let effects = self.world.effect_stack_of(id);
        for (index, effect) in effects.iter().enumerate() {
            let plugin = zexium_effects::loader::by_id(&effect.effect_id);
            let name = plugin
                .as_ref()
                .map_or_else(|| effect.effect_id.clone(), |p| effect_name(p.name()));
            let menu = Command::StackMenu {
                id,
                index,
                count: effects.len(),
                plugin: false,
            };
            let open = self.stacked(
                name,
                effect.enabled,
                Param::EffectEnabled { id, index },
                menu,
            );
            if let (true, Some(plugin)) = (open, plugin) {
                self.effect_params(id, index, effect, &plugin.param_schema());
            }
        }
        self.row(ROW, |p, w| {
            let add = Command::Dialog(DialogKind::AddEffect(id));
            p.button(tr("エフェクトを追加"), add, [w, ROW], false)
        });
    }

    fn effect_params(
        &mut self,
        id: usize,
        index: usize,
        effect: &EffectInstance,
        schema: &[ParamRowOwned],
    ) {
        let mut open = true;
        for row in schema {
            let label = effect_param_label(&row.label);
            if row.kind == ParamKind::Group {
                open = self.header(&format!("{id}/{index}/{}", row.label), label);
                continue;
            }
            if !open {
                continue;
            }
            let value = effect.params.get(&row.key).map(|param| &param.static_value);
            let to = |path| {
                param(Param::Effect {
                    id,
                    index,
                    key: row.key.clone(),
                    path,
                })
            };
            let text = match value {
                Some(Value::Text(text) | Value::FilePath(text)) => text.clone(),
                _ => String::new(),
            };
            match row.kind {
                // 色は R の行で 4 チャンネルをまとめて表示する。
                ParamKind::Color => {
                    if row.key.ends_with(COLOR_SUFFIXES[0]) {
                        let red = TrackRef::Effect {
                            id,
                            index,
                            key: row.key.clone(),
                        };
                        self.color(red, label);
                    }
                }
                ParamKind::Float => {
                    let track = TrackRef::Effect {
                        id,
                        index,
                        key: row.key.clone(),
                    };
                    self.animated(track, label, row.min, row.max);
                }
                ParamKind::Bool | ParamKind::CheckSection => {
                    let on = match value {
                        Some(Value::Bool(on)) => *on,
                        _ => row.default_float != 0.0,
                    };
                    self.labeled(label, |p, size| p.toggle(to(false), on, size));
                }
                ParamKind::Enum => {
                    let choice = Choice {
                        options: row
                            .enum_options
                            .iter()
                            .map(|name| effect_param_label(name))
                            .collect(),
                        selected: match value {
                            Some(Value::Enum(index)) => *index as usize,
                            _ => row.default_float as usize,
                        },
                    };
                    self.labeled(label, |p, size| p.choice(to(false), choice, size));
                }
                ParamKind::Text => {
                    let code = Param::Effect {
                        id,
                        index,
                        key: row.key.clone(),
                        path: false,
                    };
                    self.caption(label);
                    self.row(CODE_H, |p, w| p.multiline(code, text, [w, CODE_H]));
                }
                ParamKind::FilePath | ParamKind::Folder => {
                    self.labeled(label, |p, [w, h]| {
                        let pick = Command::Pick(Pick::Path {
                            target: to(true),
                            folder: row.kind == ParamKind::Folder,
                        });
                        View::row()
                            .size(w, h)
                            .with(p.text(to(true), text, [w - h, h]))
                            .with(p.icon(IconName::FolderOpen, pick, [h, h], false))
                    });
                }
                ParamKind::Button if row.key == "analyze" => {
                    let analyze = Command::Track { id, index };
                    self.row(ROW, |p, w| p.button(label, analyze, [w, ROW], false));
                }
                _ => {}
            }
        }
    }

    fn plugins(&mut self, id: usize) {
        if !self.header("plugins", tr("音声プラグイン")) {
            return;
        }
        let chain = self.world.get_plugin_chain(id).unwrap_or_default();
        for (index, plugin) in chain.iter().enumerate() {
            let name = zexium_audio::plugin_registry::find_by_id_or_path(&plugin.plugin_id)
                .map_or_else(|| plugin.plugin_id.clone(), |entry| entry.name);
            let menu = Command::StackMenu {
                id,
                index,
                count: chain.len(),
                plugin: true,
            };
            if !self.stacked(
                name,
                !plugin.bypass,
                Param::PluginBypass { id, index },
                menu,
            ) {
                continue;
            }
            for info in &plugin.param_info {
                let target = param(Param::Plugin {
                    id,
                    index,
                    param: info.id,
                });
                let spec = NumberSpec {
                    value: plugin.params.get(&info.id).copied().unwrap_or(info.default),
                    min: info.min,
                    max: info.max,
                    decimals: 3,
                };
                self.labeled(info.name.clone(), |p, size| p.number(target, spec, size));
            }
        }
        self.row(ROW, |p, w| {
            let add = Command::Dialog(DialogKind::AddPlugin(id));
            p.button(tr("音声プラグインを追加"), add, [w, ROW], false)
        });
    }
}

const fn param(param: Param) -> Target {
    Target::Param { param, end: false }
}

fn spec(value: f32, min: f32, max: f32, whole: bool) -> NumberSpec {
    let span = max - min;
    NumberSpec {
        value: value.into(),
        min: min.into(),
        max: max.into(),
        decimals: if whole {
            0
        } else if span <= 10.0 {
            3
        } else {
            1
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Param, channels, color_ends, ends, keys, number_actions, object_track, set_actions,
    };
    use crate::control::Setting;
    use crate::fixture::with_text as workspace;
    use zexium_actions::{AnyAction, PropertyAction};
    use zexium_session::Workspace;

    fn apply(workspace: &mut Workspace, actions: Vec<AnyAction>) {
        assert!(!actions.is_empty());
        for action in actions {
            workspace.apply(action).unwrap();
        }
    }

    #[test]
    fn end_value_starts_an_animation() {
        let dir = tempfile::tempdir().unwrap();
        let (mut workspace, id) = workspace(&dir);
        let x = object_track(id, "x");
        let set = |workspace: &mut Workspace, end, value| {
            let actions = number_actions(workspace.active().world(), &x, end, value);
            apply(workspace, actions);
            ends(workspace.active().world(), &x)
        };
        assert_eq!(set(&mut workspace, false, 5.0), Some((5.0, None)));
        assert_eq!(set(&mut workspace, true, 50.0), Some((5.0, Some(50.0))));
        assert_eq!(set(&mut workspace, false, 7.0), Some((7.0, Some(50.0))));
    }

    #[test]
    fn remap_point_is_added_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let (mut workspace, id) = workspace(&dir);
        let point = Param::Remap { id, frame: 10 };
        for (setting, count) in [(Setting::Number(3.0), 1), (Setting::Toggle(false), 0)] {
            let actions = set_actions(workspace.active().world(), &point, false, setting);
            apply(&mut workspace, actions);
            let remap = workspace.active().world().time_remap_of(id);
            assert_eq!(remap.keyframes.len(), count);
        }
    }

    #[test]
    fn color_channels_share_keyframes_and_easing() {
        let dir = tempfile::tempdir().unwrap();
        let (mut workspace, id) = workspace(&dir);
        let red = object_track(id, "color_r");
        let set = |workspace: &mut Workspace, end, setting| {
            let param = Param::Color(red.clone());
            let actions = set_actions(workspace.active().world(), &param, end, setting);
            apply(workspace, actions);
            color_ends(workspace.active().world(), &red).unwrap()
        };
        let from = [0.2, 0.4, 0.6, 1.0];
        let to = [1.0, 0.0, 0.0, 0.5];
        assert_eq!(
            set(&mut workspace, false, Setting::Color(from)),
            (from, None)
        );
        assert_eq!(
            set(&mut workspace, true, Setting::Color(to)),
            (from, Some(to))
        );

        // R だけへの編集でも、残りのチャンネルが同じ中間点とイージングを持つ。
        let points = |workspace: &Workspace| {
            channels(&red).map(|track| {
                keys(workspace.active().world(), &track)
                    .iter()
                    .map(|key| (key.frame, key.engine_payload.clone()))
                    .collect::<Vec<_>>()
            })
        };
        let first = keys(workspace.active().world(), &red)[0].clone();
        apply(
            &mut workspace,
            vec![AnyAction::Property(PropertyAction::SetKeyframe {
                target: red.clone(),
                frame: first.frame,
                value: first.value,
                engine_id: first.engine_id,
                engine_payload: vec![1, 2, 3],
            })],
        );
        let [r, g, b, a] = points(&workspace);
        assert!(r == g && g == b && b == a);
        assert_eq!(r[0].1, vec![1, 2, 3]);
        assert_eq!(
            color_ends(workspace.active().world(), &red),
            Some((from, Some(to)))
        );

        let end = r[1].0;
        apply(
            &mut workspace,
            vec![AnyAction::Property(PropertyAction::RemoveKeyframe {
                target: red.clone(),
                frame: end,
            })],
        );
        assert!(points(&workspace).iter().all(|track| track.len() == 1));
    }
}
