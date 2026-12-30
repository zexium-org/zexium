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
