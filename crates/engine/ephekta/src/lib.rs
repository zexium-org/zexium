//! ephekta接続層。エフェクト列と深度平面の合成を ngpu テクスチャ上で実行する。

mod cube;
mod effect;

use std::collections::HashMap;
use std::path::PathBuf;
use zexium_shared_abi::num;

use ephekta::ngpu::api::device::SlotPolicy;
use ephekta::ngpu::api::resource::{
    AnyTextureKind, DirectInterpolatedKind, Extent2D, MipLevels, StorageFormat, TextureDesc,
    TextureFlags,
};
use ephekta::{
    ColorMeta, CropRect, Ephekta, FrameDesc, LayerSource, Output, PlanarVideoFrame, ToneMap,
    Transform,
};

pub use effect::{Request, is_host_effect, is_passthrough};
pub use ephekta::ngpu::api::device::{Device, Queue};
pub use ephekta::ngpu::api::resource::ExternalHandle;
/// kind消去済みテクスチャ。ブランド`'d`は消去しない。
pub type Texture<'d> = ephekta::ngpu::api::resource::Texture<'d, AnyTextureKind>;
pub use ephekta::{
    Blend, Effect, Extrusion, Light, MAX_PLANES, Mesh, Plane, PlaneLighting, Surface, VideoFormat,
};

/// 被写界深度。深度は平面の合成結果を使う。
#[derive(Clone, Copy, Debug)]
pub struct DepthOfField {
    pub focus_depth: f32,
    pub aperture: f32,
    pub max_radius: f32,
    pub blades: u32,
}

/// モーションブラー。速度は平面の合成結果を使う。
#[derive(Clone, Copy, Debug)]
pub struct MotionBlur {
    pub shutter: f32,
    pub samples: u32,
}

/// 深度平面の場面。
pub struct Scene<'d> {
    pub planes: Vec<Plane<'d>>,
    /// `None` は照明なしの合成。
    pub lighting: Option<PlaneLighting>,
    pub depth_of_field: Option<DepthOfField>,
    pub motion_blur: Option<MotionBlur>,
}

/// ephekta実行器。ホストの ngpu デバイス／キューを共有する。
pub struct Compositor<'d> {
    device: Device<'d>,
    fx: Ephekta<'d>,
    luts: HashMap<PathBuf, cube::Lut>,
}

const DECODE_GPU_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// 値を変換せずに合成する。
const fn passthrough(size: [u32; 2]) -> FrameDesc {
    FrameDesc::new(size)
        .with_output(Output::Linear)
        .with_tone_map(ToneMap::None)
}

impl<'d> Compositor<'d> {
    /// # Errors
    /// ephekta初期化の失敗。
    pub fn new(device: Device<'d>, queue: &Queue<'d>) -> Result<Self, String> {
        let fx = Ephekta::new(&device, queue).map_err(|e| e.to_string())?;
        Ok(Self {
            device,
            fx,
            luts: HashMap::new(),
        })
    }

    /// `source` へ `requests` を順に適用して `target` へ書く。両者は同じ寸法。
    ///
    /// # Errors
    /// LUTファイルの読込、ephekta実行の失敗。
    pub fn apply(
        &mut self,
        source: &Texture<'d>,
        requests: &[Request],
        target: &Texture<'d>,
    ) -> Result<(), String> {
        let mut effects = Vec::new();
        for request in requests {
            effects.extend(self.effects(request)?);
        }
        let size = [source.width(), source.height()];
        let mut frame = self
            .fx
            .begin(passthrough(size))
            .map_err(|e| e.to_string())?;
        frame
            .planes(&[Plane::new(source.clone(), 0.0)], None)
            .map_err(|e| e.to_string())?;
        for effect in effects {
            frame.effect(effect).map_err(|e| e.to_string())?;
        }
        frame.finish_to(target).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 画像の輪郭を押し出したメッシュを作る。`reuse` のバッファは使い回す。
    ///
    /// # Errors
    /// ephekta実行の失敗。
    pub fn extrude(
        &self,
        spec: &Extrusion<'d>,
        reuse: Option<Mesh<'d>>,
    ) -> Result<Mesh<'d>, String> {
        self.fx.extrude(spec, reuse).map_err(|e| e.to_string())
    }

