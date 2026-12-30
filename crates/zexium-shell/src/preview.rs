//! 実描画の表示と、画面上での直接操作。

use contixion::shell::Chrome;
use contixion::widgets::view::View;
use zexium_actions::{AnyAction, CameraParams, PreviewAction};
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::{ActiveObject, get_active_objects_system, resolve_object_camera};
use zexium_ecs::transform::{
    Camera, Projection, compute_global_matrix, compute_mvp, compute_perspective_matrix,
    compute_view_matrix, mat4_inverse, mat4_mul,
};
use zexium_object_api::UNIT_SIZE_PX;
use zexium_renderer::{RenderEngine, Usage};
use zexium_session::Workspace;

use crate::control::Painter;
use crate::properties;
use crate::style::{Rect, Style};
use crate::surface::Part;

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
    let mvp = compute_mvp(
        &compute_global_matrix(&world.get_transform(id)?),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hit {
    Scale(usize),
    Rotate(usize),
    Object(usize),
}

pub(crate) fn hit(world: &EcsWorld, image: Rect, at: Point) -> Option<Hit> {
    let (active, _) = get_active_objects_system(world);
    for &id in world.selected_ids() {
        if let Some(shape) = outline(world, &active, id, image) {
            let near = |anchor| length(sub(anchor, at)) <= ANCHOR_RADIUS;
            if near(shape.rotate) {
                return Some(Hit::Rotate(id));
            }
            if near(shape.scale) {
                return Some(Hit::Scale(id));
            }
        }
    }
    let mut found: Option<(usize, f32)> = None;
    for object in &active {
        let id = object.clip_instance as usize;
        let Some(shape) = outline(world, &active, id, image) else {
            continue;
        };
        if shape.corners.is_some_and(|corners| inside(at, &corners)) {
            // 後に描くものほど手前にある。
            found = Some((id, 0.0));
            continue;
        }
        let distance = length(sub(shape.origin, at));
        if distance <= PICK_RADIUS && found.is_none_or(|(_, nearest)| distance < nearest) {
            found = Some((id, distance));
        }
    }
    found.map(|(id, _)| Hit::Object(id))
}

#[derive(Debug, Clone, Copy)]
enum CameraMove {
    Orbit,
    Dolly,
    Pan,
}

#[derive(Debug, Clone)]
enum Kind {
    /// 開始時の x, y。
    Move(Vec<(usize, Point)>),
    Center(Vec<(usize, Point)>),
    /// 開始時の拡大率。
    Scale(Point),
    /// 開始時の角度。
    Rotate(f32),
    Camera(Camera, CameraMove),
}

/// 画面上のドラッグ。
#[derive(Debug, Clone)]
pub(crate) struct Gizmo {
    id: usize,
    kind: Kind,
    from: Point,
    origin: Point,
    stage: Stage,
}

/// 開始値として扱う、現在の区間の値。
fn value(world: &EcsWorld, id: usize, key: &str) -> f32 {
    properties::ends(world, &properties::object_track(id, key)).map_or(0.0, |(start, _)| start)
}

/// 押している修飾キー。
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Held {
    pub(crate) ctrl: bool,
    pub(crate) shift: bool,
    pub(crate) alt: bool,
}

impl Gizmo {
    /// 選択済みのオブジェクトを `hit` からつかむ。
    pub(crate) fn grab(
        world: &EcsWorld,
        image: Rect,
        hit: Hit,
        from: Point,
        held: Held,
    ) -> Option<Self> {
        let (Hit::Scale(id) | Hit::Rotate(id) | Hit::Object(id)) = hit;
        let point = |id, x: &str, y: &str| [value(world, id, x), value(world, id, y)];
        let kind = match hit {
            Hit::Object(_) if held.ctrl && held.alt => {
                let center = world.get_transform(id)?;
                Kind::Center(vec![(id, [center.center_x, center.center_y])])
            }
            Hit::Rotate(_) => Kind::Rotate(value(world, id, "rot_z")),
            Hit::Scale(_) if held.alt => Kind::Rotate(value(world, id, "rot_z")),
            Hit::Object(_) if !held.alt => Kind::Move(
                world
                    .selected_ids()
                    .iter()
                    .filter(|id| world.get_transform(**id).is_some())
                    .map(|&id| (id, point(id, "x", "y")))
                    .collect(),
            ),
            _ => Kind::Scale(point(id, "scale_x", "scale_y")),
        };
        Some(Self {
            id,
            kind,
            from,
            origin: outline(world, &get_active_objects_system(world).0, id, image)?.origin,
            stage: Stage::of(world, id, image),
        })
    }

    /// 選択中のカメラをつかむ。
    pub(crate) fn grab_camera(
        world: &EcsWorld,
        image: Rect,
        from: Point,
        held: Held,
    ) -> Option<Self> {
        let (id, camera) = world
            .selected_ids()
            .iter()
            .find_map(|&id| Some((id, world.get_camera_params(id)?)))?;
        let movement = if held.ctrl {
            CameraMove::Dolly
        } else if held.shift {
            CameraMove::Pan
        } else {
            CameraMove::Orbit
        };
        Some(Self {
            id,
            kind: Kind::Camera(camera, movement),
            from,
            origin: from,
            stage: Stage::of(world, id, image),
        })
    }

    pub(crate) const fn start(&self) -> Point {
        self.from
    }

    /// ポインタが `at` にあるときの編集。何度適用しても同じ結果になる。
    pub(crate) fn drag(&self, world: &EcsWorld, at: Point) -> Vec<AnyAction> {
        let set = |id, key: &str, value| {
            properties::number_actions(world, &properties::object_track(id, key), false, value)
        };
        match &self.kind {
            Kind::Move(starts) => {
                let [dx, dy] = self.stage.delta(self.from, at);
                starts
                    .iter()
                    .flat_map(|&(id, [x, y])| {
                        [set(id, "x", x + dx), set(id, "y", y + dy)]
                            .into_iter()
                            .flatten()
                    })
                    .collect()
            }
            Kind::Center(starts) => {
                let [dx, dy] = self.stage.delta(self.from, at);
                starts
                    .iter()
                    .map(|&(id, [x, y])| {
                        AnyAction::Preview(PreviewAction::SetCenterOffset {
                            id,
                            center_x: x + dx / UNIT_SIZE_PX,
                            center_y: y + dy / UNIT_SIZE_PX,
                        })
                    })
                    .collect()
            }
            Kind::Scale([x, y]) => {
                let start = length(sub(self.from, self.origin)).max(1.0);
                let ratio = (length(sub(at, self.origin)) / start).max(0.01);
                [
                    set(self.id, "scale_x", x * ratio),
                    set(self.id, "scale_y", y * ratio),
                ]
                .concat()
            }
            Kind::Rotate(start) => {
                // 画面の y は下向き、場面の角度は反時計回りが正。
                let turn = angle(sub(self.from, self.origin)) - angle(sub(at, self.origin));
                let turn = (turn + 180.0).rem_euclid(360.0) - 180.0;
                set(self.id, "rot_z", start + turn)
            }
            Kind::Camera(camera, movement) => {
                let camera = moved_camera(*camera, sub(at, self.from), *movement);
                vec![AnyAction::Preview(PreviewAction::SetCamera {
                    id: self.id,
                    camera: CameraParams {
                        pos: [camera.pos_x, camera.pos_y, camera.pos_z],
                        target: [camera.target_x, camera.target_y, camera.target_z],
                        near: camera.near,
                        far: camera.far,
                        tilt_deg: camera.tilt_deg,
                        fov_deg: camera.fov_deg,
                        focus_distance: camera.focus_distance,
                        depth_blur_strength: camera.depth_blur_strength,
                    },
                })]
            }
        }
    }
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = v
        .iter()
        .map(|axis| axis * axis)
        .sum::<f32>()
        .sqrt()
        .max(1e-6);
    v.map(|axis| axis / length)
}

fn moved_camera(start: Camera, delta: Point, movement: CameraMove) -> Camera {
    let [dx, dy] = delta.map(|axis| axis * 0.35);
    let target = [start.target_x, start.target_y, start.target_z];
    let offset = [
        start.pos_x - target[0],
        start.pos_y - target[1],
        start.pos_z - target[2],
    ];
    let radius = offset
        .iter()
        .map(|axis| axis * axis)
        .sum::<f32>()
        .sqrt()
        .max(1.0);
    let (offset, shift) = match movement {
        CameraMove::Orbit => {
            let yaw = offset[0].atan2(offset[2]) + dx.to_radians();
            let pitch = ((offset[1] / radius).asin() + dy.to_radians()).clamp(-1.5, 1.5);
            let flat = radius * pitch.cos();
            (
                [flat * yaw.sin(), radius * pitch.sin(), flat * yaw.cos()],
                [0.0; 3],
            )
        }
        CameraMove::Dolly => {
            let ratio = dy.mul_add(4.0, radius).max(1.0) / radius;
            (offset.map(|axis| axis * ratio), [0.0; 3])
        }
        CameraMove::Pan => {
            let forward = normalize(offset.map(|axis| -axis));
            let right = normalize([forward[2], 0.0, -forward[0]]);
            let up = normalize([
                right[1] * forward[2] - right[2] * forward[1],
                right[2] * forward[0] - right[0] * forward[2],
                right[0] * forward[1] - right[1] * forward[0],
            ]);
            (
                offset,
                std::array::from_fn(|axis| (right[axis] * dx - up[axis] * dy) * 2.0),
            )
        }
    };
    let target: [f32; 3] = std::array::from_fn(|axis| target[axis] + shift[axis]);
    Camera {
        pos_x: target[0] + offset[0],
        pos_y: target[1] + offset[1],
        pos_z: target[2] + offset[2],
        target_x: target[0],
        target_y: target[1],
        target_z: target[2],
        ..start
    }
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

#[cfg(test)]
mod tests {
    use super::{Gizmo, Held, Hit, hit, outline, value};
    use crate::style::Rect;

    const IMAGE: Rect = [100.0, 50.0, 960.0, 540.0];

    fn origin(workspace: &zexium_session::Workspace, id: usize) -> [f32; 2] {
        let world = workspace.active().world();
        let (active, _) = zexium_ecs::systems::get_active_objects_system(world);
        outline(world, &active, id, IMAGE).unwrap().origin
    }

    fn drag(hit: Hit, from: [f32; 2], to: [f32; 2]) -> (zexium_session::Workspace, usize) {
        let dir = tempfile::tempdir().unwrap();
        let (mut workspace, id) = crate::fixture::with_text(&dir);
        let world = workspace.active().world();
        let gizmo = Gizmo::grab(world, IMAGE, hit, from, Held::default()).unwrap();
        // 同じ位置を 2 回適用しても変わらない。
        for _ in 0..2 {
            for action in gizmo.drag(workspace.active().world(), to) {
                workspace.apply(action).unwrap();
            }
        }
        (workspace, id)
    }

    #[test]
    fn moved_object_follows_the_pointer() {
        let dir = tempfile::tempdir().unwrap();
        let (workspace, id) = crate::fixture::with_text(&dir);
        let from = origin(&workspace, id);
        assert_eq!(
            hit(workspace.active().world(), IMAGE, from),
            Some(Hit::Object(id))
        );
        let to = [from[0] + 120.0, from[1] - 60.0];
        let (workspace, id) = drag(Hit::Object(id), from, to);
        let origin = origin(&workspace, id);
        assert!((origin[0] - to[0]).abs() < 1.0, "{origin:?} {to:?}");
        assert!((origin[1] - to[1]).abs() < 1.0, "{origin:?} {to:?}");
    }

    #[test]
    fn scale_follows_the_distance_from_the_origin() {
        let dir = tempfile::tempdir().unwrap();
        let (workspace, id) = crate::fixture::with_text(&dir);
        let [x, y] = origin(&workspace, id);
        let before = value(workspace.active().world(), id, "scale_x");
        let (workspace, id) = drag(Hit::Scale(id), [x + 10.0, y], [x + 20.0, y]);
        let after = value(workspace.active().world(), id, "scale_x");
        assert!((after - before * 2.0).abs() < 1e-3, "{after}");
    }
}
