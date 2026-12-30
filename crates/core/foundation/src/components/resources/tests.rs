use super::*;

#[test]
fn bpm_grid_uses_subdivision_frames() {
    let mut meta = SceneMeta::new(0, "Scene 1");
    meta.fps = 30;
    meta.grid_mode = 1;
    meta.grid_bpm = 120.0;
    meta.grid_subdivision = 2;
    meta.enable_snap = true;
    meta.magnetic_snap_range = 10;

    assert_eq!(meta.effective_grid_interval(), 8);
    assert_eq!(meta.snap_frame(7), 8);
    assert_eq!(meta.snap_frame(15), 16);
}

#[test]
fn fixed_frame_grid_uses_configured_interval() {
    let mut meta = SceneMeta::new(0, "Scene 1");
    meta.grid_mode = 2;
    meta.grid_interval = 24;
    meta.enable_snap = true;
    meta.magnetic_snap_range = 10;

    assert_eq!(meta.effective_grid_interval(), 24);
    assert_eq!(meta.snap_frame(23), 24);
    assert_eq!(meta.snap_frame(25), 24);
}
