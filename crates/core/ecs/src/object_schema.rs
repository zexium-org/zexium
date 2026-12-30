use crate::effects::ParamKind;

#[derive(Clone, Copy, Debug)]
pub enum Range {
    Fixed(f32, f32),
    StageWidth,
    StageHeight,
    StageDiag,
}

#[derive(Clone, Copy, Debug)]
pub struct ParamSchema {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: ParamKind,
    pub range: Range,
    pub enum_options: &'static [&'static str],
    pub depends_on: Option<&'static str>,
    pub depends_eq: f32,
}

#[must_use]
pub const fn dep(mut schema: ParamSchema, on: &'static str, eq: f32) -> ParamSchema {
    schema.depends_on = Some(on);
    schema.depends_eq = eq;
    schema
}

pub fn is_visible(schema: &ParamSchema, get: impl Fn(&str) -> f32) -> bool {
    match schema.depends_on {
        None => true,
        Some(key) => (get(key) - schema.depends_eq).abs() < f32::EPSILON,
    }
}

const fn float_fixed(key: &'static str, label: &'static str, min: f32, max: f32) -> ParamSchema {
    ParamSchema {
        key,
        label,
        kind: ParamKind::Float,
        range: Range::Fixed(min, max),
        enum_options: &[],
        depends_on: None,
        depends_eq: 0.0,
    }
}

const fn float_stage(key: &'static str, label: &'static str, range: Range) -> ParamSchema {
    ParamSchema {
        key,
        label,
        kind: ParamKind::Float,
        range,
        enum_options: &[],
        depends_on: None,
        depends_eq: 0.0,
    }
}

const fn bool_field(key: &'static str, label: &'static str) -> ParamSchema {
    ParamSchema {
        key,
        label,
        kind: ParamKind::Bool,
        range: Range::Fixed(0.0, 1.0),
        enum_options: &[],
        depends_on: None,
        depends_eq: 0.0,
    }
}

const fn text_field(key: &'static str, label: &'static str) -> ParamSchema {
    ParamSchema {
        key,
        label,
        kind: ParamKind::Text,
        range: Range::Fixed(0.0, 0.0),
        enum_options: &[],
        depends_on: None,
        depends_eq: 0.0,
    }
}

/// 列挙の最後の番号。定数式で使えるよう、数え上げる。
const fn last_index(options: &[&str]) -> f32 {
    let mut index = 1;
    let mut value = 0.0;
    while index < options.len() {
        value += 1.0;
        index = index.saturating_add(1);
    }
    value
}

const fn enum_field(
    key: &'static str,
    label: &'static str,
    options: &'static [&'static str],
) -> ParamSchema {
    ParamSchema {
        key,
        label,
        kind: ParamKind::Enum,
        range: Range::Fixed(0.0, last_index(options)),
        enum_options: options,
        depends_on: None,
        depends_eq: 0.0,
    }
}

pub const TRANSFORM_SCHEMA: &[ParamSchema] = &[
    float_stage("x", "X", Range::StageWidth),
    float_stage("y", "Y", Range::StageHeight),
    float_stage("z", "Z", Range::StageDiag),
    float_fixed("scale_x", "拡大率X", 0.0, 10.0),
    float_fixed("scale_y", "拡大率Y", 0.0, 10.0),
    float_fixed("rot_x", "X軸回転", -360.0, 360.0),
    float_fixed("rot_y", "Y軸回転", -360.0, 360.0),
    float_fixed("rot_z", "Z軸回転", -360.0, 360.0),
    float_fixed("opacity", "不透明度", 0.0, 1.0),
];

const TEXT_ALIGN_OPTIONS: &[&str] = &["左寄せ", "中央", "右寄せ"];
const TIMER_OPTIONS: &[&str] = &[
    "本文",
    "s",
    "ss",
    "sss",
    "ssss",
    "ss.ff",
    "mm:ss",
    "mm:ss.ff",
    "hh:mm:ss",
    "hh:mm:ss.ff",
];

