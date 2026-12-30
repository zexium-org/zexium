use super::group_control::bool_to_f32;
use super::param_access::ParamAccess;
use serde::{Deserialize, Serialize};
use shipyard::Component;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Component, Serialize, Deserialize)]
pub struct TextContent {
    pub text: String,
    pub font_size: f32,
    pub color: [f32; 4],
    pub font_family_stack: Vec<String>,
    pub bold: bool,
    pub italic: bool,
    pub align: TextAlign,
    pub line_height: f32,
    pub outline_width: f32,
    pub outline_color: [f32; 4],
    /// 0 は本文を表示し、1 以降は時刻を [`Self::timer_text`] の書式で表示する。
    pub timer_format: u8,
    pub timer_count_down: bool,
    /// 時刻の初期値（秒）。
    pub timer_start: f32,
    /// 時刻の進む速さ（%）。
    pub timer_rate: f32,
}

impl TextContent {
    /// クリップ先頭から `elapsed` 秒の表示。時刻表示でなければ `None`。
    #[must_use]
    pub fn timer_text(&self, elapsed: f64) -> Option<String> {
        let direction = if self.timer_count_down { -1.0 } else { 1.0 };
        let value =
            f64::from(self.timer_start) + elapsed * direction * f64::from(self.timer_rate) / 100.0;
        // 1/100 秒で丸める。
        let magnitude = Duration::try_from_secs_f64(value.abs()).unwrap_or_default();
        let ticks = magnitude.as_micros().saturating_add(5_000) / 10_000;
        let (abs, sub) = (ticks / 100, ticks % 100);
        // 秒だけの書式は符号を持ち、時計の書式は絶対値を表示する。
        let sign = if value < 0.0 && abs > 0 { "-" } else { "" };
        let (h, m, s) = (abs / 3600 % 24, abs / 60 % 60, abs % 60);
        Some(match self.timer_format {
            1 => format!("{sign}{abs}"),
            2 => format!("{sign}{abs:02}"),
            3 => format!("{sign}{abs:03}"),
            4 => format!("{sign}{abs:04}"),
            5 => format!("{s:02}.{sub:02}"),
            6 => format!("{m:02}:{s:02}"),
            7 => format!("{m:02}:{s:02}.{sub:02}"),
            8 => format!("{h:02}:{m:02}:{s:02}"),
            9 => format!("{h:02}:{m:02}:{s:02}.{sub:02}"),
            _ => return None,
        })
    }
}

impl From<&TextContent> for zexium_schema::TextContent {
    fn from(value: &TextContent) -> Self {
        Self {
            text: value.text.clone(),
            font_size: value.font_size,
            color: value.color.to_vec(),
            font_family_stack: value.font_family_stack.clone(),
            bold: value.bold,
            italic: value.italic,
            align: match value.align {
                TextAlign::Left => zexium_schema::TextAlign::Left as i32,
                TextAlign::Center => zexium_schema::TextAlign::Center as i32,
                TextAlign::Right => zexium_schema::TextAlign::Right as i32,
            },
            line_height: value.line_height,
            outline_width: value.outline_width,
            outline_color: value.outline_color.to_vec(),
            timer_format: u32::from(value.timer_format),
            timer_count_down: value.timer_count_down,
            timer_start: value.timer_start,
            timer_rate: value.timer_rate,
        }
    }
}

impl TryFrom<&zexium_schema::TextContent> for TextContent {
    type Error = String;

    fn try_from(value: &zexium_schema::TextContent) -> Result<Self, Self::Error> {
        let mut color = [0.0; 4];
        for (idx, v) in value.color.iter().take(4).enumerate() {
            if let Some(slot) = color.get_mut(idx) {
                *slot = *v;
            }
        }
        let mut outline_color = [0.0; 4];
        for (idx, v) in value.outline_color.iter().take(4).enumerate() {
            if let Some(slot) = outline_color.get_mut(idx) {
                *slot = *v;
            }
        }
        Ok(Self {
            text: value.text.clone(),
            font_size: value.font_size,
            color,
            font_family_stack: value.font_family_stack.clone(),
            bold: value.bold,
            italic: value.italic,
            align: match value.align() {
                zexium_schema::TextAlign::Left => TextAlign::Left,
                zexium_schema::TextAlign::Center => TextAlign::Center,
                zexium_schema::TextAlign::Right => TextAlign::Right,
            },
            line_height: value.line_height,
            outline_width: value.outline_width,
            outline_color,
            timer_format: u8::try_from(value.timer_format).unwrap_or(0),
            timer_count_down: value.timer_count_down,
            timer_start: value.timer_start,
            // 時刻表示を持たない保存データは等速とする。
            timer_rate: if value.timer_format == 0 && value.timer_rate == 0.0 {
                100.0
            } else {
                value.timer_rate
            },
        })
    }
}

