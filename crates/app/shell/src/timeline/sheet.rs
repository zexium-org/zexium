//! タイムラインの描画。

use super::{
    BAR, BPM_LINE, Draft, EDGE_W, HEADER_W, LAYER_H, LOCKED, Lift, Placement, RULER_H, tick_step,
    zoom_percent,
};
use crate::command::Command;
use crate::control::Painter;
use crate::style::{Color, Rect, Style, darker, with_alpha};
use crate::surface::{Axis, Part};
use contixion::icons::IconName;
use contixion::widgets::view::View;
use zexium_ecs::{EcsWorld, SceneSettings, TimelineData};
use zexium_foundation::num;
use zexium_media_runtime::waveform::{self, Peak};
use zexium_object_api::{
    AUDIO_STABLE_ID, CAMERA_STABLE_ID, GROUP_CONTROL_STABLE_ID, IMAGE_STABLE_ID, LIGHT_STABLE_ID,
    RAY_TRACING_STABLE_ID, SCENE_STABLE_ID, SHAPE_STABLE_ID, TEXT_STABLE_ID, VIDEO_STABLE_ID,
};
use zexium_session::Project;

/// 持ち上げたオブジェクトの、つかんだものの幅の上限と高さ、不透明度。
const LIFTED_W: f32 = 140.0;
const LIFTED_H: f32 = LAYER_H * 0.6;
const LIFTED_OPACITY: f32 = 0.55;

/// 1 フレーム分の描画。
pub(super) struct Sheet<'a, 'p> {
    pub(super) painter: &'a mut Painter<'p>,
    pub(super) project: &'a Project,
    pub(super) world: &'a EcsWorld,
    pub(super) scene: SceneSettings,
    pub(super) scale: f32,
    pub(super) scroll: [f32; 2],
    pub(super) grid: Rect,
}

impl Sheet<'_, '_> {
    pub(super) fn view(
        mut self,
        objects: &[TimelineData],
        layers: &[(bool, bool)],
        draft: &Draft,
        extent: [f32; 2],
        [x, y, w, h]: Rect,
    ) -> View {
        let style = self.painter.style;
        let [_, _, gw, gh] = self.grid;
        let rows = self.rows(layers.len());
        let zoom = format!("{}%", zoom_percent(self.scale));
        let zoom = self
            .painter
            .button(zoom, Command::ZoomMenu, [HEADER_W, RULER_H], false);
        let ruler = self.ruler(gw);
        let headers = self.headers(layers, rows.clone(), gh);
        let body = self.body(objects, layers, draft, rows, extent);
        let [horizontal, vertical] = self.bars(extent);
        View::boxed()
            .size(w, h)
            .fill(style.base())
            .with(zoom)
            .with(ruler.at(HEADER_W, 0.0))
            .with(headers.at(0.0, RULER_H))
            .with(body.at(HEADER_W, RULER_H))
            .with(horizontal.at(HEADER_W, RULER_H + gh))
            .with(vertical.at(HEADER_W + gw, RULER_H))
            .at(x, y)
    }

    fn rows(&self, count: usize) -> std::ops::Range<usize> {
        let first = num::floor(self.scroll[1] / LAYER_H);
        let shown = num::floor(self.grid[3] / LAYER_H) + 2;
        first..(first + shown).min(count)
    }

    /// 見えているフレームの範囲。
    fn frames(&self) -> (i32, i32) {
        let first = num::trunc_i32(f64::from(self.scroll[0] / self.scale));
        (
            first,
            first + num::trunc_i32(f64::from(self.grid[2] / self.scale)) + 1,
        )
    }

