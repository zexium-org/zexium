//! 数値型の変換。`as` を使わずに丸め方を固定する。

use std::time::Duration;

/// 最も近い `f32`。`u32` を超える値は `u32::MAX` に丸める。
#[must_use]
pub fn real(n: usize) -> f32 {
    let [high0, high1, low0, low1] = u32::try_from(n).unwrap_or(u32::MAX).to_be_bytes();
    let high = u16::from_be_bytes([high0, high1]);
    let low = u16::from_be_bytes([low0, low1]);
    f32::from(high) * 65_536.0 + f32::from(low)
}

/// 最も近い `f32`。
#[must_use]
pub fn real_signed(n: i32) -> f32 {
    let magnitude = real(usize::try_from(n.unsigned_abs()).unwrap_or(usize::MAX));
    if n < 0 { -magnitude } else { magnitude }
}

/// 最も近い整数。非数は 0、範囲外は両端。
#[must_use]
pub fn nearest(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    let whole = Duration::try_from_secs_f64(value.abs().round()).map_or(u64::MAX, |d| d.as_secs());
    let magnitude = i64::try_from(whole).unwrap_or(i64::MAX);
    if value < 0.0 {
        0_i64.saturating_sub(magnitude)
    } else {
        magnitude
    }
}

/// 最も近い `f32` (偶数丸め)。`f32` の正規化数より小さい値は 0。
#[must_use]
pub fn narrow(value: f64) -> f32 {
    if value.is_nan() {
        return f32::NAN;
    }
    let bits = value.to_bits();
    let sign = (bits >> 63) << 31;
    let exponent = (bits >> 52) & 0x7ff;
    let fraction = bits & ((1 << 52) - 1);
    // 指数の基準は `f64` が 1023、`f32` が 127。
    let magnitude = match exponent.checked_sub(1023 - 127) {
        None | Some(0) => 0,
        Some(biased @ 1..255) => {
            // 落とす 29 ビットを偶数丸めする。繰り上がりは指数へ伝わる。
            let carry = (fraction >> 29) & 1;
            let rounded = fraction.saturating_add(0x0fff_ffff).saturating_add(carry) >> 29;
            (biased << 23).saturating_add(rounded)
        }
        Some(_) => 0x7f80_0000,
    };
    f32::from_bits(u32::try_from(sign | magnitude).unwrap_or(0))
}

/// 最も近い `f32`。
#[must_use]
pub fn real_u32(n: u32) -> f32 {
    real(usize::try_from(n).unwrap_or(usize::MAX))
}

/// 小数部を切り捨てた非負の整数。負と非数は 0。
#[must_use]
pub fn floor(value: f32) -> usize {
    let whole = Duration::try_from_secs_f32(value.max(0.0)).map_or(0, |d| d.as_secs());
    usize::try_from(whole).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::{floor, narrow, real};

    #[test]
    fn narrowing_rounds_to_the_nearest_value() {
        for value in [0.0, -1.5, 0.1, 1.0 / 3.0, 16_777_217.0, 1e38, -1e39, 3.5e38] {
            let text: f32 = value.to_string().parse().expect("number");
            assert_eq!(narrow(value).to_bits(), text.to_bits(), "{value}");
        }
    }

    #[test]
    fn converts_without_losing_small_values() {
        assert_eq!(real(1920).to_bits(), 1920.0_f32.to_bits());
        assert_eq!(real(480_001).to_bits(), 480_001.0_f32.to_bits());
        assert_eq!([floor(2.9), floor(-1.0), floor(f32::NAN)], [2, 0, 0]);
    }
}
