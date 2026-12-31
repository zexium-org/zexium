//! 色の選択で使う HSV と 16 進表記。

use zexium_foundation::num;

/// 色相 (度)、彩度、明度。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hsv {
    pub(crate) h: f32,
    pub(crate) s: f32,
    pub(crate) v: f32,
}

impl Hsv {
    pub(crate) fn from_rgb([r, g, b]: [f32; 3]) -> Self {
        let max = r.max(g).max(b);
        let span = max - r.min(g).min(b);
        let sector = if span <= 0.0 {
            0.0
        } else if max.total_cmp(&r).is_eq() {
            ((g - b) / span).rem_euclid(6.0)
        } else if max.total_cmp(&g).is_eq() {
            (b - r) / span + 2.0
        } else {
            (r - g) / span + 4.0
        };
        Self {
            h: sector * 60.0,
            s: if max <= 0.0 { 0.0 } else { span / max },
            v: max,
        }
    }

    pub(crate) fn to_rgb(self) -> [f32; 3] {
        [5.0, 3.0, 1.0].map(|offset: f32| {
            let k = (offset + self.h / 60.0).rem_euclid(6.0);
            (self.v * self.s).mul_add(-k.min(4.0 - k).clamp(0.0, 1.0), self.v)
        })
    }

    /// `rgb` を表す HSV。灰色や黒で決まらない値は `self` から引き継ぐ。
    pub(crate) fn matching(self, rgb: [f32; 3]) -> Self {
        let same = self
            .to_rgb()
            .iter()
            .zip(rgb)
            .all(|(a, b)| (a - b).abs() < 1e-4);
        if same {
            return self;
        }
        let next = Self::from_rgb(rgb);
        Self {
            h: if next.s > 0.0 { next.h } else { self.h },
            ..next
        }
    }
}

/// `#RRGGBBAA`。
pub fn to_hex(color: [f32; 4]) -> String {
    let [r, g, b, a] = color.map(|c| num::byte((c.clamp(0.0, 1.0) * 255.0).round()));
    format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
}

/// `RRGGBB` か `RRGGBBAA`。先頭の `#` は省ける。
pub fn from_hex(text: &str) -> Option<[f32; 4]> {
    let digits = text.trim().trim_start_matches('#');
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut color = [1.0; 4];
    for (channel, at) in color.iter_mut().zip((0..digits.len()).step_by(2)) {
        let byte = u8::from_str_radix(digits.get(at..at + 2)?, 16).ok()?;
        *channel = f32::from(byte) / 255.0;
    }
    Some(color)
}

#[cfg(test)]
mod tests {
    use super::{Hsv, from_hex, to_hex};

    #[test]
    fn hsv_and_hex_round_trip() {
        for text in ["#FF0000FF", "#12AB3480", "#000000FF", "#FFFFFF00"] {
            let color = from_hex(text).unwrap();
            let [r, g, b, a] = color;
            let [r, g, b] = Hsv::from_rgb([r, g, b]).to_rgb();
            assert_eq!(to_hex([r, g, b, a]), text);
        }
        assert_eq!(from_hex("ff8000"), from_hex("#FF8000FF"));
        assert_eq!(from_hex("#12345"), None);
    }

    #[test]
    fn hue_is_kept_while_the_color_is_gray() {
        let picked = Hsv {
            h: 200.0,
            s: 0.0,
            v: 0.5,
        };
        assert_eq!(picked.matching([0.5; 3]), picked);
        assert_eq!(picked.matching([0.2; 3]).h, 200.0);
    }
}
