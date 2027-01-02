//! 描画エンジン。
//!
//! 描画資源は全てngpu型とする。mediaはngpu平面／ephekta合成
//! テクスチャを直接受け渡す。
//! ABI v2: プラグイン公開Slang（エフェクト／
//! `custom_render／オブジェクト）は` `plugin_effect` 経由でngpu実行する。
//! ephekta のエフェクトと深度平面の合成は `zexium-ephekta` が実行する。

use ab_glyph::{Font, FontArc};
use shipyard::EntityId;
use std::collections::{HashMap, HashSet};
use zexium_ecs::resources::ProjectResource;
use zexium_ecs::systems::{ActiveObject, CapturedObjects};
use zexium_effects as effects;
use zexium_foundation::config;
use zexium_foundation::types::Value;
use zexium_infra::hot_reload::{self as hot_reload_crate, ReloadEvent};
use zexium_object_api::{IMAGE_STABLE_ID, UNIT_SIZE_PX, VIDEO_STABLE_ID};
use zexium_objects::{by_kind_id, registry};

mod bind_layouts;
mod draw;
mod extrude;
mod frame;
mod host_effect;
mod hot_reload;
mod plugin_effect;
mod ray_tracing;
mod shaders;
mod spectrum;
#[cfg(test)]
mod tests;
mod text;
mod textures;
mod warp;
pub use plugin_effect::Usage;

use bind_layouts::{
    NGPU_CLIP_COMPOSITE_BINDINGS, NGPU_COMPOSITE_BINDINGS, NGPU_MEDIA_BINDINGS,
    NGPU_STANDARD_BINDINGS,
};
use ngpu::api::device::{Device, Queue, SlotPolicy};
use ngpu::api::encoder::{
    BoundDraw, BufferUse, Color, ColorAttachment, CommandEncoder, CommandEncoderDesc, LoadOp,
    NoPipeline, PushWords, Raster, RenderPass, RenderPassDesc, ResourceUse, StoreOp, TextureUse,
};
use ngpu::api::pipeline::{AnySignature, RenderTarget};
use ngpu::api::resource::{
    AddressMode, AnyBufferKind, AnyTextureKind, BufferDesc, BufferUsage, FilterMode,
    MemoryPlacement, ResourceAccess, Sampler, SamplerDesc, ScatteredKind,
};

/// kind消去済みテクスチャ。ブランド`'d`は消去しない。
pub(super) type Texture<'d> = ngpu::api::resource::Texture<'d, AnyTextureKind>;
/// kind消去済みバッファ。
pub(super) type Buffer<'d> = ngpu::api::resource::Buffer<'d, AnyBufferKind>;
/// 色1枚・署名消去済みレンダーパイプライン。
pub(super) type RenderPipeline<'d> = ngpu::api::pipeline::RenderPipeline<'d, 1, AnySignature>;
/// 色2枚版（押し出し）。
pub(super) type RenderPipeline2<'d> = ngpu::api::pipeline::RenderPipeline<'d, 2, AnySignature>;
/// 署名消去済みcomputeパイプライン。
pub(super) type ComputePipeline<'d> = ngpu::api::pipeline::ComputePipeline<'d, AnySignature>;
/// 色1枚の描き先。
pub(super) type Target<'d> = RenderTarget<'d, 1>;
/// 色2枚の描き先（押し出し）。
pub(super) type Target2<'d> = RenderTarget<'d, 2>;
/// パイプライン未設定のレンダーパス（色`N`枚）。
pub(super) type Pass<'d, 'a, const N: usize> = RenderPass<'d, 'a, NoPipeline, N>;
/// ラスタパイプライン設定済みのレンダーパス（色`N`枚）。
pub(super) type BoundPass<'d, 'a, const N: usize> =
    RenderPass<'d, 'a, BoundDraw<Raster, AnySignature>, N>;

/// `label` のコマンドエンコーダを開始する。
pub(super) fn encoder<'d>(device: &Device<'d>, label: &'static str) -> CommandEncoder<'d> {
    device.create_command_encoder(&CommandEncoderDesc { label: Some(label) })
}

