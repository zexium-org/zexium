//! カメラと光源の抽出。

use super::super::*;
use super::KIND_TEXT;
use crate::EcsWorld;
use zexium_foundation::components::TextContent;

static DUMMY_CAMERA_META: zexium_object_api::ObjectMeta = zexium_object_api::ObjectMeta {
    stable_id: zexium_object_api::StrRef::from_str(zexium_object_api::CAMERA_STABLE_ID),
    name: zexium_object_api::StrRef::from_str("Camera"),
    dimensionality: zexium_object_api::Dimensionality::ThreeD,
    property_groups: zexium_object_api::FfiSlice::from_static(&[]),
};

static DUMMY_LIGHT_META: zexium_object_api::ObjectMeta = zexium_object_api::ObjectMeta {
    stable_id: zexium_object_api::StrRef::from_str(zexium_object_api::LIGHT_STABLE_ID),
    name: zexium_object_api::StrRef::from_str("Light"),
    dimensionality: zexium_object_api::Dimensionality::ThreeD,
    property_groups: zexium_object_api::FfiSlice::from_static(&[]),
};

unsafe extern "C" fn dummy_camera_meta() -> *const zexium_object_api::ObjectMeta {
    &raw const DUMMY_CAMERA_META
}

unsafe extern "C" fn dummy_light_meta() -> *const zexium_object_api::ObjectMeta {
    &raw const DUMMY_LIGHT_META
}

unsafe extern "C" fn dummy_vertex_count() -> u32 {
    0
}

unsafe extern "C" fn dummy_slang() -> zexium_object_api::SlangSource {
    zexium_object_api::SlangSource {
        ptr: std::ptr::null(),
        len: 0,
    }
}

unsafe extern "C" fn dummy_render(_ctx: *const zexium_object_api::RenderContext) {}

static DUMMY_CAMERA_VTABLE: zexium_object_api::ObjectVTable = zexium_object_api::ObjectVTable {
    meta: dummy_camera_meta,
    vertex_count: dummy_vertex_count,
    slang: dummy_slang,
    render: dummy_render,
    read_ref_layer: None,
    setup_accelerator: None,
};

static DUMMY_LIGHT_VTABLE: zexium_object_api::ObjectVTable = zexium_object_api::ObjectVTable {
    meta: dummy_light_meta,
    vertex_count: dummy_vertex_count,
    slang: dummy_slang,
    render: dummy_render,
    read_ref_layer: None,
    setup_accelerator: None,
};

fn setup_camera_kind() -> u32 {
    zexium_objects::loader::register_static(
        zexium_object_api::CAMERA_STABLE_ID,
        "Camera",
        &DUMMY_CAMERA_VTABLE,
    )
}

fn setup_light_kind() -> u32 {
    zexium_objects::loader::register_static(
        zexium_object_api::LIGHT_STABLE_ID,
        "Light",
        &DUMMY_LIGHT_VTABLE,
    )
}

#[test]
fn camera_independent_object_resolves_view_and_is_not_rendered() {
    let mut world = EcsWorld::new();
    let camera_kind = setup_camera_kind();

    let mut custom_camera = zexium_foundation::transform::Camera::for_resolution(1920.0, 1080.0);
    custom_camera.pos_z = 2000.0;
    custom_camera.fov_deg = 30.0;
    let cam_id = world.add_camera_object(0, 60, camera_kind, 0, custom_camera);
    world.set_layer(cam_id, 0);

    let child_id = world.add_object(0, 60, KIND_TEXT, 1, Some(TextContent::default()));
    world.set_layer(child_id, 1);

    world.set_current_frame(0);
    let (active, _captured) = get_active_objects_system(&world);

    assert_eq!(active.len(), 1);
    assert_eq!(
        active.first().expect("index").clip_instance,
        child_id as u64
    );

    let default_cam = zexium_foundation::transform::Camera::for_resolution(1920.0, 1080.0);
    let default_mvp = zexium_foundation::transform::compute_mvp(
        &zexium_foundation::transform::compute_global_matrix(
            &zexium_foundation::transform::Transform::default(),
        ),
        &default_cam,
        1920.0,
        1080.0,
        zexium_foundation::transform::Projection::Perspective {
            fov_deg: default_cam.fov_deg,
        },
    );
    assert_ne!(active.first().expect("index").mvp, default_mvp);
}

