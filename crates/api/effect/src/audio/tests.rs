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