pub const TEXT_SCHEMA: &[ParamSchema] = &[
    text_field("text", "本文"),
    float_fixed("font_size", "フォントサイズ", 1.0, 500.0),
    bool_field("bold", "太字"),
    bool_field("italic", "斜体"),
    enum_field("align", "文字揃え", TEXT_ALIGN_OPTIONS),
    float_fixed("line_height", "行間", 0.5, 3.0),
    float_fixed("outline_width", "縁取り幅", 0.0, 50.0),
    float_fixed("outline_r", "縁取りR", 0.0, 1.0),
    float_fixed("outline_g", "縁取りG", 0.0, 1.0),
    float_fixed("outline_b", "縁取りB", 0.0, 1.0),
    float_fixed("outline_a", "縁取りA", 0.0, 1.0),
    enum_field("timer_format", "時刻表示", TIMER_OPTIONS),
    bool_field("timer_count_down", "カウントダウン"),
    float_fixed("timer_start", "初期値(秒)", -86400.0, 86400.0),
    float_fixed("timer_rate", "再生速度(%)", 0.0, 1000.0),
];

const FIGURE_OPTIONS: &[&str] = &[
    "多角形",
    "円",
    "四角形",
    "三角形",
    "五角形",
    "六角形",
    "星",
    "扇形",
    "くさび形",
    "超公式",
    "矢印",
    "集中線",
    "背景",
    "線",
    "オーディオスペクトラム",
];

const ROUND_TARGET_OPTIONS: &[&str] = &["外側", "内側", "両方"];
const BAR_TYPE_OPTIONS: &[&str] = &["三角", "矩形", "両矢印"];
const CAP_OPTIONS: &[&str] = &["丸", "平ら", "四角"];
const SPECTRUM_TYPE_OPTIONS: &[&str] = &["棒", "ブロック", "曲線"];
const SPECTRUM_DATA_OPTIONS: &[&str] = &["スペクトラム", "波形"];
const SPECTRUM_LAYOUT_OPTIONS: &[&str] = &["直線", "円形"];
const SPECTRUM_DIRECTION_OPTIONS: &[&str] = &["上向き", "下向き", "両方"];
const SPECTRUM_CHANNEL_OPTIONS: &[&str] = &["両方", "左", "右"];

