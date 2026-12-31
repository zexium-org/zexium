//! ABI v2 プラグインエフェクト実行（Slang公開）。
//!
//! プラグイン／Luaエフェクトが公開するSlangフラグメント
//! （prelude＋`fs_main(VertexOutput)`、`u` uniform、`input_tex`、
//! 任意で `map_tex`）をngpu bindless形式へ変換してコンパイルし、
//! `フルスクリーンパスで実行する。compute_slang／Lua` computeは
//! `cs_main(DirectSpatial<float4> target, Interpolated<float4> input_tex,
//! Filter input_sampler, BufRO<Uniforms> uniforms, uint index, ThreadId id)`
//! （Lua computeはuniforms/index無し）規約で実行する。
//! `custom_renderは` `EffectRenderContext` 経由で同じ実行系へ接続する。

use super::Value;
use std::collections::HashMap;
use zexium_ecs::systems::ClipSpan;
use zexium_foundation::num::{floor, real_signed, real_u32};
use zexium_shared_abi::Roi;

mod custom;
mod run;

use custom::{
    CACHE_HANDLE, CUSTOM_STATE, CustomState, custom_exec_computeshader, custom_exec_pixelshader,
    custom_get_resource_data, custom_get_resource_size, custom_release_resource,
    custom_set_resource_data,
};
use source::declares_map;
pub(super) use source::{EFFECT_PRELUDE, wrap_compute_slang, wrap_effect_slang, wrap_object_slang};
mod source;
#[cfg(test)]
mod tests;

/// 描いた画像の使い道。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Usage {
    #[default]
    Exporting = 0,
    Playing = 1,
    Paused = 2,
}

/// 利用者が書いたシェーダー。`shader_source` の文字列か `shader_file` の内容。
fn user_shader(params: &HashMap<String, Value>) -> Option<String> {
    match (params.get("shader_source"), params.get("shader_file")) {
        (Some(Value::Text(code)), _) if !code.trim().is_empty() => Some(code.clone()),
        (_, Some(Value::FilePath(path))) if !path.is_empty() => std::fs::read_to_string(path).ok(),
        _ => None,
    }
}

/// エフェクトへ uniform の末尾で渡す実行文脈（prelude の `EffectFrame`）。
#[derive(Clone, Copy, Debug)]
pub(super) struct EffectContext {
    pub(super) span: ClipSpan,
    pub(super) fps: u32,
    pub(super) bounds: Roi,
    /// 透明でない画素があり得る範囲。
    pub(super) drawn: Roi,
    /// ランダム系の乱数列をオブジェクトごとに分ける種。
    pub(super) seed: u16,
    pub(super) usage: Usage,
}

impl EffectContext {
    fn values(&self) -> [f32; 8] {
        [
            real_signed(self.span.local_frame),
            real_signed(self.span.duration),
            real_u32(self.fps),
            f32::from(self.seed),
            self.bounds.x,
            self.bounds.y,
            self.bounds.w,
            self.bounds.h,
        ]
    }

    fn append_to(&self, uniform: &mut Vec<u8>) {
        uniform.resize(uniform.len().next_multiple_of(16), 0);
        uniform.extend_from_slice(bytemuck::cast_slice(&self.values()));
        let usage = [f32::from(self.usage as u8), 0.0, 0.0, 0.0];
        uniform.extend_from_slice(bytemuck::cast_slice(&usage));
    }
}

/// 描き先の画素の矩形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PixelRect {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl PixelRect {
    /// `roi` に掛かる画素。描き先の外は除く。
    pub(super) fn covering(roi: Roi, width: u32, height: u32) -> Self {
        let span = |start: f32, length: f32, limit: u32| {
            let at = |v: f32| u32::try_from(floor(v.clamp(0.0, real_u32(limit)))).unwrap_or(limit);
            let first = at(start.floor());
            (first, at((start + length).ceil()).saturating_sub(first))
        };
        let (x, width) = span(roi.x, roi.w, width);
        let (y, height) = span(roi.y, roi.h, height);
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// 画面全体の矩形。
pub(super) const fn screen(width: f32, height: f32) -> Roi {
    Roi {
        x: 0.0,
        y: 0.0,
        w: width,
        h: height,
    }
}

/// `mvp` が単位矩形を写す先の、画素座標の外接矩形。
/// 射影できない場合は画面全体とする。
pub(super) fn screen_bounds(mvp: &[f32; 16], width: f32, height: f32) -> Roi {
    let full = screen(width, height);
    let [x_axis, y_axis, _, origin]: [[f32; 4]; 4] = bytemuck::cast(*mvp);
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        let mut clip = origin;
        for ((out, a), b) in clip.iter_mut().zip(x_axis).zip(y_axis) {
            *out += f32::mul_add(b, y, a * x);
        }
        let [clip_x, clip_y, _, w] = clip;
        if w <= f32::EPSILON {
            return full;
        }
        let pixel = [
            f32::midpoint(clip_x / w, 1.0) * width,
            (1.0 - clip_y / w) * 0.5 * height,
        ];
        for ((low, high), at) in min.iter_mut().zip(&mut max).zip(pixel) {
            *low = low.min(at);
            *high = high.max(at);
        }
    }
    let ([left, top], [right, bottom]) = (min, max);
    Roi {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    }
}
