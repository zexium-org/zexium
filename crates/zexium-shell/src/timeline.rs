//! タイムラインの座標と描画。

use std::collections::HashMap;

use contixion::icons::IconName;
use contixion::widgets::view::View;
use zexium_ecs::{EcsWorld, SceneSettings, TimelineData};
use zexium_media_runtime::waveform::{self, Peak};
use zexium_object_api::{
    AUDIO_STABLE_ID, CAMERA_STABLE_ID, GROUP_CONTROL_STABLE_ID, IMAGE_STABLE_ID, LIGHT_STABLE_ID,
    SCENE_STABLE_ID, SHAPE_STABLE_ID, TEXT_STABLE_ID, VIDEO_STABLE_ID,
};
use zexium_session::Project;

use crate::command::Command;
use crate::control::Painter;
use crate::style::{Color, Rect, Style, darker, with_alpha};
use crate::surface::{Axis, Part};

pub(crate) const LAYER_H: f32 = 30.0;
const RULER_H: f32 = 32.0;
const HEADER_W: f32 = 60.0;
const BAR: f32 = 14.0;
const EDGE_W: f32 = 6.0;
/// 端に近いとみなす距離と、1 回に送る距離。
const AUTO_SCROLL: (f32, f32) = (48.0, 24.0);
pub(crate) const MIN_DURATION: i32 = 5;
const BPM_LINE: Color = [0.5, 0.8, 1.0, 0.5];
const LOCKED: Color = [0.6, 0.3, 0.3, 1.0];

/// 倍率 (1 フレームあたりの px) を、表示する百分率へ変える。
pub(crate) fn zoom_percent(scale: f32) -> i32 {
    let percent = if scale <= 1.0 {
        scale * 100.0
    } else {
        (scale - 1.0).mul_add(300.0 / 9.0, 100.0)
    };
    percent.round() as i32
}

/// 表示する百分率を倍率へ変える。
pub(crate) fn zoom_scale(percent: i32) -> f32 {
    let percent = percent as f32;
    if percent <= 100.0 {
        percent / 100.0
    } else {
        (percent - 100.0).mul_add(9.0 / 300.0, 1.0)
    }
}

/// 確定前の配置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placement {
    pub(crate) start: i32,
    pub(crate) end: i32,
    pub(crate) layer: i32,
}

/// 確定前の表示。
#[derive(Default)]
pub(crate) struct Draft {
    pub(crate) clips: HashMap<usize, Placement>,
    /// 選択の枠 (画面の座標の対角)。
    pub(crate) marquee: Option<[[f32; 2]; 2]>,
}

/// 表示位置。
#[derive(Default)]
pub(crate) struct Timeline {
    scroll: [f32; 2],
    grid: Rect,
    /// 全体の幅と高さ (px)。
    extent: [f32; 2],
}

impl Timeline {
    pub(crate) fn frame_at(&self, scale: f32, x: f32) -> i32 {
        let frame = (x - self.grid[0] + self.scroll[0]) / scale;
        (frame.round() as i32).max(0)
    }

    pub(crate) fn layer_at(&self, y: f32) -> i32 {
        ((y - self.grid[1] + self.scroll[1]) / LAYER_H).floor() as i32
    }

    pub(crate) fn scroll_by(&mut self, dx: f32, dy: f32) {
        let [_, _, w, h] = self.grid;
        self.scroll = [
            (self.scroll[0] + dx).clamp(0.0, (self.extent[0] - w).max(0.0)),
            (self.scroll[1] + dy).clamp(0.0, (self.extent[1] - h).max(0.0)),
        ];
    }

    /// つまみを `delta` px 動かした分だけ送る。
    pub(crate) fn drag_bar(&mut self, axis: Axis, delta: f32) {
        let ratio = |extent: f32, window: f32| extent / window.max(1.0);
        match axis {
            Axis::Horizontal => {
                self.scroll_by(delta * ratio(self.extent[0], self.grid[2]), 0.0);
            }
            Axis::Vertical => self.scroll_by(0.0, delta * ratio(self.extent[1], self.grid[3])),
        }
    }

    /// 画面の `x` にあるフレームを動かさずに倍率を変える。
    pub(crate) fn rescale(&mut self, from: f32, to: f32, x: f32) {
        let offset = x - self.grid[0];
        self.scroll[0] = ((self.scroll[0] + offset) / from)
            .mul_add(to, -offset)
            .max(0.0);
    }

    /// ドラッグ中のポインタが端にあれば送る。送ったら `true`。
    pub(crate) fn auto_scroll(&mut self, [x, y]: [f32; 2]) -> bool {
        let (margin, step) = AUTO_SCROLL;
        let [left, top, w, h] = self.grid;
        let push = |at: f32, from: f32, size: f32| {
            if at < from + margin {
                -step
            } else if at > from + size - margin {
                step
            } else {
                0.0
            }
        };
        let before = self.scroll;
        let dy = push(y, top, h) * f32::from(u8::from(h > margin * 2.0)) * 0.25;
        self.scroll_by(push(x, left, w), dy);
        self.scroll != before
    }

