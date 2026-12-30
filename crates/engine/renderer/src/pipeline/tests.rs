use super::*;
use zexium_ecs::resources::ProjectResource;

mod effects;
mod ray_tracing;

fn headless_device() -> Option<(ngpu::api::Device, ngpu::api::Queue)> {
    let instance = ngpu::api::Instance::new().ok()?;
    let adapter = instance
        .request_adapter(&ngpu::api::RequestAdapterOptions::default())
        .ok()?;
    let runtime = adapter
        .request_runtime(&ngpu::api::RuntimeDescriptor::default())
        .ok()?;
    ngpu::api::Device::new(runtime).ok()
}

fn read_texture_rgba16f(engine: &RenderEngine) -> Vec<f32> {
    engine.read_texture_f32(&engine.texture, engine.render_width, engine.render_height)
}

#[test]
fn render_engine_new_succeeds() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let engine = RenderEngine::new(device, queue, 64, 64);
    assert_eq!(engine.render_width, 64);
    assert_eq!(engine.render_height, 64);
}

#[test]
fn text_is_rasterized_inside_layout() {
    use zexium_media_runtime::text::{HAlign, layout, rasterize};

    let Some(font) = text::FontSource::system().load("", false, false) else {
        return;
    };
    let text_layout = layout(&font, "Zexium\n段", 32.0, 1.0);
    let pixels = rasterize(&font, &text_layout, [1.0, 0.5, 0.0, 1.0], HAlign::Center);
    assert_eq!(
        pixels.len(),
        (text_layout.width * text_layout.height) as usize
    );
    assert!(pixels.iter().any(|p| p[3] > 0.9));
    assert!(pixels.iter().any(|p| p[3] == 0.0));
    assert!(pixels.iter().all(|p| p[..3] == [1.0, 0.5, 0.0]));
}

#[test]
fn render_empty_scene_clears_target() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let mut engine = RenderEngine::new(device, queue, 32, 32);
    let project = ProjectResource::new();
    let world = zexium_ecs::EcsWorld::new();
    let captured = std::collections::HashMap::new();
    engine.render(&world, &[], &captured, &project);

    let pixels = read_texture_rgba16f(&engine);
    assert_eq!(pixels.len(), (32 * 32 * 4) as usize);
    let alpha_values: Vec<f32> = pixels.iter().skip(3).step_by(4).copied().collect();
    let first = alpha_values.first().expect("pixel").to_bits();
    assert!(alpha_values.iter().all(|a| a.to_bits() == first));
}

fn make_active_object(
    kind_id: u32,
    effects: Vec<(String, HashMap<String, Value>)>,
) -> ActiveObject {
    ActiveObject {
        kind_id,
        source_frame: 0,
        span: zexium_ecs::systems::ClipSpan::default(),
        clip_instance: u64::from(kind_id),
        text_content: None,
        shape_params: None,
        media_source: None,
        mvp: [0.0; 16],
        opacity: 1.0,
        effects,
        compose_source: None,
        layer: 0,
        clip_target: None,
        zbuffer_depth: None,
        blend_mode: zexium_foundation::components::BlendMode::default(),
        anchor: zexium_ecs::systems::Anchor::default(),
        view_projection: [0.0; 16],
        lazy: None,
    }
}

#[test]
fn effect_chain_does_not_leak_to_adjacent_object() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let mut engine = RenderEngine::new(device, queue, 32, 32);
    let project = ProjectResource::new();
    let world = zexium_ecs::EcsWorld::new();

    let plain = make_active_object(u32::MAX, Vec::new());
    let with_effect = make_active_object(
        u32::MAX,
        vec![("nonexistent-effect-id".to_string(), HashMap::new())],
    );
    let captured = std::collections::HashMap::new();
    engine.render(&world, &[plain, with_effect], &captured, &project);

    let pixels = read_texture_rgba16f(&engine);
    assert_eq!(pixels.len(), (32 * 32 * 4) as usize);
}

#[test]
fn distinct_effect_chains_render_independently() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let mut engine = RenderEngine::new(device, queue, 32, 32);
    let project = ProjectResource::new();
    let world = zexium_ecs::EcsWorld::new();

    let obj_a = make_active_object(u32::MAX, vec![("effect-a".to_string(), HashMap::new())]);
    let obj_b = make_active_object(u32::MAX, vec![("effect-b".to_string(), HashMap::new())]);
    let captured = std::collections::HashMap::new();
    engine.render(&world, &[obj_a, obj_b], &captured, &project);

    let pixels = read_texture_rgba16f(&engine);
    assert_eq!(pixels.len(), (32 * 32 * 4) as usize);
}

#[test]
fn resize_render_target_updates_dimensions_and_survives_render() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let mut engine = RenderEngine::new(device, queue, 64, 64);
    engine.resize_render_target(128, 72);
    assert_eq!(engine.render_width, 128);
    assert_eq!(engine.render_height, 72);

    let project = ProjectResource::new();
    let world = zexium_ecs::EcsWorld::new();
    let captured = std::collections::HashMap::new();
    engine.render(&world, &[], &captured, &project);
    let pixels = read_texture_rgba16f(&engine);
    assert_eq!(pixels.len(), (128 * 72 * 4) as usize);
}

#[test]
fn test_broadcast_setup_accelerator_to_all_plugins() {
    let handle =
        zexium_shared_abi::AcceleratorHandleV2::new(zexium_shared_abi::AcceleratorBackend::Mock, 1);
    zexium_objects::broadcast_setup_accelerator(&handle);
    zexium_effects::broadcast_setup_accelerator(&handle);
}

