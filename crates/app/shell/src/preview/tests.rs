use super::{Gizmo, Held, Hit, Tool, hit, outline, value};
use crate::style::Rect;

const IMAGE: Rect = [100.0, 50.0, 960.0, 540.0];

fn origin(workspace: &zexium_session::Workspace, id: usize) -> [f32; 2] {
    let world = workspace.active().world();
    let (active, _) = zexium_ecs::systems::get_active_objects_system(world);
    outline(world, &active, id, IMAGE).unwrap().pivot
}

fn handle(workspace: &zexium_session::Workspace, id: usize, direction: [i8; 2]) -> [f32; 2] {
    let world = workspace.active().world();
    let (active, _) = zexium_ecs::systems::get_active_objects_system(world);
    outline(world, &active, id, IMAGE).unwrap().at(direction)
}

fn drag(hit: Hit, from: [f32; 2], to: [f32; 2], held: Held) -> (zexium_session::Workspace, usize) {
    let dir = tempfile::tempdir().unwrap();
    let (mut workspace, id) = crate::fixture::with_text(&dir);
    let world = workspace.active().world();
    let gizmo = Gizmo::grab(world, IMAGE, hit, from, held).unwrap();
    // 同じ位置を 2 回適用しても変わらない。
    for _ in 0..2 {
        for action in gizmo.drag(workspace.active().world(), to, held).actions {
            workspace.apply(action).unwrap();
        }
    }
    (workspace, id)
}

const POSITION: [&str; 3] = ["x", "y", "z"];

/// 吸着しない移動。
const FREE: Held = Held {
    ctrl: true,
    shift: false,
    alt: false,
};

#[test]
fn moved_object_follows_the_pointer() {
    let dir = tempfile::tempdir().unwrap();
    let (workspace, id) = crate::fixture::with_text(&dir);
    let from = origin(&workspace, id);
    assert_eq!(
        hit(workspace.active().world(), IMAGE, from, Some(Tool::Frame)),
        Some(Hit::Object(id))
    );
    let to = [from[0] + 120.0, from[1] - 60.0];
    let (workspace, id) = drag(Hit::Object(id), from, to, FREE);
    let origin = origin(&workspace, id);
    assert!((origin[0] - to[0]).abs() < 1.0, "{origin:?} {to:?}");
    assert!((origin[1] - to[1]).abs() < 1.0, "{origin:?} {to:?}");
}

#[test]
fn move_snaps_to_the_image_center() {
    let dir = tempfile::tempdir().unwrap();
    let (workspace, id) = crate::fixture::with_text(&dir);
    let from = origin(&workspace, id);
    let to = [from[0] + 3.0, from[1] + 100.0];
    let (workspace, id) = drag(Hit::Object(id), from, to, Held::default());
    assert!((value(workspace.active().world(), id, "x")).abs() < 0.2);
}

#[test]
fn corner_keeps_the_aspect_and_edge_changes_one_axis() {
    let dir = tempfile::tempdir().unwrap();
    let (workspace, id) = crate::fixture::with_text(&dir);
    let pivot = origin(&workspace, id);
    let before = ["scale_x", "scale_y"].map(|key| value(workspace.active().world(), id, key));
    for (direction, ratio) in [([1, -1], [2.0, 2.0]), ([1, 0], [2.0, 1.0])] {
        let from = handle(&workspace, id, direction);
        let to = [
            from[0].mul_add(2.0, -pivot[0]),
            from[1].mul_add(2.0, -pivot[1]),
        ];
        assert_eq!(
            hit(workspace.active().world(), IMAGE, from, Some(Tool::Frame)),
            Some(Hit::Scale(id, direction))
        );
        let (scaled, id) = drag(Hit::Scale(id, direction), from, to, Held::default());
        let after = ["scale_x", "scale_y"].map(|key| value(scaled.active().world(), id, key));
        for axis in 0..2 {
            let expected = (*before.get(axis).unwrap()) * (*ratio.get(axis).unwrap());
            assert!(
                ((*after.get(axis).unwrap()) - expected).abs() < 0.01,
                "{direction:?} {after:?}"
            );
        }
    }
}

