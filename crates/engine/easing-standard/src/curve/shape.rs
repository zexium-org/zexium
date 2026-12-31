//! ベジェ・バウンス・弾性の形。

pub(super) fn bezier_ease(t: f32, h1: [f32; 2], h2: [f32; 2]) -> f32 {
    let sample_x = |u: f32| {
        let mu = 1.0 - u;
        (u * u).mul_add(
            u,
            (3.0 * mu * u * u).mul_add(h2[0], 3.0 * mu * mu * u * h1[0]),
        )
    };
    let sample_y = |u: f32| {
        let mu = 1.0 - u;
        (u * u).mul_add(
            u,
            (3.0 * mu * u * u).mul_add(h2[1], 3.0 * mu * mu * u * h1[1]),
        )
    };
    let mut u = t;
    for _ in 0..8 {
        let mu = 1.0 - u;
        let err = sample_x(u) - t;
        if err.abs() < 1e-5 {
            break;
        }
        let dx = (3.0 * u * u).mul_add(
            1.0 - h2[0],
            (6.0 * mu * u).mul_add(h2[0] - h1[0], 3.0 * mu * mu * h1[0]),
        );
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

    let func1 =
        |prog: f32| -> f32 { ((cor - 1.0).mul_add(prog, 1.0).max(1e-6).ln() / ln_cor).floor() };
    let func2 = |prog: f32| -> f32 {
        prog + 0.5 + 1.0 / (cor - 1.0)
            - (cor + 1.0) * cor.powf(func1(prog + 0.5)) / 2.0f32.mul_add(cor, -2.0)
    };

    let progress = if reversed { 1.0 - t } else { t };
    let f2 = func2(progress / period);
    let tmp = f32::mul_add(
        4.0 * f2,
        f2,
        -cor.powf(2.0 * func1(progress / period + 0.5)),
    );

    let limit_value = period * (1.0 / (1.0 - cor) - 0.5);
    let raw_ret = if limit_value > 1.0 {
        let n = ((cor - 1.0).mul_add(1.0 / period + 0.5, 1.0).max(1e-6).ln() / ln_cor).floor();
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
        f32::mul_add(coef, -(omega * prog).cos(), 1.0)
    };
    let func_elastic_derivative = |prog: f32| -> f32 {
        let angle = omega * prog;
        let c = angle.cos();
        let s = angle.sin();
        if decay == 0.0 {
            (omega * (1.0 - prog)).mul_add(s, c)
        } else {
            let exp_kt = exp_k.powf(prog);
            (omega * (exp_kt - exp_k)).mul_add(s, decay * exp_kt * c)
        }
    };
    let func_elastic_derivative_2 = |prog: f32| -> f32 {
        let angle = omega * prog;
        let c = angle.cos();
        let s = angle.sin();
        if decay == 0.0 {
            (2.0 * omega).mul_add(-s, omega * omega * (1.0 - prog) * c)
        } else {
            let exp_kt = exp_k.powf(prog);
            let omega_sq = omega * omega;
            (2.0 * omega * decay * exp_kt).mul_add(
                -s,
                omega_sq.mul_add(-exp_k, decay.mul_add(-decay, omega_sq) * exp_kt) * c,
            )
        }
    };

    let mut extremum_t = (decay / frequency).max(0.0).sqrt().mul_add(-0.05, 0.5) / frequency;
    for _ in 0..3 {
        let d2 = func_elastic_derivative_2(extremum_t);
        if d2.abs() > 1e-9 {
            extremum_t -= func_elastic_derivative(extremum_t) / d2;
        }
    }
    let extremum_x = func_elastic(extremum_t);
    let tmp = func_elastic(progress);
    let raw_ret = if progress < extremum_t {
        amplitude.mul_add(extremum_x - 1.0, 1.0) / extremum_x.abs().max(1e-6) * tmp
    } else {
        amplitude.mul_add(tmp - 1.0, 1.0)
    };
    if reversed { 1.0 - raw_ret } else { raw_ret }
}