    fn ruler(&mut self, w: f32) -> View {
        let style = self.painter.style;
        let fps = i32::try_from(self.scene.fps.max(1)).unwrap_or(30);
        let step = tick_step(self.scale);
        let (first, last) = self.frames();
        let line = |x: f32, color: Color, top: f32| {
            View::boxed()
                .size(1.0, RULER_H - top)
                .fill(color)
                .at(x, top)
        };
        let mut ruler = View::clip()
            .size(w, RULER_H)
            .fill(style.panel())
            .scroll(self.scroll[0], 0.0)
            .target(self.painter.surface.tag(Part::Ruler));
        if let Some((start, end)) = self.project.selection_range() {
            ruler = ruler.with(
                View::boxed()
                    .size(num::real_signed(end - start) * self.scale, RULER_H)
                    .fill(with_alpha(style.accent(), 0.35))
                    .at(num::real_signed(start) * self.scale, 0.0),
            );
        }
        let ticks = (first / step..=last / step).map(|index| index * step);
        for frame in ticks {
            let x = num::real_signed(frame) * self.scale;
            ruler = ruler.with(line(x, style.hover(), 15.0));
            ruler = if frame % fps == 0 {
                ruler
                    .with(Style::label(clock(frame / fps), 10.0, style.text()).at(x + 3.0, 2.0))
                    .with(Style::label(format!("{frame}f"), 8.0, style.sub()).at(x + 3.0, 17.0))
            } else {
                ruler.with(Style::label(frame.to_string(), 10.0, style.sub()).at(x + 3.0, 9.0))
            };
        }
        ruler.with(View::boxed().size(2.0, RULER_H).fill(style.accent()).at(
            num::real_signed(self.world.current_frame()) * self.scale,
            0.0,
        ))
    }

    fn headers(&mut self, layers: &[(bool, bool)], rows: std::ops::Range<usize>, h: f32) -> View {
        let style = self.painter.style;
        let selected = self.project.selected_layer();
        let rows = rows.map(|index| {
            let layer = i32::try_from(index).unwrap_or(i32::MAX);
            let (visible, locked) = layers.get(index).copied().unwrap_or((true, false));
            let fill = if layer == selected {
                style.accent()
            } else if locked {
                LOCKED
            } else if !visible {
                style.base()
            } else if index.is_multiple_of(2) {
                style.panel()
            } else {
                style.raised()
            };
            let icon = |on: bool, name| on.then(|| View::icon(name, 12.0, [1.0; 4]));
            View::row()
                .size(HEADER_W, LAYER_H - 1.0)
                .fill(fill)
                .align_center()
                .justify_center()
                .gap(4.0)
                .with(Style::label((index + 1).to_string(), 12.0, style.text()))
                .with_all(icon(!visible, IconName::VisibilityOff))
                .with_all(icon(locked, IconName::Lock))
                .target(self.painter.surface.tag(Part::Layer(layer)))
                .at(0.0, num::real(index) * LAYER_H)
        });
        View::clip()
            .size(HEADER_W, h)
            .scroll(0.0, self.scroll[1])
            .with_all(rows)
    }

    fn body(
        &mut self,
        objects: &[TimelineData],
        layers: &[(bool, bool)],
        draft: &Draft,
        rows: std::ops::Range<usize>,
        extent: [f32; 2],
    ) -> View {
        let style = self.painter.style;
        let [gx, gy, w, h] = self.grid;
        let [sx, sy] = self.scroll;
        let mut body = View::clip()
            .size(w, h)
            .scroll(sx, sy)
            .target(self.painter.surface.tag(Part::Grid));
        for index in rows.clone() {
            let y = num::real(index) * LAYER_H;
            let selected =
                i32::try_from(index).unwrap_or(i32::MAX) == self.project.selected_layer();
            let fill = if selected {
                with_alpha(style.accent(), 0.08)
            } else {
                [
                    1.0,
                    1.0,
                    1.0,
                    if index.is_multiple_of(2) { 0.02 } else { 0.0 },
                ]
            };
            body = body.with(
                View::boxed()
                    .size(w, LAYER_H)
                    .fill(fill)
                    .border_bottom(1.0, [0.5, 0.5, 0.5, 0.2])
                    .at(sx, y),
            );
        }
        body = body.with_all(self.grid_lines());
        let (first, last) = self.frames();
        let mut clips = Vec::new();
        let mut lifted = Vec::new();
        for object in objects {
            let Ok(id) = usize::try_from(object.id) else {
                continue;
            };
            let origin = Placement {
                start: object.start_frame,
                end: object.end_frame,
                layer: object.layer,
            };
            let drafted = draft.clips.get(&id).copied();
            let place = drafted.unwrap_or(origin);
            if drafted.is_some() && draft.lift.is_some() {
                lifted.push((id, object, origin));
            }
            if place.end < first || place.start > last {
                continue;
            }
            body = body.with_all(self.coverage(object, place));
            if usize::try_from(place.layer).is_ok_and(|layer| rows.contains(&layer)) {
                clips.push((id, object, place));
            }
        }
        for (id, object, place) in clips {
            if draft.lift.is_some() && draft.clips.contains_key(&id) {
                body = body.with(self.ghost(object, place));
                continue;
            }
            let locked = usize::try_from(place.layer)
                .ok()
                .and_then(|layer| layers.get(layer))
                .is_some_and(|(_, locked)| *locked);
            body = body.with(self.clip(id, object, place, locked));
        }
        if let Some(lift) = draft.lift {
            body = body.with_all(self.lifted(&lifted, lift));
        }
        let playhead = View::boxed()
            .size(2.0, extent[1].max(h))
            .fill(style.accent())
            .at(
                num::real_signed(self.world.current_frame()) * self.scale,
                0.0,
            );
        let marquee = draft.marquee.map(|[a, b]| {
            let corner = [
                (a[0].min(b[0]) - gx + sx).max(0.0),
                (a[1].min(b[1]) - gy + sy).max(0.0),
            ];
            View::boxed()
                .size((a[0] - b[0]).abs(), (a[1] - b[1]).abs())
                .fill(with_alpha(style.accent(), 0.2))
                .border(1.0, style.accent())
                .at(corner[0], corner[1])
        });
        body.with(playhead).with_all(marquee)
    }

