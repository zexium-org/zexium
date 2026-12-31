zexium_effect_api::fragment_effect! {
    id: "gradient",
    name: "Gradient",
    category: "Color",
    shader: "gradient",
    params: [
        ("gradient_type", "形状", Enum, 0.0, 3.0, 1.0, 0.0, "Linear\0Round\0Square\0Convex"),
        ("coordinate_mode", "座標", Enum, 0.0, 1.0, 1.0, 0.0, "Pixel\0Relative"),
        ("extend_mode", "範囲外", Enum, 0.0, 2.0, 1.0, 0.0, "Clamp\0Wrap\0Mirror"),
        ("blend_mode", "合成モード", Enum, 0.0, 32.0, 1.0, 0.0, "Normal\0Dissolve\0Darker\0Multiply\0ColorBurn\0LinearBurn\0Subtract\0Lighter\0Screen\0ColorDodge\0LinearDodge\0Add\0Overlay\0SoftLight\0HardLight\0Difference\0VividLight\0LinearLight\0PinLight\0HardMix\0Exclusion\0DarkerColor\0LighterColor\0Division\0Hue\0Saturation\0Color\0Luminosity\0DestinationOver\0DestinationOut\0SourceAtop\0XOR\0MaskInvert"),
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("size", "サイズ", Float, 0.0, 100_000.0, 0.1, 100.0),
        ("rotation", "角度", Float, -360.0, 360.0, 0.1, 0.0),
        ("opacity", "不透明度", Float, 0.0, 100.0, 0.1, 100.0),
        ("mid_count", "中間色の数", Float, 0.0, 3.0, 1.0, 0.0),
        ("from", "開始色", Color, [1.0, 1.0, 1.0, 1.0]),
        ("to", "終了色", Color, [0.0, 0.0, 0.0, 1.0]),
        ("mid1_at", "中間色1の位置", Float, 0.0, 100.0, 0.1, 25.0),
        ("mid1", "中間色1", Color, [0.5, 0.5, 0.5, 1.0]),
        ("mid2_at", "中間色2の位置", Float, 0.0, 100.0, 0.1, 50.0),
        ("mid2", "中間色2", Color, [0.5, 0.5, 0.5, 1.0]),
        ("mid3_at", "中間色3の位置", Float, 0.0, 100.0, 0.1, 75.0),
        ("mid3", "中間色3", Color, [0.5, 0.5, 0.5, 1.0]),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;
