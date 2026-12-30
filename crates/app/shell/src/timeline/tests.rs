use super::{Timeline, clock, snap, zoom_percent, zoom_scale};
use zexium_actions::{AnyAction, TimelineAction};

#[test]
fn zoom_labels_round_trip() {
    for percent in [10, 25, 50, 75, 100, 150, 200, 300, 400] {
        assert_eq!(zoom_percent(zoom_scale(percent)), percent);
    }
}

#[test]
fn rescale_keeps_the_frame_under_the_pointer() {
    let mut timeline = Timeline {
        scroll: [100.0, 0.0],
        grid: [60.0, 0.0, 500.0, 300.0],
        extent: [5000.0, 300.0],
    };
    let frame = timeline.frame_at(1.0, 260.0);
    timeline.rescale(1.0, 2.5, 260.0);
    assert_eq!(timeline.frame_at(2.5, 260.0), frame);
}

#[test]
fn auto_scroll_runs_past_the_end_and_faster_near_the_edge() {
    let timeline = || Timeline {
        scroll: [0.0; 2],
        grid: [60.0, 0.0, 500.0, 300.0],
        extent: [500.0, 900.0],
    };
    let travel = |x: f32| {
        let mut timeline = timeline();
        assert!(timeline.auto_scroll([x, 150.0], true, 0.016));
        timeline.scroll[0]
    };
    assert!(travel(600.0) > travel(520.0));
    let mut inner = timeline();
    assert!(!inner.auto_scroll([300.0, 150.0], true, 0.016));
    assert!(!inner.auto_scroll([300.0, 299.0], false, 0.016));
    assert!(inner.auto_scroll([300.0, 299.0], true, 0.016));
}

#[test]
fn clock_uses_the_shortest_form() {
    assert_eq!(clock(5), "5s");
    assert_eq!(clock(65), "1:05");
    assert_eq!(clock(3725), "1:02:05");
}

#[test]
fn snap_reaches_the_playhead_only_within_range() {
    let dir = tempfile::tempdir().unwrap();
    let (mut workspace, id) = crate::fixture::with_text(&dir);
    let world = workspace.active().world();
    let scene = world.active_scene();
    let mut settings = world.get_scene(scene).unwrap();
    settings.enable_snap = true;
    settings.magnetic_snap_range = 5;
    settings.grid_mode = 2;
    settings.grid_interval = 1000;
    workspace
        .apply(AnyAction::Settings(
            zexium_actions::SettingsAction::SetSceneSettings {
                scene_id: Some(scene),
                name: settings.name,
                width: settings.width,
                height: settings.height,
                fps: settings.fps,
                grid_mode: settings.grid_mode,
                grid_bpm: settings.grid_bpm,
                grid_offset: settings.grid_offset,
                grid_interval: settings.grid_interval,
                grid_subdivision: settings.grid_subdivision,
                enable_snap: settings.enable_snap,
                magnetic_snap_range: settings.magnetic_snap_range,
            },
        ))
        .unwrap();
    for action in [
        TimelineAction::SetZoom { percent: 100 },
        TimelineAction::Seek { frame: 200 },
    ] {
        workspace.apply(AnyAction::Timeline(action)).unwrap();
    }
    let world = workspace.active().world();
    assert_eq!(snap(world, &[id], &[197, 287]), 3);
    assert_eq!(snap(world, &[id], &[150, 240]), 0);
}
