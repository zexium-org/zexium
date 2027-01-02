use image::GenericImageView;
use ngpu::api::device::SlotPolicy;
use ngpu::api::resource::{
    Extent2D, InterpolatedKind, MipLevels, SampledFormat, TextureDataLayout, TextureDesc,
    TextureFlags,
};
use std::path::Path;
use zexium_media_api::{Device, ImageSource, Queue, Texture};

pub struct StaticImageDecoder {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl StaticImageDecoder {
    /// # Errors
    ///
    /// 画像を開けない、またはデコードできない場合。
    pub fn open(path: &Path) -> Result<Self, String> {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
        {
            return Self::rasterize(path);
        }
        let img = image::open(path).map_err(|e| e.to_string())?;
        let (width, height) = img.dimensions();
        Ok(Self {
            width,
            height,
            rgba: img.to_rgba8().into_raw(),
        })
    }

    /// SVG を文書の寸法で画素にする。
    fn rasterize(path: &Path) -> Result<Self, String> {
        use resvg::{tiny_skia, usvg};
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let options = usvg::Options {
            resources_dir: path.parent().map(Path::to_path_buf),
            ..usvg::Options::default()
        };
        // フォントは `<text>` があるときだけ読み込まれる。
        let fonts = usvg::FontdbResolver::system();
        let resolvers = usvg::Resolvers {
            font: &fonts,
            ..usvg::Resolvers::default()
        };
        let tree = usvg::Tree::from_data(&data, &options, &resolvers).map_err(|e| e.to_string())?;
        let size = tree.size().to_int_size();
        let (width, height) = (size.width(), size.height());
        let mut pixmap = tiny_skia::Pixmap::new(width, height)
            .ok_or_else(|| "SVG の寸法が大きすぎます".to_owned())?;
        resvg::render(
            &tree,
            tiny_skia::Transform::identity(),
            &mut pixmap.as_mut(),
        );
        // `ImageSource` は非乗算アルファを持つ。
        let rgba = pixmap
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let c = pixel.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        Ok(Self {
            width,
            height,
            rgba,
        })
    }
}

impl<'d> ImageSource<'d> for StaticImageDecoder {
    fn width(&self) -> u32 {
        self.width
    }
    fn height(&self) -> u32 {
        self.height
    }

    fn texture(&self, device: &Device<'d>, queue: &Queue<'d>) -> Result<Texture<'d>, String> {
        let side = |value: u32| {
            std::num::NonZeroU32::new(value.max(1)).unwrap_or(std::num::NonZeroU32::MIN)
        };
        let texture = device
            .create_texture(
                SlotPolicy::Wait,
                &TextureDesc {
                    label: Some("static-image"),
                    extent: Extent2D::new(side(self.width), side(self.height)),
                    kind: InterpolatedKind {
                        format: SampledFormat::Rgba16Float,
                    },
                    flags: TextureFlags::COPY_DST,
                    mip_levels: MipLevels::ONE,
                },
            )
            .map_err(|error| format!("static-image texture: {error}"))?
            .erase_kind();
        let float_data = zexium_color::u8_to_rgba16f(&self.rgba);
        let _ = queue.write_texture_sync(
            &texture,
            bytemuck::cast_slice(&float_data),
            &TextureDataLayout {
                mip_level: 0,
                x: 0,
                y: 0,
                width: self.width,
                height: self.height,
            },
        );
        Ok(texture)
    }
}

use zexium_media_api::{EntryFn, MediaKind, MediaMeta, MediaVTable};

static EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "bmp", "webp", "gif", "tiff", "svg"];

static META: MediaMeta = MediaMeta {
    id: "zexium.media.image",
    name: "Static Image Decoder",
    kind: MediaKind::Image,
    extensions_ptr: EXTENSIONS.as_ptr(),
    extensions_len: EXTENSIONS.len(),
};
static VTABLE: std::sync::OnceLock<MediaVTable> = std::sync::OnceLock::new();

fn meta() -> &'static MediaMeta {
    &META
}

fn open_image<'d>(
    path: &Path,
    _device: &Device<'d>,
) -> Result<Box<dyn ImageSource<'d> + 'd>, String> {
    StaticImageDecoder::open(path).map(|d| Box::new(d) as Box<dyn ImageSource<'d> + 'd>)
}

/// # Safety
///
/// 呼び出しの前提条件は無い。返すポインタはライブラリを読み込んでいる間だけ有効。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zexium_media_entry() -> *const MediaVTable {
    VTABLE.get_or_init(|| MediaVTable {
        meta,
        open_video: None,
        open_image: Some(open_image),
        decode_audio: None,
    })
}

const _: EntryFn = zexium_media_entry;

#[cfg(test)]
mod tests {
    use super::StaticImageDecoder;

    #[test]
    fn svg_is_rasterized_at_its_document_size() {
        let path = std::env::temp_dir().join(format!("zexium-svg-{}.svg", std::process::id()));
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="2" height="2" fill="#f00"/></svg>"##,
        )
        .expect("svg");
        let image = StaticImageDecoder::open(&path).expect("decode");
        let _ = std::fs::remove_file(path);
        assert_eq!((image.width, image.height), (4, 2));
        assert_eq!((*image.rgba.get(..4).unwrap()), [255, 0, 0, 255]);
        assert_eq!((*image.rgba.get(12..16).unwrap()), [0, 0, 0, 0]);
    }
}
