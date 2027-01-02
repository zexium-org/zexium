//! オーディオスペクトラム図形。タイムラインで鳴っている音声を解析し、画素にする。

use super::RenderEngine;
use super::text::RasterTarget;
use std::time::Duration;
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::get_active_audio_system;
use zexium_effect_api::audio::fft;
use zexium_foundation::components::{FIGURE_SPECTRUM, ParamAccess, ShapeParams};
use zexium_foundation::num::{floor, real};

/// 解析に使うサンプルレート。
const RATE: f32 = 48_000.0;
const FFT_SIZE: usize = 2048;
/// 1 辺の上限（画素）。
const MAX_SIDE: f32 = 4096.0;

/// `frame` の時点を末尾とする `len` 個の、タイムライン全体の左右のサンプル。
fn timeline_window(world: &EcsWorld, frame: i32, len: usize) -> Vec<[f32; 2]> {
    let mut mix = vec![[0.0f32; 2]; len];
    for entity in get_active_audio_system(world, frame) {
        let Some(source) = &entity.media_source else {
            continue;
        };
        let Ok(buffer) = zexium_media_runtime::cache::global().load_audio(&source.path) else {
            continue;
        };
        let channels = usize::from(buffer.channels.max(1));
        let source_frame = f64::from(u32::try_from(entity.source_frame).unwrap_or(0));
        let end = source_frame / entity.fps * f64::from(buffer.sample_rate);
        let step = f64::from(buffer.sample_rate) / f64::from(RATE);
        for (i, out) in mix.iter_mut().enumerate() {
            let back = f64::from(real(len.saturating_sub(i)));
            let Ok(at) = Duration::try_from_secs_f64(f64::mul_add(back, -step, end)) else {
                continue;
            };
            let at = usize::try_from(at.as_secs()).unwrap_or(usize::MAX);
            let base = at.saturating_mul(channels);
            for (channel, value) in out.iter_mut().enumerate() {
                let offset = channel.min(channels.saturating_sub(1));
                let sample = buffer.samples.get(base.saturating_add(offset));
                *value = f32::mul_add(sample.copied().unwrap_or(0.0), entity.audio.volume, *value);
            }
        }
    }
    mix
}

/// 図形の値を読む。
struct Style<'a>(&'a ShapeParams);

impl Style<'_> {
    fn get(&self, key: &str) -> f32 {
        self.0.get_param(key).unwrap_or(0.0)
    }

    fn choice(&self, key: &str) -> usize {
        self.count(key)
    }

    /// 四捨五入した非負の整数。
    fn count(&self, key: &str) -> usize {
        floor(self.get(key).round())
    }

    fn is(&self, key: &str) -> bool {
        self.get(key) > 0.5
    }
}

/// 解析に要るサンプル数。
fn window_len(shape: &ShapeParams) -> usize {
    let style = Style(shape);
    if style.choice("spec_data") == 1 {
        floor(style.get("spec_duration").clamp(0.001, 10.0) * RATE)
    } else {
        FFT_SIZE
    }
}

/// 帯域ごとの大きさ（0..1）か、波形の値（-1..1）。
fn values(shape: &ShapeParams, window: &[[f32; 2]]) -> Vec<f32> {
    let style = Style(shape);
    let volume = style.get("spec_volume") / 100.0;
    let channel = style.choice("spec_channel");
    let mono = window.iter().map(|[l, r]| match channel {
        1 => *l,
        2 => *r,
        _ => (l + r) / 2.0,
    });
    if style.choice("spec_data") == 1 {
        let samples: Vec<f32> = mono.collect();
        let resolution = (style.get("spec_waveform_resolution") / 100.0).clamp(0.0, 1.0);
        let points = floor(real(samples.len()) * resolution).clamp(2, 1024);
        let chunk = samples.len().checked_div(points).unwrap_or(1).max(1);
        let absolute = style.is("spec_absolute");
        return samples
            .chunks(chunk)
            .take(points)
            .map(|c| {
                let sum: f32 = c.iter().map(|&v| if absolute { v.abs() } else { v }).sum();
                (sum / real(c.len()) * volume).clamp(-1.0, 1.0)
            })
            .collect();
    }
    let mut re: Vec<f32> = mono
        .enumerate()
        .map(|(i, v)| {
            // Hann 窓。
            let phase = real(i) / real(FFT_SIZE) * std::f32::consts::TAU;
            v * 0.5f32.mul_add(-phase.cos(), 0.5)
        })
        .collect();
    re.resize(FFT_SIZE, 0.0);
    let mut im = vec![0.0; FFT_SIZE];
    fft(&mut re, &mut im, false);
    // 窓の利得を戻し、振幅 1 の正弦波を 1 とする。
    let magnitude: Vec<f32> = re
        .iter()
        .zip(&im)
        .take(const { FFT_SIZE / 2 })
        .map(|(re, im)| re.hypot(*im) * 4.0 / real(FFT_SIZE))
        .collect();
    bands(&style, &magnitude, volume)
}

