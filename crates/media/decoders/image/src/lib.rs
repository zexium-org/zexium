use image::GenericImageView;
use ngpu::api::{TextureDataLayout, TextureDesc, TextureFlags, TextureFormat, TextureKind};
use std::path::Path;
use zexium_media_api::{Device, ImageSource, Queue, Texture};

pub struct StaticImageDecoder {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl StaticImageDecoder {
    pub fn open(path: &Path) -> Result<Self, String> {
        let img = image::open(path).map_err(|e| e.to_string())?;
        let (width, height) = img.dimensions();
        Ok(Self {
            width,
            height,
            rgba: img.to_rgba8().into_raw(),
        })
    }
}

impl ImageSource for StaticImageDecoder {
    fn width(&self) -> u32 {
        self.width
    }
    fn height(&self) -> u32 {
        self.height
    }

    fn texture(&self, device: &Device, queue: &Queue) -> Texture {
        let texture = device
            .create_texture(&TextureDesc {
                label: Some("static-image"),
                width: self.width.max(1),
                height: self.height.max(1),
                format: TextureFormat::Rgba16Float,
                kind: TextureKind::Interpolated,
                flags: TextureFlags::COPY_DST,
                mip_levels: 1,
            })
            .expect("static-image texture");
        let float_data = zexium_color::u8_to_rgba16f(&self.rgba);
        let _ = queue.write_texture(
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
        texture
    }
}

use zexium_media_api::{EntryFn, MediaKind, MediaMeta, MediaVTable};

static EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "bmp", "webp", "gif", "tiff"];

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

fn open_image(path: &Path) -> Result<Box<dyn ImageSource>, String> {
    StaticImageDecoder::open(path).map(|d| Box::new(d) as Box<dyn ImageSource>)
}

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
