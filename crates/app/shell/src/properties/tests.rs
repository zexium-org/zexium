use super::{Param, channels, color_ends, ends, keys, number_actions, object_track, set_actions};
use crate::control::Setting;
use crate::fixture::with_text as workspace;
use zexium_actions::{AnyAction, PropertyAction};
use zexium_session::Workspace;

fn apply(workspace: &mut Workspace, actions: Vec<AnyAction>) {
    assert_ne!(actions, [] as [zexium_actions::AnyAction; 0]);
    for action in actions {
        workspace.apply(action).unwrap();
    }
}

#[test]
fn end_value_starts_an_animation() {
    let dir = tempfile::tempdir().unwrap();
    let (mut workspace, id) = workspace(&dir);
    let x = object_track(id, "x");
    let set = |workspace: &mut Workspace, end, value| {
        let actions = number_actions(workspace.active().world(), &x, end, value);
        apply(workspace, actions);
        ends(workspace.active().world(), &x)
    };
    assert_eq!(set(&mut workspace, false, 5.0), Some((5.0, None)));
    assert_eq!(set(&mut workspace, true, 50.0), Some((5.0, Some(50.0))));
    assert_eq!(set(&mut workspace, false, 7.0), Some((7.0, Some(50.0))));
}

#[test]
fn remap_point_is_added_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let (mut workspace, id) = workspace(&dir);
    let point = Param::Remap { id, frame: 10 };
    for (setting, count) in [(Setting::Number(3.0), 1), (Setting::Toggle(false), 0)] {
        let actions = set_actions(workspace.active().world(), &point, false, setting);
        apply(&mut workspace, actions);
        let remap = workspace.active().world().time_remap_of(id);
        assert_eq!(remap.keyframes.len(), count);
    }
}

#[test]
fn color_channels_share_keyframes_and_easing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut workspace, id) = workspace(&dir);
    let red = object_track(id, "color_r");
    let set = |workspace: &mut Workspace, end, setting| {
        let param = Param::Color(red.clone());
        let actions = set_actions(workspace.active().world(), &param, end, setting);
        apply(workspace, actions);
        color_ends(workspace.active().world(), &red).unwrap()
    };
    let from = [0.2, 0.4, 0.6, 1.0];
    let to = [1.0, 0.0, 0.0, 0.5];
    assert_eq!(
        set(&mut workspace, false, Setting::Color(from)),
        (from, None)
    );
    assert_eq!(
        set(&mut workspace, true, Setting::Color(to)),
        (from, Some(to))
    );

    // R だけへの編集でも、残りのチャンネルが同じ中間点とイージングを持つ。
    let points = |workspace: &Workspace| {
        channels(&red).map(|track| {
            keys(workspace.active().world(), &track)
                .iter()
                .map(|key| (key.frame, key.engine_payload.clone()))
                .collect::<Vec<_>>()
        })
    };
    let first = keys(workspace.active().world(), &red)
        .first()
        .unwrap()
        .clone();
    apply(
        &mut workspace,
        vec![AnyAction::Property(PropertyAction::SetKeyframe {
            target: red.clone(),
            frame: first.frame,
            value: first.value,
            engine_id: first.engine_id,
            engine_payload: vec![1, 2, 3],
        })],
    );
    let [r, g, b, a] = points(&workspace);
    assert!(r == g && g == b && b == a);
    assert_eq!(r.first().unwrap().1, vec![1, 2, 3]);
    assert_eq!(
        color_ends(workspace.active().world(), &red),
        Some((from, Some(to)))
    );

    let end = r.get(1).unwrap().0;
    apply(
        &mut workspace,
        vec![AnyAction::Property(PropertyAction::RemoveKeyframe {
            target: red.clone(),
            frame: end,
        })],
    );
    assert!(points(&workspace).iter().all(|track| track.len() == 1));
}
