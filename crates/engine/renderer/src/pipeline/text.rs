//! テキスト描画。CPUでラスタライズし、ngpuテクスチャへアップロードする。

use super::{Font, FontArc, RenderEngine, Texture};
use ab_glyph::{FontVec, VariableFont};
use fontique::{
    Attributes, Collection, CollectionOptions, FontStyle, FontWeight, FontWidth, GenericFamily,
    QueryFamily, QueryFont, QueryStatus, SourceCache,
};
use ngpu::api::device::SlotPolicy;
use ngpu::api::resource::{
    Extent2D, InterpolatedKind, MipLevels, SampledFormat, TextureDataLayout, TextureDesc,
    TextureFlags,
};
use zexium_foundation::components::{TextAlign, TextContent};
use zexium_foundation::num::{floor, real};
use zexium_media_runtime::text::{HAlign, TextLayout, layout, rasterize};

pub(super) struct RasterTarget<'d> {
    /// 再描画を省く鍵。毎フレーム描き直す画像は `None`。
    pub(super) content: Option<TextContent>,
    pub(super) texture: Texture<'d>,
}

pub(super) struct FontSource {
    collection: Collection,
    cache: SourceCache,
}

impl FontSource {
    pub(super) fn system() -> Self {
        Self {
            collection: Collection::new(CollectionOptions {
                system_fonts: true,
                ..CollectionOptions::default()
            }),
            cache: SourceCache::new_shared(),
        }
    }

    /// `family` を優先し、存在しない場合は `sans-serif` を返す。
    pub(super) fn load(&mut self, family: &str, bold: bool, italic: bool) -> Option<FontArc> {
        let mut query = self.collection.query(&mut self.cache);
        query.set_families([
            QueryFamily::Named(family),
            QueryFamily::Generic(GenericFamily::SansSerif),
        ]);
        query.set_attributes(Attributes::new(
            FontWidth::NORMAL,
            if italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            },
            if bold {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            },
        ));
        let mut font = None;
        query.matches_with(|candidate| {
            font = instantiate(candidate);
            match font {
                Some(_) => QueryStatus::Stop,
                None => QueryStatus::Continue,
            }
        });
        font
    }
}

fn instantiate(candidate: &QueryFont) -> Option<FontArc> {
    let bytes = candidate.blob.as_ref().to_vec();
    let mut font = FontVec::try_from_vec_and_index(bytes, candidate.index).ok()?;
    for (tag, value) in candidate.synthesis.variation_settings() {
        font.set_variation(&tag.to_bytes(), value);
    }
    Some(FontArc::new(font))
}

const fn h_align(align: TextAlign) -> HAlign {
    match align {
        TextAlign::Left => HAlign::Left,
        TextAlign::Center => HAlign::Center,
        TextAlign::Right => HAlign::Right,
    }
}

impl<'d> RenderEngine<'d> {
    fn resolve_font(&mut self, family: &str, bold: bool, italic: bool) -> Option<FontArc> {
        let key = (family.to_owned(), bold, italic);
        if let Some(font) = self.fonts.get(&key) {
            return Some(font.clone());
        }
        let font = self.font_source.load(family, bold, italic)?;
        self.fonts.insert(key, font.clone());
        Some(font)
    }

    pub(super) fn resolve_font_stack(
        &mut self,
        stack: &[String],
        text: &str,
        bold: bool,
        italic: bool,
    ) -> Option<FontArc> {
        let mut fallback: Option<FontArc> = None;
        for family in stack {
            let Some(font) = self.resolve_font(family, bold, italic) else {
                continue;
            };
            let covers_all = text.chars().all(|c| c == '\n' || font.glyph_id(c).0 != 0);
            if covers_all {
                return Some(font);
            }
            fallback = Some(font);
        }
        fallback.or_else(|| self.resolve_font("", bold, italic))
    }

    /// 描画済みテキストの寸法を返す。内容が前回と同一の場合は再描画しない。
    pub(super) fn render_text_target(
        &mut self,
        clip_instance: u64,
        content: &TextContent,
    ) -> Option<(u32, u32)> {
        if let Some(target) = self.raster_targets.get(&clip_instance)
            && target.content.as_ref() == Some(content)
        {
            return Some((target.texture.width(), target.texture.height()));
        }
        let font = self.resolve_font_stack(
            &content.font_family_stack,
            &content.text,
            content.bold,
            content.italic,
        )?;
        let text_layout = layout(&font, &content.text, content.font_size, content.line_height);
        let TextLayout {
            mut width,
            mut height,
            ..
        } = text_layout;
        let mut pixels = rasterize(&font, &text_layout, content.color, h_align(content.align));
        if content.outline_width > 0.0 {
            let size = [width, height].map(|side| usize::try_from(side).unwrap_or(usize::MAX));
            let (grown, wide, tall) =
                outlined(&pixels, size, content.outline_width, content.outline_color);
            pixels = grown;
            width = u32::try_from(wide).unwrap_or(u32::MAX);
            height = u32::try_from(tall).unwrap_or(u32::MAX);
        }
        let texture = self.upload_raster(&pixels, width, height)?;
        self.raster_targets.insert(
            clip_instance,
            RasterTarget {
                content: Some(content.clone()),
                texture,
            },
        );
        Some((width, height))
    }

