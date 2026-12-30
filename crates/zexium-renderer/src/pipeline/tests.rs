use super::*;
use zexium_ecs::resources::ProjectResource;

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
    assert!(alpha_values.iter().all(|&a| a == alpha_values[0]));
}

fn make_active_object(
    kind_id: u32,
    effects: Vec<(String, HashMap<String, Value>)>,
) -> ActiveObject {
    ActiveObject {
        kind_id,
        source_frame: 0,
        span: zexium_ecs::systems::ClipSpan::default(),
        clip_instance: kind_id as u64,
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
        blend_mode: zexium_ecs::components::BlendMode::default(),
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

/// `cargo xtask build` で配置した同梱エフェクトの全シェーダーが実行できる。
#[test]
fn bundled_effects_run_on_gpu() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug");
    let effects_dir = root.join("effects");
    if !effects_dir.is_dir() {
        return;
    }
    zexium_effects::loader::load_all(&effects_dir, &root.join("scripts"));
    let mut engine = RenderEngine::new(device, queue, 32, 32);
    let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
    let context = super::plugin_effect::EffectContext {
        span: zexium_ecs::systems::ClipSpan::default(),
        fps: 30,
        seed: 0,
        usage: super::Usage::default(),
        bounds: super::plugin_effect::screen_bounds(&[0.0; 16], 32.0, 32.0),
    };
    let failed: Vec<String> = zexium_effects::loader::registry()
        .iter()
        .filter(|effect| !matches!(effect.kind(), zexium_effect_api::EffectKind::Audio))
        .filter(|effect| {
            !engine.run_plugin_effect(effect.id(), &HashMap::new(), &context, &src, &dst)
        })
        .map(|effect| effect.id().to_owned())
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn screen_bounds_maps_the_unit_quad_to_pixels() {
    // 単位矩形を x 1.0 倍・y 0.5 倍し、NDC 原点へ置く。
    let mut mvp = [0.0; 16];
    (mvp[0], mvp[5], mvp[10], mvp[15]) = (1.0, 0.5, 1.0, 1.0);
    let roi = super::plugin_effect::screen_bounds(&mvp, 200.0, 100.0);
    assert_eq!((roi.x, roi.y, roi.w, roi.h), (50.0, 37.5, 100.0, 25.0));
}

/// 実行文脈（時刻）がシェーダーへ届くことを、登場フェードの出力で確認する。
#[test]
fn effect_context_reaches_the_shader() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let effects_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug");
    if !effects_dir.join("effects").is_dir() {
        return;
    }
    zexium_effects::loader::load_all(&effects_dir.join("effects"), &effects_dir.join("scripts"));
    let mut engine = RenderEngine::new(device, queue, 4, 4);
    let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
    let white: Vec<u8> = half::f16::from_f32(1.0).to_le_bytes().repeat(4 * 4 * 4);
    let layout = ngpu::api::TextureDataLayout {
        mip_level: 0,
        x: 0,
        y: 0,
        width: 4,
        height: 4,
    };
    assert!(engine.queue.write_texture(&src, &white, &layout).is_ok());

    let mut alpha_at = |local_frame| {
        let context = super::plugin_effect::EffectContext {
            span: zexium_ecs::systems::ClipSpan {
                local_frame,
                duration: 60,
            },
            fps: 30,
            seed: 0,
            usage: super::Usage::default(),
            bounds: super::plugin_effect::screen_bounds(&[0.0; 16], 4.0, 4.0),
        };
        assert!(engine.run_plugin_effect("in_out_fade", &HashMap::new(), &context, &src, &dst));
        let pixels = engine.read_texture_f32(&dst, 4, 4);
        pixels.first_chunk::<4>().copied().unwrap_or_default()
    };
    let [_, _, _, hidden] = alpha_at(0);
    assert!(hidden < 0.01);
    let [_, _, _, shown] = alpha_at(30);
    assert!(shown > 0.99);
    // 半透明の出力は乗算済みのまま書き込まれる（色とアルファが一致する）。
    let [red, _, _, alpha] = alpha_at(1);
    assert!(alpha > 0.05 && alpha < 0.95);
    assert!((red - alpha).abs() < 0.01, "red={red} alpha={alpha}");
}

/// 共通の座標変換（回転の向き・切り抜きの辺）を出力画素で確認する。
#[test]
fn transform_effects_move_the_expected_pixels() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let effects_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug");
    if !effects_dir.join("effects").is_dir() {
        return;
    }
    zexium_effects::loader::load_all(&effects_dir.join("effects"), &effects_dir.join("scripts"));
    let mut engine = RenderEngine::new(device, queue, 4, 4);
    let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
    // (0, 1) の1画素だけを不透明にする。
    let one = half::f16::from_f32(1.0).to_le_bytes();
    let mut pixels = vec![0u8; 4 * 4 * 8];
    for (index, byte) in pixels.iter_mut().skip(4 * 8).take(8).enumerate() {
        *byte = one.get(index % 2).copied().unwrap_or_default();
    }
    let layout = ngpu::api::TextureDataLayout {
        mip_level: 0,
        x: 0,
        y: 0,
        width: 4,
        height: 4,
    };
    assert!(engine.queue.write_texture(&src, &pixels, &layout).is_ok());
    let context = super::plugin_effect::EffectContext {
        span: zexium_ecs::systems::ClipSpan::default(),
        fps: 30,
        seed: 0,
        usage: super::Usage::default(),
        bounds: super::plugin_effect::screen_bounds(&[0.0; 16], 4.0, 4.0),
    };
    let mut lit = |id: &str, key: &str, value: f32| {
        let params = HashMap::from([(key.to_owned(), Value::Number(value))]);
        assert!(engine.run_plugin_effect(id, &params, &context, &src, &dst));
        engine
            .read_texture_f32(&dst, 4, 4)
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, rgba)| rgba.last().is_some_and(|alpha| *alpha > 0.5))
            .map(|(index, _)| (index % 4, index / 4))
            .collect::<Vec<_>>()
    };
    // 時計回りに 90 度。
    assert_eq!(lit("rotate", "angle", 90.0), [(2, 0)]);
    // 下2画素を切ると、中心合わせで残りが1画素下がる。
    assert_eq!(lit("crop", "bottom", 2.0), [(0, 2)]);
    assert_eq!(lit("crop", "bottom", 3.0), []);
    // 多段パス: 角を立てた太さ1の縁取りと、横3画素の膨張。
    assert_eq!(
        lit("outline", "angular", 1.0).len(),
        16,
        "太さ3の正方形膨張は画面全体を覆う"
    );
    assert_eq!(lit("morphology", "width", 3.0), [(0, 1), (1, 1)]);
}

