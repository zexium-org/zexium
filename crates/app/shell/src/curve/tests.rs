use super::{CurveDrag, CurveEditor, Hit, Modifiers, Viewport, hit};
use crate::fixture::with_text;
use zexium_actions::{AnyAction, PropertyAction, TrackRef};
use zexium_easing_standard::{CurvePath, Shape, Side};

const RECT: [f32; 4] = [10.0, 20.0, 400.0, 200.0];

#[test]
fn screen_and_curve_coordinates_are_inverse() {
    let viewport = Viewport::default();
    let back = viewport.curve(RECT, viewport.screen(RECT, [0.3, 0.7]));
    assert!((back[0] - 0.3).abs() < 1e-4 && (back[1] - 0.7).abs() < 1e-4);
}

#[test]
fn zoom_keeps_the_point_under_the_pointer() {
    let mut viewport = Viewport::default();
    let at = [110.0, 70.0];
    let before = viewport.curve(RECT, at);
    viewport.zoom(RECT, at, 0.5);
    let after = viewport.curve(RECT, at);
    assert!((before[0] - after[0]).abs() < 1e-4 && (before[1] - after[1]).abs() < 1e-4);
}

#[test]
fn handles_are_hit_only_on_selected_anchors() {
    let viewport = Viewport::default();
    let mut path = CurvePath::default();
    path.set_shape(&[0].into(), &Shape::Bezier);
    let tip = viewport.screen(RECT, path.controls(0).unwrap()[1]);
    assert_eq!(hit(&path, &[].into(), &viewport, RECT, tip), None);
    assert_eq!(
        hit(&path, &[0].into(), &viewport, RECT, tip),
        Some(Hit::Handle(0, Side::Leave))
    );
    let end = viewport.screen(RECT, [1.0, 1.0]);
    assert_eq!(
        hit(&path, &[].into(), &viewport, RECT, end),
        Some(Hit::Node(1))
    );
}

#[test]
fn dragging_an_anchor_writes_the_curve_to_the_keyframe() {
    let dir = tempfile::tempdir().unwrap();
    let (mut workspace, id) = with_text(&dir);
    let target = TrackRef::Object {
        id,
        key: "x".into(),
    };
    for (frame, value) in [(0, 0.0), (60, 100.0)] {
        workspace
            .apply(AnyAction::Property(PropertyAction::SetKeyframe {
                target: target.clone(),
                frame,
                value,
                engine_id: crate::properties::zexium_easing_id().to_owned(),
                engine_payload: Vec::new(),
            }))
            .unwrap();
    }
    let project = workspace.active();
    let mut editor = CurveEditor::open(project.world(), project.id(), target).unwrap();
    editor.rect = RECT;

    let add = editor
        .reshape(project.world(), |path| {
            path.insert(0.5);
        })
        .unwrap();
    workspace.apply(add).unwrap();

    let world = workspace.active().world();
    let from = editor.viewport.screen(RECT, [0.5, 0.5]);
    editor.selected = [1].into();
    editor.drag = Some(CurveDrag::Nodes {
        start: editor.path(world).unwrap(),
        grabbed: 1,
        from,
    });
    let to = editor.viewport.screen(RECT, [0.25, 0.8]);
    let moved = editor.drag_to(world, to, Modifiers::default()).unwrap();
    workspace.apply(moved).unwrap();

    let path = editor.path(workspace.active().world()).unwrap();
    let at = path.nodes().get(1).unwrap().at;
    assert!((at[0] - 0.25).abs() < 1e-3 && (at[1] - 0.8).abs() < 1e-3);
}
