//! 音声エフェクトの ABI と共通の信号処理。
//!
//! ホストはクリップとエフェクトの組ごとに状態を 1 つ作り、ステレオのブロックを順に渡す。
//! 再生位置が飛んだら状態を作り直すため、実装は連続した入力を前提にできる。

use std::ffi::c_void;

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
        self.map(|channel, x, i| x + (f(channel, x, i) - x) * wet);
    }

    /// クリップ先頭からの秒数。
    #[must_use]
    pub fn seconds(&self, i: usize) -> f64 {
        (self.position + i as u64) as f64 / f64::from(self.rate)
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
pub unsafe extern "C" fn rate<T: AudioProcessor>(params: *const f32, count: u32) -> f32 {
    // Safety: 呼び出し規約による。
    T::rate(unsafe { std::slice::from_raw_parts(params, count as usize) })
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
            let line = &mut self.lines[channel];
            line.write(x);
            let phase = &mut self.phase[channel];
            *phase = (*phase + step).rem_euclid(1.0);
            [0.0, 0.5]
                .iter()
                .map(|offset| {
                    let at = (*phase + offset).fract();
                    line.read(1.0 + at * window) * (std::f32::consts::PI * at).sin().powi(2)
                })
                .sum()
        });
    }
}

#[doc(hidden)]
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
            rate: block.sample_rate as f32,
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