    pub(super) fn upload_raster(
        &self,
        pixels: &[[f32; 4]],
        width: u32,
        height: u32,
    ) -> Option<Texture<'d>> {
        let bytes: Vec<u8> = pixels
            .as_flattened()
            .iter()
            .flat_map(|value| half::f16::from_f32(*value).to_le_bytes())
            .collect();
        let side = |value: u32| {
            std::num::NonZeroU32::new(value.max(1)).unwrap_or(std::num::NonZeroU32::MIN)
        };
        let texture = self
            .device
            .create_texture(
                SlotPolicy::Wait,
                &TextureDesc {
                    label: Some("Text Target"),
                    extent: Extent2D::new(side(width), side(height)),
                    kind: InterpolatedKind {
                        format: SampledFormat::Rgba16Float,
                    },
                    flags: TextureFlags::COPY_DST,
                    mip_levels: MipLevels::ONE,
                },
            )
            .ok()?
            .erase_kind();
        self.queue
            .write_texture_sync(
                &texture,
                &bytes,
                &TextureDataLayout {
                    mip_level: 0,
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
            )
            .ok()?;
        Some(texture)
    }
}

/// 縁取りを文字の下へ敷く。縁が切れないよう、画像を四方へ縁の幅だけ広げる。
///
/// 返すのは (画素, 幅, 高さ)。画素は非乗算 RGBA。
fn outlined(
    pixels: &[[f32; 4]],
    [width, height]: [usize; 2],
    radius: f32,
    color: [f32; 4],
) -> (Vec<[f32; 4]>, usize, usize) {
    let margin = floor(radius.ceil());
    let [wide, tall] = [width, height].map(|side| side.saturating_add(margin.saturating_mul(2)));
    // 膨張の重み。文字画素の端から `radius` までを覆い、外周の画素は覆う割合を重みにする。
    let mut kernel = Vec::new();
    for y in 0..=margin.saturating_mul(2) {
        for x in 0..=margin.saturating_mul(2) {
            let distance = (real(x) - real(margin)).hypot(real(y) - real(margin));
            let weight = (radius + 1.0 - distance).clamp(0.0, 1.0);
            if weight > 0.0 {
                kernel.push((x, y, weight));
            }
        }
    }
    let mut coverage = vec![0.0f32; wide.saturating_mul(tall)];
    for (y, line) in pixels.chunks(width.max(1)).enumerate() {
        for (x, &[.., alpha]) in line.iter().enumerate() {
            if alpha <= 0.0 {
                continue;
            }
            for &(dx, dy, weight) in &kernel {
                let at = y
                    .saturating_add(dy)
                    .saturating_mul(wide)
                    .saturating_add(x.saturating_add(dx));
                if let Some(covered) = coverage.get_mut(at) {
                    *covered = covered.max(alpha * weight);
                }
            }
        }
    }
    let [red, green, blue, opacity] = color;
    let mut out: Vec<[f32; 4]> = coverage
        .into_iter()
        .map(|covered| [red, green, blue, covered * opacity])
        .collect();
    for (row, line) in out
        .chunks_mut(wide.max(1))
        .skip(margin)
        .zip(pixels.chunks(width.max(1)))
    {
        for (below, &[r, g, b, above]) in row.iter_mut().skip(margin).zip(line) {
            let [br, bg, bb, under] = *below;
            let rest = under * (1.0 - above);
            let total = above + rest;
            if total > 0.0 {
                let mix = |top: f32, bottom: f32| bottom.mul_add(rest, top * above) / total;
                *below = [mix(r, br), mix(g, bg), mix(b, bb), total];
            }
        }
    }
    (out, wide, tall)
}

#[cfg(test)]
mod tests {
    use super::outlined;

    #[test]
    fn outline_surrounds_only_covered_pixels() {
        // 中央だけが不透明。隣の極小値は枠を作らない。
        let mut pixels = vec![[1.0, 1.0, 1.0, 0.0]; 9];
        for (at, alpha) in [(4, 1.0), (0, 1e-7)] {
            if let Some(pixel) = pixels.get_mut(at) {
                pixel[3] = alpha;
            }
        }
        let (out, width, height) = outlined(&pixels, [3, 3], 1.0, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!((width, height), (5, 5));
        let at = |x: usize, y: usize| out.get(y * width + x).copied().unwrap_or_default();
        assert_eq!(at(2, 2), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(at(1, 2), [1.0, 0.0, 0.0, 1.0]);
        assert!(at(0, 0)[3] < 1e-3);
    }
}