pub const SHAPE_SCHEMA: &[ParamSchema] = &[
    enum_field("figure", "図形の種類", FIGURE_OPTIONS),
    dep(float_fixed("sides", "辺の数", 3.0, 32.0), "figure", 0.0),
    dep(
        float_fixed("extrude_depth", "押し出し量", 0.0, 5.0),
        "figure",
        0.0,
    ),
    float_fixed("stroke_width", "線幅", 0.0, 500.0),
    float_fixed("aspect", "縦横比", -100.0, 100.0),
    float_fixed("corner_radius", "角の丸み", 0.0, 500.0),
    dep(
        float_fixed("inflation", "膨らみ", 0.0, 100.0),
        "figure",
        6.0,
    ),
    dep(
        float_fixed("central_angle", "中心角", 0.0, 360.0),
        "figure",
        7.0,
    ),
    float_fixed("dent", "くぼみ", 0.0, 100.0),
    dep(
        float_fixed("superformula_m", "M", 0.0, 100.0),
        "figure",
        9.0,
    ),
    dep(
        float_fixed("superformula_n", "N", 0.1, 100.0),
        "figure",
        9.0,
    ),
    dep(float_fixed("density", "密度", 0.0, 100.0), "figure", 11.0),
    dep(
        float_fixed("line_length", "線の長さ", 0.0, 100.0),
        "figure",
        11.0,
    ),
    dep(
        float_fixed("line_thickness", "線の太さ", 0.0, 100.0),
        "figure",
        11.0,
    ),
    dep(
        float_fixed("center_width", "中心の幅", 0.0, 100.0),
        "figure",
        11.0,
    ),
    dep(float_fixed("speed", "速さ", 0.0, 100.0), "figure", 11.0),
    dep(
        float_fixed("bar_length", "軸の長さ", 0.0, 100.0),
        "figure",
        10.0,
    ),
    dep(
        float_fixed("bar_thickness", "軸の太さ", 0.0, 100.0),
        "figure",
        10.0,
    ),
    bool_field("show_cut_line", "切れ込み線"),
    enum_field("round_target", "丸める角", ROUND_TARGET_OPTIONS),
    dep(
        float_fixed("central_base", "切れ込みの向き", -100.0, 100.0),
        "figure",
        7.0,
    ),
    dep(
        enum_field("bar_type", "軸の形", BAR_TYPE_OPTIONS),
        "figure",
        10.0,
    ),
    dep(
        float_fixed("start_x", "始点X", -4000.0, 4000.0),
        "figure",
        13.0,
    ),
    dep(
        float_fixed("start_y", "始点Y", -4000.0, 4000.0),
        "figure",
        13.0,
    ),
    dep(
        float_fixed("end_x", "終点X", -4000.0, 4000.0),
        "figure",
        13.0,
    ),
    dep(
        float_fixed("end_y", "終点Y", -4000.0, 4000.0),
        "figure",
        13.0,
    ),
    dep(
        float_fixed("length_rate", "長さ", 0.0, 100.0),
        "figure",
        13.0,
    ),
    dep(
        float_fixed("dash_length", "破線の長さ", 0.0, 1000.0),
        "figure",
        13.0,
    ),
    dep(
        float_fixed("dash_gap", "破線の間隔", 0.0, 1000.0),
        "figure",
        13.0,
    ),
    dep(enum_field("cap", "端の形", CAP_OPTIONS), "figure", 13.0),
    dep(
        enum_field("spec_type", "表示形式", SPECTRUM_TYPE_OPTIONS),
        "figure",
        14.0,
    ),
    dep(
        enum_field("spec_data", "波形の種類", SPECTRUM_DATA_OPTIONS),
        "figure",
        14.0,
    ),
    dep(
        enum_field("spec_layout", "並び", SPECTRUM_LAYOUT_OPTIONS),
        "figure",
        14.0,
    ),
    dep(
        enum_field("spec_direction", "方向", SPECTRUM_DIRECTION_OPTIONS),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_width", "横幅", 1.0, 4000.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_height", "高さ", 0.0, 2000.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_thickness", "線の太さ", 0.0, 100.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_volume", "音量(%)", 0.0, 1000.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_resolution", "分割数", 1.0, 1000.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_range", "周波数の範囲(%)", 0.0, 100.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_position", "周波数の位置(%)", 0.0, 100.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_smooth", "なめらかさ", 1.0, 100.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_duration", "期間(秒)", 0.0, 10.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_waveform_resolution", "解像度(%)", 0.0, 100.0),
        "figure",
        14.0,
    ),
    dep(
        enum_field("spec_channel", "チャンネル", SPECTRUM_CHANNEL_OPTIONS),
        "figure",
        14.0,
    ),
    dep(bool_field("spec_absolute", "絶対値"), "figure", 14.0),
    dep(
        float_fixed("spec_blocks", "ブロック数", 1.0, 100.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_block_width", "ブロックの幅(%)", 0.0, 100.0),
        "figure",
        14.0,
    ),
    dep(
        float_fixed("spec_block_height", "ブロックの高さ(%)", 0.0, 100.0),
        "figure",
        14.0,
    ),
    dep(bool_field("spec_edge_only", "先端のみ"), "figure", 14.0),
    dep(bool_field("spec_line_only", "線のみ"), "figure", 14.0),
];