    /// 再生位置が見えるページへ送る。
    pub(crate) fn follow(&mut self, scale: f32, frame: i32) {
        let x = frame as f32 * scale;
        if x < self.scroll[0] || x > self.scroll[0] + self.grid[2] {
            self.scroll[0] = x;
        }
    }

    pub(crate) fn contains(&self, at: [f32; 2]) -> bool {
        crate::style::contains(self.grid, at)
    }

    /// 選択の枠に触れるオブジェクト。
    pub(crate) fn enclosed(&self, world: &EcsWorld, [a, b]: [[f32; 2]; 2]) -> Vec<usize> {
        let scale = world.zoom();
        let frames = [a[0].min(b[0]), a[0].max(b[0])].map(|x| self.frame_at(scale, x));
        let layers = [a[1].min(b[1]), a[1].max(b[1])].map(|y| self.layer_at(y));
        world
            .get_timeline_objects()
            .iter()
            .filter(|object| {
                object.start_frame <= frames[1]
                    && object.end_frame >= frames[0]
                    && (layers[0]..=layers[1]).contains(&object.layer)
            })
            .filter_map(|object| usize::try_from(object.id).ok())
            .collect()
    }

    pub(crate) fn view(
        &mut self,
        painter: &mut Painter,
        project: &Project,
        draft: &Draft,
        rect @ [x, y, w, h]: Rect,
    ) -> View {
        let world = project.world();
        let scale = world.zoom();
        let layers = world.layer_states();
        self.grid = [
            x + HEADER_W,
            y + RULER_H,
            (w - HEADER_W - BAR).max(0.0),
            (h - RULER_H - BAR).max(0.0),
        ];
        let objects = world.get_timeline_objects();
        let last = objects.iter().map(|object| object.end_frame).max();
        let frames = 100.max(world.total_frames()).max(last.unwrap_or(0) + 120);
        self.extent = [frames as f32 * scale, layers.len() as f32 * LAYER_H];
        self.scroll_by(0.0, 0.0);
        let scene = world.get_scene(world.active_scene()).unwrap_or_default();
        let sheet = Sheet {
            painter,
            project,
            world,
            scene,
            scale,
            scroll: self.scroll,
            grid: self.grid,
        };
        sheet.view(&objects, &layers, draft, self.extent, rect)
    }
}

/// 1 フレーム分の描画。
struct Sheet<'a, 'p> {
    painter: &'a mut Painter<'p>,
    project: &'a Project,
    world: &'a EcsWorld,
    scene: SceneSettings,
    scale: f32,
    scroll: [f32; 2],
    grid: Rect,
}

impl Sheet<'_, '_> {
    fn view(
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
        let zoom = style
            .centered(zoom, [HEADER_W, RULER_H], style.text())
            .fill(style.raised())
            .target(self.painter.surface.button(Command::ZoomMenu));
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
        let first = (self.scroll[1] / LAYER_H) as usize;
        let shown = (self.grid[3] / LAYER_H) as usize + 2;
        first..(first + shown).min(count)
    }