/// 散らばった読み取りバッファ（`BufRO`）を作り、kindを消去して保持する。
pub(super) fn create_scattered_buffer<'d>(
    device: &Device<'d>,
    label: &'static str,
    size: u64,
    element_stride: u32,
) -> Result<Buffer<'d>, String> {
    let size = std::num::NonZeroU64::new(size).ok_or_else(|| "バッファ寸法が0です".to_owned())?;
    device
        .create_buffer(
            SlotPolicy::Wait,
            &BufferDesc {
                label: Some(label),
                size,
                kind: ScatteredKind {
                    element_stride: std::num::NonZeroU32::new(element_stride),
                    placement: MemoryPlacement::DeviceLocal,
                },
                usage: BufferUsage::COPY_DST,
            },
        )
        .map(ngpu::api::resource::Buffer::erase_kind)
        .map_err(|error| format!("{}: {error}", t!("バッファ生成失敗")))
}

use shaders::{
    BLEND_VARIANT_COUNT, build_clip_composite_pipelines, build_composite_pipelines,
    build_media_pipelines, build_readback_pipeline, build_standard_pipelines,
};
use text::{FontSource, RasterTarget};
use textures::{
    create_dummy_map_texture, create_effect_texture, create_render_target, create_texture,
    stable_id_of,
};
use zexium_foundation::num::nearest;
pub use zexium_infra::device_lost::{
    install_device_lost_watcher, is_device_lost, reset_device_lost,
};

mod compose;
mod composite;
mod prepare;
mod uniforms;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ComposeCacheKey {
    Scene(i32),
    FrameBuffer(EntityId),
    /// レイトレーシングが 1 枚ずつ描くオブジェクト。
    Plane(u64),
}

const STANDARD_UNIFORM_SIZE: u64 = 224;
const MEDIA_UNIFORM_SIZE: u64 = 80;
const MAX_OBJECTS: u64 = config::MAX_SCENE_OBJECTS;

/// 0 から 1 の色成分を 8 ビットにする。
fn to_byte(value: f32) -> u8 {
    let level = nearest(f64::from(value.clamp(0.0, 1.0) * 255.0));
    u8::try_from(level).unwrap_or(0)
}

fn create_uniform_buffer<'d>(
    device: &Device<'d>,
    label: &'static str,
    stride: u64,
) -> Result<Buffer<'d>, String> {
    create_scattered_buffer(
        device,
        label,
        stride.saturating_mul(MAX_OBJECTS),
        u32::try_from(stride).unwrap_or(0),
    )
}

fn create_sampler<'d>(device: &Device<'d>) -> Result<Sampler<'d>, String> {
    device
        .create_sampler(
            SlotPolicy::Wait,
            &SamplerDesc {
                address_mode_u: AddressMode::ClampToEdge,
                address_mode_v: AddressMode::ClampToEdge,
                address_mode_w: AddressMode::ClampToEdge,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            },
        )
        .map_err(|error| format!("{}: {error}", t!("サンプラ生成失敗")))
}