#[must_use]
pub fn from_db(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[must_use]
pub fn to_db(amplitude: f32) -> f32 {
    20.0 * amplitude.abs().max(1e-6).log10()
}

/// 時定数 `seconds` の 1 次追従の係数。
#[must_use]
pub fn smoothing(seconds: f32, rate: f32) -> f32 {
    (-1.0 / (seconds.max(1e-4) * rate)).exp()
}

/// 周波数 `hz` の正弦波。`t` は秒。-1..1。
#[must_use]
pub fn sine(t: f64, hz: f32) -> f32 {
    (t * f64::from(hz) * std::f64::consts::TAU).sin() as f32
}

/// 遅延線。長さは必要に応じて伸びる。
#[derive(Default)]
pub struct Delay {
    samples: Vec<f32>,
    head: usize,
}

impl Delay {
    /// 遅延の上限（サンプル）。192 kHz で約 2 分。
    const LIMIT: usize = 1 << 24;

    /// `delay` サンプル前の値。端数は線形補間する。
    pub fn read(&mut self, delay: f32) -> f32 {
        let delay = delay.clamp(1.0, (Self::LIMIT - 2) as f32);
        self.reserve(delay as usize + 2);
        let len = self.samples.len();
        let at = |back: usize| self.samples[(self.head + len - back) % len];
        let whole = delay as usize;
        at(whole) + (at(whole + 1) - at(whole)) * delay.fract()
    }

    pub fn write(&mut self, value: f32) {
        self.reserve(2);
        self.samples[self.head] = value;
        self.head = (self.head + 1) % self.samples.len();
    }

    fn reserve(&mut self, len: usize) {
        if len <= self.samples.len() {
            return;
        }
        // 古い順に並べ直してから、過去側を無音で延ばす。
        self.samples.rotate_left(self.head);
        let grow = len.next_power_of_two() - self.samples.len();
        self.samples.splice(0..0, std::iter::repeat_n(0.0, grow));
        self.head = 0;
    }
}

/// 2 次の IIR フィルタ（RBJ Audio EQ Cookbook の係数）。
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    z1: f32,
    z2: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Coefficients {
    b: [f32; 3],
    a: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    LowPass,
    HighPass,
    BandPass,
    Notch,
    Peak(f32),
    LowShelf(f32),
    HighShelf(f32),
}

impl Coefficients {
    /// `gain` を持つ形の値は振幅の倍率。
    #[must_use]
    pub fn new(shape: Shape, hz: f32, q: f32, rate: f32) -> Self {
        let w = std::f32::consts::TAU * (hz / rate).clamp(1e-5, 0.499);
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * q.max(1e-3));
        let flat = [1.0 + alpha, -2.0 * cos, 1.0 - alpha];
        let (b, a) = match shape {
            Shape::LowPass => ([(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0], flat),
            Shape::HighPass => ([(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0], flat),
            Shape::BandPass => ([alpha, 0.0, -alpha], flat),
            Shape::Notch => ([1.0, -2.0 * cos, 1.0], flat),
            Shape::Peak(gain) => {
                let k = gain.max(1e-3).sqrt();
                (
                    [1.0 + alpha * k, -2.0 * cos, 1.0 - alpha * k],
                    [1.0 + alpha / k, -2.0 * cos, 1.0 - alpha / k],
                )
            }
            Shape::LowShelf(gain) | Shape::HighShelf(gain) => {
                let k = gain.max(1e-3).sqrt();
                let side = if matches!(shape, Shape::LowShelf(_)) {
                    1.0
                } else {
                    -1.0
                };
                let edge = 2.0 * k.sqrt() * alpha;
                let (p, m) = (k + 1.0, side * (k - 1.0));
                (
                    [
                        k * (p - m * cos + edge),
                        side * 2.0 * k * (side * (k - 1.0) - p * cos),
                        k * (p - m * cos - edge),
                    ],
                    [
                        p + m * cos + edge,
                        side * -2.0 * (side * (k - 1.0) + p * cos),
                        p + m * cos - edge,
                    ],
                )
            }
        };
        Self {
            b: b.map(|v| v / a[0]),
            a: [a[1] / a[0], a[2] / a[0]],
        }
    }
}

impl Biquad {
    pub fn run(&mut self, c: &Coefficients, x: f32) -> f32 {
        let y = c.b[0] * x + self.z1;
        self.z1 = c.b[1] * x - c.a[0] * y + self.z2;
        self.z2 = c.b[2] * x - c.a[1] * y;
        y
    }
}

/// 音量の変化のさせ方。
#[derive(Clone, Copy, Debug)]
pub enum Dynamics {
    Compressor,
    Limiter,
    Expander,
    Gate,
}

/// 包絡線の追従と、左右それぞれの状態。
#[derive(Default)]
pub struct Follower([f32; 2]);

impl Follower {
    /// `x` の絶対値へ、上昇は `attack`、下降は `release` の係数で追従する。
    pub fn run(&mut self, channel: usize, x: f32, attack: f32, release: f32) -> f32 {
        let level = &mut self.0[channel & 1];
        let k = if x.abs() > *level { attack } else { release };
        *level = k * *level + (1.0 - k) * x.abs();
        *level
    }
}

impl Dynamics {
    /// `[比, しきい値 dB, 増幅 dB, 立ち上がり秒, 戻り秒]` の順の値で処理する。
    pub fn process(self, follower: &mut Follower, block: &mut Block<'_>) {
        let [ratio, threshold, makeup, attack, release] = std::array::from_fn(|i| block.param(i));
        let attack = smoothing(attack, block.rate);
        let release = smoothing(release, block.rate);
        block.map(|channel, x, _| {
            let level = to_db(follower.run(channel, x, attack, release));
            let over = level - threshold;
            let change = match self {
                Self::Compressor => -over.max(0.0) * (1.0 - 1.0 / ratio.max(1e-3)),
                Self::Limiter => -over.max(0.0),
                Self::Expander => over.min(0.0) * (ratio - 1.0).max(0.0),
                Self::Gate => {
                    if over < 0.0 {
                        -120.0
                    } else {
                        0.0
                    }
                }
            };
            x * from_db(change + makeup)
        });
    }
}

/// 掃引できる状態変数フィルタ。
#[derive(Clone, Copy, Default)]
pub struct Swept {
    low: f32,
    band: f32,
}

impl Swept {
    /// (帯域通過, 帯域阻止) の出力。
    pub fn run(&mut self, x: f32, hz: f32, q: f32, rate: f32) -> (f32, f32) {
        let f = 2.0 * (std::f32::consts::PI * (hz / rate).clamp(1e-5, 1.0 / 6.0)).sin();
        let damping = (1.0 / q.max(1e-3)).min(2.0 - f);
        self.low += f * self.band;
        let high = x - self.low - damping * self.band;
        self.band += f * high;
        (self.band * damping, high + self.low)
    }
}

/// `HOP` ずつ進める短時間フーリエ変換。出力は約 `SIZE` サンプル遅れる。
pub struct Spectral<const SIZE: usize, const HOP: usize> {
    input: Vec<f32>,
    output: Vec<f32>,
    ready: std::collections::VecDeque<f32>,
}

impl<const SIZE: usize, const HOP: usize> Default for Spectral<SIZE, HOP> {
    fn default() -> Self {
        Self {
            input: Vec::with_capacity(SIZE),
            output: vec![0.0; SIZE],
            ready: std::iter::repeat_n(0.0, HOP).collect(),
        }
    }
}

impl<const SIZE: usize, const HOP: usize> Spectral<SIZE, HOP> {
    /// 1 サンプル入れて 1 サンプル取り出す。`edit` はスペクトル（実部, 虚部）を書き換える。
    pub fn run(&mut self, x: f32, edit: impl FnOnce(&mut [f32], &mut [f32])) -> f32 {
        self.input.push(x);
        if self.input.len() == SIZE {
            let window = |i: usize| (std::f32::consts::PI * (i as f32 + 0.5) / SIZE as f32).sin();
            let mut re: Vec<f32> = self
                .input
                .iter()
                .enumerate()
                .map(|(i, v)| v * window(i))
                .collect();
            let mut im = vec![0.0; SIZE];
            fft(&mut re, &mut im, false);
            edit(&mut re, &mut im);
            fft(&mut re, &mut im, true);
            for (i, (out, v)) in self.output.iter_mut().zip(&re).enumerate() {
                // 窓の 2 乗の重なりの和は SIZE / (2 HOP)。
                *out += v * window(i) * (2.0 * HOP as f32 / SIZE as f32);
            }
            self.ready.extend(self.output.drain(..HOP));
            self.output.resize(SIZE, 0.0);
            self.input.drain(..HOP);
        }
        self.ready.pop_front().unwrap_or(0.0)
    }
}

/// 長さが 2 の冪の複素 FFT。`inverse` は 1/N も掛ける。
pub fn fft(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut size = 2;
    while size <= n {
        let step = sign * std::f32::consts::TAU / size as f32;
        for start in (0..n).step_by(size) {
            for k in 0..size / 2 {
                let (sin, cos) = (step * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + size / 2);
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        size *= 2;
    }
    if inverse {
        re.iter_mut()
            .chain(im.iter_mut())
            .for_each(|v| *v /= n as f32);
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

#[cfg(test)]
mod tests {
    use super::{Biquad, Coefficients, Delay, Shape, Spectral};

    #[test]
    fn delay_returns_past_samples_while_growing() {
        let mut delay = Delay::default();
        for n in 0..100 {
            delay.write(n as f32);
        }
        assert_eq!(delay.read(1.0), 99.0);
        let mut long = Delay::default();
        long.read(8.0);
        for n in 0..20 {
            long.write(n as f32);
        }
        assert_eq!(long.read(3.0), 17.0);
        long.read(100.0);
        assert_eq!(long.read(3.0), 17.0);
        long.write(20.0);
        assert_eq!(long.read(2.0), 19.0);
    }

    #[test]
    fn low_pass_keeps_dc_and_drops_nyquist() {
        let c = Coefficients::new(Shape::LowPass, 1000.0, 0.707, 48000.0);
        let (mut dc, mut high) = (Biquad::default(), Biquad::default());
        let mut out = (0.0, 0.0);
        for n in 0..4800 {
            out = (
                dc.run(&c, 1.0),
                high.run(&c, if n % 2 == 0 { 1.0 } else { -1.0 }),
            );
        }
        assert!((out.0 - 1.0).abs() < 1e-3 && out.1.abs() < 1e-3);
    }

    #[test]
    fn untouched_spectrum_reproduces_the_input_after_the_latency() {
        let mut stft = Spectral::<64, 32>::default();
        let input: Vec<f32> = (0..512).map(|n| (n as f32 * 0.3).sin()).collect();
        let output: Vec<f32> = input.iter().map(|&x| stft.run(x, |_, _| {})).collect();
        for n in 128..512 {
            assert!((output[n] - input[n - 63]).abs() < 1e-3, "{n}");
        }
    }
}
