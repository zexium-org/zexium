use zexium_effect_api::passes::{PassError, Passes, buffer, object, output};

fn render(passes: &Passes<'_>) -> Result<(), PassError> {
    let field = buffer("field/0");
    passes.draw([0.0; 4], object(), object(), field)?;
    let softened = buffer("softened/0");
    passes.blur(field, softened, passes.param(35), true)?;
    passes.draw([1.0, 0.0, 0.0, 0.0], object(), softened, output())
}

zexium_effect_api::fragment_effect! {
    id: "noise_displacement_map",
    name: "NoiseDisplacementMap",
    category: "Distortion",
    shader: "noise_displacement_map",
    render: render,
    params: [
        ("noise_type", "ノイズの種類", Enum, 0.0, 9.0, 1.0, 0.0, "Fractal\0Random\0Block\0Perlin\0Cellular\0Voronoi\0Simplex\0Curl\0Marble\0Flow"),
        ("noise_strength", "ノイズの強さ", Float, 0.0, 200.0, 0.1, 100.0),
        ("noise_threshold", "ノイズのしきい値", Float, 0.0, 100.0, 0.1, 0.0),
        ("levels", "階調数", Float, 2.0, 256.0, 1.0, 256.0),
        ("size", "サイズ", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("scale_x", "横の比率", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("scale_y", "縦の比率", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("scale_z", "奥行きの比率", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("noise_x", "ノイズX", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("noise_y", "ノイズY", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("noise_z", "ノイズZ", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("noise_angle", "ノイズの角度", Float, -360.0, 360.0, 0.1, 0.0),
        ("speed_x", "速度X", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("speed_y", "速度Y", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("speed_z", "変化速度", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("octaves", "オクターブ", Float, 0.0, 32.0, 1.0, 5.0),
        ("lacunarity", "ラクナリティ", Float, 1.0, 4.0, 0.01, 2.0),
        ("gain", "減衰", Float, 0.0, 1.0, 0.01, 0.5),
        ("warp_strength", "ゆがみ量", Float, 0.0, 100_000.0, 0.1, 0.0),
        ("warp_scale", "ゆがみの大きさ", Float, 1.0, 100_000.0, 0.1, 100.0),
        ("fractal_mode", "合成方法", Enum, 0.0, 2.0, 1.0, 0.0, "Normal\0Turbulence\0Ridged"),
        ("distance_mode", "距離の計算", Enum, 0.0, 2.0, 1.0, 0.0, "Euclidean\0Manhattan\0Chebyshev"),
        ("cell_output", "セルの出力", Enum, 0.0, 2.0, 1.0, 0.0, "F1\0F2\0Difference"),
        ("voronoi_output", "ボロノイの出力", Enum, 0.0, 1.0, 1.0, 0.0, "CellValue\0Edge"),
        ("stripe_interval", "縞の間隔", Float, 1.0, 2000.0, 0.1, 64.0),
        ("stripe_warp", "縞のゆがみ", Float, 0.0, 1000.0, 0.1, 100.0),
        ("flow_amount", "流れの量", Float, 0.0, 1000.0, 0.1, 100.0),
        ("transform_mode", "変形", Enum, 0.0, 2.0, 1.0, 0.0, "Move\0Zoom\0Rotate"),
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 10.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 10.0),
        ("zoom_x", "横の拡大率", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("zoom_y", "縦の拡大率", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("rotation", "回転", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("center_x", "中心X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("center_y", "中心Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("blur", "ぼかし", Float, 0.0, 250.0, 0.1, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
