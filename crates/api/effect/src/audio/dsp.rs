//! 音声エフェクトの信号処理部品。

use super::Block;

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
