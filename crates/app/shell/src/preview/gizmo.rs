//! プレビュー上の操作子。

use super::{ANCHOR_RADIUS, PICK_RADIUS, Point, Stage, angle, inside, length, outline, sub};
use crate::properties;
use crate::style::Rect;
use zexium_actions::{AnyAction, CameraParams, PreviewAction};
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::{get_active_objects_system, parent_matrix};
use zexium_foundation::transform::Camera;
use zexium_object_api::UNIT_SIZE_PX;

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
pub(super) fn value(world: &EcsWorld, id: usize, key: &str) -> f32 {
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
                    .filter(|&&id| {
                        world.get_transform(id).is_some() && !follows_selected(world, id)
                    })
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
                let delta = self.stage.delta(self.from, at);
                starts
                    .iter()
                    .flat_map(|&(id, [x, y])| {
                        let [dx, dy] = in_parent_space(world, id, delta);
                        [set(id, "x", x + dx), set(id, "y", y + dy)]
                            .into_iter()
                            .flatten()
                    })
                    .collect()
            }
            Kind::Center(starts) => {
                let delta = self.stage.delta(self.from, at);
                starts
                    .iter()
                    .map(|&(id, [x, y])| {
                        let [dx, dy] = in_parent_space(world, id, delta);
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

/// 選択中の祖先と一緒に動くか。
fn follows_selected(world: &EcsWorld, id: usize) -> bool {
    std::iter::successors(world.parent_of(id), |&parent| world.parent_of(parent))
        .any(|ancestor| world.selected_ids().contains(&ancestor))
}

/// 画面上の移動量を、親の回転と拡大を除いた量にする。
fn in_parent_space(world: &EcsWorld, id: usize, [dx, dy]: Point) -> Point {
    let Some(parent) = parent_matrix(world, id) else {
        return [dx, dy];
    };
    let [a, b, _, _, c, d, ..] = parent.0;
    let determinant = a * d - c * b;
    if determinant.abs() < 1e-6 {
        return [dx, dy];
    }
    [
        (d * dx - c * dy) / determinant,
        (a * dy - b * dx) / determinant,
    ]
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