    /// 見えているフレームの範囲。
    fn frames(&self) -> (i32, i32) {
        let first = (self.scroll[0] / self.scale) as i32;
        (first, first + (self.grid[2] / self.scale) as i32 + 1)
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
                    .size((end - start) as f32 * self.scale, RULER_H)
                    .fill(with_alpha(style.accent(), 0.35))
                    .at(start as f32 * self.scale, 0.0),
            );
        }
        let ticks = (first / step..=last / step).map(|index| index * step);
        for frame in ticks {
            let x = frame as f32 * self.scale;
            ruler = ruler.with(line(x, style.hover(), 15.0));
            ruler = if frame % fps == 0 {
                ruler
                    .with(
                        style
                            .label(clock(frame / fps), 10.0, style.text())
                            .at(x + 3.0, 2.0),
                    )
                    .with(
                        style
                            .label(format!("{frame}f"), 8.0, style.sub())
                            .at(x + 3.0, 17.0),
                    )
            } else {
                ruler.with(
                    style
                        .label(frame.to_string(), 10.0, style.sub())
                        .at(x + 3.0, 9.0),
                )
            };
        }
        ruler.with(
            View::boxed()
                .size(2.0, RULER_H)
                .fill(style.accent())
                .at(self.world.current_frame() as f32 * self.scale, 0.0),
        )
    }

    fn headers(&mut self, layers: &[(bool, bool)], rows: std::ops::Range<usize>, h: f32) -> View {
        let style = self.painter.style;
        let selected = self.project.selected_layer();
        let rows = rows.map(|index| {
            let layer = index as i32;
            let (visible, locked) = layers[index];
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
                .with(style.label((index + 1).to_string(), 12.0, style.text()))
                .with_all(icon(!visible, IconName::VisibilityOff))
                .with_all(icon(locked, IconName::Lock))
                .target(self.painter.surface.tag(Part::Layer(layer)))
                .at(0.0, index as f32 * LAYER_H)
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
            let y = index as f32 * LAYER_H;
            let selected = index as i32 == self.project.selected_layer();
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
        for object in objects {
            let Ok(id) = usize::try_from(object.id) else {
                continue;
            };
            let place = draft.clips.get(&id).copied().unwrap_or(Placement {
                start: object.start_frame,
                end: object.end_frame,
                layer: object.layer,
            });
            if place.end < first || place.start > last {
                continue;
            }
            body = body.with_all(self.coverage(object, place));
            if usize::try_from(place.layer).is_ok_and(|layer| rows.contains(&layer)) {
                clips.push((id, object, place));
            }
        }
        for (id, object, place) in clips {
            let locked = usize::try_from(place.layer)
                .ok()
                .and_then(|layer| layers.get(layer))
                .is_some_and(|(_, locked)| *locked);
            body = body.with(self.clip(id, object, place, locked));
        }
        let playhead = View::boxed()
            .size(2.0, extent[1].max(h))
            .fill(style.accent())
            .at(self.world.current_frame() as f32 * self.scale, 0.0);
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
        let stride = (6.0 / (interval * self.scale)).ceil().max(1.0) as i32;
        let offset = if self.scene.grid_mode == 1 {
            self.scene.grid_offset * self.scene.fps as f32
        } else {
            0.0
        };
        let bar = self.scene.grid_subdivision.max(1) * 4;
        let from = (((first as f32 - offset) / interval) as i32 / stride - 1).max(0);
        (from..)
            .map(|index| index * stride)
            .map(|index| (index, (index as f32).mul_add(interval, offset)))
            .take_while(|(_, frame)| *frame <= last as f32)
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
                    (place.end - place.start) as f32 * self.scale,
                    (place.layer + down + 1 - top) as f32 * LAYER_H,
                )
                .fill(with_alpha(style.accent(), 0.18))
                .border(1.0, with_alpha(style.accent(), 0.55))
                .at(place.start as f32 * self.scale, top as f32 * LAYER_H),
        )
    }

    fn clip(&mut self, id: usize, object: &TimelineData, place: Placement, locked: bool) -> View {
        let style = self.painter.style;
        let x = place.start as f32 * self.scale;
        let w = ((place.end - place.start) as f32 * self.scale).max(2.0);
        let h = LAYER_H * 0.8;
        let selected = self.world.is_selected(id);
        let color = kind_color(object.kind);
        let inset = (self.scroll[0] - x).max(0.0);
        let mut clip = View::clip()
            .size(w, h)
            .target(self.painter.surface.tag(Part::Clip(id)));
        clip = if selected {
            clip.fill(darker(color, 0.8)).border(2.0, style.accent())
        } else {
            clip.gradient(color, darker(color, 2.0), 0.0)
                .border(1.0, darker(color, 1.4))
        };
        if let Some(path) = &object.media_path
            && self.world.is_audio_object(id)
            && let Some(wave) = waveform::get(path)
            && let Some(peaks) = wave.levels.last()
        {
            clip = clip.with_all(self.wave(peaks, [x, w, h]));
        }
        clip = clip.with(
            style
                .label(clip_name(self.world, id, object), 10.0, [1.0; 4])
                .at(inset + 6.0, 5.0),
        );
        if !locked {
            for (end, at) in [(false, 0.0), (true, w - EDGE_W)] {
                clip = clip.with(
                    View::boxed()
                        .size(EDGE_W.min(w / 2.0), h)
                        .target(self.painter.surface.tag(Part::ClipEdge { id, end }))
                        .at(at.max(0.0), 0.0),
                );
            }
        } else {
            clip = clip.opacity(0.6);
        }
        clip.at(x, LAYER_H.mul_add(place.layer.max(0) as f32, LAYER_H * 0.1))
    }

    /// 見えている範囲の波形。
    fn wave(&self, peaks: &[Peak], [x, w, h]: [f32; 3]) -> Vec<View> {
        const COLUMN: f32 = 3.0;
        let from = ((self.scroll[0] - x).max(0.0) / COLUMN) as usize;
        let to = ((self.scroll[0] + self.grid[2] - x).min(w) / COLUMN).max(0.0) as usize;
        (from..to)
            .filter_map(|column| {
                let left = column as f32 * COLUMN;
                let peak = peaks.get((left / w * peaks.len() as f32) as usize)?;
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

fn knob(style: Style, [w, h]: [f32; 2]) -> View {
    View::boxed().size(w, h).fill(style.hover()).radius(4.0)
}

const fn tick_step(scale: f32) -> i32 {
    if scale > 5.0 {
        10
    } else if scale > 1.0 {
        30
    } else if scale > 0.5 {
        60
    } else {
        300
    }
}

fn clock(seconds: i32) -> String {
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
fn grid_interval(scene: &SceneSettings, scale: f32) -> f32 {
    let fps = scene.fps.max(1) as f32;
    let interval = match scene.grid_mode {
        1 => fps * 60.0 / scene.grid_bpm.max(1.0) / scene.grid_subdivision.max(1) as f32,
        2 => scene.grid_interval as f32,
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
        _ => [0.45, 0.48, 0.52],
    };
    [r, g, b, 1.0]
}

fn clip_name(world: &EcsWorld, id: usize, object: &TimelineData) -> String {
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

/// `frames` のいずれかを近くの端・再生位置・目盛へ吸着させる移動量。
pub(crate) fn snap(world: &EcsWorld, moving: &[usize], frames: &[i32]) -> i32 {
    let scene = world.get_scene(world.active_scene()).unwrap_or_default();
    if !scene.enable_snap {
        return 0;
    }
    let scale = world.zoom();
    let reach = (scene.magnetic_snap_range as f32 / scale) as i32;
    let edges: Vec<i32> = world
        .get_timeline_objects()
        .iter()
        .filter(|object| usize::try_from(object.id).is_ok_and(|id| !moving.contains(&id)))
        .flat_map(|object| [object.start_frame, object.end_frame])
        .chain([0, world.current_frame()])
        .collect();
    let interval = grid_interval(&scene, scale);
    let offset = if scene.grid_mode == 1 {
        scene.grid_offset * scene.fps as f32
    } else {
        0.0
    };
    let nearest_line = |frame: i32| {
        let line = ((frame as f32 - offset) / interval).round();
        line.mul_add(interval, offset).round() as i32
    };
    frames
        .iter()
        .flat_map(|&frame| {
            edges
                .iter()
                .copied()
                .chain([nearest_line(frame)])
                .map(move |edge| edge - frame)
        })
        .filter(|delta| delta.abs() <= reach)
        .min_by_key(|delta| delta.abs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{Timeline, clock, snap, zoom_percent, zoom_scale};
    use zexium_actions::{AnyAction, TimelineAction};

    #[test]
    fn zoom_labels_round_trip() {
        for percent in [10, 25, 50, 75, 100, 150, 200, 300, 400] {
            assert_eq!(zoom_percent(zoom_scale(percent)), percent);
        }
    }

    #[test]
    fn rescale_keeps_the_frame_under_the_pointer() {
        let mut timeline = Timeline {
            scroll: [100.0, 0.0],
            grid: [60.0, 0.0, 500.0, 300.0],
            extent: [5000.0, 300.0],
        };
        let frame = timeline.frame_at(1.0, 260.0);
        timeline.rescale(1.0, 2.5, 260.0);
        assert_eq!(timeline.frame_at(2.5, 260.0), frame);
    }

    #[test]
    fn clock_uses_the_shortest_form() {
        assert_eq!(clock(5), "5s");
        assert_eq!(clock(65), "1:05");
        assert_eq!(clock(3725), "1:02:05");
    }

    #[test]
    fn snap_reaches_the_playhead_only_within_range() {
        let dir = tempfile::tempdir().unwrap();
        let (mut workspace, id) = crate::fixture::with_text(&dir);
        let world = workspace.active().world();
        let scene = world.active_scene();
        let mut settings = world.get_scene(scene).unwrap();
        settings.enable_snap = true;
        settings.magnetic_snap_range = 5;
        settings.grid_mode = 2;
        settings.grid_interval = 1000;
        workspace
            .apply(AnyAction::Settings(
                zexium_actions::SettingsAction::SetSceneSettings {
                    scene_id: Some(scene),
                    name: settings.name,
                    width: settings.width,
                    height: settings.height,
                    fps: settings.fps,
                    grid_mode: settings.grid_mode,
                    grid_bpm: settings.grid_bpm,
                    grid_offset: settings.grid_offset,
                    grid_interval: settings.grid_interval,
                    grid_subdivision: settings.grid_subdivision,
                    enable_snap: settings.enable_snap,
                    magnetic_snap_range: settings.magnetic_snap_range,
                },
            ))
            .unwrap();
        for action in [
            TimelineAction::SetZoom { percent: 100 },
            TimelineAction::Seek { frame: 200 },
        ] {
            workspace.apply(AnyAction::Timeline(action)).unwrap();
        }
        let world = workspace.active().world();
        assert_eq!(snap(world, &[id], &[197, 287]), 3);
        assert_eq!(snap(world, &[id], &[150, 240]), 0);
    }
}
