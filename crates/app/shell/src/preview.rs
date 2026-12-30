//! 実描画の表示と、画面上での直接操作。

use contixion::shell::Chrome;
use contixion::widgets::view::View;
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::{
    ActiveObject, get_active_objects_system, parent_matrix, resolve_object_camera,
};
use zexium_foundation::transform::{
    Camera, Projection, compute_chained_matrix, compute_global_matrix, compute_mvp,
    compute_perspective_matrix, compute_view_matrix, mat4_inverse, mat4_mul,
};
use zexium_renderer::{RenderEngine, Usage};
use zexium_session::Workspace;

use crate::control::Painter;
use crate::properties;
use crate::style::{Rect, Style};
use crate::surface::Part;

mod gizmo;
#[cfg(test)]
mod tests;

#[cfg(test)]
use gizmo::value;
pub(crate) use gizmo::{Gizmo, Held, Hit, hit};

const ANCHOR_RADIUS: f32 = 8.0;
const PICK_RADIUS: f32 = 24.0;
const ANCHOR_OFFSET: f32 = 48.0;
const ROTATE_GAP: f32 = 16.0;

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

/// 列優先の行列 `m` で同次座標を写す。
fn transform(m: &[f32; 16], p: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|row| (0..4).map(|column| m[column * 4 + row] * p[column]).sum())
}

fn divide([x, y, z, w]: [f32; 4]) -> Option<[f32; 3]> {
    (w.abs() > 1e-6).then_some([x / w, y / w, z / w])
}

/// 描画と同じ射影で、場面と画面を対応させる。
#[derive(Debug, Clone, Copy)]
struct Stage {
    camera: Camera,
    size: [f32; 2],
    image: Rect,
}

impl Stage {
    fn of(world: &EcsWorld, id: usize, image: Rect) -> Self {
        let project = world.get_project();
        Self {
            camera: resolve_object_camera(world, id),
            size: [project.width.max(1) as f32, project.height.max(1) as f32],
            image,
        }
    }

    fn to_screen(self, [x, y, _]: [f32; 3]) -> Point {
        let [left, top, w, h] = self.image;
        [
            x.mul_add(0.5, 0.5).mul_add(w, left),
            y.mul_add(-0.5, 0.5).mul_add(h, top),
        ]
    }

    /// 行列 `mvp` で写した `points` の画面上の位置。
    fn place<const N: usize>(self, mvp: &[f32; 16], points: [Point; N]) -> Option<[Point; N]> {
        let mut screen = points;
        for point in &mut screen {
            *point = self.to_screen(divide(transform(mvp, [point[0], point[1], 0.0, 1.0]))?);
        }
        Some(screen)
    }

    /// 画面上の点を通る視線と z=0 の面の交点。
    fn unproject(self, inverse: &[f32; 16], at: Point) -> Option<Point> {
        let [left, top, w, h] = self.image;
        let x = (at[0] - left) / w.max(1.0) * 2.0 - 1.0;
        let y = 1.0 - (at[1] - top) / h.max(1.0) * 2.0;
        let near = divide(transform(inverse, [x, y, -1.0, 1.0]))?;
        let far = divide(transform(inverse, [x, y, 1.0, 1.0]))?;
        let depth = far[2] - near[2];
        (depth.abs() > 1e-6).then(|| {
            let t = -near[2] / depth;
            [
                t.mul_add(far[0] - near[0], near[0]),
                t.mul_add(far[1] - near[1], near[1]),
            ]
        })
    }

    /// 画面上の移動を、z=0 の面での移動へ変える。
    fn delta(self, from: Point, to: Point) -> Point {
        let Camera {
            fov_deg, near, far, ..
        } = self.camera;
        let projection =
            compute_perspective_matrix(fov_deg, self.size[0] / self.size[1], near, far);
        let inverse = mat4_inverse(&mat4_mul(&projection, &compute_view_matrix(&self.camera)));
        let exact = inverse.and_then(|inverse| {
            Some(sub(
                self.unproject(&inverse, to)?,
                self.unproject(&inverse, from)?,
            ))
        });
        exact.unwrap_or_else(|| {
            let scale = self.size[0] / self.image[2].max(1.0);
            let [dx, dy] = sub(to, from);
            [dx * scale, -dy * scale]
        })
    }
}

/// オブジェクトの画面上の形。
struct Outline {
    origin: Point,
    corners: Option<[Point; 4]>,
    scale: Point,
    rotate: Point,
}

/// 描画に使う行列。描かないもの (グループ制御など) は自身の変形から求める。
fn matrix(world: &EcsWorld, active: &[ActiveObject], id: usize) -> Option<([f32; 16], bool)> {
    if let Some(object) = active
        .iter()
        .find(|object| object.clip_instance == id as u64)
    {
        return Some((object.mvp, true));
    }
    let (start, end) = properties::span(world, id)?;
    if !(start..end).contains(&world.current_frame()) {
        return None;
    }
    let project = world.get_project();
    let camera = resolve_object_camera(world, id);
    let own = compute_global_matrix(&world.get_transform(id)?);
    let mvp = compute_mvp(
        &compute_chained_matrix(parent_matrix(world, id).as_slice(), &own),
        &camera,
        project.width.max(1) as f32,
        project.height.max(1) as f32,
        Projection::Perspective {
            fov_deg: camera.fov_deg,
        },
    );
    Some((mvp, false))
}