impl Default for TextContent {
    fn default() -> Self {
        Self {
            text: "New Text".to_owned(),
            font_size: 48.0,
            color: [1.0, 1.0, 1.0, 1.0],
            font_family_stack: vec![String::new()],
            bold: false,
            italic: false,
            align: TextAlign::Left,
            line_height: 1.2,
            outline_width: 0.0,
            outline_color: [0.0, 0.0, 0.0, 1.0],
            timer_format: 0,
            timer_count_down: false,
            timer_start: 0.0,
            timer_rate: 100.0,
        }
    }
}

impl ParamAccess for TextContent {
    fn get_param(&self, key: &str) -> Option<f32> {
        Some(match key {
            "font_size" => self.font_size,
            "bold" => bool_to_f32(self.bold),
            "italic" => bool_to_f32(self.italic),
            "align" => match self.align {
                TextAlign::Left => 0.0,
                TextAlign::Center => 1.0,
                TextAlign::Right => 2.0,
            },
            "line_height" => self.line_height,
            "outline_width" => self.outline_width,
            "timer_format" => f32::from(self.timer_format),
            "timer_count_down" => bool_to_f32(self.timer_count_down),
            "timer_start" => self.timer_start,
            "timer_rate" => self.timer_rate,
            "color_r" => self.color[0],
            "color_g" => self.color[1],
            "color_b" => self.color[2],
            "color_a" => self.color[3],
            "outline_r" => self.outline_color[0],
            "outline_g" => self.outline_color[1],
            "outline_b" => self.outline_color[2],
            "outline_a" => self.outline_color[3],
            _ => return None,
        })
    }
    fn set_param(&mut self, key: &str, value: f32) -> bool {
        match key {
            "font_size" => self.font_size = value,
            "bold" => self.bold = value > 0.5,
            "italic" => self.italic = value > 0.5,
            "align" => {
                self.align = match value.round().to_string().parse::<i32>().unwrap_or(0) {
                    1 => TextAlign::Center,
                    2 => TextAlign::Right,
                    _ => TextAlign::Left,
                }
            }
            "line_height" => self.line_height = value,
            "outline_width" => self.outline_width = value,
            "timer_format" => {
                self.timer_format = (1..=9u8)
                    .find(|n| (f32::from(*n) - value).abs() < 0.5)
                    .unwrap_or(0);
            }
            "timer_count_down" => self.timer_count_down = value > 0.5,
            "timer_start" => self.timer_start = value,
            "timer_rate" => self.timer_rate = value.max(0.0),
            "color_r" => self.color[0] = value,
            "color_g" => self.color[1] = value,
            "color_b" => self.color[2] = value,
            "color_a" => self.color[3] = value,
            "outline_r" => self.outline_color[0] = value,
            "outline_g" => self.outline_color[1] = value,
            "outline_b" => self.outline_color[2] = value,
            "outline_a" => self.outline_color[3] = value,
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::TextContent;

    #[test]
    fn timer_counts_in_the_chosen_format() {
        let mut text = TextContent {
            timer_format: 9,
            ..TextContent::default()
        };
        assert_eq!(text.timer_text(3723.456).as_deref(), Some("01:02:03.46"));
        text.timer_count_down = true;
        text.timer_start = 10.0;
        text.timer_format = 2;
        assert_eq!(text.timer_text(3.0).as_deref(), Some("07"));
        text.timer_format = 0;
        assert_eq!(text.timer_text(3.0), None);
    }
}
