use super::{Gizmo, Held, Hit, hit, outline, value};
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
        hit(workspace.active().world(), IMAGE, from, true),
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
        let to = [from[0] * 2.0 - pivot[0], from[1] * 2.0 - pivot[1]];
        assert_eq!(
            hit(workspace.active().world(), IMAGE, from, true),
            Some(Hit::Scale(id, direction))
        );
        let (scaled, id) = drag(Hit::Scale(id, direction), from, to, Held::default());
        let after = ["scale_x", "scale_y"].map(|key| value(scaled.active().world(), id, key));
        for axis in 0..2 {
            let expected = before[axis] * ratio[axis];
            assert!(
                (after[axis] - expected).abs() < 0.01,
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