/// Dual Kawase のぼかし幅、縁取りの太さ、影と角丸の合成を出力画素で確認する。
#[test]
fn blur_based_effects_keep_their_sizes() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug");
    if !root.join("effects").is_dir() {
        return;
    }
    zexium_effects::loader::load_all(&root.join("effects"), &root.join("scripts"));
    const N: usize = 128;
    let mut engine = RenderEngine::new(device, queue, N as u32, N as u32);
    let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
    let context = super::plugin_effect::EffectContext {
        span: zexium_ecs::systems::ClipSpan::default(),
        fps: 30,
        seed: 0,
        usage: super::Usage::default(),
        bounds: super::plugin_effect::screen_bounds(&[0.0; 16], N as f32, N as f32),
    };
    let mut run = |id: &str, square: std::ops::Range<usize>, params: &[(&str, f32)]| {
        let one = half::f16::from_f32(1.0).to_le_bytes();
        let pixels: Vec<u8> = (0..N * N)
            .flat_map(|i| {
                let lit = square.contains(&(i % N)) && square.contains(&(i / N));
                [if lit { one } else { [0, 0] }; 4].concat()
            })
            .collect();
        let layout = ngpu::api::TextureDataLayout {
            mip_level: 0,
            x: 0,
            y: 0,
            width: N as u32,
            height: N as u32,
        };
        assert!(engine.queue.write_texture(&src, &pixels, &layout).is_ok());
        let params = params
            .iter()
            .map(|&(key, value)| (key.to_owned(), Value::Number(value)))
            .collect();
        assert!(engine.run_plugin_effect(id, &params, &context, &src, &dst));
        engine
            .read_texture_f32(&dst, N as u32, N as u32)
            .chunks_exact(4)
            .map(|rgba| rgba.last().copied().unwrap_or_default())
            .collect::<Vec<f32>>()
    };
    let at = |alpha: &[f32], x: usize, y: usize| alpha.get(y * N + x).copied().unwrap_or_default();

    // 1画素を広げた分布の標準偏差が指定値になる。
    for sigma in [2.0f32, 8.0, 16.0] {
        let alpha = run("gaussian_blur", 64..65, &[("blur", sigma)]);
        let total: f32 = alpha.iter().sum();
        let moment = |power: i32, center: f32| {
            let weighted = alpha
                .iter()
                .enumerate()
                .map(|(i, a)| a * ((i % N) as f32 - center).powi(power));
            weighted.sum::<f32>() / total
        };
        let measured = moment(2, moment(1, 0.0)).sqrt();
        assert!((total - 1.0).abs() < 0.02, "total={total}");
        assert!(
            (measured - sigma).abs() < sigma * 0.05,
            "{sigma}: {measured}"
        );
    }
    // 直線の辺の縁は、指定の太さになる。縁のみでは内側が空く。
    for thickness in [10.0f32, 20.0] {
        let alpha = run("outline", 48..80, &[("thickness", thickness)]);
        let width: f32 = (0..48).map(|x| at(&alpha, x, 64)).sum();
        assert!((width - thickness).abs() < 1.5, "{thickness}: {width}");
    }
    let ring = run(
        "outline",
        48..80,
        &[("thickness", 10.0), ("outline_only", 1.0)],
    );
    assert!(at(&ring, 64, 64) < 0.01 && at(&ring, 43, 64) > 0.99);
    // 影は指定量だけずれ、角丸は角だけを落とす。
    let shadow = run("shadow", 48..80, &[("x", 10.0), ("blur", 0.0)]);
    assert!((at(&shadow, 85, 64) - 0.5).abs() < 0.01 && at(&shadow, 95, 64) < 0.01);
    let inner = run("inner_shadow", 48..80, &[("x", 10.0), ("blur", 0.0)]);
    assert!((at(&inner, 50, 64) - 1.0).abs() < 0.01 && at(&inner, 40, 64) < 0.01);
    let round = run("round_corner", 48..80, &[("radius", 12.0)]);
    assert!(at(&round, 48, 48) < 0.1 && at(&round, 64, 64) > 0.99);
}

