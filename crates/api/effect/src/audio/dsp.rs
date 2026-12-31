//! 音声エフェクトの信号処理部品。

use super::Block;
use zexium_shared_abi::num;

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
    num::narrow((t * f64::from(hz) * std::f64::consts::TAU).sin())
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
        let delay = delay.clamp(1.0, num::real(Self::LIMIT - 2));
        self.reserve(num::floor(delay) + 2);
        let len = self.samples.len();
        let at = |back: usize| {
            let index = (self.head + len - back) % len;
            self.samples.get(index).copied().unwrap_or(0.0)
        };
        let whole = num::floor(delay);
        f32::mul_add(at(whole + 1) - at(whole), delay.fract(), at(whole))
    }

    pub fn write(&mut self, value: f32) {
        self.reserve(2);
        if let Some(slot) = self.samples.get_mut(self.head) {
            *slot = value;
        }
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
        let omega = std::f32::consts::TAU * (hz / rate).clamp(1e-5, 0.499);
        let (sin, cos) = omega.sin_cos();
        let alpha = sin / (2.0 * q.max(1e-3));
        let flat = [1.0 + alpha, -2.0 * cos, 1.0 - alpha];
        let (zeros, poles) = match shape {
            Shape::LowPass => ([(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0], flat),
            Shape::HighPass => (
                [
                    f32::midpoint(1.0, cos),
                    -(1.0 + cos),
                    f32::midpoint(1.0, cos),
                ],
                flat,
            ),
            Shape::BandPass => ([alpha, 0.0, -alpha], flat),
            Shape::Notch => ([1.0, -2.0 * cos, 1.0], flat),
            Shape::Peak(gain) => {
                let root = gain.max(1e-3).sqrt();
                (
                    [
                        alpha.mul_add(root, 1.0),
                        -2.0 * cos,
                        alpha.mul_add(-root, 1.0),
                    ],
                    [1.0 + alpha / root, -2.0 * cos, 1.0 - alpha / root],
                )
            }
            Shape::LowShelf(gain) | Shape::HighShelf(gain) => {
                let root = gain.max(1e-3).sqrt();
                let side = if matches!(shape, Shape::LowShelf(_)) {
                    1.0
                } else {
                    -1.0
                };
                let edge = 2.0 * root.sqrt() * alpha;
                let (p, m) = (root + 1.0, side * (root - 1.0));
                (
                    [
                        root * (f32::mul_add(m, -cos, p) + edge),
                        side * 2.0 * root * f32::mul_add(p, -cos, side * (root - 1.0)),
                        root * (f32::mul_add(m, -cos, p) - edge),
                    ],
                    [
                        f32::mul_add(m, cos, p) + edge,
                        side * -2.0 * f32::mul_add(p, cos, side * (root - 1.0)),
                        f32::mul_add(m, cos, p) - edge,
                    ],
                )
            }
        };
        Self {
            b: zeros.map(|v| v / poles[0]),
            a: [poles[1] / poles[0], poles[2] / poles[0]],
        }
    }
}

impl Biquad {
    pub fn run(&mut self, c: &Coefficients, x: f32) -> f32 {
        let y = c.b[0].mul_add(x, self.z1);
        self.z1 = c.a[0].mul_add(-y, c.b[1] * x) + self.z2;
        self.z2 = c.a[1].mul_add(-y, c.b[2] * x);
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
        let level = super::side(&mut self.0, channel);
        let k = if x.abs() > *level { attack } else { release };
        *level = f32::mul_add(1.0 - k, x.abs(), k * *level);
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
        self.low = f.mul_add(self.band, self.low);
        let high = damping.mul_add(-self.band, x - self.low);
        self.band = f.mul_add(high, self.band);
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
            let window =
                |i: usize| (std::f32::consts::PI * (num::real(i) + 0.5) / num::real(SIZE)).sin();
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
                *out = f32::mul_add(v * window(i), 2.0 * num::real(HOP) / num::real(SIZE), *out);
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
        let step = sign * std::f32::consts::TAU / num::real(size);
        for (re, im) in re.chunks_mut(size).zip(im.chunks_mut(size)) {
            let (re_low, re_high) = re.split_at_mut(size / 2);
            let (im_low, im_high) = im.split_at_mut(size / 2);
            let low = re_low.iter_mut().zip(im_low);
            let high = re_high.iter_mut().zip(im_high);
            for (k, ((re_a, im_a), (re_b, im_b))) in low.zip(high).enumerate() {
                let (turn_y, turn_x) = (step * num::real(k)).sin_cos();
                let x = im_b.mul_add(-turn_y, *re_b * turn_x);
                let y = im_b.mul_add(turn_x, *re_b * turn_y);
                (*re_b, *im_b) = (*re_a - x, *im_a - y);
                (*re_a, *im_a) = (*re_a + x, *im_a + y);
            }
        }
        size *= 2;
    }
    if inverse {
        re.iter_mut()
            .chain(im.iter_mut())
            .for_each(|v| *v /= num::real(n));
    }
}
