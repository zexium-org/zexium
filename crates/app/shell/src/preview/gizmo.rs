//! プレビュー上の操作子。

use super::outline::{Direction, Outline, Stage, outline};
use super::snap::Targets;
use super::{HANDLE_RADIUS, PICK_RADIUS, Point, angle, length, sub};
use crate::properties;
use crate::style::Rect;
use contixion::platform::Cursor;
use zexium_actions::{AnyAction, CameraParams, PreviewAction};
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::{ActiveObject, get_active_objects_system, parent_matrix};
use zexium_foundation::transform::Camera;
use zexium_object_api::UNIT_SIZE_PX;

/// 回転を刻む角度。
const ROTATE_STEP: f32 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hit {
    Scale(usize, Direction),
    Rotate(usize),
    Object(usize),
}

impl Hit {
    pub(crate) const fn id(self) -> usize {
        match self {
            Self::Scale(id, _) | Self::Rotate(id) | Self::Object(id) => id,
        }
    }
}

/// ロックされたレイヤー上か。
pub(super) fn locked(world: &EcsWorld, id: usize) -> bool {
    let layer = world
        .get_timeline_objects()
        .iter()
        .find(|object| usize::try_from(object.id) == Ok(id))
        .map(|object| object.layer);
    layer
        .and_then(|layer| usize::try_from(layer).ok())
        .and_then(|layer| world.layer_states().get(layer).copied())
        .is_some_and(|(_, locked)| locked)
}

/// `at` にあるもの。`handles` は選択中の枠のつまみを対象にするか。
pub(crate) fn hit(world: &EcsWorld, image: Rect, at: Point, handles: bool) -> Option<Hit> {
    let (active, _) = get_active_objects_system(world);
    let near = |point| length(sub(point, at)) <= HANDLE_RADIUS;
    if handles {
        let handle = world
            .selected_ids()
            .iter()
            .filter(|&&id| !locked(world, id))
            .find_map(|&id| {
                let shape = outline(world, &active, id, image)?;
                if near(shape.rotate_knob()) {
                    return Some(Hit::Rotate(id));
                }
                shape
                    .handles()
                    .find(|&(_, point)| near(point))
                    .map(|(direction, _)| Hit::Scale(id, direction))
            });
        if handle.is_some() {
            return handle;
        }
    }
    let mut found: Option<(usize, f32)> = None;
    for object in &active {
        let id = object.clip_instance as usize;
        let Some(shape) = outline(world, &active, id, image).filter(|_| !locked(world, id)) else {
            continue;
        };
        if shape.drawn && shape.contains(at) {
            // 後に描くものほど手前にある。
            found = Some((id, 0.0));
            continue;
        }
        let distance = length(sub(shape.pivot, at));
        if distance <= PICK_RADIUS && found.is_none_or(|(_, nearest)| distance < nearest) {
            found = Some((id, distance));
        }
    }
    // 描画しないものは中心で選ぶ。
    let undrawn = || {
        world.selected_ids().iter().copied().find(|&id| {
            !locked(world, id)
                && outline(world, &active, id, image).is_some_and(|shape| {
                    !shape.drawn && length(sub(shape.pivot, at)) <= PICK_RADIUS
                })
        })
    };
    found.map(|(id, _)| id).or_else(undrawn).map(Hit::Object)
}

/// `hit` に重ねたポインタの形。
pub(crate) fn cursor(world: &EcsWorld, image: Rect, hit: Hit) -> Cursor {
    let Hit::Scale(id, direction) = hit else {
        return Cursor::Grab;
    };
    let (active, _) = get_active_objects_system(world);
    match outline(world, &active, id, image) {
        // 角は縦横の両方を変えるため、向きを持つ形にしない。
        Some(shape) if direction.contains(&0) => {
            let [dx, dy] = sub(shape.at(direction), shape.at([0, 0]));
            if dx.abs() > dy.abs() {
                Cursor::ResizeHorizontal
            } else {
                Cursor::ResizeVertical
            }
        }
        _ => Cursor::Pointer,
    }
}

/// つまみを二度押ししたときの、初期値へ戻す編集。
pub(crate) fn reset(world: &EcsWorld, hit: Hit) -> Vec<AnyAction> {
    let values: &[(&str, f32)] = match hit {
        Hit::Scale(..) => &[("scale_x", 1.0), ("scale_y", 1.0)],
        Hit::Rotate(_) => &[("rot_z", 0.0)],
        Hit::Object(_) => &[],
    };
    values
        .iter()
        .flat_map(|&(key, value)| set(world, hit.id(), key, value))
        .collect()
}

#[derive(Debug, Clone, Copy)]
enum CameraMove {
    Orbit,
    Dolly,
    Pan,
}

