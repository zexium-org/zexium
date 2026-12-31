//! 枠、つまみ、吸着線、編集中の値の描画。

use super::manipulator::Arrow;
use super::outline::Outline;
use super::{Point, sub};
use crate::style::{Color, Rect, Style};
use contixion::widgets::view::View;
use zexium_foundation::lane;

const WHITE: Color = [1.0, 1.0, 1.0, 1.0];
/// 映像の上でも読める下地。
const SHADE: Color = [0.0, 0.0, 0.0, 0.7];
const HANDLE: f32 = 8.0;
const KNOB: f32 = 10.0;
const READOUT: [f32; 2] = [150.0, 22.0];
/// x, y, z の軸の名前と色。
const AXES: [(&str, Color); 3] = [
    ("X", [0.95, 0.30, 0.30, 1.0]),
    ("Y", [0.35, 0.80, 0.30, 1.0]),
    ("Z", [0.35, 0.55, 1.0, 1.0]),
];

/// プレビュー領域の原点を基準にした描画の列。
pub(super) struct Marks {
    style: Style,
    area: Rect,
    pub(super) views: Vec<View>,
}

impl Marks {
    pub(super) const fn new(style: Style, area: Rect) -> Self {
        Self {
            style,
            area,
            views: Vec::new(),
        }
    }

    fn local(&self, at: Point) -> Point {
        sub(at, [self.area[0], self.area[1]])
    }

    fn line(&mut self, from: Point, to: Point, width: f32, color: Color) {
        let line = View::line(self.local(from), self.local(to), width, color);
        self.views.push(line);
    }

    /// 白い面をアクセント色で縁取った点。
    fn dot(&mut self, at: Point, size: f32, round: bool) {
        let [x, y] = self.local(at);
        for (size, color) in [(size, self.style.accent()), (size - 3.0, WHITE)] {
            let radius = if round { size / 2.0 } else { 1.0 };
            self.views.push(
                View::boxed()
                    .size(size, size)
                    .fill(color)
                    .radius(radius)
                    .at(x - size / 2.0, y - size / 2.0),
            );
        }
    }

    pub(super) fn frame(&mut self, shape: &Outline, width: f32) {
        let color = self.style.accent();
        for index in 0..4 {
            self.line(
                lane::of4(shape.corners, index),
                lane::of4(shape.corners, (index + 1) % 4),
                width,
                color,
            );
        }
    }

    pub(super) fn handles(&mut self, shape: &Outline) {
        let color = self.style.accent();
        self.line(shape.at([0, 1]), shape.rotate_knob(), 1.0, color);
        for (_, at) in shape.handles() {
            self.dot(at, HANDLE, false);
        }
        self.dot(shape.rotate_knob(), KNOB, true);
    }

    pub(super) fn pivot(&mut self, shape: &Outline) {
        let [x, y] = shape.pivot;
        let color = self.style.accent();
        self.line([x - 4.0, y], [x + 4.0, y], 1.0, color);
        self.line([x, y - 4.0], [x, y + 4.0], 1.0, color);
    }

    pub(super) fn arrow(&mut self, arrow: Arrow, axis: usize, active: bool) {
        let (name, color) = lane::of3(AXES, axis);
        let [from, to] = arrow.line;
        self.line(from, to, if active { 4.0 } else { 2.0 }, color);
        let [x, y] = self.local(to);
        self.views.push(
            View::boxed()
                .size(18.0, 18.0)
                .fill(color)
                .radius(9.0)
                .with(Style::cell(name, [18.0, 18.0], SHADE))
                .at(x - 9.0, y - 9.0),
        );
    }

    pub(super) fn ring(&mut self, segments: &[[Point; 2]], axis: usize, active: bool) {
        for &[from, to] in segments {
            self.line(
                from,
                to,
                if active { 4.0 } else { 2.0 },
                lane::of3(AXES, axis).1,
            );
        }
    }

    pub(super) fn guide(&mut self, [from, to]: [Point; 2]) {
        let color = self.style.accent();
        self.line(from, to, 1.0, color);
    }

    /// ポインタの右下の値。領域からはみ出す場合は内側へ寄せる。
    pub(super) fn readout(&mut self, text: &str, at: Point) {
        let [x, y] = self.local(at);
        let [w, h] = READOUT;
        let x = (x + 14.0).min(self.area[2] - w).max(0.0);
        let y = (y + 14.0).min(self.area[3] - h).max(0.0);
        self.views.push(
            View::boxed()
                .size(w, h)
                .fill(SHADE)
                .radius(4.0)
                .with(Style::cell(text, [w, h], WHITE))
                .at(x, y),
        );
    }
}