/// 周波数の強さを帯域へまとめる。
fn bands(style: &Style<'_>, magnitude: &[f32], volume: f32) -> Vec<f32> {
    let count = style.count("spec_resolution").clamp(1, 1024);
    let bins = real(magnitude.len());
    let span = bins * (style.get("spec_range") / 100.0).clamp(0.01, 1.0);
    let start = (bins - span) * (style.get("spec_position") / 100.0).clamp(0.0, 1.0);
    let edge = |band: usize| floor(start + span * real(band) / real(count));
    let bands: Vec<f32> = (0..count)
        .map(|band| {
            let low = edge(band);
            let high = edge(band.saturating_add(1)).max(low.saturating_add(1));
            let peak = magnitude
                .iter()
                .take(high)
                .skip(low)
                .fold(0.0f32, |a, &b| a.max(b));
            // -60 dB..0 dB を 0..1 にする。
            (1.0 + (peak * volume).max(1e-6).log10() / 3.0).clamp(0.0, 1.0)
        })
        .collect();
    let radius = style.count("spec_smooth").clamp(1, 100) / 2;
    (0..count)
        .map(|i| {
            let end = i.saturating_add(radius).saturating_add(1).min(count);
            let around = bands.get(i.saturating_sub(radius)..end).unwrap_or_default();
            around.iter().sum::<f32>() / real(around.len()).max(1.0)
        })
        .collect()
}

/// 塗る形。座標は画像の中心が原点、y は下が正。
enum Mark {
    /// 中心線の 2 端と半幅を持つ矩形。
    Bar([f32; 2], [f32; 2], f32),
    /// 丸い端を持つ線。
    Stroke([f32; 2], [f32; 2], f32),
}

impl Mark {
    const fn parts(&self) -> ([f32; 2], [f32; 2], f32, bool) {
        match *self {
            Self::Bar(a, b, half) => (a, b, half, false),
            Self::Stroke(a, b, half) => (a, b, half, true),
        }
    }

    /// `alpha` の各画素を、この形が覆う割合まで上げる。
    fn paint(&self, alpha: &mut [f32], width: usize, height: usize) {
        let (a, b, half, round) = self.parts();
        let ([ax, ay], [bx, by]) = (a, b);
        let delta = [bx - ax, by - ay];
        let length = delta[0].hypot(delta[1]);
        if length <= 0.0 && !round {
            return;
        }
        let [ux, uy] = if length > 0.0 {
            delta.map(|v| v / length)
        } else {
            [1.0, 0.0]
        };
        let center = [real(width) / 2.0, real(height) / 2.0];
        let range = |from: f32, to: f32, middle: f32, size: usize| {
            let low = from.min(to) - half - 1.0 + middle;
            let high = from.max(to) + half + 1.0 + middle;
            floor(low)..floor(high).saturating_add(1).min(size)
        };
        let [cx, cy] = center;
        let columns = range(ax, bx, cx, width);
        let rows = range(ay, by, cy, height);
        for (y, line) in alpha
            .chunks_mut(width.max(1))
            .enumerate()
            .take(rows.end)
            .skip(rows.start)
        {
            for (x, pixel) in line
                .iter_mut()
                .enumerate()
                .take(columns.end)
                .skip(columns.start)
            {
                let p = [real(x) + 0.5 - cx - ax, real(y) + 0.5 - cy - ay];
                let t = p[1].mul_add(uy, p[0] * ux);
                let across = p[0].mul_add(-uy, p[1] * ux).abs();
                let distance = if round {
                    (t - t.clamp(0.0, length)).hypot(across) - half
                } else {
                    (across - half).max((-t).max(t - length))
                };
                *pixel = pixel.max((0.5 - distance).clamp(0.0, 1.0));
            }
        }
    }
}