#[derive(Clone, Copy, Debug)]
pub struct ColorParamSchema {
    pub keys: [&'static str; 4],
    pub label: &'static str,
}

pub const SHAPE_COLOR_SCHEMA: &[ColorParamSchema] = &[ColorParamSchema {
    keys: ["fill_r", "fill_g", "fill_b", "fill_a"],
    label: "塗り",
}];

pub const TEXT_COLOR_SCHEMA: &[ColorParamSchema] = &[
    ColorParamSchema {
        keys: ["color_r", "color_g", "color_b", "color_a"],
        label: "文字色",
    },
    ColorParamSchema {
        keys: ["outline_r", "outline_g", "outline_b", "outline_a"],
        label: "縁の色",
    },
];

pub const AUDIO_SCHEMA: &[ParamSchema] = &[
    float_fixed("volume", "音量", 0.0, 2.0),
    dep(float_fixed("pan", "パン", -1.0, 1.0), "mute", 0.0),
    bool_field("mute", "ミュート"),
];

const CAMERA_TARGET_LAYER_MODE_OPTIONS: &[&str] = &["原点", "カメラ基準", "レイヤー基準"];

pub const GROUP_CONTROL_SCHEMA: &[ParamSchema] = &[
    float_fixed("layer_count_down", "対象レイヤー数(下)", 0.0, 100.0),
    float_fixed("layer_count_up", "対象レイヤー数(上)", 0.0, 100.0),
    bool_field("generate_framebuffer", "フレームバッファを生成"),
    dep(
        bool_field("hide_captured", "補足オブジェクトを描画しない"),
        "generate_framebuffer",
        1.0,
    ),
    bool_field("camera_enabled", "カメラ制御を有効にする"),
    dep(
        float_stage("camera_pos_x", "カメラX", Range::StageWidth),
        "camera_enabled",
        1.0,
    ),
    dep(
        float_stage("camera_pos_y", "カメラY", Range::StageHeight),
        "camera_enabled",
        1.0,
    ),
    dep(
        float_stage("camera_pos_z", "カメラZ", Range::StageDiag),
        "camera_enabled",
        1.0,
    ),
    dep(
        float_stage("camera_target_x", "目標X", Range::StageWidth),
        "camera_enabled",
        1.0,
    ),
    dep(
        float_stage("camera_target_y", "目標Y", Range::StageHeight),
        "camera_enabled",
        1.0,
    ),
    dep(
        float_stage("camera_target_z", "目標Z", Range::StageDiag),
        "camera_enabled",
        1.0,
    ),
    dep(
        enum_field(
            "camera_target_layer_mode",
            "目標レイヤー",
            CAMERA_TARGET_LAYER_MODE_OPTIONS,
        ),
        "camera_enabled",
        1.0,
    ),
    dep(
        float_fixed("camera_target_layer", "目標レイヤー番号", -100.0, 100.0),
        "camera_target_layer_mode",
        2.0,
    ),
    dep(
        float_fixed("camera_tilt_deg", "傾き", -180.0, 180.0),
        "camera_enabled",
        1.0,
    ),
    dep(
        float_fixed("camera_fov_deg", "視野角", 1.0, 179.0),
        "camera_enabled",
        1.0,
    ),
    dep(
        bool_field("camera_zbuffer_enabled", "Zバッファを使用"),
        "camera_enabled",
        1.0,
    ),
    dep(
        float_fixed("camera_focus_distance", "深度ぼけ基準距離", 0.0, 100_000.0),
        "camera_enabled",
        1.0,
    ),
    dep(
        float_fixed("camera_depth_blur_strength", "深度ぼけ強度", 0.0, 100.0),
        "camera_enabled",
        1.0,
    ),
];

const CLIP_MODE_OPTIONS: &[&str] = &["アルファ", "アルファ反転", "輝度", "輝度反転", "クロマキー"];

pub const CLIP_TARGET_SCHEMA: &[ParamSchema] = &[
    bool_field("enabled", "クリッピング対象を設定する"),
    float_fixed("layer_count_down", "対象レイヤー数(下)", 0.0, 100.0),
    float_fixed("layer_count_up", "対象レイヤー数(上)", 0.0, 100.0),
    enum_field("mode", "モード", CLIP_MODE_OPTIONS),
    dep(
        float_fixed("chroma_hue", "色相(度)", 0.0, 360.0),
        "mode",
        4.0,
    ),
    dep(
        float_fixed("chroma_tolerance", "許容角度(度)", 0.0, 180.0),
        "mode",
        4.0,
    ),
    bool_field("blend_edge", "境界を滑らかにする"),
    bool_field("render_self", "オブジェクト自身を描画する"),
];

#[must_use]
pub fn resolve_range(range: Range, stage_width: f32, stage_height: f32) -> (f32, f32) {
    match range {
        Range::Fixed(min, max) => (min, max),
        Range::StageWidth => (-stage_width / 2.0, stage_width / 2.0),
        Range::StageHeight => (-stage_height / 2.0, stage_height / 2.0),
        Range::StageDiag => (-stage_width, stage_width),
    }
}
