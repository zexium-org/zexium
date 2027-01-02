//! レイトレーシングオブジェクトの通し描画。

use super::super::*;
use super::with_headless_device;
use zexium_foundation::components::{GroupControl, TextContent};

/// 文字の画素数。背景は暗いので赤成分で数える。
fn glyph_pixels(engine: &RenderEngine<'_>) -> usize {
    let pixels = engine.read_frame_rgba8();
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] >= 32)
        .count()
}

#[test]
fn captured_objects_are_lit_by_the_controller_effects() {
    with_headless_device(|device, queue| {
        let objects =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug/objects");
        if !objects.is_dir() {
            return;
        }
        zexium_objects::loader::load_all(&objects);
        let kind = |id| zexium_objects::loader::by_stable_id(id).map(|plugin| plugin.kind_id);
        let (Some(ray_tracing), Some(text)) = (
            kind(zexium_object_api::RAY_TRACING_STABLE_ID),
            kind(zexium_object_api::TEXT_STABLE_ID),
        ) else {
            return;
        };
        let mut world = zexium_ecs::EcsWorld::new();
        let controller = GroupControl {
            generate_framebuffer: true,
            hide_captured: true,
            ..GroupControl::default()
        };
        world.add_group_control_object(0, 1, ray_tracing, 0, controller);
        world.add_object(0, 1, text, 1, Some(TextContent::default()));
        let project = world.get_project();
        let mut engine = RenderEngine::new(device, queue, project.width, project.height).unwrap();
        let (mut active, captured) = zexium_ecs::systems::get_active_objects_system(&world);
        assert_eq!((active.len(), captured.len()), (1, 1));

        engine.render(&world, &active, &captured, &project);
        let unlit = glyph_pixels(&engine);
        assert!(unlit > 0);

        // 光量 0 の環境光だけを置くと、対象は照らされず黒くなる。
        let dark = HashMap::from([("type".to_owned(), Value::Enum(2))]);
        let blur = HashMap::from([
            ("shutter".to_owned(), Value::Number(180.0)),
            ("samples".to_owned(), Value::Number(8.0)),
        ]);
        for obj in &mut active {
            obj.effects.push(("rt_light".to_owned(), dark.clone()));
            obj.effects
                .push(("rt_motion_blur".to_owned(), blur.clone()));
        }
        engine.render(&world, &active, &captured, &project);
        assert_eq!(glyph_pixels(&engine), 0);
    });
}

#[test]
fn flat_effects_are_rejected_after_solid_ones() {
    let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
    if !built.join("effects").is_dir() {
        return;
    }
    zexium_effects::loader::load_all(&built.join("effects"));
    let mut world = zexium_ecs::EcsWorld::new();
    let id = world.add_object(0, 1, 0, 0, None);
    assert!(world.add_effect(id, "rt_material").is_ok());
    assert!(!world.accepts_effect(id, "gaussian_blur"));
    assert!(world.add_effect(id, "gaussian_blur").is_err());
    assert!(world.add_effect(id, "flatten").is_ok());
    assert!(world.add_effect(id, "gaussian_blur").is_ok());
    // 画像化を外す、無効にする、前へ動かす操作は、どれも並びを壊す。
    assert!(world.remove_effect(id, 1).is_err());
    assert!(world.set_effect_enabled(id, 1, false).is_err());
    assert!(world.reorder_effect(id, 2, 1).is_err());
    assert_eq!(world.effect_stack_of(id).len(), 3);
}

/// 押し出した図形は、傾けると側面の分だけ広く映る。
#[test]
fn extruded_objects_show_their_sides() {
    with_headless_device(|device, queue| {
        let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !built.join("objects").is_dir() || !built.join("effects").is_dir() {
            return;
        }
        zexium_objects::loader::load_all(&built.join("objects"));
        zexium_effects::loader::load_all(&built.join("effects"));
        let Some(text) = zexium_objects::loader::by_stable_id(zexium_object_api::TEXT_STABLE_ID)
        else {
            return;
        };
        let mut world = zexium_ecs::EcsWorld::new();
        let id = world.add_object(0, 1, text.kind_id, 0, Some(TextContent::default()));
        let project = world.get_project();
        let mut engine = RenderEngine::new(device, queue, project.width, project.height).unwrap();
        let mut draw = |world: &zexium_ecs::EcsWorld| {
            let (active, captured) = zexium_ecs::systems::get_active_objects_system(world);
            engine.render(world, &active, &captured, &project);
            glyph_pixels(&engine)
        };
        world.set_transform_param(id, "rot_y", 60.0);
        let flat = draw(&world);
        assert!(world.add_effect(id, "extrude").is_ok());
        let solid = draw(&world);
        assert!(flat > 0 && solid > flat * 3 / 2, "{flat} -> {solid}");

        // 正面から見ると側面は隠れ、平面とほぼ同じ形になる。
        world.set_transform_param(id, "rot_y", 0.0);
        let front = draw(&world);
        assert!(world.remove_effect(id, 0).is_ok());
        let plain = draw(&world);
        assert!(front.abs_diff(plain) < plain / 5, "{plain} vs {front}");
    });
}

/// レイトレーシングの中でも、押し出した立体は側面を持つ。
#[test]
fn extruded_objects_stay_solid_under_ray_tracing() {
    with_headless_device(|device, queue| {
        let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !built.join("objects").is_dir() || !built.join("effects").is_dir() {
            return;
        }
        zexium_objects::loader::load_all(&built.join("objects"));
        zexium_effects::loader::load_all(&built.join("effects"));
        let kind = |id| zexium_objects::loader::by_stable_id(id).map(|plugin| plugin.kind_id);
        let (Some(ray_tracing), Some(text)) = (
            kind(zexium_object_api::RAY_TRACING_STABLE_ID),
            kind(zexium_object_api::TEXT_STABLE_ID),
        ) else {
            return;
        };
        let mut world = zexium_ecs::EcsWorld::new();
        let controller = GroupControl {
            generate_framebuffer: true,
            hide_captured: true,
            ..GroupControl::default()
        };
        world.add_group_control_object(0, 1, ray_tracing, 0, controller);
        let id = world.add_object(0, 1, text, 1, Some(TextContent::default()));
        world.set_transform_param(id, "rot_y", 60.0);
        let project = world.get_project();
        let mut engine = RenderEngine::new(device, queue, project.width, project.height).unwrap();
        // 側面まで照らす白い環境光。
        let ambient = HashMap::from(
            [
                ("type", Value::Enum(2)),
                ("color_r", Value::Number(1.0)),
                ("color_g", Value::Number(1.0)),
                ("color_b", Value::Number(1.0)),
                ("intensity", Value::Number(1.0)),
            ]
            .map(|(key, value)| (key.to_owned(), value)),
        );
        let mut draw = |world: &zexium_ecs::EcsWorld| {
            let (mut active, captured) = zexium_ecs::systems::get_active_objects_system(world);
            for obj in &mut active {
                obj.effects.push(("rt_light".to_owned(), ambient.clone()));
            }
            engine.render(world, &active, &captured, &project);
            glyph_pixels(&engine)
        };
        let flat = draw(&world);
        assert!(world.add_effect(id, "extrude").is_ok());
        let solid = draw(&world);
        assert!(flat > 0 && solid > flat * 3 / 2, "{flat} -> {solid}");
    });
}