/// 全プラグインエフェクトが実機の GPU で実行でき、有限の画素を出力する。
#[test]
fn every_plugin_effect_runs() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let built = root.join("../../target/debug");
    if !built.join("effects").is_dir() {
        return;
    }
    zexium_effects::loader::load_all(&built.join("effects"), &built.join("scripts"));
    const N: usize = 64;
    let mut engine = RenderEngine::new(device, queue, N as u32, N as u32);
    let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
    let context = super::plugin_effect::EffectContext {
        span: zexium_ecs::systems::ClipSpan::default(),
        fps: 30,
        seed: 0,
        usage: super::Usage::default(),
        bounds: super::plugin_effect::screen_bounds(&[0.0; 16], N as f32, N as f32),
    };
    let one = half::f16::from_f32(1.0).to_le_bytes();
    let pixels: Vec<u8> = (0..N * N)
        .flat_map(|i| {
            let lit = (16..48).contains(&(i % N)) && (16..48).contains(&(i / N));
            [if lit { one } else { [0, 0] }; 4].concat()
        })
        .collect();
    let layout = ngpu::api::TextureDataLayout {
        mip_level: 0,
        x: 0,
        y: 0,
        width: N as u32,
        height: N as u32,
    };
    let plugins = std::fs::read_dir(root.join("../effect/plugins")).expect("plugins");
    let failed: Vec<String> = plugins
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        // 音声エフェクトは描画しない。
        .filter(|id| !id.starts_with("audio_"))
        .filter(|id| {
            assert!(engine.queue.write_texture(&src, &pixels, &layout).is_ok());
            !engine.run_plugin_effect(id, &HashMap::new(), &context, &src, &dst)
                || !engine
                    .read_texture_f32(&dst, N as u32, N as u32)
                    .iter()
                    .all(|value| value.is_finite())
        })
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

