//! 音声エフェクトの ABI と共通の信号処理。
//!
//! ホストはクリップとエフェクトの組ごとに状態を 1 つ作り、ステレオのブロックを順に渡す。
//! 再生位置が飛んだら状態を作り直すため、実装は連続した入力を前提にできる。

use std::ffi::c_void;
use zexium_shared_abi::num;

mod dsp;
#[cfg(test)]
mod tests;

pub use dsp::{
    Biquad, Coefficients, Delay, Dynamics, Follower, Shape, Spectral, Swept, fft, from_db, sine,
    smoothing, to_db,
};

/// ホストが 1 回の処理で渡すブロック。
#[repr(C)]
pub struct AudioBlock {
    pub left: *mut f32,
    pub right: *mut f32,
    pub len: u32,
    pub sample_rate: u32,
    /// クリップ先頭から数えた、ブロック先頭のサンプル位置。
    pub position: u64,
    /// クリップ全体のサンプル数。
    pub length: u64,
    pub params: *const f32,
    pub param_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AudioVTable {
    /// `sample_rate` 用の状態を作る。`destroy` で 1 回だけ解放する。
    pub create: unsafe extern "C" fn(sample_rate: u32) -> *mut c_void,
    pub process: unsafe extern "C" fn(state: *mut c_void, block: *const AudioBlock) -> u32,
    pub destroy: unsafe extern "C" fn(state: *mut c_void),
    /// 素材を読み進める速さの倍率。負は逆再生。
    pub rate: unsafe extern "C" fn(params: *const f32, count: u32) -> f32,
}

/// `process` へ渡すブロックの安全な形。
pub struct Block<'a> {
    pub left: &'a mut [f32],
    pub right: &'a mut [f32],
    pub rate: f32,
    pub position: u64,
    pub length: u64,
    params: &'a [f32],
}

impl Block<'_> {
    /// 宣言順 `index` 番目のパラメータ。
    #[must_use]
    pub fn param(&self, index: usize) -> f32 {
        self.params.get(index).copied().unwrap_or(0.0)
    }

    /// 左右の 1 サンプルずつを `f` で置き換える。`f` は (チャンネル, 値, ブロック内の番号) を受ける。
    pub fn map(&mut self, mut f: impl FnMut(usize, f32, usize) -> f32) {
        for (i, (l, r)) in self.left.iter_mut().zip(self.right.iter_mut()).enumerate() {
            *l = f(0, *l, i);
            *r = f(1, *r, i);
        }
    }

    /// `map` の結果を `wet` の割合で原音へ混ぜる。
    pub fn mix(&mut self, wet: f32, mut f: impl FnMut(usize, f32, usize) -> f32) {
        self.map(|channel, x, i| (f(channel, x, i) - x).mul_add(wet, x));
    }

    /// クリップ先頭からの秒数。
    #[must_use]
    pub fn seconds(&self, i: usize) -> f64 {
        num::wide(self.position + i as u64) / f64::from(self.rate)
    }
}