#[test]
fn multi_camera_scene_switching_across_timeline() {
    let mut world = EcsWorld::new();
    let camera_kind = setup_camera_kind();

    let mut cam1 = zexium_foundation::transform::Camera::for_resolution(1920.0, 1080.0);
    cam1.pos_z = 500.0;
    let cam1_id = world.add_camera_object(0, 30, camera_kind, 0, cam1);
    world.set_layer(cam1_id, 0);

    let mut cam2 = zexium_foundation::transform::Camera::for_resolution(1920.0, 1080.0);
    cam2.pos_z = 2500.0;
    let cam2_id = world.add_camera_object(30, 30, camera_kind, 0, cam2);
    world.set_layer(cam2_id, 0);

    let child_id = world.add_object(0, 60, KIND_TEXT, 1, Some(TextContent::default()));
    world.set_layer(child_id, 1);

    world.set_current_frame(10);
    let (active_at_10, _) = get_active_objects_system(&world);
    assert_eq!(active_at_10.len(), 1);
    let mvp_10 = active_at_10.first().expect("index").mvp;

    world.set_current_frame(45);
    let (active_at_45, _) = get_active_objects_system(&world);
    assert_eq!(active_at_45.len(), 1);
    let mvp_45 = active_at_45.first().expect("index").mvp;

    assert_ne!(mvp_10, mvp_45);
}

#[test]
fn multi_camera_layer_priority_selects_top_layer() {
    let mut world = EcsWorld::new();
    let camera_kind = setup_camera_kind();

    let mut cam_top = zexium_foundation::transform::Camera::for_resolution(1920.0, 1080.0);
    cam_top.fov_deg = 30.0;
    let cam_top_id = world.add_camera_object(0, 60, camera_kind, 0, cam_top);
    world.set_layer(cam_top_id, 0);

    let mut cam_bottom = zexium_foundation::transform::Camera::for_resolution(1920.0, 1080.0);
    cam_bottom.fov_deg = 90.0;
    let cam_bottom_id = world.add_camera_object(0, 60, camera_kind, 1, cam_bottom);
    world.set_layer(cam_bottom_id, 1);

    let child_id = world.add_object(0, 60, KIND_TEXT, 2, Some(TextContent::default()));
    world.set_layer(child_id, 2);

    world.set_current_frame(0);
    let (active, _) = get_active_objects_system(&world);
    assert_eq!(active.len(), 1);

    let top_mvp = zexium_foundation::transform::compute_mvp(
        &zexium_foundation::transform::compute_global_matrix(
            &zexium_foundation::transform::Transform::default(),
        ),
        &cam_top,
        1920.0,
        1080.0,
        zexium_foundation::transform::Projection::Perspective {
            fov_deg: cam_top.fov_deg,
        },
    );
    assert_eq!(active.first().expect("index").mvp, top_mvp);
}

#[test]
fn light_independent_object_is_excluded_from_active() {
    let mut world = EcsWorld::new();
    let light_kind = setup_light_kind();

    let light_id = world.add_light_object(0, 60, light_kind, 0);
    world.set_layer(light_id, 0);

    let child_id = world.add_object(0, 60, KIND_TEXT, 1, Some(TextContent::default()));
    world.set_layer(child_id, 1);

    world.set_current_frame(0);
    let (active, _) = get_active_objects_system(&world);

    assert_eq!(active.len(), 1);
    assert_eq!(
        active.first().expect("index").clip_instance,
        child_id as u64
    );
}

#[test]
fn camera_params_get_set() {
    let mut world = EcsWorld::new();
    let camera_kind = zexium_objects::loader::ensure_kind_id(zexium_object_api::CAMERA_STABLE_ID);
    let cam = zexium_foundation::transform::Camera::for_resolution(1920.0, 1080.0);
    let cam_id = world.add_camera_object(0, 60, camera_kind, 0, cam);

    let retrieved = world.get_camera_params(cam_id);
    assert_eq!(retrieved, Some(cam));

    let mut updated = cam;
    updated.fov_deg = 75.0;
    world.set_camera_params(cam_id, updated);

    let retrieved_updated = world.get_camera_params(cam_id);
    assert_eq!(retrieved_updated, Some(updated));
}
