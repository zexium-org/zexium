//! 同梱エフェクトの GPU テスト。

use super::super::*;
use super::with_headless_device;
use zexium_foundation::num::{real, real_u32};

/// エフェクトを描画と同じ経路で実行する。画素を変えないものは実行しない。
fn run<'d>(
    engine: &mut RenderEngine<'d>,
    id: &str,
    context: &super::super::plugin_effect::EffectContext,
    source: &Texture<'d>,
    target: &Texture<'d>,
) -> bool {
    if zexium_ephekta::is_passthrough(id) {
        true
    } else if zexium_ephekta::is_host_effect(id) {
        engine.run_host_effect(id, &HashMap::new(), source, target)
    } else {
        engine.run_plugin_effect(id, &HashMap::new(), context, source, target)
    }
}

/// `cargo xtask build` で配置した同梱エフェクトの全シェーダーが実行できる。
#[test]
fn bundled_effects_run_on_gpu() {
    with_headless_device(|device, queue| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        let effects_dir = root.join("effects");
        if !effects_dir.is_dir() {
            return;
        }
        zexium_effects::loader::load_all(&effects_dir);
        let mut engine = RenderEngine::new(device, queue, 32, 32).unwrap();
        let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
        let context = super::super::plugin_effect::EffectContext {
            span: zexium_ecs::systems::ClipSpan::default(),
            fps: 30,
            seed: 0,
            usage: super::super::Usage::default(),
            bounds: super::super::plugin_effect::screen_bounds(&[0.0; 16], 32.0, 32.0),
            drawn: super::super::plugin_effect::screen_bounds(&[0.0; 16], 32.0, 32.0),
        };
        let failed: Vec<String> = zexium_effects::loader::registry()
            .iter()
            .filter(|effect| !matches!(effect.kind(), zexium_effect_api::EffectKind::Audio))
            .filter(|effect| !run(&mut engine, &effect.id, &context, &src, &dst))
            .map(|effect| effect.id.clone())
            .collect();
        assert!(failed.is_empty(), "{failed:?}");
    });
}