/// 帯の並べ方。
struct Axis {
    circular: bool,
    /// 0: 上向き、1: 下向き、2: 両方。
    direction: usize,
    width: f32,
    height: f32,
    pitch: f32,
    count: f32,
}

impl Axis {
    /// `i` 番目の帯の、基線からの距離 `d` の点。
    fn point(&self, i: f32, d: f32) -> [f32; 2] {
        if self.circular {
            let radius = self.width / 2.0;
            let (sin, cos) = (std::f32::consts::TAU * i / self.count).sin_cos();
            [sin * (radius + d), -cos * (radius + d)]
        } else {
            [self.pitch.mul_add(i + 0.5, -self.width / 2.0), -d]
        }
    }

    const fn sides(&self) -> &'static [f32] {
        match self.direction {
            1 => &[-1.0],
            2 => &[1.0, -1.0],
            _ => &[1.0],
        }
    }
}

fn bar_marks(axis: &Axis, values: &[f32], thickness: f32, marks: &mut Vec<Mark>) {
    for (i, &value) in values.iter().enumerate() {
        let length = value * axis.height;
        let (low, high) = match axis.direction {
            1 => (-length, 0.0),
            2 => (-length, length),
            _ => (0.0, length),
        };
        marks.push(Mark::Bar(
            axis.point(real(i), low),
            axis.point(real(i), high),
            thickness.min(axis.pitch) / 2.0,
        ));
    }
}

fn block_marks(axis: &Axis, values: &[f32], style: &Style<'_>, marks: &mut Vec<Mark>) {
    let blocks = style.count("spec_blocks").clamp(1, 1000);
    let cell = axis.height / real(blocks);
    let size = cell * style.get("spec_block_height") / 100.0;
    let half = axis.pitch * style.get("spec_block_width") / 200.0;
    for (i, &value) in values.iter().enumerate() {
        let lit = floor((value.abs() * real(blocks)).round());
        let first = if style.is("spec_edge_only") {
            lit.saturating_sub(1)
        } else {
            0
        };
        for block in first..lit {
            let low = real(block).mul_add(cell, (cell - size) / 2.0);
            for side in axis.sides() {
                marks.push(Mark::Bar(
                    axis.point(real(i), side * low),
                    axis.point(real(i), side * (low + size)),
                    half,
                ));
            }
        }
    }
}

fn curve_marks(axis: &Axis, values: &[f32], style: &Style<'_>, marks: &mut Vec<Mark>) {
    const STEPS: usize = 8;
    let half = style.get("spec_thickness").max(0.0) / 2.0;
    let line_only = style.is("spec_line_only");
    let at = |i: usize| values.get(i).copied();
    for (i, &value) in values.iter().enumerate() {
        let wrapped = at(0).filter(|_| axis.circular);
        let Some(next) = at(i.saturating_add(1)).or(wrapped) else {
            continue;
        };
        let before = i.checked_sub(1).and_then(at).unwrap_or(value);
        let after = at(i.saturating_add(2)).unwrap_or(next);
        // Catmull-Rom で帯の先端を滑らかに結ぶ。
        let curve = |t: f32| {
            0.5 * ((3.0f32.mul_add(-next, 3.0f32.mul_add(value, -before)) + after) * t * t).mul_add(
                t,
                ((4.0f32.mul_add(next, 5.0f32.mul_add(-value, 2.0 * before)) - after) * t)
                    .mul_add(t, f32::mul_add(next - before, t, 2.0 * value)),
            )
        };
        for step in 0..STEPS {
            let [t0, t1] = [step, step.saturating_add(1)].map(|s| real(s) / real(STEPS));
            let ends = |side: f32| {
                [t0, t1].map(|t| axis.point(real(i) + t, side * curve(t) * axis.height))
            };
            for &side in axis.sides() {
                let [p0, p1] = ends(side);
                marks.push(Mark::Stroke(p0, p1, half));
                if !line_only {
                    let base = axis.point(real(i) + t0, 0.0);
                    let span = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
                    marks.push(Mark::Bar(base, p0, span / 2.0 + 0.5));
                }
            }
        }
    }
}