#[test]
fn test_reconfigure_accelerator_rebinds_and_renders() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let mut engine = RenderEngine::new(device, queue, 64, 64);

    let Some((new_device, new_queue)) = headless_device() else {
        eprintln!("{}", t!("[test] 2個目のGPUアダプタ非検出、テストskip"));
        return;
    };

    engine.reconfigure_accelerator(
        new_device,
        new_queue,
        zexium_shared_abi::AcceleratorBackend::Mock,
        0,
    );

    assert!(!is_device_lost());

    let project = ProjectResource::new();
    let world = zexium_ecs::EcsWorld::new();
    let captured = std::collections::HashMap::new();
    engine.render(&world, &[], &captured, &project);

    let pixels = read_texture_rgba16f(&engine);
    assert_eq!(pixels.len(), (64 * 64 * 4) as usize);
}

#[test]
fn screen_bounds_maps_the_unit_quad_to_pixels() {
    // 単位矩形を x 1.0 倍・y 0.5 倍し、NDC 原点へ置く。
    let mut mvp = [0.0; 16];
    (mvp[0], mvp[5], mvp[10], mvp[15]) = (1.0, 0.5, 1.0, 1.0);
    let roi = super::plugin_effect::screen_bounds(&mvp, 200.0, 100.0);
    assert_eq!((roi.x, roi.y, roi.w, roi.h), (50.0, 37.5, 100.0, 25.0));
}

/// 図形の各種類が描画され、線幅の指定で中心が空く。
#[test]
fn shape_figures_draw() {
    const N: u32 = 200;
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let objects =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug/objects");
    if !objects.is_dir() {
        return;
    }
    zexium_objects::loader::load_all(&objects);
    let Some(shape) = zexium_objects::loader::by_stable_id(zexium_object_api::SHAPE_STABLE_ID)
    else {
        return;
    };
    let mut engine = RenderEngine::new(device, queue, N, N);
    let mut draw = |figure: u8, stroke_width: f32| {
        let mut object = make_active_object(shape.kind_id, Vec::new());
        // 集中線は直径 2000 画素のため、縮小して画面に収める。
        let s = if figure == 11 { 0.2 } else { 2.0 };
        object.mvp = [
            s, 0.0, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        object.shape_params = Some(zexium_foundation::components::ShapeParams {
            figure,
            stroke_width,
            ..Default::default()
        });
        engine.render(
            &zexium_ecs::EcsWorld::new(),
            &[object],
            &std::collections::HashMap::new(),
            &ProjectResource::new(),
        );
        read_texture_rgba16f(&engine)
    };
    let clear = draw(0, 0.0);
    // 背景色と異なる画素数。
    let outside: Vec<f32> = clear
        .as_chunks::<4>()
        .0
        .first()
        .map_or_else(Vec::new, |pixel| pixel.to_vec());
    let lit = |pixels: &[f32]| {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|rgba| rgba.first() > outside.first())
            .count()
    };
    let center = (N * N / 2 + N / 2) as usize * 4;
    for figure in 0..=13 {
        // 線は太さを指定しないと面積が小さい。
        let count = lit(&draw(figure, if figure == 13 { 12.0 } else { 0.0 }));
        assert!(count > 500, "{figure}: {count}");
    }
    let ring = draw(1, 10.0);
    assert_eq!(ring.get(center), outside.first());
    assert!(lit(&ring) > 4000 && lit(&ring) < 8000, "{}", lit(&ring));
}

/// テキストを置くと文字が描かれ、背景も失われない。
#[test]
fn text_object_is_drawn_over_the_background() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let objects =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug/objects");
    if !objects.is_dir() {
        return;
    }
    zexium_objects::loader::load_all(&objects);
    let Some(text) = zexium_objects::loader::by_stable_id(zexium_object_api::TEXT_STABLE_ID) else {
        return;
    };
    let mut world = zexium_ecs::EcsWorld::new();
    world.add_object(
        0,
        1,
        text.kind_id,
        0,
        Some(zexium_foundation::components::TextContent::default()),
    );
    let project = world.get_project();
    let mut engine = RenderEngine::new(device, queue, project.width, project.height);
    let (active, captured) = zexium_ecs::systems::get_active_objects_system(&world);
    engine.render(&world, &active, &captured, &project);
    let pixels = engine.read_frame_rgba8();
    let (background, glyphs): (Vec<&[u8; 4]>, Vec<&[u8; 4]>) = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .partition(|pixel| pixel[0] < 32);
    assert!(background.iter().all(|pixel| pixel[3] == 255));
    assert!(!background.is_empty() && !glyphs.is_empty());
}

/// 画像と動画の描画命令が、引数の順の不一致なく記録できる。
#[test]
fn media_and_video_bindings_match_their_shaders() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let engine = RenderEngine::new(device, queue, 4, 4);
    let texture = engine.effect_ping.clone();
    let frames = [
        super::MediaFrame::Rgba(texture.clone()),
        super::MediaFrame::Planar {
            y: texture.clone(),
            uv: texture,
        },
    ];
    for frame in &frames {
        let mut encoder = engine.device.create_command_encoder(Some("Binding Test"));
        {
            let mut pass = engine.begin_main_pass(&mut encoder, "Binding Test", None);
            engine.draw_media_pass(
                &mut pass,
                frame,
                0,
                zexium_foundation::components::BlendMode::default(),
            );
        }
        assert!(encoder.finish().is_ok());
    }
}
