use ab_glyph::{Font, FontArc, GlyphId, PxScaleFont, ScaleFont, point};
use zexium_shared_abi::num;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

impl HAlign {
    fn origin_x(self, line_width: f32, target_width: f32) -> f32 {
        match self {
            Self::Left => 0.0,
            Self::Center => (target_width - line_width) / 2.0,
            Self::Right => target_width - line_width,
        }
    }
}

struct TextLine {
    glyphs: Vec<(GlyphId, f32)>,
    width: f32,
}

pub struct TextLayout {
    lines: Vec<TextLine>,
    font_size: f32,
    line_height_px: f32,
    pub width: u32,
    pub height: u32,
}

fn layout_line(font: &PxScaleFont<&FontArc>, line: &str) -> TextLine {
    let mut previous = None;
    let mut width = 0.0;
    let glyphs = line
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| {
            let id = font.glyph_id(c);
            width += previous.map_or(0.0, |previous| font.kern(previous, id));
            let x = width;
            width += font.h_advance(id);
            previous = Some(id);
            (id, x)
        })
        .collect();
    TextLine { glyphs, width }
}

pub fn layout(font: &FontArc, text: &str, font_size: f32, line_height: f32) -> TextLayout {
    let scaled = font.as_scaled(font_size);
    let line_height_px = scaled.height() * line_height.max(0.01);
    let lines: Vec<TextLine> = text
        .split('\n')
        .map(|line| layout_line(&scaled, line))
        .collect();
    let width = lines.iter().map(|line| line.width).fold(0.0_f32, f32::max);
    let height = line_height_px * num::real(lines.len());
    TextLayout {
        lines,
        font_size,
        line_height_px,
        width: num::floor_u32(width.ceil().max(1.0)),
        height: num::floor_u32(height.ceil().max(1.0)),
    }
}

/// `layout.width * layout.height` 画素の非乗算アルファ画像を返す。
/// 補間時の縁の変色を防ぐため、透明画素も`color`のRGBを持つ。
#[must_use]
pub fn rasterize(
    font: &FontArc,
    layout: &TextLayout,
    color: [f32; 4],
    align: HAlign,
) -> Vec<[f32; 4]> {
    let (width, height) = (
        i32::try_from(layout.width).unwrap_or(i32::MAX),
        layout.height.cast_signed(),
    );
    let [red, green, blue, opacity] = color;
    let mut pixels = vec![[red, green, blue, 0.0]; layout.width as usize * layout.height as usize];
    let ascent = font.as_scaled(layout.font_size).ascent();
    for (row, line) in layout.lines.iter().enumerate() {
        let origin_x = align.origin_x(line.width, num::real_u32(layout.width));
        let baseline = num::real(row).mul_add(layout.line_height_px, ascent);
        let outlines = line.glyphs.iter().filter_map(|&(id, x)| {
            font.outline_glyph(
                id.with_scale_and_position(layout.font_size, point(origin_x + x, baseline)),
            )
        });
        for outline in outlines {
            let min = outline.px_bounds().min;
            let (left, top) = (
                num::trunc_i32(f64::from(min.x)),
                num::trunc_i32(f64::from(min.y)),
            );
            outline.draw(|x, y, coverage| {
                let (x, y) = (
                    left + i32::try_from(x).unwrap_or(i32::MAX),
                    top + y.cast_signed(),
                );
                if (0..width).contains(&x) && (0..height).contains(&y) {
                    let index = usize::try_from(y * width + x).unwrap_or(0);
                    if let Some(pixel) = pixels.get_mut(index) {
                        let alpha = &mut pixel[3];
                        *alpha =
                            ((1.0 - *alpha) * opacity).mul_add(coverage.clamp(0.0, 1.0), *alpha);
                    }
                }
            });
        }
    }
    pixels
}
