//! ABI v2 プラグインエフェクト実行（Slang公開）。
//!
//! プラグイン／Luaエフェクトが公開するSlangフラグメント
//! （prelude＋`fs_main(VertexOutput)`、`u` uniform、`input_tex`、
//! 任意で `map_tex`）をngpu bindless形式へ変換してコンパイルし、
//! フルスクリーンパスで実行する。compute_slang／Lua computeは
//! `cs_main(DirectSpatial<float4> target, Interpolated<float4> input_tex,
//! Filter input_sampler, BufRO<Uniforms> uniforms, uint index, ThreadId id)`
//! （Lua computeはuniforms/index無し）規約で実行する。
//! custom_renderは `EffectRenderContext` 経由で同じ実行系へ接続する。

use super::*;
use std::collections::HashMap;
use zexium_ecs::systems::ClipSpan;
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
    /// ランダム系の乱数列をオブジェクトごとに分ける種。
    pub(super) seed: u16,
    pub(super) usage: Usage,
}

impl EffectContext {
    fn values(&self) -> [f32; 8] {
        [
            self.span.local_frame as f32,
            self.span.duration as f32,
            self.fps as f32,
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

/// `mvp` が単位矩形を写す先の、画素座標の外接矩形。
/// 射影できない場合は画面全体とする。
pub(super) fn screen_bounds(mvp: &[f32; 16], width: f32, height: f32) -> Roi {
    let full = Roi {
        x: 0.0,
        y: 0.0,
        w: width,
        h: height,
    };
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        let clip = |row: usize| mvp[row] * x + mvp[4 + row] * y + mvp[12 + row];
        let w = clip(3);
        if w <= f32::EPSILON {
            return full;
        }
        let pixel = [
            (clip(0) / w + 1.0) * 0.5 * width,
            (1.0 - clip(1) / w) * 0.5 * height,
        ];
        for axis in 0..2 {
            min[axis] = min[axis].min(pixel[axis]);
            max[axis] = max[axis].max(pixel[axis]);
        }
    }
    Roi {
        x: min[0],
        y: min[1],
        w: max[0] - min[0],
        h: max[1] - min[1],
    }
}
