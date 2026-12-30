//! ベジェ・バウンス・弾性の形。

pub(super) fn bezier_ease(t: f32, h1: [f32; 2], h2: [f32; 2]) -> f32 {
    let sample_x = |u: f32| {
        let mu = 1.0 - u;
        3.0 * mu * mu * u * h1[0] + 3.0 * mu * u * u * h2[0] + u * u * u
    };
    let sample_y = |u: f32| {
        let mu = 1.0 - u;
        3.0 * mu * mu * u * h1[1] + 3.0 * mu * u * u * h2[1] + u * u * u
    };
    let mut u = t;
    for _ in 0..8 {
        let mu = 1.0 - u;
        let err = sample_x(u) - t;
        if err.abs() < 1e-5 {
            break;
        }
        let dx =
            3.0 * mu * mu * h1[0] + 6.0 * mu * u * (h2[0] - h1[0]) + 3.0 * u * u * (1.0 - h2[0]);
        if dx.abs() < 1e-6 {
            break;
        }
        u -= err / dx;
    }
    sample_y(u.clamp(0.0, 1.0))
}

pub(super) fn bounce_ease(t: f32, cor: f32, period: f32, reversed: bool) -> f32 {
    let cor = cor.clamp(0.001, 0.999);
    let period = period.max(0.001);
    let ln_cor = cor.ln();

    let func1 = |prog: f32| -> f32 { (((cor - 1.0) * prog + 1.0).max(1e-6).ln() / ln_cor).floor() };
    let func2 = |prog: f32| -> f32 {
        prog + 0.5 + 1.0 / (cor - 1.0)
            - (cor + 1.0) * cor.powf(func1(prog + 0.5)) / (2.0 * cor - 2.0)
    };

    let progress = if reversed { 1.0 - t } else { t };
    let f2 = func2(progress / period);
    let tmp = 4.0 * f2 * f2 - cor.powf(2.0 * func1(progress / period + 0.5));

    let limit_value = period * (1.0 / (1.0 - cor) - 0.5);
    let raw_ret = if limit_value > 1.0 {
        let n = ((1.0 + (cor - 1.0) * (1.0 / period + 0.5)).max(1e-6).ln() / ln_cor).floor();
        if progress < period * ((cor.powf(n) - 1.0) / (cor - 1.0) - 0.5) {
            tmp
        } else {
            0.0
        }
    } else if progress < limit_value {
        tmp
    } else {
        0.0
    };

    let ret = if reversed { -1.0 - raw_ret } else { raw_ret };
    1.0 + ret
}

pub fn bounce_handle(cor: f32, period: f32, reversed: bool) -> (f32, f32) {
    let mut x_rel = (period * (cor + 1.0) * 0.5).clamp(0.0, 1.0);
    let mut y_rel = (1.0 - cor * cor).clamp(0.0, 1.0);
    if reversed {
        x_rel = 1.0 - x_rel;
        y_rel = 1.0 - y_rel;
    }
    (x_rel, y_rel)
}

pub fn bounce_set_handle(x: f32, y: f32, reversed: bool) -> (f32, f32) {
    let mut x_rel = x.clamp(0.0, 1.0);
    let mut y_rel = y.clamp(0.0, 1.0);
    if reversed {
        x_rel = 1.0 - x_rel;
        y_rel = 1.0 - y_rel;
    }
    let cor = (1.0 - y_rel.clamp(0.001, 1.0)).sqrt();
    let period = 2.0 * x_rel.clamp(0.001, 1.0) / (cor + 1.0);
    (cor, period)
}

pub(super) fn elastic_ease(
    t: f32,
    amplitude: f32,
    frequency: f32,
    decay: f32,
    reversed: bool,
) -> f32 {
    let frequency = frequency.max(0.001);
    let progress = if reversed { 1.0 - t } else { t };
    let omega = std::f32::consts::TAU * frequency;
    let exp_k = (-decay).exp();

    let func_elastic = |prog: f32| -> f32 {
        let coef = if decay == 0.0 {
            1.0 - prog
        } else {
            (exp_k.powf(prog) - exp_k) / (1.0 - exp_k)
        };
        1.0 - coef * (omega * prog).cos()
    };
    let func_elastic_derivative = |prog: f32| -> f32 {
        let angle = omega * prog;
        let c = angle.cos();
        let s = angle.sin();
        if decay == 0.0 {
            c + omega * (1.0 - prog) * s
        } else {
            let exp_kt = exp_k.powf(prog);
            decay * exp_kt * c + omega * (exp_kt - exp_k) * s
        }
    };
    let func_elastic_derivative_2 = |prog: f32| -> f32 {
        let angle = omega * prog;
        let c = angle.cos();
        let s = angle.sin();
        if decay == 0.0 {
            omega * omega * (1.0 - prog) * c - 2.0 * omega * s
        } else {
            let exp_kt = exp_k.powf(prog);
            let omega_sq = omega * omega;
            ((omega_sq - decay * decay) * exp_kt - omega_sq * exp_k) * c
                - 2.0 * omega * decay * exp_kt * s
        }
    };

    let mut extremum_t = (0.5 - (decay / frequency).max(0.0).sqrt() * 0.05) / frequency;
    for _ in 0..3 {
        let d2 = func_elastic_derivative_2(extremum_t);
        if d2.abs() > 1e-9 {
            extremum_t -= func_elastic_derivative(extremum_t) / d2;
        }
    }
    let extremum_x = func_elastic(extremum_t);
    let tmp = func_elastic(progress);
    let raw_ret = if progress < extremum_t {
        (amplitude * (extremum_x - 1.0) + 1.0) / extremum_x.abs().max(1e-6) * tmp
    } else {
        amplitude * (tmp - 1.0) + 1.0
    };
    if reversed { 1.0 - raw_ret } else { raw_ret }
}

pub fn elastic_amp_handle_y(amplitude: f32) -> f32 {
    1.0 + amplitude
}

pub fn elastic_set_amp(y: f32) -> f32 {
    (y - 1.0).clamp(0.0, 1.0)
}

pub fn elastic_freq_decay_handle(frequency: f32, decay: f32, reversed: bool) -> (f32, f32) {
    let frequency = frequency.max(0.001);
    let x = if reversed {
        1.0 - 0.5 / frequency
    } else {
        0.5 / frequency
    };
    let anchor_y = if reversed { 0.0 } else { 1.0 };
    let y = anchor_y - (-(decay - 1.0) * 0.1).exp();
    (x, y)
}

pub fn elastic_set_freq_decay(x: f32, y: f32, reversed: bool) -> (f32, f32) {
    let value_freq = if reversed { 1.0 - x } else { x };
    let anchor_y = if reversed { 0.0 } else { 1.0 };
    let value_decay = y - anchor_y + 1.0;
    let frequency = (0.5 / value_freq.max(0.0001)).max(0.5);
    let decay = -10.0 * (1.0 - value_decay.clamp(0.0, 0.9999)).ln() + 1.0;
    (frequency, decay)
}