#[derive(Debug, Clone)]
enum Kind {
    /// 開始時の x, y と、つかんだ枠の外接矩形。
    Move {
        starts: Vec<(usize, Point)>,
        bounds: [Point; 2],
        targets: Targets,
    },
    Center(Point),
    /// 開始時の拡大率。
    Scale {
        starts: Vec<(usize, Point)>,
        shape: Outline,
        direction: Direction,
    },
    /// 開始時の角度。
    Rotate {
        starts: Vec<(usize, f32)>,
        pivot: Point,
    },
    Camera(Camera, CameraMove),
}

/// 画面上のドラッグ。
#[derive(Debug, Clone)]
pub(crate) struct Gizmo {
    id: usize,
    kind: Kind,
    from: Point,
    stage: Stage,
    cursor: Cursor,
}

/// ある位置へのドラッグの結果。
pub(crate) struct Dragged {
    pub(crate) actions: Vec<AnyAction>,
    /// 吸着した位置を示す線。
    pub(super) guides: Vec<[Point; 2]>,
    /// 編集中の値。
    pub(super) readout: String,
}

/// 開始値として扱う、現在の区間の値。
pub(super) fn value(world: &EcsWorld, id: usize, key: &str) -> f32 {
    properties::ends(world, &properties::object_track(id, key)).map_or(0.0, |(start, _)| start)
}

fn set(world: &EcsWorld, id: usize, key: &str, value: f32) -> Vec<AnyAction> {
    properties::number_actions(world, &properties::object_track(id, key), false, value)
}

fn round(value: f32, digits: i32) -> f32 {
    let unit = 10f32.powi(digits);
    (value * unit).round() / unit
}

/// 押している修飾キー。
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Held {
    pub(crate) ctrl: bool,
    pub(crate) shift: bool,
    pub(crate) alt: bool,
}

/// `grabbed` と一緒に編集する対象。
fn group(world: &EcsWorld, grabbed: usize) -> impl Iterator<Item = usize> {
    let selected = world.selected_ids();
    let ids: Vec<usize> = if selected.contains(&grabbed) {
        selected.iter().copied().collect()
    } else {
        vec![grabbed]
    };
    ids.into_iter().filter(move |&id| {
        world.get_transform(id).is_some() && !locked(world, id) && !follows_selected(world, id)
    })
}

/// つかんだもの以外の描くオブジェクトと、画像の端と中央。
fn targets(
    world: &EcsWorld,
    active: &[ActiveObject],
    image: Rect,
    moving: &[(usize, Point)],
) -> Targets {
    let mut targets = Targets::of(image);
    active
        .iter()
        .map(|object| object.clip_instance as usize)
        .filter(|id| {
            !moving.iter().any(|(moved, _)| moved == id)
                && !std::iter::successors(world.parent_of(*id), |&p| world.parent_of(p))
                    .any(|parent| moving.iter().any(|&(moved, _)| moved == parent))
        })
        .filter_map(|id| outline(world, active, id, image))
        .for_each(|shape| targets.add(shape.bounds()));
    targets
}

impl Gizmo {
    /// `hit` をつかむ。
    pub(crate) fn grab(
        world: &EcsWorld,
        image: Rect,
        hit: Hit,
        from: Point,
        held: Held,
    ) -> Option<Self> {
        let id = hit.id();
        let (active, _) = get_active_objects_system(world);
        let shape = outline(world, &active, id, image)?;
        let pairs = |x: &str, y: &str| -> Vec<(usize, Point)> {
            group(world, id)
                .map(|id| (id, [value(world, id, x), value(world, id, y)]))
                .collect()
        };
        let kind = match hit {
            Hit::Object(_) if held.ctrl && held.alt => {
                let transform = world.get_transform(id)?;
                Kind::Center([transform.center_x, transform.center_y])
            }
            Hit::Object(_) => {
                let starts = pairs("x", "y");
                let targets = targets(world, &active, image, &starts);
                Kind::Move {
                    starts,
                    bounds: shape.bounds(),
                    targets,
                }
            }
            Hit::Scale(_, direction) => Kind::Scale {
                starts: pairs("scale_x", "scale_y"),
                shape,
                direction,
            },
            Hit::Rotate(_) => Kind::Rotate {
                starts: group(world, id)
                    .map(|id| (id, value(world, id, "rot_z")))
                    .collect(),
                pivot: shape.pivot,
            },
        };
        let cursor = match cursor(world, image, hit) {
            Cursor::Grab => Cursor::Grabbing,
            other => other,
        };
        Some(Self {
            id,
            kind,
            from,
            stage: Stage::of(world, id, image),
            cursor,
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
            stage: Stage::of(world, id, image),
            cursor: Cursor::Grabbing,
        })
    }

    pub(crate) const fn start(&self) -> Point {
        self.from
    }

    pub(crate) const fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// ドラッグ前の値へ戻す編集。
    pub(crate) fn cancel(&self, world: &EcsWorld) -> Vec<AnyAction> {
        // 吸着は開始値をずらすため止める。
        let held = Held {
            ctrl: true,
            ..Held::default()
        };
        self.drag(world, self.from, held).actions
    }

