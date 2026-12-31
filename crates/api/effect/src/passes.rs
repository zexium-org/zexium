//! 多段パスのエフェクト（`custom_render`）の共通部品。
//!
//! uniform は「パラメータ（`float4 p[N]`）、`float4 step_info`」の順に渡し、
//! ホストが末尾へ `EffectFrame` を加える。

use crate::{EffectRenderContext, ResourceKind, ResourceRef, StrRef, uniform_size_std};

/// Dual Kawase の縮小段数の上限。
const MAX_LEVEL: usize = 8;

/// 縮小段のバッファ名。`/` の後の値は、縦横を 2 の何乗分の1にするかを表す。
const LEVELS: [&str; MAX_LEVEL] = [
    "level/1", "level/2", "level/3", "level/4", "level/5", "level/6", "level/7", "level/8",
];

/// 等倍の一時バッファ。
#[must_use]
pub const fn buffer(name: &'static str) -> ResourceRef {
    ResourceRef::named(StrRef::from_str(name))
}

/// 処理前のオブジェクト。
#[must_use]
pub const fn object() -> ResourceRef {
    ResourceRef::object()
}

/// このエフェクトの出力先。
#[must_use]
pub const fn output() -> ResourceRef {
    ResourceRef {
        kind: ResourceKind::Framebuffer,
        name: StrRef::empty(),
    }
}

/// `sigma` 画素の Gaussian 相当となる Dual Kawase の段数と標本間隔。
///
/// 段数 L の往復で加わる分散は、(11/12)·(4^L − 1)/3·(1 + 2·offset²)。
#[must_use]
pub fn kawase_plan(sigma: f32) -> (usize, f32) {
    let variance = sigma * sigma * 12.0 / 11.0;
    let mut level = 1;
    let mut scale = 1.0;
    while level < MAX_LEVEL && variance > scale * 5.5 {
        level += 1;
        scale = f32::mul_add(scale, 4.0, 1.0);
    }
    let offset = ((variance / scale - 1.0).max(0.0) / 2.0).sqrt();
    (level, offset)
}

/// 1回の `custom_render` 呼び出し。
pub struct Passes<'a> {
    context: &'a EffectRenderContext,
    shader: &'a [u8],
    values: &'a [f32],
}

/// パスの失敗。ホストが返した状態値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassError(pub u32);

/// `step_info.x`: 以下の値は共通部品が使う。エフェクト固有のパスは 0 以上を使う。
const STEP_DOWN: f32 = -1.0;
const STEP_UP: f32 = -2.0;

impl<'a> Passes<'a> {
    /// # Safety
    ///
    /// `context` はホストが `custom_render` へ渡した、`'a` の間有効なポインタであること。
    /// `params_ptr` は `'a` の間有効な `count` 個の初期化済み `f32` を指すこと。
    #[must_use]
    pub unsafe fn new(
        context: *const EffectRenderContext,
        shader: &'a [u8],
        params_ptr: *const f32,
        count: u32,
    ) -> Option<Self> {
        // Safety: 呼び出し元の保証により、`'a` の間参照できる。
        let context = unsafe { context.as_ref() }?;
        let values = if count == 0 {
            &[]
        } else {
            // Safety: 同上。`count` 個の値が初期化されている。
            unsafe { std::slice::from_raw_parts(params_ptr, count as usize) }
        };
        Some(Self {
            context,
            shader,
            values,
        })
    }

    /// 宣言順 `index` 番目のパラメータ。
    #[must_use]
    pub fn param(&self, index: usize) -> f32 {
        self.values.get(index).copied().unwrap_or(0.0)
    }

    /// `EffectFrame` の8値（時刻4、外接矩形4）。
    #[must_use]
    pub const fn frame(&self) -> [f32; 8] {
        self.context.frame
    }

    /// パスを1回実行する。`input` が `input_tex`、`map` が `map_tex` になる。
    ///
    /// # Errors
    ///
    /// ホストがパスを実行できなかった場合。
    pub fn draw(
        &self,
        step: [f32; 4],
        input: ResourceRef,
        map: ResourceRef,
        target: ResourceRef,
    ) -> Result<(), PassError> {
        let size =
            uniform_size_std(u32::try_from(self.values.len()).unwrap_or(u32::MAX)).max(16) as usize;
        let mut constant = Vec::with_capacity(size + 16);
        constant.extend(self.values.iter().flat_map(|v| v.to_le_bytes()));
        constant.resize(size, 0);
        constant.extend(step.iter().flat_map(|v| v.to_le_bytes()));
        let resources = [input, map];
        // Safety: 各ポインタと長さは、この呼び出しの間有効な値を指す。
        let status = unsafe {
            (self.context.exec_pixelshader)(
                self.shader.as_ptr(),
                self.shader.len(),
                target,
                resources.as_ptr(),
                u32::try_from(resources.len()).unwrap_or(u32::MAX),
                constant.as_ptr(),
                constant.len(),
            )
        };
        match status {
            0 => Ok(()),
            code => Err(PassError(code)),
        }
    }

