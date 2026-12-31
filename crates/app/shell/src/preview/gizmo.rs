//! プレビュー上の操作子。

use super::manipulator::{self, Tool, plane};
use super::outline::{Direction, Outline, outline};
use super::pose::Basis;
use super::snap::Targets;
use super::space::{Stage, Vector, add, cross, dot, minus, normalize, scaled};
use super::{HANDLE_RADIUS, PICK_RADIUS, Point, angle, length, sub};
use crate::properties;
use crate::style::Rect;
use contixion::platform::Cursor;
use zexium_actions::{AnyAction, CameraParams, PreviewAction};
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::{ActiveObject, get_active_objects_system};
use zexium_foundation::lane;
use zexium_foundation::transform::Camera;
use zexium_infra::localization::tr;
use zexium_object_api::UNIT_SIZE_PX;

/// 回転を刻む角度。
const ROTATE_STEP: f32 = 15.0;
/// 軸の移動を刻む長さ。
const MOVE_STEP: f32 = 10.0;
/// 視線と面の角度がこれより浅いときは、面の交点を使わない。
const EDGE_ON: f32 = 0.2;
const POSITION: [&str; 3] = ["x", "y", "z"];
const ROTATION: [&str; 3] = ["rot_x", "rot_y", "rot_z"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Scale(usize, Direction),
    Rotate(usize),
    Object(usize),
    /// 0, 1, 2 は x, y, z の移動軸。
    Axis(usize, usize),
    /// 0, 1, 2 は `rot_x`, `rot_y`, `rot_z` の輪。
    Ring(usize, usize),
}

