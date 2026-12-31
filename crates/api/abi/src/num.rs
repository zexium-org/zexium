//! 数値型の変換。`as` を使わずに丸め方を固定する。

use std::time::Duration;

/// 最も近い `f32`。`u32` を超える値は `u32::MAX` に丸める。
#[must_use]
pub fn real(n: usize) -> f32 {
    let [high0, high1, low0, low1] = u32::try_from(n).unwrap_or(u32::MAX).to_be_bytes();
    let high = u16::from_be_bytes([high0, high1]);
    let low = u16::from_be_bytes([low0, low1]);
    f32::mul_add(f32::from(high), 65_536.0, f32::from(low))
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

/// 最も近い `i32`。非数は 0、範囲外は両端。
#[must_use]
pub fn round_i32(value: f64) -> i32 {
    i32::try_from(nearest(value)).unwrap_or(if value < 0.0 { i32::MIN } else { i32::MAX })
}

/// 小数部を切り捨てた `i32`。非数は 0、範囲外は両端。
#[must_use]
pub fn trunc_i32(value: f64) -> i32 {
    round_i32(value.trunc())
}

/// 小数部を切り捨てた 8 ビット値。非数と負は 0、255 を超える値は 255。
#[must_use]
pub fn byte(value: f32) -> u8 {
    u8::try_from(floor(value)).unwrap_or(u8::MAX)
}

/// 最も近い `f64`。
#[must_use]
pub fn wide(n: u64) -> f64 {
    let high = u32::try_from(n >> 32).unwrap_or(u32::MAX);
    let low = u32::try_from(n & 0xffff_ffff).unwrap_or(u32::MAX);
    f64::from(high).mul_add(4_294_967_296.0, f64::from(low))
}

/// 最も近い `f64`。
#[must_use]
pub fn wide_signed(n: i64) -> f64 {
    let magnitude = wide(n.unsigned_abs());
    if n < 0 { -magnitude } else { magnitude }
}

/// 小数部を切り捨てた非負の `u32`。負と非数は 0、範囲外は `u32::MAX`。
#[must_use]
pub fn floor_u32(value: f32) -> u32 {
    u32::try_from(floor(value)).unwrap_or(u32::MAX)
}

/// 最も近い `f64`。
#[must_use]
pub fn wide_len(n: usize) -> f64 {
    wide(u64::try_from(n).unwrap_or(u64::MAX))
}

/// 小数部を切り捨てた非負の `u32`。負と非数は 0、範囲外は `u32::MAX`。
#[must_use]
pub fn unsigned(value: f64) -> u32 {
    u32::try_from(nearest(value.trunc()).max(0)).unwrap_or(u32::MAX)
}

/// 小数部を切り捨てた添字。負と非数は 0。
#[must_use]
pub fn index(value: f64) -> usize {
    usize::try_from(nearest(value.trunc()).max(0)).unwrap_or(usize::MAX)
}

/// C ABI の構造体に書く大きさ。
///
/// # Panics
///
/// 大きさが `i32` に収まらない型。定数の文脈ではコンパイルに失敗する。
#[must_use]
pub const fn struct_size<T>() -> i32 {
    assert!(size_of::<T>() <= 0x7fff_ffff, "struct is too large for i32");
    let [a, b, c, d, ..] = size_of::<T>().to_le_bytes();
    i32::from_le_bytes([a, b, c, d])
}

#[cfg(test)]
mod tests {
    use super::{byte, floor, narrow, real, round_i32, trunc_i32};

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

    #[test]
    fn saturates_at_the_integer_limits() {
        assert_eq!(
            [
                round_i32(-2.5),
                trunc_i32(-2.5),
                round_i32(1e20),
                round_i32(-1e20)
            ],
            [-3, -2, i32::MAX, i32::MIN]
        );
        assert_eq!([byte(-1.0), byte(254.9), byte(1e9)], [0, 254, 255]);
    }
}
