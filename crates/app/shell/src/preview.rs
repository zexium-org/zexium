//! 実描画の表示と、画面上での直接操作。

use contixion::icons::IconName;
use contixion::platform::WindowKey;
use contixion::shell::Chrome;
use contixion::widgets::FloatingActionButtonState;
use contixion::widgets::view::View;
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::get_active_objects_system;
use zexium_foundation::num;
use zexium_infra::localization::tr;
use zexium_renderer::{RenderEngine, Usage};
use zexium_session::Workspace;

use crate::control::Painter;
use crate::style::Rect;
use crate::surface::Part;

mod gizmo;
mod manipulator;
mod marks;
mod outline;
mod pose;
mod snap;
mod space;
#[cfg(test)]
mod tests;

#[cfg(test)]
use gizmo::value;
pub use gizmo::{Dragged, Gizmo, Held, Hit, cursor, hit, reset};
pub use manipulator::Tool;
use marks::Marks;
use outline::{Outline, outline};
use pose::Basis;
use space::Stage;

const HANDLE_RADIUS: f32 = 8.0;
const PICK_RADIUS: f32 = 24.0;

type Point = [f32; 2];

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn length([x, y]: Point) -> f32 {
    x.hypot(y)
}

fn angle([x, y]: Point) -> f32 {
    y.atan2(x).to_degrees()
}

/// ドラッグ中に重ねて示すもの。
struct Feedback {
    guides: Vec<[Point; 2]>,
    readout: String,
    at: Point,
    part: Hit,
}

/// 描いた画像が表す状態。
#[derive(PartialEq, Eq)]
struct Shown {
    project: u64,
    revision: u64,
    frame: i32,
    media: u64,
    usage: Usage,
}

#[derive(Default)]
pub struct Preview {
    engine: Option<RenderEngine>,
    shown: Option<Shown>,
    /// 画像を表示している矩形。
    pub(crate) image: Rect,
    /// ポインタの下にある操作対象。
    pub(crate) hover: Option<Hit>,
    pub(crate) tool: Tool,
    feedback: Option<Feedback>,
    /// `engine` の GPU を持つウィンドウ。
    window: Option<WindowKey>,
}

impl Preview {
    /// 描画面を手放したウィンドウの資源を使わない。
    pub(crate) fn forget(&mut self, window: WindowKey) {
        if self.window == Some(window) {
            self.window = None;
            self.engine = None;
            self.shown = None;
        }
    }

    /// 状態が変わっていれば描き直す。
    pub(crate) fn refresh(
        &mut self,
        chrome: &mut Chrome,
        workspace: &Workspace,
        window: WindowKey,
    ) {
        if let Some(previous) = self.window
            && previous != window
        {
            self.forget(previous);
        }
        self.window = Some(window);
        let project = workspace.active();
        let usage = if workspace.playing() {
            Usage::Playing
        } else {
            Usage::Paused
        };
        let world = project.world();
        let shown = Shown {
            project: project.id(),
            revision: world.revision(),
            frame: world.current_frame(),
            media: zexium_media_runtime::cache::global().ready_generation(),
            usage,
        };
        if self.shown.as_ref() == Some(&shown) {
            return;
        }
        let format = world.get_project();
        let engine = match &mut self.engine {
            Some(engine) => engine,
            slot => {
                let Some((device, queue)) = chrome.gpu() else {
                    return;
                };
                match RenderEngine::new(device.clone(), queue.clone(), format.width, format.height)
                {
                    Ok(engine) => slot.insert(engine),
                    Err(error) => {
                        eprintln!("[Zexium] {error}");
                        return;
                    }
                }
            }
        };
        if [engine.render_width, engine.render_height] != [format.width, format.height]
            && let Err(error) = engine.resize_render_target(format.width, format.height)
        {
            eprintln!("[Zexium] {error}");
            return;
        }
        let (active, captured) = get_active_objects_system(world);
        engine.usage = usage;
        engine.render(world, &active, &captured, &format);
        chrome.set_image(Some(&engine.texture));
        self.shown = Some(shown);
    }

    /// `at` へのドラッグ中の表示を更新する。
    pub(crate) fn dragging(&mut self, dragged: &Dragged, at: Point, part: Hit) {
        self.feedback = Some(Feedback {
            part,
            guides: dragged.guides.clone(),
            readout: dragged.readout.clone(),
            at,
        });
    }

    /// ドラッグでの編集が始まっているか。
    pub(crate) const fn edited(&self) -> bool {
        self.feedback.is_some()
    }

    pub(crate) fn drag_ended(&mut self) {
        self.feedback = None;
    }