pub struct RenderEngine<'d> {
    pub device: Device<'d>,
    pub queue: Queue<'d>,
    /// メイン描画先（色＋深度）。
    pub target: Target<'d>,
    /// `target` 色のサンプル／読み戻し用コピー。
    pub texture: Texture<'d>,
    uniform_buffer: Buffer<'d>,
    media_uniform_buffer: Buffer<'d>,
    font_source: FontSource,
    fonts: HashMap<(String, bool, bool), FontArc>,
    raster_targets: HashMap<u64, RasterTarget<'d>>,
    pub render_width: u32,
    pub render_height: u32,
    /// 描く画像の使い道。
    pub usage: Usage,
    pipelines: HashMap<u32, ([RenderPipeline<'d>; BLEND_VARIANT_COUNT], u32)>,
    sampler: Sampler<'d>,
    effect_ping: Texture<'d>,
    effect_pong: Texture<'d>,
    effect_object_pool: Vec<composite::ObjectTarget<'d>>,
    composite_pipeline: [RenderPipeline<'d>; BLEND_VARIANT_COUNT],
    clip_composite_pipeline: [RenderPipeline<'d>; BLEND_VARIANT_COUNT],
    media_pipeline: [RenderPipeline<'d>; BLEND_VARIANT_COUNT],
    readback_pipeline: ComputePipeline<'d>,
    scene_texture_cache: HashMap<ComposeCacheKey, Texture<'d>>,
    dummy_map_texture: Texture<'d>,
    hot_reload_rx: Option<std::sync::mpsc::Receiver<ReloadEvent>>,
    /// 映像は指定フレームの復号を待って描く。書き出しと解析で使う。
    pub wait_for_media: bool,
    compositor: Option<zexium_ephekta::Compositor<'d>>,
    extrude_pipeline: Option<RenderPipeline2<'d>>,
    /// 押し出した立体。クリップごと。
    solids: HashMap<u64, extrude::Solid<'d>>,
    /// 立体を描く間だけ使う、色と深度テストの描き先。
    extrude_target: Option<Target2<'d>>,
    plugin_pipelines: HashMap<String, RenderPipeline<'d>>,
    plugin_compute_pipelines: HashMap<String, ComputePipeline<'d>>,
    /// ブランド内所有のメディアキャッシュ。描画器ごとに別。
    media: zexium_media_runtime::cache::MediaCache<'d>,
}

impl<'d> RenderEngine<'d> {
    /// # Errors
    /// GPU の資源を作れない場合。
    pub fn new(
        device: Device<'d>,
        queue: Queue<'d>,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        install_device_lost_watcher(&device);
        let hot_reload_rx = if config::SYSTEM_DEFAULT_HOT_RELOAD_ENABLED {
            Some(hot_reload_crate::spawn_watcher(
                zexium_objects::default_objects_dir(),
                zexium_effects::default_effects_dir(),
            ))
        } else {
            None
        };
        Ok(Self {
            target: create_render_target(&device, width, height)?,
            texture: create_texture(&device, "Main Texture", width, height)?,
            uniform_buffer: create_uniform_buffer(
                &device,
                "Standard Object Uniform Buffer",
                STANDARD_UNIFORM_SIZE,
            )?,
            media_uniform_buffer: create_uniform_buffer(
                &device,
                "Media Uniform Buffer",
                MEDIA_UNIFORM_SIZE,
            )?,
            font_source: FontSource::system(),
            fonts: HashMap::new(),
            raster_targets: HashMap::new(),
            render_width: width,
            render_height: height,
            usage: Usage::default(),
            pipelines: build_standard_pipelines(&device)?,
            sampler: create_sampler(&device)?,
            effect_ping: create_effect_texture(&device, width, height)?,
            effect_pong: create_effect_texture(&device, width, height)?,
            effect_object_pool: Vec::new(),
            composite_pipeline: build_composite_pipelines(&device)?,
            clip_composite_pipeline: build_clip_composite_pipelines(&device)?,
            media_pipeline: build_media_pipelines(&device)?,
            readback_pipeline: build_readback_pipeline(&device)?,
            scene_texture_cache: HashMap::new(),
            dummy_map_texture: create_dummy_map_texture(&device, &queue)?,
            hot_reload_rx,
            compositor: None,
            wait_for_media: false,
            extrude_pipeline: None,
            solids: HashMap::new(),
            extrude_target: None,
            plugin_pipelines: HashMap::new(),
            plugin_compute_pipelines: HashMap::new(),
            media: zexium_media_runtime::cache::MediaCache::new(device.clone(), queue.clone()),
            device,
            queue,
        })
    }

    /// 新しいngpuデバイス／キューで全リソースを作り直す。
    /// ブランドが変わるため消費して新しいエンジンを返し、
    /// GPU以外の状態（寸法・用途・フォント・ホットリロード）は引き継ぐ。
    ///
    /// # Errors
    /// GPU の資源を作れない場合。
    pub fn reconfigure_accelerator<'e>(
        self,
        new_device: Device<'e>,
        new_queue: Queue<'e>,
        backend_kind: zexium_shared_abi::AcceleratorBackend,
        host_table_id: u64,
    ) -> Result<RenderEngine<'e>, String> {
        reset_device_lost();
        let mut engine =
            RenderEngine::new(new_device, new_queue, self.render_width, self.render_height)?;
        engine.usage = self.usage;
        engine.wait_for_media = self.wait_for_media;
        engine.font_source = self.font_source;
        engine.fonts = self.fonts;
        engine.hot_reload_rx = self.hot_reload_rx;
        let handle = zexium_shared_abi::AcceleratorHandleV2::new(backend_kind, host_table_id);
        zexium_infra::gpu_shared::broadcast_accelerator_v2(&handle);
        Ok(engine)
    }

    pub(super) fn submit(&self, encoder: CommandEncoder<'d>) {
        match encoder.finish() {
            Ok(buffer) => {
                if let Err(err) = self.queue.submit([buffer]) {
                    let _ = zexium_infra::device_lost::observe_ngpu_error(&err);
                    eprintln!(
                        "{}",
                        t!("[Zexium] submit失敗: %{arg0}", arg0 = err.to_string())
                    );
                }
            }
            Err(err) => {
                let _ = zexium_infra::device_lost::observe_ngpu_error(&err);
                eprintln!(
                    "{}",
                    t!("[Zexium] コマンド記録失敗: %{arg0}", arg0 = err.to_string())
                );
            }
        }
    }

    /// 描き先と、色の写しと、エフェクトの往復先。
    fn create_targets(
        &self,
        label: &'static str,
        width: u32,
        height: u32,
    ) -> Result<(Target<'d>, Texture<'d>, [Texture<'d>; 2]), String> {
        Ok((
            create_render_target(&self.device, width, height)?,
            create_texture(&self.device, label, width, height)?,
            [
                create_effect_texture(&self.device, width, height)?,
                create_effect_texture(&self.device, width, height)?,
            ],
        ))
    }

    /// # Errors
    /// GPU の資源を作れない場合。元の寸法を保つ。
    pub fn resize_render_target(&mut self, width: u32, height: u32) -> Result<(), String> {
        let (target, texture, effects) = self.create_targets("Main Texture", width, height)?;
        self.render_width = width;
        self.render_height = height;
        self.target = target;
        self.texture = texture;
        [self.effect_ping, self.effect_pong] = effects;
        self.effect_object_pool.clear();
        eprintln!(
            "{}",
            t!(
                "[Zexium] レンダーターゲット変更: %{arg0}×%{arg1}",
                arg0 = format!("{width}"),
                arg1 = format!("{height}")
            )
        );
        Ok(())
    }

    fn ensure_effect_object_target(&mut self, index: usize) -> Result<Texture<'d>, String> {
        while self.effect_object_pool.len() <= index {
            self.effect_object_pool.push(composite::ObjectTarget::new(
                &self.device,
                self.render_width,
                self.render_height,
            )?);
        }
        self.effect_object_pool
            .get(index)
            .map(|target| target.texture.clone())
            .ok_or_else(|| "描き先がありません".to_owned())
    }

    /// メインターゲットへのレンダーパスを開始する。
    pub(super) fn begin_main_pass<'a>(
        &'a self,
        encoder: &'a mut CommandEncoder<'d>,
        label: &'static str,
        clear: Option<Color>,
    ) -> Pass<'d, 'a, 1> {
        encoder.begin_render_pass(&RenderPassDesc {
            label: Some(label),
            colors: &[ColorAttachment {
                target: &self.target,
                index: 0,
                load: clear.map_or(LoadOp::Load, LoadOp::Clear),
                store: StoreOp::Store,
            }],
            depth_clear: clear.map(|_| 1.0),
            proof: None,
        })
    }
}
