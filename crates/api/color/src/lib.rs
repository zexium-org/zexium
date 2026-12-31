use half::f16;
use zexium_shared_abi::num;

pub const CHANNELS: usize = 4;

#[must_use]
pub fn u8_to_rgba16f(data: &[u8]) -> Vec<f16> {
    data.iter()
        .map(|&c| f16::from_f32(f32::from(c) / 255.0))
        .collect()
}

#[must_use]
pub fn rgba16f_to_u8(data: &[f16]) -> Vec<u8> {
    data.iter()
        .map(|&c| num::byte((c.to_f32().clamp(0.0, 1.0) * 255.0).round()))
        .collect()
}

#[must_use]
pub fn rgb_to_hsv(red: f32, green: f32, blue: f32) -> (f32, f32, f32) {
    let max = red.max(green).max(blue);
    let min = red.min(green).min(blue);
    let delta = max - min;
    let hue = if delta == 0.0 {
        0.0
    } else if max.total_cmp(&red).is_eq() {
        60.0 * ((green - blue) / delta).rem_euclid(6.0)
    } else if max.total_cmp(&green).is_eq() {
        60.0 * ((blue - red) / delta + 2.0)
    } else {
        60.0 * ((red - green) / delta + 4.0)
    };
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    (hue, saturation, max)
}

#[must_use]
pub fn hsv_to_rgb(hue: f32, saturation: f32, value: f32) -> (f32, f32, f32) {
    let chroma = value * saturation;
    let second = chroma * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let floor = value - chroma;
    let (red, green, blue) = match num::floor_u32(hue.rem_euclid(360.0) / 60.0) {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    (red + floor, green + floor, blue + floor)
}

#[must_use]
pub fn hue_distance(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

#[cfg(test)]
mod hsv_tests {
    use super::*;

    #[test]
    fn round_trip_pure_red() {
        let (hue, saturation, value) = rgb_to_hsv(1.0, 0.0, 0.0);
        let (r, g, b) = hsv_to_rgb(hue, saturation, value);
        assert!((r - 1.0).abs() < 1e-5 && g.abs() < 1e-5 && b.abs() < 1e-5);
    }

    #[test]
    fn hue_distance_wraps_at_360() {
        assert!((hue_distance(350.0, 10.0) - 20.0).abs() < 1e-5);
    }

    #[test]
    fn hue_distance_zero_for_equal() {
        assert_eq!(hue_distance(120.0, 120.0), 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_preserves_endpoints() {
        let src = [0u8, 128, 255, 255];
        let f = u8_to_rgba16f(&src);
        assert_eq!(f.first().unwrap().to_f32(), 0.0);
        assert_eq!(f.get(2).unwrap().to_f32(), 1.0);
        let back = rgba16f_to_u8(&f);
        assert_eq!((*back.first().unwrap()), 0);
        assert_eq!((*back.get(2).unwrap()), 255);
    }
}