    /// Dual Kawase で `source` を `sigma` 画素ぼかして `target` へ書く。
    /// `hard` は外接矩形の端の色を外側へ延ばす。
    ///
    /// # Errors
    ///
    /// いずれかのパスが失敗した場合。
    pub fn blur(
        &self,
        source: ResourceRef,
        target: ResourceRef,
        sigma: f32,
        hard: bool,
    ) -> Result<(), PassError> {
        let hard = f32::from(u8::from(hard));
        // 1段の最小の分散より小さい sigma は、元画像との混合で表す。
        let strength = sigma.clamp(0.0, 1.0);
        let (levels, offset) = if sigma > 0.0 {
            kawase_plan(sigma)
        } else {
            (1, 0.0)
        };
        let level = |index: usize| {
            let name = LEVELS.get(index.saturating_sub(1)).copied();
            buffer(name.unwrap_or("level/1"))
        };
        let mut input = source;
        for index in 1..=levels {
            self.draw([STEP_DOWN, offset, hard, 1.0], input, source, level(index))?;
            input = level(index);
        }
        for index in (1..levels).rev() {
            self.draw([STEP_UP, offset, hard, 1.0], input, source, level(index))?;
            input = level(index);
        }
        self.draw([STEP_UP, offset, hard, strength], input, source, target)
    }
}

/// 登場退場の進行率（prelude の `in_out_rate` と同じ）。
#[must_use]
pub fn in_out_rate(frame: [f32; 8], is_in: bool, is_out: bool, seconds: f32) -> f32 {
    if seconds <= 0.0 {
        return 1.0;
    }
    let fps = frame[2].max(1.0);
    let position = frame[0] / fps;
    let total = frame[1] / fps;
    let rate = |active: bool, elapsed: f32| {
        if active {
            (elapsed / seconds).clamp(0.0, 1.0)
        } else {
            1.0
        }
    };
    rate(is_in, position).min(rate(is_out, total - position))
}

/// 補間（prelude の `ease` と同じ）。
#[must_use]
pub fn ease(kind: u32, mode: u32, t: f32) -> f32 {
    match mode {
        1 => 1.0 - ease_base(kind, 1.0 - t),
        2 if kind == 11 => f32::from(u8::from(t >= 0.5)),
        2 if t < 0.5 => ease_base(kind, t * 2.0) / 2.0,
        2 => 1.0 - ease_base(kind, 2.0f32.mul_add(-t, 2.0)) / 2.0,
        3 if t < 0.5 => 0.5 - ease_base(kind, t.mul_add(-2.0, 1.0)) / 2.0,
        3 => 0.5 + ease_base(kind, t.mul_add(2.0, -1.0)) / 2.0,
        _ => ease_base(kind, t),
    }
}

fn ease_base(kind: u32, t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    match kind {
        1 => 1.0 - (std::f32::consts::FRAC_PI_2 * t).cos(),
        2..=5 => t.powi(kind.cast_signed()),
        6 => (-(1.0 - t) * 10.0).exp2(),
        7 => 1.0 - t.mul_add(-t, 1.0).max(0.0).sqrt(),
        8 => t * t * 2.70158f32.mul_add(t, -1.70158),
        9 => {
            t * t
                * 56.0f32
                    .mul_add(t, -105.0)
                    .mul_add(t, 60.0)
                    .mul_add(t, -10.0)
        }
        10 => {
            let step = (0..4u8)
                .rev()
                .find(|step| t >= (f32::from(1u8 << step) - 1.0) / 11.0)
                .unwrap_or(0);
            let num = f32::from(1u8 << step);
            let distance = f32::mul_add(num, 3.0, -2.0) / 22.0 - t;
            (7.5625 * distance).mul_add(-distance, 1.0 / 4f32.powi(3 - i32::from(step)))
        }
        11 => 0.0,
        _ => t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kawase_plan_matches_the_requested_variance() {
        for sigma in [1.0f32, 3.0, 10.0, 50.0, 250.0] {
            let (level, offset) = kawase_plan(sigma);
            let scale = (4f32.powi(i32::try_from(level).unwrap_or(i32::MAX)) - 1.0) / 3.0;
            let variance = 11.0 / 12.0 * scale * f32::mul_add(2.0 * offset, offset, 1.0);
            assert!((variance.sqrt() - sigma).abs() < sigma * 0.05, "{sigma}");
        }
    }

    #[test]
    fn easing_keeps_both_ends() {
        for (kind, mode) in (0..12).flat_map(|kind| (0..4).map(move |mode| (kind, mode))) {
            assert!(ease(kind, mode, 0.0).abs() < 1e-6, "{kind} {mode}");
            assert!((ease(kind, mode, 1.0) - 1.0).abs() < 1e-6, "{kind} {mode}");
        }
    }
}