    pub(crate) fn view(
        &mut self,
        painter: &mut Painter,
        workspace: &Workspace,
        [x, y, w, h]: Rect,
    ) -> View {
        const MARGIN: f32 = 8.0;
        let style = painter.style;
        let world = workspace.active().world();
        let format = world.get_project();
        let size = [
            num::real_u32(format.width.max(1)),
            num::real_u32(format.height.max(1)),
        ];
        let fit = (MARGIN.mul_add(-2.0, w) / size[0])
            .min(MARGIN.mul_add(-2.0, h) / size[1])
            .max(0.0);
        let [iw, ih] = size.map(|side| (side * fit).floor());
        let [ix, iy] = [((w - iw) / 2.0).floor(), ((h - ih) / 2.0).floor()];
        self.image = [x + ix, y + iy, iw, ih];
        let marks = self.marks(Marks::new(style, [x, y, w, h]), workspace);
        let tools = self.tools(painter, workspace, [w, h]);
        View::clip()
            .size(w, h)
            .fill(style.base())
            .with(
                View::boxed()
                    .size(iw, ih)
                    .fill([0.0, 0.0, 0.0, 1.0])
                    .at(ix, iy),
            )
            .with(View::image(iw, ih).at(ix, iy))
            .with_all(marks)
            .target(painter.surface.tag(Part::Preview))
            .with_all(tools)
            .at(x, y)
    }

    /// 操作子の切り替え。動かせるものを選んでいる間だけ右上に置く。
    fn tools(
        &self,
        painter: &mut Painter,
        workspace: &Workspace,
        [w, _]: [f32; 2],
    ) -> Option<View> {
        /// `FloatingActionButton` の直径。
        const DIAMETER: f32 = 56.0;
        let world = workspace.active().world();
        let movable = world
            .selected_ids()
            .iter()
            .any(|&id| world.get_transform(id).is_some());
        if workspace.playing() || !movable {
            return None;
        }
        let (icon, label) = match self.tool {
            Tool::Frame => (IconName::Resize, "枠"),
            Tool::Move => (IconName::Move, "移動"),
            Tool::Rotate => (IconName::RotateCW, "回転"),
        };
        let style = painter.style;
        Some(
            FloatingActionButtonState::new(icon, tr(label))
                .view(style.theme, style.scale)
                .target(painter.surface.tag(Part::Tool(self.tool.next())))
                .at(w - DIAMETER - 12.0, 8.0),
        )
    }

    /// 再生中は映像を隠さないよう、何も重ねない。ドラッグ中はつまみを外す。
    fn marks(&self, mut marks: Marks, workspace: &Workspace) -> Vec<View> {
        if workspace.playing() {
            return marks.views;
        }
        let world = workspace.active().world();
        let (active, _) = get_active_objects_system(world);
        let shape = |id| outline(world, &active, id, self.image);
        let selected = world.selected_ids();
        if let Some(id) = self.hover.map(Hit::id)
            && !selected.contains(&id)
            && self.feedback.is_none()
            && let Some(shape) = shape(id)
        {
            marks.frame(&shape, 1.0);
        }
        for &id in selected {
            let Some(shape) = shape(id) else {
                continue;
            };
            marks.frame(&shape, 1.5);
            marks.pivot(&shape);
            if gizmo::locked(world, id) || world.get_transform(id).is_none() {
                continue;
            }
            self.manipulator(&mut marks, world, id, &shape);
        }
        if let Some(feedback) = &self.feedback {
            for &guide in &feedback.guides {
                marks.guide(guide);
            }
            if !feedback.readout.is_empty() {
                marks.readout(&feedback.readout, feedback.at);
            }
        }
        marks.views
    }

    /// 選んでいる操作子。ドラッグ中は、つかんでいる軸と輪だけを残す。
    fn manipulator(&self, marks: &mut Marks, world: &EcsWorld, id: usize, shape: &Outline) {
        let grabbed = self.feedback.as_ref().map(|feedback| feedback.part);
        let active = grabbed.or(self.hover);
        let stage = Stage::of(world, id, self.image);
        let basis = Basis::parent(world, id);
        match self.tool {
            Tool::Frame if grabbed.is_none() => marks.handles(shape),
            Tool::Frame => {}
            Tool::Move => {
                for axis in 0..3 {
                    let part = Hit::Axis(id, axis);
                    if grabbed.is_none_or(|grabbed| grabbed == part) {
                        let arrow = manipulator::arrow(&stage, shape, &basis, axis);
                        marks.arrow(arrow, axis, active == Some(part));
                    }
                }
            }
            Tool::Rotate => {
                let normals = basis.rotation_axes(world, id);
                for (axis, normal) in normals.into_iter().enumerate() {
                    let part = Hit::Ring(id, axis);
                    if grabbed.is_none_or(|grabbed| grabbed == part) {
                        let ring = manipulator::ring(&stage, shape, normal);
                        marks.ring(&ring, axis, active == Some(part));
                    }
                }
            }
        }
    }
}