impl Hit {
    pub(crate) const fn id(self) -> usize {
        match self {
            Self::Scale(id, _)
            | Self::Rotate(id)
            | Self::Object(id)
            | Self::Axis(id, _)
            | Self::Ring(id, _) => id,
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

/// 選択中の操作子のうち `at` にあるもの。
fn hit_handle(
    world: &EcsWorld,
    active: &[ActiveObject],
    image: Rect,
    at: Point,
    tool: Tool,
) -> Option<Hit> {
    let near = |point| length(sub(point, at)) <= HANDLE_RADIUS;
    world
        .selected_ids()
        .iter()
        .filter(|&&id| !locked(world, id) && world.get_transform(id).is_some())
        .find_map(|&id| {
            let shape = outline(world, active, id, image)?;
            let manipulated = || {
                let stage = Stage::of(world, id, image);
                let basis = Basis::parent(world, id);
                let axis = manipulator::pick(world, &stage, &shape, &basis, id, tool, at)?;
                Some(match tool {
                    Tool::Rotate => Hit::Ring(id, axis),
                    _ => Hit::Axis(id, axis),
                })
            };
            if tool != Tool::Frame {
                return manipulated();
            }
            if near(shape.rotate_knob()) {
                return Some(Hit::Rotate(id));
            }
            shape
                .handles()
                .find(|&(_, point)| near(point))
                .map(|(direction, _)| Hit::Scale(id, direction))
        })
}

/// `at` にあるもの。`tool` は選択中の枠の操作子で、なければ本体だけを対象にする。
pub fn hit(world: &EcsWorld, image: Rect, at: Point, tool: Option<Tool>) -> Option<Hit> {
    let (active, _) = get_active_objects_system(world);
    if let Some(handle) = tool.and_then(|tool| hit_handle(world, &active, image, at, tool)) {
        return Some(handle);
    }
    let mut found: Option<(usize, f32)> = None;
    for object in &active {
        let id = usize::try_from(object.clip_instance).unwrap_or(usize::MAX);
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
pub fn cursor(world: &EcsWorld, image: Rect, hit: Hit) -> Cursor {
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
pub fn reset(world: &EcsWorld, hit: Hit) -> Vec<AnyAction> {
    let values: &[(&str, f32)] = match hit {
        Hit::Scale(..) => &[("scale_x", 1.0), ("scale_y", 1.0)],
        Hit::Rotate(_) => &[("rot_z", 0.0)],
        Hit::Axis(_, axis) => return set(world, hit.id(), lane::of3(POSITION, axis), 0.0),
        Hit::Ring(_, axis) => return set(world, hit.id(), lane::of3(ROTATION, axis), 0.0),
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
    /// 画面に平行な移動。開始時の x, y, z と、つかんだ枠の外接矩形。
    Move {
        starts: Vec<(usize, Vector)>,
        bounds: [Point; 2],
        targets: Targets,
        /// 移動する面の中心と法線。
        plane: (Vector, Vector),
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
    /// 1 軸の移動。
    Axis {
        starts: Vec<(usize, Vector)>,
        axis: usize,
        origin: Vector,
        /// パラメータ 1 あたりの場面内の移動。
        step: Vector,
        /// 軸が視線にほぼ平行で、縦のドラッグを使う。
        depth: bool,
    },
    /// 1 軸まわりの回転。
    Ring {
        starts: Vec<(usize, f32)>,
        axis: usize,
        origin: Vector,
        normal: Vector,
    },
    Camera(Camera, CameraMove),
}

/// 画面上のドラッグ。
#[derive(Debug, Clone)]
pub struct Gizmo {
    id: usize,
    kind: Kind,
    from: Point,
    stage: Stage,
    cursor: Cursor,
    part: Hit,
}

/// ある位置へのドラッグの結果。
pub struct Dragged {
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
pub struct Held {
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
    moving: &[(usize, Vector)],
) -> Targets {
    let mut targets = Targets::of(image);
    active
        .iter()
        .map(|object| usize::try_from(object.clip_instance).unwrap_or(usize::MAX))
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
        let stage = Stage::of(world, id, image);
        let pairs = |x: &str, y: &str| -> Vec<(usize, Point)> {
            group(world, id)
                .map(|id| (id, [value(world, id, x), value(world, id, y)]))
                .collect()
        };
        let positions = || -> Vec<(usize, Vector)> {
            group(world, id)
                .map(|id| (id, POSITION.map(|key| value(world, id, key))))
                .collect()
        };
        let angles = |axis: usize| -> Vec<(usize, f32)> {
            group(world, id)
                .map(|id| (id, value(world, id, lane::of3(ROTATION, axis))))
                .collect()
        };
        let kind = match hit {
            Hit::Object(_) if held.ctrl && held.alt => {
                let transform = world.get_transform(id)?;
                Kind::Center([transform.center_x, transform.center_y])
            }
            Hit::Object(_) => {
                let starts = positions();
                let targets = targets(world, &active, image, &starts);
                // 親の xy 面を動かす。真横から見る場合は画面に平行な面にする。
                let basis = Basis::parent(world, id);
                let normal = normalize(cross(basis.unit(0), basis.unit(1)));
                let forward = stage.forward();
                let normal = if dot(normal, forward).abs() < EDGE_ON {
                    forward
                } else {
                    normal
                };
                Kind::Move {
                    starts,
                    bounds: shape.bounds(),
                    targets,
                    plane: (shape.center, normal),
                }
            }
            Hit::Scale(_, direction) => Kind::Scale {
                starts: pairs("scale_x", "scale_y"),
                shape,
                direction,
            },
            Hit::Rotate(_) => Kind::Rotate {
                starts: angles(2),
                pivot: shape.pivot,
            },
            Hit::Axis(_, axis) => {
                let basis = Basis::parent(world, id);
                Kind::Axis {
                    starts: positions(),
                    axis,
                    origin: shape.center,
                    step: lane::of3(basis.0, axis),
                    depth: manipulator::arrow(&stage, &shape, &basis, axis).depth,
                }
            }
            Hit::Ring(_, axis) => Kind::Ring {
                starts: angles(axis),
                axis,
                origin: shape.center,
                normal: lane::of3(Basis::parent(world, id).rotation_axes(world, id), axis),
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
            stage,
            cursor,
            part: hit,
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
            part: Hit::Object(id),
        })
    }

    pub(crate) const fn start(&self) -> Point {
        self.from
    }

    /// つかんでいるもの。
    pub(crate) const fn part(&self) -> Hit {
        self.part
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

    /// `origin` を通る面の上で、ドラッグが進んだ量。
    fn plane_delta(&self, at: Point, origin: Vector, normal: Vector) -> Vector {
        let on = |point| self.stage.on_plane(point, origin, normal);
        on(at)
            .zip(on(self.from))
            .map_or([0.0; 3], |(to, from)| minus(to, from))
    }

    /// `normal` 軸まわりにドラッグが進んだ角度。
    fn ring_turn(&self, at: Point, origin: Vector, normal: Vector) -> f32 {
        let forward = self.stage.forward();
        if dot(normal, forward).abs() > EDGE_ON {
            let [u, v] = plane(normal);
            let angle_at = |point| {
                let offset = minus(self.stage.on_plane(point, origin, normal)?, origin);
                Some(angle([dot(offset, u), dot(offset, v)]))
            };
            return angle_at(at)
                .zip(angle_at(self.from))
                .map_or(0.0, |(to, from)| wrap(to - from));
        }
        // 輪を真横から見るため、手前の点が進む向きへのドラッグ量を角度にする。
        let front = normalize(minus(scaled(normal, dot(forward, normal)), forward));
        let step = self.stage.units_per_pixel(origin) * 50.0;
        let near = add(origin, scaled(front, step));
        let turned = add(near, scaled(cross(normal, front), step));
        let Some((a, b)) = self.stage.project(near).zip(self.stage.project(turned)) else {
            return 0.0;
        };
        let along = sub(b, a);
        let [dx, dy] = sub(at, self.from);
        f32::mul_add(dy, along[1], dx * along[0]) / length(along).max(1e-3) * 0.5
    }

    /// `starts` の位置を、場面内で `delta` 動かす。
    fn translate(
        &self,
        world: &EcsWorld,
        starts: &[(usize, Vector)],
        delta: Vector,
    ) -> (Vec<AnyAction>, String) {
        let mut readout = String::new();
        let actions = starts
            .iter()
            .flat_map(|&(id, start)| {
                let moved = Basis::parent(world, id).solve(delta).unwrap_or(delta);
                let to = add(start, moved).map(|axis| round(axis, 1));
                if id == self.id {
                    readout = format!("X {}  Y {}", to[0], to[1]);
                }
                // 奥行きは動いたときだけ書く。
                let axes = if moved[2].abs() < 0.05 { 2 } else { 3 };
                (0..axes).flat_map(move |axis| {
                    set(world, id, lane::of3(POSITION, axis), lane::of3(to, axis))
                })
            })
            .collect();
        (actions, readout)
    }

    /// `starts` の `key` の角度を `turn` 増やす。
    fn rotate(
        &self,
        world: &EcsWorld,
        starts: &[(usize, f32)],
        key: &str,
        turn: f32,
        stepped: bool,
    ) -> (Vec<AnyAction>, String) {
        let mut readout = String::new();
        let actions = starts
            .iter()
            .flat_map(|&(id, start)| {
                let turned = start + turn;
                let turned = if stepped {
                    (turned / ROTATE_STEP).round() * ROTATE_STEP
                } else {
                    round(turned, 1)
                };
                if id == self.id {
                    readout = format!("{turned}°");
                }
                set(world, id, key, turned)
            })
            .collect();
        (actions, readout)
    }

    /// 画面に平行な移動。`Shift` は 1 軸に固定し、`Ctrl` は吸着を切る。
    fn drag_move(
        &self,
        world: &EcsWorld,
        at: Point,
        held: Held,
        starts: &[(usize, Vector)],
        (bounds, targets): ([Point; 2], &Targets),
        (origin, normal): (Vector, Vector),
    ) -> (Vec<AnyAction>, String, Vec<[Point; 2]>) {
        let mut guides = Vec::new();
        let mut moved = sub(at, self.from);
        let fixed = held
            .shift
            .then(|| usize::from(moved[0].abs() >= moved[1].abs()));
        if let Some(axis) = fixed
            && let Some(value) = moved.get_mut(axis)
        {
            *value = 0.0;
        }
        for axis in (0..2).filter(|&axis| !held.ctrl && fixed != Some(axis)) {
            let [min, max] = bounds.map(|corner| lane::of2(corner, axis) + lane::of2(moved, axis));
            if let Some((shift, line)) = targets.nearest(axis, min, max) {
                if let Some(value) = moved.get_mut(axis) {
                    *value += shift;
                }
                guides.push(self.stage.guide(axis, line));
            }
        }
        let to = [self.from[0] + moved[0], self.from[1] + moved[1]];
        let delta = self.plane_delta(to, origin, normal);
        let (actions, readout) = self.translate(world, starts, delta);
        (actions, readout, guides)
    }

    /// 1 軸の移動。`Shift` は刻み幅に丸める。
    fn drag_axis(
        &self,
        world: &EcsWorld,
        at: Point,
        held: Held,
        starts: &[(usize, Vector)],
        (axis, origin, step, depth): (usize, Vector, Vector, bool),
    ) -> (Vec<AnyAction>, String) {
        let mut amount = if depth {
            // 上へのドラッグで奥へ送る。
            let distance = (self.from[1] - at[1]) * self.stage.units_per_pixel(origin);
            distance * dot(self.stage.forward(), step) / dot(step, step).max(1e-6)
        } else {
            let along = |point| self.stage.along(point, origin, step);
            along(at)
                .zip(along(self.from))
                .map_or(0.0, |(to, from)| to - from)
        };
        if held.shift {
            amount = (amount / MOVE_STEP).round() * MOVE_STEP;
        }
        let (actions, _) = self.translate(world, starts, scaled(step, amount));
        let start = starts
            .iter()
            .find(|(id, _)| *id == self.id)
            .map_or(0.0, |(_, start)| lane::of3(*start, axis));
        let name = lane::of3(POSITION, axis).to_uppercase();
        (actions, format!("{name} {}", round(start + amount, 1)))
    }

    /// ポインタが `at` にあるときの編集。何度適用しても同じ結果になる。
    pub(crate) fn drag(&self, world: &EcsWorld, at: Point, held: Held) -> Dragged {
        let mut guides = Vec::new();
        let (actions, readout) = match &self.kind {
            Kind::Move {
                starts,
                bounds,
                targets,
                plane,
            } => {
                let (actions, readout, lines) =
                    self.drag_move(world, at, held, starts, (*bounds, targets), *plane);
                guides = lines;
                (actions, readout)
            }
            Kind::Axis {
                starts,
                axis,
                origin,
                step,
                depth,
            } => self.drag_axis(world, at, held, starts, (*axis, *origin, *step, *depth)),
            Kind::Ring {
                starts,
                axis,
                origin,
                normal,
            } => {
                let turn = self.ring_turn(at, *origin, *normal);
                self.rotate(world, starts, lane::of3(ROTATION, *axis), turn, held.shift)
            }
            Kind::Center([x, y]) => {
                let basis = Basis::parent(world, self.id);
                let forward = self.stage.forward();
                let origin = [0.0; 3];
                let delta = self.plane_delta(at, origin, forward);
                let [dx, dy, _] = basis.solve(delta).unwrap_or(delta);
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
                let [rx, ry] = ratios(&self.stage, shape, *direction, self.from, at, held.shift);
                let mut readout = String::new();
                let actions = starts
                    .iter()
                    .flat_map(|&(id, [x, y])| {
                        let [x, y] = [round(x * rx, 3), round(y * ry, 3)];
                        if id == self.id {
                            let [w, h] = [x, y].map(|scale| round(scale * 100.0, 1));
                            readout = format!("{} {w}%  {} {h}%", tr("横"), tr("縦"));
                        }
                        [set(world, id, "scale_x", x), set(world, id, "scale_y", y)].concat()
                    })
                    .collect();
                (actions, readout)
            }
            Kind::Rotate { starts, pivot } => {
                // 画面の y は下向き、場面の角度は反時計回りが正。
                let turn = angle(sub(self.from, *pivot)) - angle(sub(at, *pivot));
                self.rotate(world, starts, "rot_z", wrap(turn), held.shift)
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
fn ratios(
    stage: &Stage,
    shape: &Outline,
    direction: Direction,
    from: Point,
    at: Point,
    free: bool,
) -> Point {
    // 枠の辺に沿った直線上で、中心からの距離を比べる。
    let axis = |axis: usize| {
        let along = |point| stage.along(point, shape.center, lane::of2(shape.sides, axis));
        match along(from).zip(along(at)) {
            Some((start, end)) if start.abs() > 1e-3 => (end / start).max(0.01),
            _ => 1.0,
        }
    };
    let corner = !direction.contains(&0);
    if corner && free {
        return [axis(0), axis(1)];
    }
    if corner {
        let [a, b] = [sub(from, shape.pivot), sub(at, shape.pivot)];
        let ratio = (f32::mul_add(a[1], b[1], a[0] * b[0]) / length(a).powi(2).max(1.0)).max(0.01);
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

/// 角度の差を -180 から 180 にする。
fn wrap(turn: f32) -> f32 {
    (turn + 180.0).rem_euclid(360.0) - 180.0
}

/// 選択中の祖先と一緒に動くか。
fn follows_selected(world: &EcsWorld, id: usize) -> bool {
    std::iter::successors(world.parent_of(id), |&parent| world.parent_of(parent))
        .any(|ancestor| world.selected_ids().contains(&ancestor))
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
                right[2].mul_add(-forward[1], right[1] * forward[2]),
                right[0].mul_add(-forward[2], right[2] * forward[0]),
                right[1].mul_add(-forward[0], right[0] * forward[1]),
            ]);
            (
                offset,
                std::array::from_fn(|axis| {
                    lane::of3(up, axis).mul_add(-dy, lane::of3(right, axis) * dx) * 2.0
                }),
            )
        }
    };
    let target: [f32; 3] =
        std::array::from_fn(|axis| lane::of3(target, axis) + lane::of3(shift, axis));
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