    fn grid_lines(&self) -> Vec<View> {
        let sy = self.scroll[1];
        let h = self.grid[3];
        let (first, last) = self.frames();
        let line = |frame: f32, color| {
            View::boxed()
                .size(1.0, h)
                .fill(color)
                .at(frame * self.scale, sy)
        };
        let faint = [0.5, 0.5, 0.5, 0.2];
        let interval = grid_interval(&self.scene, self.scale);
        // 線が潰れない間隔まで間引く。
        let stride = num::trunc_i32(f64::from((6.0 / (interval * self.scale)).ceil().max(1.0)));
        let offset = if self.scene.grid_mode == 1 {
            self.scene.grid_offset * num::real_u32(self.scene.fps)
        } else {
            0.0
        };
        let bar = self.scene.grid_subdivision.max(1) * 4;
        let from =
            (num::trunc_i32(f64::from((num::real_signed(first) - offset) / interval)) / stride - 1)
                .max(0);
        (from..i32::MAX)
            .map(|index| index * stride)
            .map(|index| (index, num::real_signed(index).mul_add(interval, offset)))
            .take_while(|(_, frame)| *frame <= num::real_signed(last))
            .filter(|(_, frame)| *frame >= 0.0)
            .map(|(index, frame)| {
                let measure = self.scene.grid_mode == 1 && index % bar == 0;
                line(frame, if measure { BPM_LINE } else { faint })
            })
            .collect()
    }

    /// グループ制御とクリッピングが及ぶレイヤーの帯。
    fn coverage(&self, object: &TimelineData, place: Placement) -> Option<View> {
        let down = object
            .group_layer_count_down
            .max(object.clip_layer_count_down);
        let up = object.group_layer_count_up.max(object.clip_layer_count_up);
        if down + up <= 0 {
            return None;
        }
        let style = self.painter.style;
        let top = (place.layer - up).max(0);
        Some(
            View::boxed()
                .size(
                    num::real_signed(place.end - place.start) * self.scale,
                    num::real_signed(place.layer + down + 1 - top) * LAYER_H,
                )
                .fill(with_alpha(style.accent(), 0.18))
                .border(1.0, with_alpha(style.accent(), 0.55))
                .at(
                    num::real_signed(place.start) * self.scale,
                    num::real_signed(top) * LAYER_H,
                ),
        )
    }

    /// オブジェクトの画面上の左端と幅。
    fn span(&self, place: Placement) -> [f32; 2] {
        [
            num::real_signed(place.start) * self.scale,
            (num::real_signed(place.end - place.start) * self.scale).max(2.0),
        ]
    }

