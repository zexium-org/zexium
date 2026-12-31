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
use ngpu::api::{
    Access, AddressMode, Buffer, BufferDesc, BufferFlags, BufferKind, Color, ColorAttachment,
    ComputePipeline, FilterMode, LoadOp, RenderPass, RenderPassDesc, RenderPipeline, RenderTarget,
    ResourceAccess, ResourceUse, Sampler, SamplerDesc, StoreOp, Texture,
};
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

fn create_uniform_buffer(
    device: &ngpu::api::Device,
    label: &'static str,
    stride: u64,
) -> Result<Buffer, String> {
    device
        .create_buffer(&BufferDesc {
            label: Some(label),
            size: stride.saturating_mul(MAX_OBJECTS),
            kind: BufferKind::Scattered,
            element_stride: u32::try_from(stride).ok(),
            flags: BufferFlags::COPY_DST,
        })
        .map_err(|error| format!("{}: {error}", t!("uniformバッファ生成失敗")))
}

fn create_sampler(device: &ngpu::api::Device) -> Result<Sampler, String> {
    device
        .create_sampler(&SamplerDesc {
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            address_mode_w: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        })
        .map_err(|error| format!("{}: {error}", t!("サンプラ生成失敗")))
}

pub struct RenderEngine {
    pub device: ngpu::api::Device,
    pub queue: ngpu::api::Queue,
    /// メイン描画先（色＋深度）。
    pub target: RenderTarget,
    /// `target` 色のサンプル／読み戻し用コピー。
    pub texture: Texture,
    uniform_buffer: Buffer,
    media_uniform_buffer: Buffer,
    font_source: FontSource,
    fonts: HashMap<(String, bool, bool), FontArc>,
    raster_targets: HashMap<u64, RasterTarget>,
    pub render_width: u32,
    pub render_height: u32,
    /// 描く画像の使い道。
    pub usage: Usage,
    pipelines: HashMap<u32, ([RenderPipeline; BLEND_VARIANT_COUNT], u32)>,
    sampler: Sampler,
    effect_ping: Texture,
    effect_pong: Texture,
    effect_object_pool: Vec<composite::ObjectTarget>,
    composite_pipeline: [RenderPipeline; BLEND_VARIANT_COUNT],
    clip_composite_pipeline: [RenderPipeline; BLEND_VARIANT_COUNT],
    media_pipeline: [RenderPipeline; BLEND_VARIANT_COUNT],
    readback_pipeline: ComputePipeline,
    scene_texture_cache: HashMap<ComposeCacheKey, Texture>,
    dummy_map_texture: Texture,
    hot_reload_rx: Option<std::sync::mpsc::Receiver<ReloadEvent>>,
    /// 映像は指定フレームの復号を待って描く。書き出しと解析で使う。
    pub wait_for_media: bool,
    compositor: Option<zexium_ephekta::Compositor>,
    extrude_pipeline: Option<RenderPipeline>,
    /// 押し出した立体。クリップごと。
    solids: HashMap<u64, extrude::Solid>,
    /// 立体を描く間だけ使う、色と深度テストの描き先。
    extrude_target: Option<ngpu::api::RenderTarget>,
    plugin_pipelines: HashMap<String, RenderPipeline>,
    plugin_compute_pipelines: HashMap<String, ngpu::api::ComputePipeline>,
}

impl RenderEngine {
    /// # Errors
    /// GPU の資源を作れない場合。
    pub fn new(
        device: ngpu::api::Device,
        queue: ngpu::api::Queue,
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
            device,
            queue,
        })
    }

    /// 新しいngpuデバイス／キューで全リソースを作り直す。
    ///
    /// # Errors
    /// GPU の資源を作れない場合。元の状態を保つ。
    pub fn reconfigure_accelerator(
        &mut self,
        new_device: ngpu::api::Device,
        new_queue: ngpu::api::Queue,
        backend_kind: zexium_shared_abi::AcceleratorBackend,
        host_table_id: u64,
    ) -> Result<(), String> {
        install_device_lost_watcher(&new_device);
        reset_device_lost();
        let (width, height) = (self.render_width, self.render_height);
        let target = create_render_target(&new_device, width, height)?;
        let texture = create_texture(&new_device, "Main Texture", width, height)?;
        let uniform_buffer = create_uniform_buffer(
            &new_device,
            "Standard Object Uniform Buffer",
            STANDARD_UNIFORM_SIZE,
        )?;
        let media_uniform_buffer =
            create_uniform_buffer(&new_device, "Media Uniform Buffer", MEDIA_UNIFORM_SIZE)?;
        let pipelines = build_standard_pipelines(&new_device)?;
        let sampler = create_sampler(&new_device)?;
        let effects = [
            create_effect_texture(&new_device, width, height)?,
            create_effect_texture(&new_device, width, height)?,
        ];
        let composite_pipeline = build_composite_pipelines(&new_device)?;
        let clip_composite_pipeline = build_clip_composite_pipelines(&new_device)?;
        let media_pipeline = build_media_pipelines(&new_device)?;
        let readback_pipeline = build_readback_pipeline(&new_device)?;
        let dummy_map_texture = create_dummy_map_texture(&new_device, &new_queue)?;

        self.target = target;
        self.texture = texture;
        self.uniform_buffer = uniform_buffer;
        self.media_uniform_buffer = media_uniform_buffer;
        self.pipelines = pipelines;
        self.sampler = sampler;
        [self.effect_ping, self.effect_pong] = effects;
        self.effect_object_pool.clear();
        self.composite_pipeline = composite_pipeline;
        self.clip_composite_pipeline = clip_composite_pipeline;
        self.media_pipeline = media_pipeline;
        self.readback_pipeline = readback_pipeline;
        self.dummy_map_texture = dummy_map_texture;
        self.scene_texture_cache.clear();
        self.raster_targets.clear();
        self.solids.clear();
        self.extrude_target = None;
        self.compositor = None;
        self.plugin_pipelines.clear();
        self.plugin_compute_pipelines.clear();
        self.device = new_device;
        self.queue = new_queue;
        let handle = zexium_shared_abi::AcceleratorHandleV2::new(backend_kind, host_table_id);
        zexium_infra::gpu_shared::broadcast_accelerator_v2(&handle);
        Ok(())
    }

    pub(super) fn submit(&self, encoder: ngpu::api::CommandEncoder) {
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
    ) -> Result<(RenderTarget, Texture, [Texture; 2]), String> {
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

    fn ensure_effect_object_target(&mut self, index: usize) -> Result<Texture, String> {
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
        encoder: &'a mut ngpu::api::CommandEncoder,
        label: &'static str,
        clear: Option<Color>,
    ) -> RenderPass<'a> {
        encoder.begin_render_pass(&RenderPassDesc {
            label: Some(label),
            colors: &[ColorAttachment {
                target: &self.target,
                index: 0,
                load: clear.map_or(LoadOp::Load, LoadOp::Clear),
                store: StoreOp::Store,
            }],
            depth_clear: clear.map(|_| 1.0),
        })
    }
}
