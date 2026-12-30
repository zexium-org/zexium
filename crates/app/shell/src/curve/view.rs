//! グラフの描画。

use contixion::widgets::view::View;
use zexium_easing_standard::{EasingPayload, Side, ease};
use zexium_ecs::EcsWorld;
use zexium_infra::localization::tr;

use super::{CurveDrag, CurveEditor, Viewport, handle_tip};
use crate::command::{Command, CurveCommand};
use crate::control::Painter;
use crate::style::{Rect, Style, with_alpha};
use crate::surface::Part;

/// 上段の操作の高さ。
const BAR_H: f32 = 28.0;
const NODE: f32 = 9.0;
const KNOB: f32 = 7.0;
/// 曲線を結ぶ点の横の間隔 (px)。
const STEP: f32 = 3.0;

fn square(center: [f32; 2], side: f32, color: [f32; 4]) -> View {
    View::boxed()
        .size(side, side)
        .fill(color)
        .at(center[0] - side / 2.0, center[1] - side / 2.0)
}

/// 目盛りの間隔。表示の幅に応じて粗くする。
fn tick(width: f32) -> f32 {
    [0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0]
        .into_iter()
        .find(|step| width / step <= 12.0)
        .unwrap_or(5.0)
}

/// 目盛りと、区間の端 (0 と 1) の線。
fn grid(style: Style, viewport: &Viewport, rect: Rect) -> Vec<View> {
    let [_, _, w, h] = rect;
    let mut lines = Vec::new();
    for (axis, range) in [viewport.x, viewport.y].into_iter().enumerate() {
        let step = tick(range[1] - range[0]);
        let mut at = (range[0] / step).ceil() * step;
        while at <= range[1] {
            let edge = at.abs() < step / 2.0 || (at - 1.0).abs() < step / 2.0;
            let color = if edge {
                with_alpha(style.sub(), 0.7)
            } else {
                style.raised()
            };
            let point = viewport.screen(rect, if axis == 0 { [at, 0.0] } else { [0.0, at] });
            lines.push(if axis == 0 {
                View::boxed()
                    .size(1.0, h)
                    .fill(color)
                    .at(point[0] - rect[0], 0.0)
            } else {
                View::boxed()
                    .size(w, 1.0)
                    .fill(color)
                    .at(0.0, point[1] - rect[1])
            });
            at += step;
        }
    }
    lines
}

fn polyline(
    viewport: &Viewport,
    rect: Rect,
    color: [f32; 4],
    value: impl Fn(f32) -> f32,
) -> Vec<View> {
    let [left, top, w, _] = rect;
    let [from, to] =
        [[left, top], [left + w, top]].map(|p| viewport.curve(rect, p)[0].clamp(0.0, 1.0));
    let width = viewport.screen(rect, [to, 0.0])[0] - viewport.screen(rect, [from, 0.0])[0];
    let steps = (width / STEP).ceil().max(1.0) as u16;
    let at = |i: u16| {
        let t = from + (to - from) * f32::from(i) / f32::from(steps);
        let [x, y] = viewport.screen(rect, [t, value(t)]);
        [x - left, y - top]
    };
    (0..steps)
        .map(|i| View::line(at(i), at(i + 1), 2.0, color))
        .collect()
}

impl CurveEditor {
    pub(crate) fn view(
        &mut self,
        painter: &mut Painter,
        world: &EcsWorld,
        [x, y, w, h]: Rect,
    ) -> View {
        let style = painter.style;
        self.rect = [x, y + BAR_H, w, (h - BAR_H).max(1.0)];
        let body = View::clip()
            .size(w, self.rect[3])
            .fill(style.base())
            .target(painter.surface.tag(Part::CurveGraph));
        View::boxed()
            .size(w, h)
            .fill(style.panel())
            .with(self.bar(painter, w))
            .with(body.with_all(self.graph(style, world)).at(0.0, BAR_H))
            .at(x, y)
    }

