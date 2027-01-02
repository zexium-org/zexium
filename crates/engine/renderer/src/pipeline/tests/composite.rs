//! 専用の描き先を持つオブジェクトの合成。

use super::super::plugin_effect::{EffectContext, screen};
use super::super::*;
use super::with_headless_device;

fn built_plugins() -> Option<std::path::PathBuf> {
    let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
    let ready = built.join("objects").is_dir() && built.join("effects").is_dir();
    ready.then(|| {
        zexium_objects::loader::load_all(&built.join("objects"));
        zexium_effects::loader::load_all(&built.join("effects"));
        built
    })
}

/// 後のレイヤーの黒い図形は、手前にあれば見え、奥にあれば隠れる。
#[test]
fn effect_objects_are_occluded_by_depth() {
    with_headless_device(|device, queue| {
        if built_plugins().is_none() {
            return;
        }
        let shape =
            zexium_objects::loader::by_stable_id(zexium_object_api::SHAPE_STABLE_ID).unwrap();
        let mut engine = None;
        // 図形の深度を読む経路と、立体の深度を読む経路。
        for effects in [&["invert"][..], &["extrude", "flatten", "invert"]] {
            let mut world = zexium_ecs::EcsWorld::new();
            let white = world.add_object(0, 1, shape.kind_id, 0, None);
            let black = world.add_object(0, 1, shape.kind_id, 1, None);
            for effect in effects {
                assert!(world.add_effect(black, effect).is_ok());
            }
            let project = world.get_project();
            let engine = engine.get_or_insert_with(|| {
                RenderEngine::new(device.clone(), queue.clone(), project.width, project.height)
                    .unwrap()
            });
            let [center_x, center_y] = [project.width, project.height].map(|side| side / 2);
            let at = usize::try_from((center_y * project.width + center_x) * 4).unwrap_or(0);
            for (white_z, black_z, expected) in
                [(100.0, -100.0, 255), (-100.0, 100.0, 0), (0.0, 0.0, 0)]
            {
                world.set_transform_param(white, "z", white_z);
                world.set_transform_param(black, "z", black_z);
                let (active, captured) = zexium_ecs::systems::get_active_objects_system(&world);
                engine.render(&world, &active, &captured, &project);
                let red = engine.read_frame_rgba8().get(at).copied();
                assert_eq!(red, Some(expected), "{effects:?} {white_z} {black_z}");
            }
        }
    });
}

/// 出力の範囲を宣言したエフェクトは、その矩形の外の画素を変えない。
#[test]
fn declared_effects_process_only_their_region() {
    const SIDE: u32 = 4;
    with_headless_device(|device, queue| {
        if built_plugins().is_none() {
            return;
        }
        let mut engine = RenderEngine::new(device, queue, SIDE, SIDE).unwrap();
        let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
        let white = half::f16::from_f32(1.0).to_le_bytes().repeat(4 * 4 * 4);
        let layout = ngpu::api::resource::TextureDataLayout {
            mip_level: 0,
            x: 0,
            y: 0,
            width: SIDE,
            height: SIDE,
        };
        assert!(
            engine
                .queue
                .write_texture_sync(&src, &white, &layout)
                .is_ok()
        );
        let mut drawn = screen(2.0, 2.0);
        [drawn.x, drawn.y] = [1.0, 1.0];
        let context = EffectContext {
            span: zexium_ecs::systems::ClipSpan::default(),
            fps: 30,
            seed: 0,
            usage: Usage::default(),
            bounds: screen(4.0, 4.0),
            drawn,
        };
        assert!(engine.run_plugin_effect("invert", &HashMap::new(), &context, &src, &dst));
        let red: Vec<bool> = engine
            .read_texture_f32(&dst, SIDE, SIDE)
            .iter()
            .step_by(4)
            .map(|&value| value > 0.5)
            .collect();
        let outside: Vec<bool> = (0..SIDE)
            .flat_map(|y| (0..SIDE).map(move |x| !((1..3).contains(&x) && (1..3).contains(&y))))
            .collect();
        assert_eq!(red, outside);
    });
}
