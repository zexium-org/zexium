//! タイムラインの座標と描画。

use std::collections::HashMap;
use zexium_foundation::lane;
use zexium_foundation::num;

use contixion::widgets::view::View;
use zexium_ecs::EcsWorld;
use zexium_session::Project;

use crate::control::Painter;
use crate::style::{Color, Rect};
use crate::surface::Axis;

mod sheet;

pub use sheet::clip_name;
#[cfg(test)]
mod tests;

#[cfg(test)]
use sheet::clock;
use sheet::{Sheet, grid_interval};

pub const LAYER_H: f32 = 30.0;
const RULER_H: f32 = 32.0;
const HEADER_W: f32 = 60.0;
const BAR: f32 = 14.0;
const EDGE_W: f32 = 6.0;
/// 端に近いとみなす距離 (横, 縦)。
const SCROLL_MARGIN: [f32; 2] = [48.0, 30.0];
/// 端の帯に入った直後と、端に達したときに送る速さ (px/秒)。
const SCROLL_SPEED: [(f32, f32); 2] = [(90.0, 1100.0), (60.0, 360.0)];
/// 描画の間隔が空いた後に、一度に大きく送らないための上限 (秒)。
const SCROLL_STEP: f32 = 0.05;
pub const MIN_DURATION: i32 = 5;
const BPM_LINE: Color = [0.5, 0.8, 1.0, 0.5];
const LOCKED: Color = [0.6, 0.3, 0.3, 1.0];

/// 倍率 (1 フレームあたりの px) を、表示する百分率へ変える。
pub fn zoom_percent(scale: f32) -> i32 {
    let percent = if scale <= 1.0 {
        scale * 100.0
    } else {
        (scale - 1.0).mul_add(300.0 / 9.0, 100.0)
    };
    num::round_i32(f64::from(percent.round()))
}

/// 表示する百分率を倍率へ変える。
pub fn zoom_scale(percent: i32) -> f32 {
    let percent = num::real_signed(percent);
    if percent <= 100.0 {
        percent / 100.0
    } else {
        (percent - 100.0).mul_add(9.0 / 300.0, 1.0)
    }
}

pub use zexium_ecs::Placement;

/// ポインタに付いて動くオブジェクト。座標はタイムラインの内容の座標。
#[derive(Debug, Clone, Copy)]
pub struct Lift {
    /// つかんだオブジェクト。
    pub(crate) grabbed: usize,
    pub(crate) from: [f32; 2],
    pub(crate) to: [f32; 2],
}

/// 確定前の表示。
#[derive(Default)]
pub struct Draft {
    pub(crate) clips: HashMap<usize, Placement>,
    /// 移動中なら、`clips` は落ちる位置を示す。
    pub(crate) lift: Option<Lift>,
    /// 選択の枠 (画面の座標の対角)。
    pub(crate) marquee: Option<[[f32; 2]; 2]>,
}

/// 表示位置。
#[derive(Default)]
pub struct Timeline {
    scroll: [f32; 2],
    grid: Rect,
    /// 全体の幅と高さ (px)。
    extent: [f32; 2],
}

impl Timeline {
    pub(crate) fn frame_at(&self, scale: f32, x: f32) -> i32 {
        let frame = (x - self.grid[0] + self.scroll[0]) / scale;
        num::round_i32(f64::from(frame.round())).max(0)
    }

    /// 中間点や時刻の目盛を描く領域。
    pub(crate) const fn grid(&self) -> Rect {
        self.grid
    }

    pub(crate) fn x_of(&self, scale: f32, frame: i32) -> f32 {
        num::real_signed(frame).mul_add(scale, self.grid[0]) - self.scroll[0]
    }

    pub(crate) fn y_of(&self, layer: i32) -> f32 {
        num::real_signed(layer).mul_add(LAYER_H, self.grid[1]) - self.scroll[1]
    }

    pub(crate) fn layer_at(&self, y: f32) -> i32 {
        num::trunc_i32(f64::from(
            ((y - self.grid[1] + self.scroll[1]) / LAYER_H).floor(),
        ))
    }

    /// 画面の座標を、送りによらない内容の座標にする。
    pub(crate) fn content(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [
            x - self.grid[0] + self.scroll[0],
            y - self.grid[1] + self.scroll[1],
        ]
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
    ///
    /// 端に近いほど速い。右は内容の末尾を越えて送れる。`vertical` は縦にも送るか。
    pub(crate) fn auto_scroll(&mut self, at: [f32; 2], vertical: bool, seconds: f32) -> bool {
        let [left, top, w, h] = self.grid;
        let step = seconds.min(SCROLL_STEP);
        let push = |axis: usize, from: f32, size: f32| {
            let margin = lane::of2(SCROLL_MARGIN, axis).min(size / 3.0);
            let near = (from + margin - lane::of2(at, axis)).max(0.0);
            let far = (lane::of2(at, axis) - (from + size - margin)).max(0.0);
            let depth = (near.max(far) / margin.max(1.0)).min(1.0);
            if depth <= 0.0 {
                return 0.0;
            }
            let (slow, fast) = lane::of2(SCROLL_SPEED, axis);
            let speed = (depth * depth).mul_add(fast - slow, slow);
            speed * step * if near > 0.0 { -1.0 } else { 1.0 }
        };
        let before = self.scroll;
        let dx = push(0, left, w);
        let dy = if vertical { push(1, top, h) } else { 0.0 };
        self.extent[0] = self.extent[0].max(self.scroll[0] + dx + w);
        self.scroll_by(dx, dy);
        self.scroll.map(f32::to_bits) != before.map(f32::to_bits)
    }

    /// 再生位置が見えるページへ送る。
    pub(crate) fn follow(&mut self, scale: f32, frame: i32) {
        let x = num::real_signed(frame) * scale;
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
        // 移動と収縮の間は、送った先を内容の末尾より手前へ戻さない。
        let reached = if draft.clips.is_empty() {
            0.0
        } else {
            self.scroll[0] + self.grid[2]
        };
        self.extent = [
            (num::real_signed(frames) * scale).max(reached),
            num::real(layers.len()) * LAYER_H,
        ];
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
pub fn snap(world: &EcsWorld, moving: &[usize], frames: &[i32]) -> i32 {
    let scene = world.get_scene(world.active_scene()).unwrap_or_default();
    if !scene.enable_snap {
        return 0;
    }
    let scale = world.zoom();
    let reach = num::trunc_i32(f64::from(
        num::real_signed(scene.magnetic_snap_range) / scale,
    ));
    let edges: Vec<i32> = world
        .get_timeline_objects()
        .iter()
        .filter(|object| usize::try_from(object.id).is_ok_and(|id| !moving.contains(&id)))
        .flat_map(|object| [object.start_frame, object.end_frame])
        .chain([0, world.current_frame()])
        .collect();
    let interval = grid_interval(&scene, scale);
    let offset = if scene.grid_mode == 1 {
        scene.grid_offset * num::real_u32(scene.fps)
    } else {
        0.0
    };
    let nearest_line = |frame: i32| {
        let line = ((num::real_signed(frame) - offset) / interval).round();
        num::round_i32(f64::from(line.mul_add(interval, offset).round()))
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