    /// ポインタが `at` にあるときの編集。何度適用しても同じ結果になる。
    pub(crate) fn drag(&self, world: &EcsWorld, at: Point, held: Held) -> Dragged {
        let mut guides = Vec::new();
        let (actions, readout) = match &self.kind {
            Kind::Move {
                starts,
                bounds,
                targets,
            } => {
                let mut moved = sub(at, self.from);
                let fixed = held
                    .shift
                    .then(|| usize::from(moved[0].abs() >= moved[1].abs()));
                if let Some(axis) = fixed {
                    moved[axis] = 0.0;
                }
                for axis in (0..2).filter(|&axis| !held.ctrl && fixed != Some(axis)) {
                    let [min, max] = bounds.map(|corner| corner[axis] + moved[axis]);
                    if let Some((shift, line)) = targets.nearest(axis, min, max) {
                        moved[axis] += shift;
                        guides.push(self.stage.guide(axis, line));
                    }
                }
                let to = [self.from[0] + moved[0], self.from[1] + moved[1]];
                let delta = self.stage.delta(self.from, to);
                let mut readout = String::new();
                let actions = starts
                    .iter()
                    .flat_map(|&(id, [x, y])| {
                        let [dx, dy] = in_parent_space(world, id, delta);
                        let [x, y] = [round(x + dx, 1), round(y + dy, 1)];
                        if id == self.id {
                            readout = format!("X {x}  Y {y}");
                        }
                        [set(world, id, "x", x), set(world, id, "y", y)].concat()
                    })
                    .collect();
                (actions, readout)
            }
            Kind::Center([x, y]) => {
                let delta = self.stage.delta(self.from, at);
                let [dx, dy] = in_parent_space(world, self.id, delta);
                let action = AnyAction::Preview(PreviewAction::SetCenterOffset {
                    id: self.id,
                    center_x: x + dx / UNIT_SIZE_PX,
                    center_y: y + dy / UNIT_SIZE_PX,
                });
                (vec![action], String::new())
            }
            Kind::Scale {
                starts,
                shape,
                direction,
            } => {
                let [rx, ry] = ratios(shape, *direction, self.from, at, held.shift);
                let mut readout = String::new();
                let actions = starts
                    .iter()
                    .flat_map(|&(id, [x, y])| {
                        let [x, y] = [round(x * rx, 3), round(y * ry, 3)];
                        if id == self.id {
                            let [w, h] = [x, y].map(|scale| round(scale * 100.0, 1));
                            readout = format!("横 {w}%  縦 {h}%");
                        }
                        [set(world, id, "scale_x", x), set(world, id, "scale_y", y)].concat()
                    })
                    .collect();
                (actions, readout)
            }
            Kind::Rotate { starts, pivot } => {
                // 画面の y は下向き、場面の角度は反時計回りが正。
                let turn = angle(sub(self.from, *pivot)) - angle(sub(at, *pivot));
                let turn = (turn + 180.0).rem_euclid(360.0) - 180.0;
                let mut readout = String::new();
                let actions = starts
                    .iter()
                    .flat_map(|&(id, start)| {
                        let turned = start + turn;
                        let turned = if held.shift {
                            (turned / ROTATE_STEP).round() * ROTATE_STEP
                        } else {
                            round(turned, 1)
                        };
                        if id == self.id {
                            readout = format!("{turned}°");
                        }
                        set(world, id, "rot_z", turned)
                    })
                    .collect();
                (actions, readout)
            }
            Kind::Camera(camera, movement) => {
                let camera = moved_camera(*camera, sub(at, self.from), *movement);
                let action = AnyAction::Preview(PreviewAction::SetCamera {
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
                });
                (vec![action], String::new())
            }
        };
        Dragged {
            actions,
            guides,
            readout,
        }
    }
}

/// つまみを `from` から `at` へ動かしたときの、横と縦の倍率。
///
/// 角は縦横比を保ち、辺は 1 軸を変える。`free` はその逆にする。
fn ratios(shape: &Outline, direction: Direction, from: Point, at: Point, free: bool) -> Point {
    let [start, end] = [shape.local(from), shape.local(at)];
    let axis = |axis: usize| {
        if start[axis].abs() < 1e-3 {
            1.0
        } else {
            (end[axis] / start[axis]).max(0.01)
        }
    };
    let corner = !direction.contains(&0);
    if corner && free {
        return [axis(0), axis(1)];
    }
    if corner {
        let [a, b] = [sub(from, shape.pivot), sub(at, shape.pivot)];
        let ratio = ((a[0] * b[0] + a[1] * b[1]) / length(a).powi(2).max(1.0)).max(0.01);
        return [ratio; 2];
    }
    let held = usize::from(direction[0] == 0);
    let ratio = axis(held);
    if free {
        [ratio; 2]
    } else if held == 0 {
        [ratio, 1.0]
    } else {
        [1.0, ratio]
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
