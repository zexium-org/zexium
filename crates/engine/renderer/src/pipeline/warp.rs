//! 配置の違う画像への写像（遅延描画）。

use super::plugin_effect::EFFECT_PRELUDE;
use super::{RenderEngine, Texture};

const SHADER: &str = r#"
struct Uniforms { float4 p[3]; };
[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;

[shader("fragment")]
float4 fs_main(VertexOutput in) : SV_Target
{
    float3 at = float3(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0, 1.0);
    float3 source = float3(dot(u.p[0].xyz, at), dot(u.p[1].xyz, at), dot(u.p[2].xyz, at));
    if (source.z <= 0.0) return float4(0.0);
    float2 ndc = source.xy / source.z;
    float2 uv = float2(ndc.x + 1.0, 1.0 - ndc.y) * 0.5;
    return input_tex.SampleLevel(input_sampler, uv, 0.0) * inside(uv);
}
"#;

/// `to` の配置の NDC を `from` の配置の NDC へ写す同次行列の行。`to` が面を潰す場合は `None`。
pub(super) fn homography(from: &[f32; 16], to: &[f32; 16]) -> Option<[[f32; 3]; 3]> {
    // z = 0 の面の写像。列は x, y, 定数、行は x, y, w。
    let plane = |m: &[f32; 16]| {
        let [m0, m1, _, m3, m4, m5, _, m7, _, _, _, _, m12, m13, _, m15] = *m;
        [[m0, m4, m12], [m1, m5, m13], [m3, m7, m15]]
    };
    let (source, target) = (plane(from), plane(to));
    let [first, second, third] = target;
    let cross = |[ux, uy, uz]: [f32; 3], [vx, vy, vz]: [f32; 3]| {
        [
            f32::mul_add(uz, -vy, uy * vz),
            f32::mul_add(ux, -vz, uz * vx),
            f32::mul_add(uy, -vx, ux * vy),
        ]
    };
    let dot = |u: [f32; 3], v: [f32; 3]| u.iter().zip(v).map(|(u, v)| u * v).sum::<f32>();
    // 逆行列の列は、他の 2 行の外積を行列式で割ったもの。
    let inverse = [
        cross(second, third),
        cross(third, first),
        cross(first, second),
    ];
    let determinant = dot(first, cross(second, third));
    if determinant.abs() < 1e-12 {
        return None;
    }
    Some(source.map(|row| inverse.map(|column| dot(row, column) / determinant)))
}

impl<'d> RenderEngine<'d> {
    /// `from` の配置で描いた `texture` を、`to` の配置へ写す。
    pub(super) fn warp_placement(
        &mut self,
        texture: &Texture<'d>,
        from: &[f32; 16],
        to: &[f32; 16],
    ) {
        if from.map(f32::to_bits) == to.map(f32::to_bits) {
            return;
        }
        // 面が潰れる配置は何も見えない。
        let rows = homography(from, to).unwrap_or_default();
        let uniforms: Vec<u8> = rows
            .iter()
            .flat_map(|[x, y, z]| [*x, *y, *z, 0.0])
            .flat_map(f32::to_le_bytes)
            .collect();
        let source = format!("{EFFECT_PRELUDE}\n{SHADER}");
        if !self.run_slang_fragment("warp", &source, texture, None, &uniforms, (texture, None)) {
            eprintln!("[Zexium] warp pass failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::homography;

    #[test]
    fn homography_undoes_translation_and_scale() {
        let mut from = [0.0; 16];
        (from[0], from[5], from[15]) = (1.0, 1.0, 1.0);
        let mut to = from;
        (to[0], to[5], to[12]) = (2.0, 2.0, 0.5);
        let m = homography(&from, &to).expect("invertible");
        let [[xx, _, x0], _, [_, _, ww]] = m;
        // to の (0.5, 0) は from の原点。
        assert!(f32::mul_add(xx, 0.5, x0).abs() < 1e-6);
        assert!((xx - 0.5).abs() < 1e-6 && (ww - 1.0).abs() < 1e-6);
    }
}