#[test]
fn shift_snaps_the_rotation() {
    let dir = tempfile::tempdir().unwrap();
    let (workspace, id) = crate::fixture::with_text(&dir);
    let [x, y] = origin(&workspace, id);
    let held = Held {
        shift: true,
        ..Held::default()
    };
    let (workspace, id) = drag(Hit::Rotate(id), [x, y - 50.0], [x + 50.0, y - 40.0], held);
    let angle = value(workspace.active().world(), id, "rot_z");
    assert!((angle + 45.0).abs() < 1e-3, "{angle}");
}

#[test]
fn cancel_restores_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let (mut workspace, id) = crate::fixture::with_text(&dir);
    let from = origin(&workspace, id);
    let world = workspace.active().world();
    let gizmo = Gizmo::grab(world, IMAGE, Hit::Object(id), from, Held::default()).unwrap();
    let moved = gizmo.drag(world, [from[0] + 50.0, from[1]], FREE).actions;
    for action in moved {
        workspace.apply(action).unwrap();
    }
    for action in gizmo.cancel(workspace.active().world()) {
        workspace.apply(action).unwrap();
    }
    assert!((origin(&workspace, id)[0] - from[0]).abs() < 0.5);
}

#[test]
fn axis_arrows_move_one_parameter() {
    let dir = tempfile::tempdir().unwrap();
    let (workspace, id) = crate::fixture::with_text(&dir);
    let [x, y] = origin(&workspace, id);
    let world = workspace.active().world();
    let before = POSITION.map(|key| value(world, id, key));
    // 正面のカメラでは x は右、y は上、z は視線方向で斜めの位置に出る。
    for (axis, from) in [[x + 80.0, y], [x, y - 80.0], [x - 45.0, y + 45.0]]
        .into_iter()
        .enumerate()
    {
        let found = hit(world, IMAGE, from, Some(Tool::Move));
        assert_eq!(found, Some(Hit::Axis(id, axis)));
        let to = [from[0] + 30.0, from[1] - 30.0];
        let (moved, id) = drag(Hit::Axis(id, axis), from, to, Held::default());
        for (other, key) in POSITION.into_iter().enumerate() {
            let change = value(moved.active().world(), id, key) - (*before.get(other).unwrap());
            assert_eq!(change.abs() > 1.0, other == axis, "{axis} {key} {change}");
        }
    }
}

#[test]
fn rings_rotate_one_parameter() {
    let dir = tempfile::tempdir().unwrap();
    let (workspace, id) = crate::fixture::with_text(&dir);
    let [x, y] = origin(&workspace, id);
    let world = workspace.active().world();
    // x の輪は縦線、y の輪は横線、z の輪は円に写る。
    for (axis, from) in [[x, y - 40.0], [x + 40.0, y], [x + 45.0, y - 45.0]]
        .into_iter()
        .enumerate()
    {
        let found = hit(world, IMAGE, from, Some(Tool::Rotate));
        assert_eq!(found, Some(Hit::Ring(id, axis)));
        let to = [from[0] - 20.0, from[1] - 20.0];
        let (turned, id) = drag(Hit::Ring(id, axis), from, to, Held::default());
        for (other, key) in ["rot_x", "rot_y", "rot_z"].into_iter().enumerate() {
            let angle = value(turned.active().world(), id, key);
            assert_eq!(angle.abs() > 1.0, other == axis, "{axis} {key} {angle}");
        }
    }
}

#[test]
fn distant_object_follows_the_pointer() {
    let dir = tempfile::tempdir().unwrap();
    let (mut workspace, id) = crate::fixture::with_text(&dir);
    let from = origin(&workspace, id);
    let world = workspace.active().world();
    let deeper = crate::properties::number_actions(
        world,
        &crate::properties::object_track(id, "z"),
        false,
        -600.0,
    );
    for action in deeper {
        workspace.apply(action).unwrap();
    }
    let world = workspace.active().world();
    let gizmo = Gizmo::grab(world, IMAGE, Hit::Object(id), from, FREE).unwrap();
    let to = [from[0] + 100.0, from[1] + 50.0];
    for action in gizmo.drag(world, to, FREE).actions {
        workspace.apply(action).unwrap();
    }
    let at = origin(&workspace, id);
    assert!(
        (at[0] - to[0]).abs() < 1.0 && (at[1] - to[1]).abs() < 1.0,
        "{at:?}"
    );
}