    /// 場面を `target` の寸法で合成する。
    ///
    /// # Errors
    /// ephekta実行の失敗。
    pub fn render(&mut self, scene: Scene<'d>, target: &Texture<'d>) -> Result<(), String> {
        let size = [target.width(), target.height()];
        let mut frame = self
            .fx
            .begin(passthrough(size))
            .map_err(|e| e.to_string())?;
        let buffers = frame
            .planes(&scene.planes, scene.lighting)
            .map_err(|e| e.to_string())?;
        if let Some(dof) = scene.depth_of_field {
            frame
                .effect(Effect::DepthOfField {
                    depth: buffers.depth,
                    focus_depth: dof.focus_depth,
                    aperture: dof.aperture,
                    max_radius: dof.max_radius,
                    blades: dof.blades,
                })
                .map_err(|e| e.to_string())?;
        }
        if let Some(blur) = scene.motion_blur {
            frame
                .effect(Effect::MotionBlur {
                    velocity: buffers.velocity,
                    shutter: blur.shutter,
                    samples: blur.samples,
                })
                .map_err(|e| e.to_string())?;
        }
        frame.finish_to(target).map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// HWデコード面／平面フレームのephekta受け渡し（段6）。
impl<'d> Compositor<'d> {
    /// 外部ハンドル（dma-buf / `Win32Shared` / IOSurface）のHWデコード面を
    /// ephekta `ImportedFrame` でゼロコピーimportし、sRGB RGBA16F
    /// テクスチャへ合成して返す。CPUコピーは行わない。
    /// 面の寸法 `surface` のうち、左上の `size` を出力する。
    /// ハンドルの所有権は呼び出し側に残り、本関数の完了まで
    /// 解放・再利用してはならない（import自体は参照を複製する）。
    ///
    /// # Errors
    /// サイズ0・奇数、外部import非対応・失敗、ephekta実行の失敗。
    pub fn composite_imported(
        &mut self,
        format: ephekta::VideoFormat,
        surface: [u32; 2],
        size: [u32; 2],
        meta: ColorMeta,
        handle: &ExternalHandle,
    ) -> Result<Texture<'d>, String> {
        let imported =
            ephekta::ImportedFrame::new(&self.device, format, surface, meta, handle, None)
                .map_err(|e| format!("{e}"))?;
        self.composite_cropped(imported.source(), imported.size(), size, imported.meta())
    }

    /// 平面フレーム（NV12/YUV420P/P010）をephektaで合成し、
    /// sRGB RGBA16Fテクスチャを返す。10bit超・4:4:4相当の
    /// 色変換はephekta側の行列／レンジ処理に委ねる。
    ///
    /// # Errors
    /// テクスチャ生成、ephekta実行の失敗。
    pub fn composite_planar(
        &mut self,
        frame: &PlanarVideoFrame<'d, 2>,
        meta: ColorMeta,
    ) -> Result<Texture<'d>, String> {
        let size = [frame.width(), frame.height()];
        self.composite_cropped(LayerSource::Video2(frame), size, size, meta)
    }

    /// 3平面（YUV420P）版の [`Self::composite_planar`]。
    ///
    /// # Errors
    /// テクスチャ生成、ephekta実行の失敗。
    pub fn composite_planar3(
        &mut self,
        frame: &PlanarVideoFrame<'d, 3>,
        meta: ColorMeta,
    ) -> Result<Texture<'d>, String> {
        let size = [frame.width(), frame.height()];
        self.composite_cropped(LayerSource::Video3(frame), size, size, meta)
    }

    fn composite_cropped(
        &self,
        source: LayerSource<'d, '_>,
        frame_size: [u32; 2],
        size: [u32; 2],
        meta: ColorMeta,
    ) -> Result<Texture<'d>, String> {
        let mut transform = Transform::identity();
        if size != frame_size {
            transform = transform.with_crop(CropRect::new([0.0; 2], size.map(num::real_u32)));
        }
        let extent = Extent2D::new(
            std::num::NonZeroU32::new(size[0].max(1)).unwrap_or(std::num::NonZeroU32::MIN),
            std::num::NonZeroU32::new(size[1].max(1)).unwrap_or(std::num::NonZeroU32::MIN),
        );
        let target = self
            .device
            .create_texture(
                SlotPolicy::Wait,
                &TextureDesc {
                    label: Some("zexium-ephekta-media"),
                    extent,
                    kind: DirectInterpolatedKind {
                        format: StorageFormat::Rgba16Float,
                    },
                    flags: TextureFlags::COPY_SRC,
                    mip_levels: MipLevels::ONE,
                },
            )
            .map_err(|e| format!("{e}"))?
            .erase_kind();
        let desc = FrameDesc::new(size)
            .with_output(Output::SdrSrgb)
            .with_tone_map(ToneMap::None);
        let mut fx_frame = self.fx.begin(desc).map_err(|e| format!("{e}"))?;
        fx_frame
            .layer(source, meta, transform, Blend::Normal, 1.0)
            .map_err(|e| format!("{e}"))?;
        // 取り込んだ面は呼び出し後に再利用されるため、GPU の完了を待つ。
        fx_frame
            .finish_to_and_wait(&target, DECODE_GPU_TIMEOUT)
            .map_err(|e| format!("{e}"))?;
        Ok(target)
    }
}

/// media側の色メタ（行列ID: 0=BT601, 1=BT709, 2=BT2020、
/// ）をephekta `ColorMeta` へ写像する。
#[must_use]
pub const fn video_color_meta(color_matrix: u32, full_range: bool) -> ColorMeta {
    use ephekta::{Matrix, Primaries, Range, Transfer};
    let (primaries, matrix) = match color_matrix {
        0 => (Primaries::Bt601, Matrix::Bt601),
        2 => (Primaries::Bt2020, Matrix::Bt2020Ncl),
        _ => (Primaries::Bt709, Matrix::Bt709),
    };
    ColorMeta::bt709_limited()
        .with_primaries(primaries)
        .with_transfer(Transfer::Bt709)
        .with_range(if full_range {
            Range::Full
        } else {
            Range::Limited
        })
        .with_matrix(matrix)
}

#[cfg(test)]
mod tests;