/// 図形の各種類が描画され、線幅の指定で中心が空く。
#[test]
fn shape_figures_draw() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let objects =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/objects");
    if !objects.is_dir() {
        return;
    }
    zexium_objects::loader::load_all(&objects);
    let Some(shape) = zexium_objects::loader::by_stable_id(zexium_object_api::SHAPE_STABLE_ID)
    else {
        return;
    };
    const N: u32 = 200;
    let mut engine = RenderEngine::new(device, queue, N, N);
    let mut draw = |figure: u8, stroke_width: f32| {
        let mut object = make_active_object(shape.kind_id, Vec::new());
        // 集中線は直径 2000 画素のため、縮小して画面に収める。
        let s = if figure == 11 { 0.2 } else { 2.0 };
        object.mvp = [
            s, 0.0, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        object.shape_params = Some(zexium_ecs::components::ShapeParams {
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
    let outside: Vec<f32> = clear.chunks_exact(4).next().unwrap_or_default().to_vec();
    let lit = |pixels: &[f32]| {
        pixels
            .chunks_exact(4)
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

/// 画像を指定するエフェクトへ、ファイルの画素が届く。
#[test]
fn image_file_effect_samples_the_file() {
    const N: u16 = 32;
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug");
    if !built.join("effects").is_dir() || !built.join("decoders").is_dir() {
        return;
    }
    zexium_effects::loader::load_all(&built.join("effects"), &built.join("scripts"));
    zexium_media_runtime::loader::load_all(&built.join("decoders"));
    // 赤一色の 2x2 の 24bit BMP。
    let mut bmp = b"BM".to_vec();
    for v in [70u32, 0, 54, 40, 2, 2] {
        bmp.extend(v.to_le_bytes());
    }
    bmp.extend([1, 0, 24, 0]);
    bmp.extend([0; 24]);
    for _ in 0..2 {
        bmp.extend([0, 0, 255, 0, 0, 255, 0, 0]);
    }
    let path = std::env::temp_dir().join(format!("zexium-test-{}.bmp", std::process::id()));
    std::fs::write(&path, bmp).expect("bmp");

    let n = u32::from(N);
    let mut engine = RenderEngine::new(device, queue, n, n);
    let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
    let white = half::f16::from_f32(1.0).to_le_bytes();
    let pixels = vec![[white; 4].concat(); usize::from(N) * usize::from(N)].concat();
    let layout = ngpu::api::TextureDataLayout {
        mip_level: 0,
        x: 0,
        y: 0,
        width: n,
        height: n,
    };
    assert!(engine.queue.write_texture(&src, &pixels, &layout).is_ok());
    let context = super::plugin_effect::EffectContext {
        span: zexium_ecs::systems::ClipSpan::default(),
        fps: 30,
        seed: 0,
        usage: super::Usage::default(),
        bounds: super::plugin_effect::screen_bounds(&[0.0; 16], f32::from(N), f32::from(N)),
    };
    let params = HashMap::from([(
        "file".to_owned(),
        zexium_ecs::types::Value::FilePath(path.to_string_lossy().into_owned()),
    )]);
    assert!(engine.run_plugin_effect("texture", &params, &context, &src, &dst));
    let out = engine.read_texture_f32(&dst, n, n);
    let _ = std::fs::remove_file(path);
    let center = (usize::from(N) * usize::from(N) / 2 + usize::from(N) / 2) * 4;
    let pixel: Vec<f32> = out.iter().skip(center).take(2).copied().collect();
    assert!(
        matches!(pixel[..], [red, green] if red > 0.9 && green < 0.1),
        "{pixel:?}"
    );
}

#[test]
fn preview_only_and_user_shader_change_the_output() {
    use zexium_ecs::types::Value;
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let effects_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug");
    if !effects_dir.join("effects").is_dir() {
        return;
    }
    zexium_effects::loader::load_all(&effects_dir.join("effects"), &effects_dir.join("scripts"));
    let mut engine = RenderEngine::new(device, queue, 4, 4);
    let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
    let white: Vec<u8> = half::f16::from_f32(1.0).to_le_bytes().repeat(4 * 4 * 4);
    let layout = ngpu::api::TextureDataLayout {
        mip_level: 0,
        x: 0,
        y: 0,
        width: 4,
        height: 4,
    };
    assert!(engine.queue.write_texture(&src, &white, &layout).is_ok());

    let mut first_pixel = |id: &str, params: HashMap<String, Value>, usage| {
        let context = super::plugin_effect::EffectContext {
            span: zexium_ecs::systems::ClipSpan {
                local_frame: 0,
                duration: 60,
            },
            fps: 30,
            seed: 0,
            usage,
            bounds: super::plugin_effect::screen_bounds(&[0.0; 16], 4.0, 4.0),
        };
        assert!(engine.run_plugin_effect(id, &params, &context, &src, &dst));
        let pixels = engine.read_texture_f32(&dst, 4, 4);
        pixels.first_chunk::<4>().copied().unwrap_or_default()
    };
    assert!(first_pixel("preview_only", HashMap::new(), super::Usage::Playing)[3] > 0.99);
    assert!(first_pixel("preview_only", HashMap::new(), super::Usage::Paused)[3] < 0.01);
    assert!(first_pixel("preview_only", HashMap::new(), super::Usage::Exporting)[3] < 0.01);

    let code = r#"struct Uniforms { float4 p[2]; EffectFrame frame; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    return float4(u.p[0].x, 0.0, 0.0, 1.0);
}
"#;
    let params = HashMap::from([
        ("shader_source".to_owned(), Value::Text(code.to_owned())),
        ("value0".to_owned(), Value::Number(0.5)),
    ]);
    let [red, green, ..] = first_pixel("slang_code", params, super::Usage::Exporting);
    assert!((red - 0.5).abs() < 0.01 && green < 0.01, "{red} {green}");
    // 既定のコードは素通し。
    let [red, green, ..] = first_pixel("slang_code", HashMap::new(), super::Usage::Exporting);
    assert!(red > 0.99 && green > 0.99);
}

/// テキストを置くと文字が描かれ、背景も失われない。
#[test]
fn text_object_is_drawn_over_the_background() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("{}", t!("[test] GPUアダプタ非検出、テストskip"));
        return;
    };
    let objects =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/objects");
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
        Some(zexium_ecs::components::TextContent::default()),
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
                zexium_ecs::components::BlendMode::default(),
            );
        }
        assert!(encoder.finish().is_ok());
    }
}