    fn bar(&self, painter: &mut Painter, width: f32) -> View {
        let style = painter.style;
        let button = |painter: &mut Painter, label: &str, command: CurveCommand, on: bool| {
            painter.button(tr(label), Command::Curve(command), [96.0, BAR_H - 4.0], on)
        };
        View::row()
            .size(width, BAR_H)
            .fill(style.raised())
            .align_center()
            .pad_x(8.0)
            .gap(6.0)
            .with(button(painter, "全体を表示", CurveCommand::Fit, false))
            .with(button(painter, "反転", CurveCommand::Reverse, false))
            .with(button(painter, "吸着", CurveCommand::ToggleSnap, self.snap))
            .with(View::boxed().size((width - 4.0 * 102.0 - 16.0).max(0.0), 1.0))
            .with(button(painter, "閉じる", CurveCommand::Close, false))
    }

    fn graph(&self, style: Style, world: &EcsWorld) -> Vec<View> {
        let (rect, viewport) = (self.rect, self.viewport);
        let [left, top, _, height] = rect;
        let local = |p: [f32; 2]| {
            let [sx, sy] = viewport.screen(rect, p);
            [sx - left, sy - top]
        };
        let mut views = grid(style, &viewport, rect);
        let Some((start, end)) = self.section(world) else {
            return views;
        };
        let Some(payload) = self.payload(world) else {
            return views;
        };
        let Some(path) = self.path(world) else {
            return views;
        };
        // 目盛りの 0 と 1 が指す実際の値と、区間の両端のフレーム。
        for (at, value) in [(0.0, start.value), (1.0, end.value)] {
            let [_, y] = local([0.0, at]);
            views.push(
                style
                    .label(format!("{value:.2}"), 11.0, style.sub())
                    .at(4.0, y - 14.0),
            );
        }
        for (at, frame) in [(0.0, start.frame), (1.0, end.frame)] {
            let [x, _] = local([at, 0.0]);
            views.push(
                style
                    .label(format!("{frame}f"), 11.0, style.sub())
                    .at(x + 3.0, height - 16.0),
            );
        }
        let span = (end.frame - start.frame).max(1) as f32;
        let now = (world.current_frame() - start.frame) as f32 / span;
        if (0.0..=1.0).contains(&now) {
            views.push(
                View::boxed()
                    .size(1.0, height)
                    .fill(style.text())
                    .at(local([now, 0.0])[0], 0.0),
            );
        }
        // 加工がある場合は、加工後の曲線を重ねて示す。
        if !payload.modifiers.is_empty() {
            let applied = EasingPayload { ..payload };
            views.extend(polyline(&viewport, rect, style.sub(), |t| {
                ease(&applied, t)
            }));
        }
        views.extend(polyline(&viewport, rect, style.accent(), |t| {
            path.evaluate(t)
        }));
        for &index in &self.selected {
            let Some(node) = path.nodes().get(index) else {
                continue;
            };
            for side in [Side::Arrive, Side::Leave] {
                if let Some(tip) = handle_tip(&path, index, side) {
                    let tip = local(tip);
                    views.push(View::line(local(node.at), tip, 1.0, style.sub()));
                    views.push(square(tip, KNOB, style.text()));
                }
            }
        }
        for (index, node) in path.nodes().iter().enumerate() {
            let color = if self.selected.contains(&index) {
                style.accent()
            } else {
                style.text()
            };
            views.push(square(local(node.at), NODE, color));
        }
        if let Some(CurveDrag::Marquee { from, to, .. }) = &self.drag {
            views.push(
                View::boxed()
                    .size((to[0] - from[0]).abs(), (to[1] - from[1]).abs())
                    .fill(with_alpha(style.accent(), 0.2))
                    .at(from[0].min(to[0]) - left, from[1].min(to[1]) - top),
            );
        }
        views
    }
}