/// 値を並べた形と、それが収まる画像の寸法。
fn marks(shape: &ShapeParams, values: &[f32]) -> (Vec<Mark>, [f32; 2]) {
    let style = Style(shape);
    let width = style.get("spec_width").clamp(1.0, MAX_SIDE);
    let height = style.get("spec_height").clamp(0.0, MAX_SIDE);
    let thickness = style.get("spec_thickness").max(0.0);
    let circular = style.choice("spec_layout") == 1;
    let count = real(values.len().max(1));
    let around = if circular {
        width / 2.0 * std::f32::consts::TAU
    } else {
        width
    };
    let axis = Axis {
        circular,
        direction: style.choice("spec_direction"),
        width,
        height,
        pitch: around / count,
        count,
    };
    let mut marks = Vec::new();
    match style.choice("spec_type") {
        1 => block_marks(&axis, values, &style, &mut marks),
        2 => curve_marks(&axis, values, &style, &mut marks),
        _ => bar_marks(&axis, values, thickness, &mut marks),
    }
    let reach = height + thickness;
    let size = if circular {
        [2.0f32.mul_add(reach, width).min(MAX_SIDE); 2]
    } else {
        [width, (2.0 * reach).min(MAX_SIDE)]
    };
    (marks, size.map(|v| v.ceil().max(1.0)))
}

/// (幅, 高さ, 非乗算 RGBA)。
fn rasterize(shape: &ShapeParams, values: &[f32]) -> (u32, u32, Vec<[f32; 4]>) {
    let (marks, [width, height]) = marks(shape, values);
    let (width, height) = (floor(width), floor(height));
    let mut alpha = vec![0.0; width.saturating_mul(height)];
    for mark in &marks {
        mark.paint(&mut alpha, width, height);
    }
    let [r, g, b, a] = shape.fill_color;
    let pixels = alpha.into_iter().map(|c| [r, g, b, a * c]).collect();
    let side = |v| u32::try_from(v).unwrap_or(u32::MAX);
    (side(width), side(height), pixels)
}

impl<'d> RenderEngine<'d> {
    /// このフレームのスペクトラムを描き、画像の寸法を返す。
    pub(super) fn render_spectrum_target(
        &mut self,
        world: &EcsWorld,
        frame: i32,
        clip_instance: u64,
        shape: &ShapeParams,
    ) -> Option<(u32, u32)> {
        let window = timeline_window(world, frame, window_len(shape));
        let (width, height, pixels) = rasterize(shape, &values(shape, &window));
        let texture = self.upload_raster(&pixels, width, height)?;
        let target = RasterTarget {
            content: None,
            texture,
        };
        self.raster_targets.insert(clip_instance, target);
        Some((width, height))
    }
}

/// スペクトラム図形なら、その値。
pub(super) fn spectrum_shape(shape: Option<&ShapeParams>) -> Option<&ShapeParams> {
    shape.filter(|shape| shape.figure == FIGURE_SPECTRUM)
}

#[cfg(test)]
mod tests {
    use super::{FFT_SIZE, RATE, rasterize, real, values};
    use zexium_foundation::components::{ParamAccess, ShapeParams};

    #[test]
    fn a_tone_raises_its_own_band() {
        let mut shape = ShapeParams::default();
        shape.set_param("spec_smooth", 1.0);
        let hz = 6000.0;
        let window: Vec<[f32; 2]> = (0..FFT_SIZE)
            .map(|n| [(real(n) / RATE * hz * std::f32::consts::TAU).sin() * 0.5; 2])
            .collect();
        let bands = values(&shape, &window);
        // 32 帯で 24 kHz を分けるため、6 kHz は 8 番目。
        let band = |i| bands.get(i).copied().unwrap_or(0.0);
        assert!(band(8) > 0.8 && band(20) < 0.2, "{bands:?}");
        for kind in [0.0, 1.0, 2.0] {
            shape.set_param("spec_type", kind);
            let (width, height, pixels) = rasterize(&shape, &bands);
            assert_eq!(
                Ok(pixels.len()),
                usize::try_from(width.saturating_mul(height))
            );
            assert!(pixels.iter().any(|p| p[3] > 0.5), "{kind}");
        }
    }
}
