//! タイムラインの座標と描画。

use std::collections::HashMap;

use contixion::widgets::view::View;
use zexium_ecs::EcsWorld;
use zexium_session::Project;

use crate::control::Painter;
use crate::style::{Color, Rect};
use crate::surface::Axis;

mod sheet;

pub(crate) use sheet::clip_name;
#[cfg(test)]
mod tests;

#[cfg(test)]
use sheet::clock;
use sheet::{Sheet, grid_interval};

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

    /// 中間点や時刻の目盛を描く領域。
    pub(crate) const fn grid(&self) -> Rect {
        self.grid
    }

    pub(crate) fn x_of(&self, scale: f32, frame: i32) -> f32 {
        self.grid[0] + frame as f32 * scale - self.scroll[0]
    }

    pub(crate) fn y_of(&self, layer: i32) -> f32 {
        self.grid[1] + layer as f32 * LAYER_H - self.scroll[1]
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