/// 音声エフェクトの本体。`Default` がブロック間で持ち越す状態の初期値。
pub trait AudioProcessor: Default {
    fn process(&mut self, block: &mut Block<'_>);

    /// 素材を読み進める速さの倍率。
    #[must_use]
    fn rate(_params: &[f32]) -> f32 {
        1.0
    }
}

/// # Safety
/// `params` は `count` 個の初期化済み `f32`。
#[doc(hidden)]
#[must_use]
pub unsafe extern "C" fn rate<T: AudioProcessor>(params: *const f32, count: u32) -> f32 {
    // Safety: 呼び出し規約による。
    T::rate(unsafe { std::slice::from_raw_parts(params, count as usize) })
}

/// ステレオの組から `channel` の側を選ぶ。偶数は左、奇数は右。
pub const fn side<T>(pair: &mut [T; 2], channel: usize) -> &mut T {
    let [left, right] = pair;
    if channel & 1 == 0 { left } else { right }
}

/// 長さを変えずに音程を変える。遅延線を 2 本の窓で読み直す。
#[derive(Default)]
pub struct PitchShift {
    lines: [Delay; 2],
    /// 読み出し位置の位相。0..1。
    phase: [f32; 2],
}

impl PitchShift {
    /// `ratio` 倍の音程にする。
    pub fn apply(&mut self, block: &mut Block<'_>, ratio: f32) {
        /// 重ねて読む区間の長さ（秒）。
        const WINDOW: f32 = 0.05;
        let window = WINDOW * block.rate;
        let step = (1.0 - ratio) / window;
        if step == 0.0 {
            return;
        }
        block.map(|channel, x, _| {
            let line = side(&mut self.lines, channel);
            line.write(x);
            let phase = side(&mut self.phase, channel);
            *phase = (*phase + step).rem_euclid(1.0);
            [0.0, 0.5]
                .iter()
                .map(|offset| {
                    let at = (*phase + offset).fract();
                    line.read(at.mul_add(window, 1.0)) * (std::f32::consts::PI * at).sin().powi(2)
                })
                .sum()
        });
    }
}

#[doc(hidden)]
#[must_use]
pub unsafe extern "C" fn create<T: AudioProcessor>(_sample_rate: u32) -> *mut c_void {
    Box::into_raw(Box::<T>::default()).cast()
}

/// # Safety
/// `state` は同じ `T` の `create` が返し、まだ `destroy` していないポインタ。`block` は呼び出しの間有効で、
/// `left` `right` は重ならない `len` 個の初期化済み `f32`、`params` は `param_count` 個の `f32` を指す。
#[doc(hidden)]
pub unsafe extern "C" fn process<T: AudioProcessor>(
    state: *mut c_void,
    block: *const AudioBlock,
) -> u32 {
    // Safety: 上の呼び出し規約により、状態もブロックもこの呼び出しの間だけ排他的に参照できる。
    unsafe {
        let (Some(state), Some(block)) = (state.cast::<T>().as_mut(), block.as_ref()) else {
            return 1;
        };
        let len = block.len as usize;
        state.process(&mut Block {
            left: std::slice::from_raw_parts_mut(block.left, len),
            right: std::slice::from_raw_parts_mut(block.right, len),
            rate: num::real_u32(block.sample_rate),
            position: block.position,
            length: block.length,
            params: std::slice::from_raw_parts(block.params, block.param_count as usize),
        });
    }
    0
}

/// # Safety
/// `state` は同じ `T` の `create` が返したポインタで、呼び出しは 1 回だけ。
#[doc(hidden)]
pub unsafe extern "C" fn destroy<T: AudioProcessor>(state: *mut c_void) {
    if !state.is_null() {
        // Safety: `create` の `Box::into_raw` と対になる唯一の解放。
        drop(unsafe { Box::from_raw(state.cast::<T>()) });
    }
}

/// 音声エフェクトのエントリを定義する。行の形は `fragment_effect!` と同じ。
#[macro_export]
macro_rules! audio_effect {
    (
        id: $id:literal,
        name: $name:literal,
        category: $category:literal,
        processor: $processor:ty,
        params: [$($row:tt),* $(,)?] $(,)?
    ) => {
        static PARAM_SCHEMA: &[$crate::EffectParamSchema] = $crate::param_rows!([] $($row)*);

        static META: $crate::EffectMeta = $crate::EffectMeta {
            id: $crate::StrRef::from_str($id),
            name: $crate::StrRef::from_str($name),
            category: $crate::StrRef::from_str($category),
            param_schema: $crate::FfiSlice::from_static(PARAM_SCHEMA),
            kind: $crate::EffectKind::Audio,
            author: $crate::StrRef::from_str("Zexium"),
            description: $crate::StrRef::empty(),
            uuid: $crate::StrRef::from_str($id),
            is_dummy: 0,
            use_composition_camera: 0,
        };

        unsafe extern "C" fn meta() -> *const $crate::EffectMeta {
            &raw const META
        }
        unsafe extern "C" fn slang() -> $crate::SlangSource {
            $crate::SlangSource {
                ptr: std::ptr::null(),
                len: 0,
            }
        }
        unsafe extern "C" fn uniform_size() -> u32 {
            0
        }
        unsafe extern "C" fn pack_uniform(_: *const f32, _: u32, _: *mut u8) {}

        static AUDIO: $crate::audio::AudioVTable = $crate::audio::AudioVTable {
            create: $crate::audio::create::<$processor>,
            process: $crate::audio::process::<$processor>,
            destroy: $crate::audio::destroy::<$processor>,
            rate: $crate::audio::rate::<$processor>,
        };

        static VTABLE: $crate::EffectVTable = $crate::EffectVTable {
            meta,
            slang,
            uniform_size,
            pack_uniform,
            requires_texture_param: None,
            vertex_slang: None,
            compute_slang: None,
            compute_dispatch: None,
            custom_render: None,
            calc_roi: None,
            is_need_render_frame: None,
            audio: Some(&AUDIO),
            placement: None,
            on_property_edited: None,
            on_property_restored: None,
            poll_writeback: None,
            setup_accelerator: None,
        };

        /// ホストが解決するエントリ。返す表は静的領域にあり、ライブラリの生存中有効。
        #[unsafe(no_mangle)]
        pub extern "C" fn zexium_effect_entry_abi2() -> *const $crate::EffectVTable {
            &raw const VTABLE
        }

        const _: $crate::EntryFn = zexium_effect_entry_abi2;
    };
}
