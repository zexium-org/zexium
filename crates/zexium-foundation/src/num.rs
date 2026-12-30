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

/// 小数部を切り捨てた非負の整数。負と非数は 0。
#[must_use]
pub fn floor(value: f32) -> usize {
    let whole = Duration::try_from_secs_f32(value.max(0.0)).map_or(0, |d| d.as_secs());
    usize::try_from(whole).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::{floor, real};

    #[test]
    fn converts_without_losing_small_values() {
        assert_eq!(real(1920).to_bits(), 1920.0_f32.to_bits());
        assert_eq!(real(480_001).to_bits(), 480_001.0_f32.to_bits());
        assert_eq!([floor(2.9), floor(-1.0), floor(f32::NAN)], [2, 0, 0]);
    }
}