/// 実行文脈（時刻）がシェーダーへ届くことを、登場フェードの出力で確認する。
#[test]
fn effect_context_reaches_the_shader() {
    with_headless_device(|device, queue| {
        let effects_dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !effects_dir.join("effects").is_dir() {
            return;
        }
        zexium_effects::loader::load_all(&effects_dir.join("effects"));
        let mut engine = RenderEngine::new(device, queue, 4, 4).unwrap();
        let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
        let white: Vec<u8> = half::f16::from_f32(1.0).to_le_bytes().repeat(4 * 4 * 4);
        let layout = ngpu::api::resource::TextureDataLayout {
            mip_level: 0,
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        assert!(
            engine
                .queue
                .write_texture_sync(&src, &white, &layout)
                .is_ok()
        );

        let mut alpha_at = |local_frame| {
            let context = super::super::plugin_effect::EffectContext {
                span: zexium_ecs::systems::ClipSpan {
                    local_frame,
                    duration: 60,
                },
                fps: 30,
                seed: 0,
                usage: super::super::Usage::default(),
                bounds: super::super::plugin_effect::screen_bounds(&[0.0; 16], 4.0, 4.0),
                drawn: super::super::plugin_effect::screen_bounds(&[0.0; 16], 4.0, 4.0),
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
    });
}

/// 共通の座標変換（回転の向き・切り抜きの辺）を出力画素で確認する。
#[test]
fn transform_effects_move_the_expected_pixels() {
    with_headless_device(|device, queue| {
        let effects_dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !effects_dir.join("effects").is_dir() {
            return;
        }
        zexium_effects::loader::load_all(&effects_dir.join("effects"));
        let mut engine = RenderEngine::new(device, queue, 4, 4).unwrap();
        let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
        // (0, 1) の1画素だけを不透明にする。
        let one = half::f16::from_f32(1.0).to_le_bytes();
        let mut pixels = vec![0u8; 4 * 4 * 8];
        for (index, byte) in pixels.iter_mut().skip(4 * 8).take(8).enumerate() {
            *byte = one.get(index % 2).copied().unwrap_or_default();
        }
        let layout = ngpu::api::resource::TextureDataLayout {
            mip_level: 0,
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        assert!(
            engine
                .queue
                .write_texture_sync(&src, &pixels, &layout)
                .is_ok()
        );
        let context = super::super::plugin_effect::EffectContext {
            span: zexium_ecs::systems::ClipSpan::default(),
            fps: 30,
            seed: 0,
            usage: super::super::Usage::default(),
            bounds: super::super::plugin_effect::screen_bounds(&[0.0; 16], 4.0, 4.0),
            drawn: super::super::plugin_effect::screen_bounds(&[0.0; 16], 4.0, 4.0),
        };
        let mut lit = |id: &str, key: &str, value: f32| {
            let params = HashMap::from([(key.to_owned(), Value::Number(value))]);
            assert!(engine.run_plugin_effect(id, &params, &context, &src, &dst));
            engine
                .read_texture_f32(&dst, 4, 4)
                .as_chunks::<4>()
                .0
                .iter()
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
    });
}

/// Dual Kawase のぼかし幅、縁取りの太さ、影と角丸の合成を出力画素で確認する。
#[test]
fn blur_based_effects_keep_their_sizes() {
    const SIDE: u32 = 128;
    const N: usize = SIDE as usize;
    with_headless_device(|device, queue| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !root.join("effects").is_dir() {
            return;
        }
        zexium_effects::loader::load_all(&root.join("effects"));
        let mut engine = RenderEngine::new(device, queue, SIDE, SIDE).unwrap();
        let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
        let context = super::super::plugin_effect::EffectContext {
            span: zexium_ecs::systems::ClipSpan::default(),
            fps: 30,
            seed: 0,
            usage: super::super::Usage::default(),
            bounds: super::super::plugin_effect::screen_bounds(
                &[0.0; 16],
                real_u32(SIDE),
                real_u32(SIDE),
            ),
            drawn: super::super::plugin_effect::screen(real_u32(SIDE), real_u32(SIDE)),
        };
        let mut run = |id: &str, square: std::ops::Range<usize>, params: &[(&str, f32)]| {
            let one = half::f16::from_f32(1.0).to_le_bytes();
            let pixels: Vec<u8> = (0..N * N)
                .flat_map(|i| {
                    let lit = square.contains(&(i % N)) && square.contains(&(i / N));
                    [if lit { one } else { [0, 0] }; 4].concat()
                })
                .collect();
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
                    .write_texture_sync(&src, &pixels, &layout)
                    .is_ok()
            );
            let params = params
                .iter()
                .map(|&(key, value)| (key.to_owned(), Value::Number(value)))
                .collect();
            assert!(engine.run_plugin_effect(id, &params, &context, &src, &dst));
            engine
                .read_texture_f32(&dst, SIDE, SIDE)
                .as_chunks::<4>()
                .0
                .iter()
                .map(|rgba| rgba.last().copied().unwrap_or_default())
                .collect::<Vec<f32>>()
        };
        let at =
            |alpha: &[f32], x: usize, y: usize| alpha.get(y * N + x).copied().unwrap_or_default();

        // 1画素を広げた分布の標準偏差が指定値になる。
        for sigma in [2.0f32, 8.0, 16.0] {
            let alpha = run("gaussian_blur", 64..65, &[("blur", sigma)]);
            let total: f32 = alpha.iter().sum();
            let moment = |power: i32, center: f32| {
                let weighted = alpha
                    .iter()
                    .enumerate()
                    .map(|(i, a)| a * (real(i % N) - center).powi(power));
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
    });
}

/// 全プラグインエフェクトが実機の GPU で実行でき、有限の画素を出力する。
#[test]
fn every_plugin_effect_runs() {
    const SIDE: u32 = 64;
    const N: usize = SIDE as usize;
    with_headless_device(|device, queue| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let built = root.join("../../../target/debug");
        if !built.join("effects").is_dir() {
            return;
        }
        zexium_effects::loader::load_all(&built.join("effects"));
        let mut engine = RenderEngine::new(device, queue, SIDE, SIDE).unwrap();
        let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
        let context = super::super::plugin_effect::EffectContext {
            span: zexium_ecs::systems::ClipSpan::default(),
            fps: 30,
            seed: 0,
            usage: super::super::Usage::default(),
            bounds: super::super::plugin_effect::screen_bounds(
                &[0.0; 16],
                real_u32(SIDE),
                real_u32(SIDE),
            ),
            drawn: super::super::plugin_effect::screen(real_u32(SIDE), real_u32(SIDE)),
        };
        let one = half::f16::from_f32(1.0).to_le_bytes();
        let pixels: Vec<u8> = (0..N * N)
            .flat_map(|i| {
                let lit = (16..48).contains(&(i % N)) && (16..48).contains(&(i / N));
                [if lit { one } else { [0, 0] }; 4].concat()
            })
            .collect();
        let layout = ngpu::api::resource::TextureDataLayout {
            mip_level: 0,
            x: 0,
            y: 0,
            width: SIDE,
            height: SIDE,
        };
        let plugins = std::fs::read_dir(root.join("../../../plugins/effect")).expect("plugins");
        let failed: Vec<String> = plugins
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            // 音声エフェクトは描画しない。
            .filter(|id| !id.starts_with("audio_"))
            .filter(|id| {
                assert!(
                    engine
                        .queue
                        .write_texture_sync(&src, &pixels, &layout)
                        .is_ok()
                );
                !run(&mut engine, id, &context, &src, &dst)
                    || !engine
                        .read_texture_f32(&dst, SIDE, SIDE)
                        .iter()
                        .all(|value| value.is_finite())
            })
            .collect();
        assert!(failed.is_empty(), "{failed:?}");
    });
}

/// 画像を指定するエフェクトへ、ファイルの画素が届く。
#[test]
fn image_file_effect_samples_the_file() {
    const N: u16 = 32;
    with_headless_device(|device, queue| {
        let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !built.join("effects").is_dir() || !built.join("decoders").is_dir() {
            return;
        }
        zexium_effects::loader::load_all(&built.join("effects"));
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
        let mut engine = RenderEngine::new(device, queue, n, n).unwrap();
        let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
        let white = half::f16::from_f32(1.0).to_le_bytes();
        let pixels = vec![[white; 4].concat(); usize::from(N) * usize::from(N)].concat();
        let layout = ngpu::api::resource::TextureDataLayout {
            mip_level: 0,
            x: 0,
            y: 0,
            width: n,
            height: n,
        };
        assert!(
            engine
                .queue
                .write_texture_sync(&src, &pixels, &layout)
                .is_ok()
        );
        let context = super::super::plugin_effect::EffectContext {
            span: zexium_ecs::systems::ClipSpan::default(),
            fps: 30,
            seed: 0,
            usage: super::super::Usage::default(),
            bounds: super::super::plugin_effect::screen_bounds(
                &[0.0; 16],
                f32::from(N),
                f32::from(N),
            ),
            drawn: super::super::plugin_effect::screen_bounds(
                &[0.0; 16],
                f32::from(N),
                f32::from(N),
            ),
        };
        let params = HashMap::from([(
            "file".to_owned(),
            zexium_foundation::types::Value::FilePath(path.to_string_lossy().into_owned()),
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
    });
}

#[test]
fn preview_only_and_user_shader_change_the_output() {
    use zexium_foundation::types::Value;
    with_headless_device(|device, queue| {
        let effects_dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !effects_dir.join("effects").is_dir() {
            return;
        }
        zexium_effects::loader::load_all(&effects_dir.join("effects"));
        let mut engine = RenderEngine::new(device, queue, 4, 4).unwrap();
        let (src, dst) = (engine.effect_ping.clone(), engine.effect_pong.clone());
        let white: Vec<u8> = half::f16::from_f32(1.0).to_le_bytes().repeat(4 * 4 * 4);
        let layout = ngpu::api::resource::TextureDataLayout {
            mip_level: 0,
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        assert!(
            engine
                .queue
                .write_texture_sync(&src, &white, &layout)
                .is_ok()
        );

        let mut first_pixel = |id: &str, params: HashMap<String, Value>, usage| {
            let context = super::super::plugin_effect::EffectContext {
                span: zexium_ecs::systems::ClipSpan {
                    local_frame: 0,
                    duration: 60,
                },
                fps: 30,
                seed: 0,
                usage,
                bounds: super::super::plugin_effect::screen_bounds(&[0.0; 16], 4.0, 4.0),
                drawn: super::super::plugin_effect::screen_bounds(&[0.0; 16], 4.0, 4.0),
            };
            assert!(engine.run_plugin_effect(id, &params, &context, &src, &dst));
            let pixels = engine.read_texture_f32(&dst, 4, 4);
            pixels.first_chunk::<4>().copied().unwrap_or_default()
        };
        assert!(
            first_pixel("preview_only", HashMap::new(), super::super::Usage::Playing)[3] > 0.99
        );
        assert!(first_pixel("preview_only", HashMap::new(), super::super::Usage::Paused)[3] < 0.01);
        assert!(
            first_pixel(
                "preview_only",
                HashMap::new(),
                super::super::Usage::Exporting
            )[3] < 0.01
        );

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
        let [red, green, ..] = first_pixel("slang_code", params, super::super::Usage::Exporting);
        assert!((red - 0.5).abs() < 0.01 && green < 0.01, "{red} {green}");
        // 既定のコードは素通し。
        let [red, green, ..] =
            first_pixel("slang_code", HashMap::new(), super::super::Usage::Exporting);
        assert!(red > 0.99 && green > 0.99);
    });
}
