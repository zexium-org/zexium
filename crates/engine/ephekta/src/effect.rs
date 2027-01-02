//! Zexiumのエフェクト指定と ephekta `Effect` の対応。

use std::collections::HashMap;
use std::path::PathBuf;
use zexium_shared_abi::num;

use ephekta::Effect;

use crate::Compositor;

/// エフェクト1件の指定。
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub id: String,
    pub values: HashMap<String, f32>,
    /// ファイルを読むエフェクトの対象。
    pub file: Option<PathBuf>,
}

impl Request {
    pub(crate) fn value(&self, key: &str, default: f32) -> f32 {
        self.values.get(key).copied().unwrap_or(default)
    }

    fn color(&self, key: &str, default: f32) -> [f32; 3] {
        ["r", "g", "b"].map(|channel| self.value(&format!("{key}_{channel}"), default))
    }
}

/// ephekta が実行する画像エフェクトか。
#[must_use]
pub fn is_host_effect(id: &str) -> bool {
    matches!(
        id,
        "lens_blur" | "color_correction" | "bloom" | "color_wheels" | "tone_curve" | "lut"
    )
}

/// 画像処理の順では何もしないエフェクトか。合成の設定、平面では画素が変わらない画像化、
/// 描画側が配置と共に実行する押し出し。
#[must_use]
pub fn is_passthrough(id: &str) -> bool {
    id.starts_with("rt_") || matches!(id, "flatten" | "extrude")
}

/// `(0, black)` `(1/3, shadow)` `(2/3, highlight)` `(1, white)` を通る3次式の係数。
pub fn cubic([black, shadow, highlight, white]: [f32; 4]) -> [f32; 4] {
    let a = 13.5f32.mul_add(-(highlight - shadow), 4.5 * (white - black));
    let b = 4.5f32.mul_add(2.0f32.mul_add(-shadow, black) + highlight, -a);
    let c = white - black - a - b;
    [a, b, c, black]
}

impl<'d> Compositor<'d> {
    pub(crate) fn effects(&mut self, request: &Request) -> Result<Vec<Effect<'d>>, String> {
        let get = |key: &str, default: f32| request.value(key, default);
        Ok(match request.id.as_str() {
            "lens_blur" => vec![Effect::GaussianBlur {
                sigma: get("radius", 4.0).clamp(0.01, 64.0),
            }],
            "color_correction" => vec![
                Effect::Grade {
                    lift: [get("brightness", 0.0); 3],
                    gamma: [1.0; 3],
                    gain: [(1.0 + get("contrast", 0.0)).max(0.0); 3],
                    saturation: (1.0 + get("saturation", 0.0)).max(0.0),
                },
                Effect::Hsl {
                    hue_shift: get("hue", 0.0),
                    saturation: 1.0,
                    lightness: 0.0,
                    hue_center: 0.0,
                    hue_width: 360.0,
                },
            ],
            "bloom" => vec![Effect::Bloom {
                threshold: get("threshold", 0.8).max(0.0),
                knee: get("knee", 0.5).max(0.0),
                strength: get("strength", 1.0).max(0.0),
                levels: num::floor_u32(get("levels", 5.0).round().clamp(1.0, 8.0)),
            }],
            "color_wheels" => vec![Effect::Grade {
                lift: request.color("lift", 0.0),
                gamma: [get("gamma", 1.0).max(0.01); 3],
                gain: request.color("gain", 1.0),
                saturation: get("saturation", 1.0).max(0.0),
            }],
            "tone_curve" => {
                let curve = cubic([
                    get("black", 0.0),
                    get("shadow", 1.0 / 3.0),
                    get("highlight", 2.0 / 3.0),
                    get("white", 1.0),
                ]);
                // 0 は全色、1..=3 は赤・緑・青。
                let channel = num::floor(get("channel", 0.0).round());
                let rgb = std::array::from_fn(|i| {
                    if channel == 0 || channel == i + 1 {
                        curve
                    } else {
                        [0.0, 0.0, 1.0, 0.0]
                    }
                });
                vec![Effect::Curves { rgb }]
            }
            "lut" => match &request.file {
                Some(path) if !path.as_os_str().is_empty() => {
                    let lut = self.lut(path)?;
                    vec![Effect::Lut3d {
                        size: lut.size,
                        data: lut.data.clone(),
                    }]
                }
                _ => Vec::new(),
            },
            other => return Err(format!("unmapped: {other}")),
        })
    }
}