fn outline(world: &EcsWorld, active: &[ActiveObject], id: usize, image: Rect) -> Option<Outline> {
    let stage = Stage::of(world, id, image);
    let (mvp, drawn) = matrix(world, active, id)?;
    let [origin] = stage.place(&mvp, [[0.0; 2]])?;
    let corners = if drawn {
        stage.place(&mvp, [[-0.5, 0.5], [0.5, 0.5], [0.5, -0.5], [-0.5, -0.5]])
    } else {
        None
    };
    let (scale, rotate) = corners.map_or(
        (
            [origin[0] + ANCHOR_OFFSET, origin[1] + ANCHOR_OFFSET],
            [origin[0], origin[1] - ANCHOR_OFFSET],
        ),
        |corners| {
            let top = [
                f32::midpoint(corners[0][0], corners[1][0]),
                f32::midpoint(corners[0][1], corners[1][1]),
            ];
            let up = sub(top, origin);
            let reach = ROTATE_GAP / length(up).max(1.0);
            (
                corners[2],
                [up[0].mul_add(reach, top[0]), up[1].mul_add(reach, top[1])],
            )
        },
    );
    Some(Outline {
        origin,
        corners,
        scale,
        rotate,
    })
}

fn inside(p: Point, corners: &[Point; 4]) -> bool {
    let side = |index: usize| {
        let (a, b) = (corners[index], corners[(index + 1) % 4]);
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0.0
    };
    (1..4).all(|index| side(index) == side(0))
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
pub(crate) struct Preview {
    engine: Option<RenderEngine>,
    shown: Option<Shown>,
    /// 画像を表示している矩形。
    pub(crate) image: Rect,
}

impl Preview {
    /// 状態が変わっていれば描き直す。
    pub(crate) fn refresh(&mut self, chrome: &mut Chrome, workspace: &Workspace) {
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
                slot.insert(RenderEngine::new(
                    device.clone(),
                    queue.clone(),
                    format.width,
                    format.height,
                ))
            }
        };
        if [engine.render_width, engine.render_height] != [format.width, format.height] {
            engine.resize_render_target(format.width, format.height);
        }
        let (active, captured) = get_active_objects_system(world);
        engine.usage = usage;
        engine.render(world, &active, &captured, &format);
        chrome.set_image(Some(&engine.texture));
        self.shown = Some(shown);
    }

    pub(crate) fn view(
        &mut self,
        painter: &mut Painter,
        world: &EcsWorld,
        [x, y, w, h]: Rect,
    ) -> View {
        const MARGIN: f32 = 8.0;
        let style = painter.style;
        let format = world.get_project();
        let size = [format.width.max(1) as f32, format.height.max(1) as f32];
        let fit = ((w - MARGIN * 2.0) / size[0])
            .min((h - MARGIN * 2.0) / size[1])
            .max(0.0);
        let [iw, ih] = size.map(|side| (side * fit).floor());
        let [ix, iy] = [((w - iw) / 2.0).floor(), ((h - ih) / 2.0).floor()];
        self.image = [x + ix, y + iy, iw, ih];
        let mut handles = Vec::new();
        let (active, _) = get_active_objects_system(world);
        for &id in world.selected_ids() {
            if let Some(shape) = outline(world, &active, id, self.image) {
                handles.extend(marks(style, &shape, [x, y, w, h]));
            }
        }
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
            .with_all(handles)
            .target(painter.surface.tag(Part::Preview))
            .at(x, y)
    }
}

/// 選択の枠と、拡大・回転のつまみ。
fn marks(style: Style, shape: &Outline, area: Rect) -> Vec<View> {
    let mut marks = Vec::new();
    let mut dot = |at: Point, size: f32, round: f32| {
        let [x, y] = [at[0] - area[0] - size / 2.0, at[1] - area[1] - size / 2.0];
        if x >= 0.0 && y >= 0.0 && x < area[2] && y < area[3] {
            marks.push(
                View::boxed()
                    .size(size, size)
                    .fill(style.accent())
                    .radius(round)
                    .at(x, y),
            );
        }
    };
    if let Some(corners) = shape.corners {
        for index in 0..4 {
            let (a, b) = (corners[index], corners[(index + 1) % 4]);
            let [dx, dy] = sub(b, a);
            let steps = (length([dx, dy]) / 6.0).clamp(1.0, 80.0) as u16;
            for step in 0..steps {
                let t = f32::from(step) / f32::from(steps);
                dot([t.mul_add(dx, a[0]), t.mul_add(dy, a[1])], 2.0, 0.0);
            }
        }
    }
    dot(shape.origin, 4.0, 2.0);
    dot(shape.scale, 10.0, 0.0);
    dot(shape.rotate, 10.0, 5.0);
    marks
}