    /// 落ちる位置。
    fn ghost(&self, object: &TimelineData, place: Placement) -> View {
        let [x, w] = self.span(place);
        View::boxed()
            .size(w, LAYER_H * 0.8)
            .fill(with_alpha(kind_color(object.kind), 0.3))
            .border(1.5, self.painter.style.accent())
            .at(x, row_top(place.layer))
    }

    /// ポインタに付いて動く表示。長いものは、つかんだ位置へ向けて横に縮める。
    fn lifted(&self, objects: &[(usize, &TimelineData, Placement)], lift: Lift) -> Vec<View> {
        let shrink = objects
            .iter()
            .find(|(id, ..)| *id == lift.grabbed)
            .map_or(1.0, |&(.., place)| {
                (LIFTED_W / self.span(place)[1]).min(1.0)
            });
        objects
            .iter()
            .map(|&(id, object, place)| {
                let [x, w] = self.span(place);
                let lifted_x = (x - lift.from[0]).mul_add(shrink, lift.to[0]);
                let top = row_top(place.layer) + lift.to[1] - lift.from[1]
                    + LAYER_H.mul_add(0.8, -LIFTED_H) / 2.0;
                self.face(id, object, [lifted_x, (w * shrink).max(2.0), LIFTED_H])
                    .opacity(LIFTED_OPACITY)
                    .at(lifted_x, top)
            })
            .collect()
    }

    /// 配置を持たないオブジェクトの見た目。
    fn face(&self, id: usize, object: &TimelineData, [x, w, h]: [f32; 3]) -> View {
        let style = self.painter.style;
        let selected = self.world.is_selected(id);
        let color = kind_color(object.kind);
        let inset = (self.scroll[0] - x).max(0.0);
        let mut face = View::clip().size(w, h);
        face = if selected {
            face.fill(darker(color, 0.8)).border(2.0, style.accent())
        } else {
            face.gradient(color, darker(color, 2.0), 0.0)
                .border(1.0, darker(color, 1.4))
        };
        if let Some(path) = &object.media_path
            && self.world.is_audio_object(id)
            && let Some(wave) = waveform::get(path)
            && let Some(peaks) = wave.levels.last()
        {
            face = face.with_all(self.wave(peaks, [x, w, h]));
        }
        face.with(
            Style::label(clip_name(self.world, id, object), 10.0, [1.0; 4])
                .at(inset + 6.0, (h - 14.0) / 2.0),
        )
    }

    fn clip(&mut self, id: usize, object: &TimelineData, place: Placement, locked: bool) -> View {
        let [x, w] = self.span(place);
        let h = LAYER_H * 0.8;
        let mut clip = self
            .face(id, object, [x, w, h])
            .target(self.painter.surface.tag(Part::Clip(id)));
        if locked {
            clip = clip.opacity(0.6);
        } else {
            for (end, at) in [(false, 0.0), (true, w - EDGE_W)] {
                clip = clip.with(
                    View::boxed()
                        .size(EDGE_W.min(w / 2.0), h)
                        .target(self.painter.surface.tag(Part::ClipEdge { id, end }))
                        .at(at.max(0.0), 0.0),
                );
            }
        }
        clip.at(x, row_top(place.layer))
    }

    /// 見えている範囲の波形。
    fn wave(&self, peaks: &[Peak], [x, w, h]: [f32; 3]) -> Vec<View> {
        const COLUMN: f32 = 3.0;
        let from = num::floor((self.scroll[0] - x).max(0.0) / COLUMN);
        let to = num::floor(((self.scroll[0] + self.grid[2] - x).min(w) / COLUMN).max(0.0));
        (from..to)
            .filter_map(|column| {
                let left = num::real(column) * COLUMN;
                let peak = peaks.get(num::floor(left / w * num::real(peaks.len())))?;
                let level = (peak.max - peak.min).clamp(0.0, 2.0) / 2.0 * h;
                Some(
                    View::boxed()
                        .size(COLUMN - 1.0, level.max(1.0))
                        .fill([1.0, 1.0, 1.0, 0.35])
                        .at(left, (h - level) / 2.0),
                )
            })
            .collect()
    }

    fn bars(&mut self, extent: [f32; 2]) -> [View; 2] {
        let style = self.painter.style;
        let [_, _, w, h] = self.grid;
        let thumb = |window: f32, extent: f32, scroll: f32| {
            let ratio = window / extent.max(window).max(1.0);
            [scroll * ratio, (window * ratio).max(16.0)]
        };
        let [left, length] = thumb(w, extent[0], self.scroll[0]);
        let horizontal = View::boxed()
            .size(w, BAR)
            .fill(style.panel())
            .with(knob(style, [length, BAR - 6.0]).at(left.min((w - length).max(0.0)), 3.0));
        let [top, length] = thumb(h, extent[1], self.scroll[1]);
        let vertical = View::boxed()
            .size(BAR, h)
            .fill(style.panel())
            .with(knob(style, [BAR - 6.0, length]).at(3.0, top.min((h - length).max(0.0))));
        let mut tag = |axis| self.painter.surface.tag(Part::TimelineBar(axis));
        [
            horizontal.target(tag(Axis::Horizontal)),
            vertical.target(tag(Axis::Vertical)),
        ]
    }
}

/// レイヤーの行に置くオブジェクトの上端。
fn row_top(layer: i32) -> f32 {
    LAYER_H.mul_add(num::real_signed(layer.max(0)), LAYER_H * 0.1)
}

fn knob(style: Style, [w, h]: [f32; 2]) -> View {
    View::boxed().size(w, h).fill(style.hover()).radius(4.0)
}

pub(super) fn clock(seconds: i32) -> String {
    let (hours, minutes, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{rest:02}")
    } else if minutes > 0 {
        format!("{minutes}:{rest:02}")
    } else {
        format!("{rest}s")
    }
}

/// 目盛線の間隔 (フレーム)。
pub(super) fn grid_interval(scene: &SceneSettings, scale: f32) -> f32 {
    let fps = num::real_u32(scene.fps.max(1));
    let interval = match scene.grid_mode {
        1 => fps * 60.0 / scene.grid_bpm.max(1.0) / num::real_signed(scene.grid_subdivision.max(1)),
        2 => num::real_signed(scene.grid_interval),
        _ if scale < 0.5 => fps,
        _ if scale < 1.5 => 10.0,
        _ if scale < 3.0 => 5.0,
        _ => 1.0,
    };
    // 音楽の拍は 1 フレーム未満にもなるため、下限で割り算を守る。
    interval.max(0.1)
}

fn kind_color(kind: i32) -> Color {
    let plugin = u32::try_from(kind)
        .ok()
        .and_then(zexium_objects::by_kind_id);
    let [r, g, b] = match plugin
        .as_ref()
        .map_or("", |plugin| plugin.stable_id.as_str())
    {
        VIDEO_STABLE_ID => [0.29, 0.51, 0.78],
        IMAGE_STABLE_ID => [0.26, 0.63, 0.61],
        AUDIO_STABLE_ID => [0.32, 0.62, 0.34],
        TEXT_STABLE_ID => [0.72, 0.52, 0.22],
        SHAPE_STABLE_ID => [0.64, 0.42, 0.74],
        SCENE_STABLE_ID => [0.45, 0.47, 0.78],
        GROUP_CONTROL_STABLE_ID => [0.72, 0.36, 0.42],
        CAMERA_STABLE_ID => [0.74, 0.40, 0.60],
        LIGHT_STABLE_ID => [0.72, 0.66, 0.28],
        RAY_TRACING_STABLE_ID => [0.62, 0.40, 0.66],
        _ => [0.45, 0.48, 0.52],
    };
    [r, g, b, 1.0]
}

pub fn clip_name(world: &EcsWorld, id: usize, object: &TimelineData) -> String {
    if let Some(name) = object.media_path.as_ref().and_then(|path| path.file_name()) {
        return name.to_string_lossy().into_owned();
    }
    if let Some(line) = world
        .get_text(id)
        .and_then(|text| text.text.lines().next().map(str::to_owned))
        .filter(|line| !line.is_empty())
    {
        return line;
    }
    u32::try_from(object.kind)
        .ok()
        .and_then(zexium_objects::by_kind_id)
        .map_or_else(String::new, |plugin| {
            zexium_infra::localization::object_name(&plugin.name)
        })
}
