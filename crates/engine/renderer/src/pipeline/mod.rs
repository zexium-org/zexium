//! 描画エンジン。
//!
//! 描画資源は全てngpu型とする。mediaはngpu平面／ephekta合成
//! テクスチャを直接受け渡す。
//! ABI v2: プラグイン公開Slang（エフェクト／Lua compute／
//! custom_render／オブジェクト）は plugin_effect 経由でngpu実行する。
//! ephekta写像可能なチェーンはephekta経路を優先する。

use ab_glyph::{Font, FontArc};
use shipyard::EntityId;
use std::collections::{HashMap, HashSet};
use zexium_ecs::resources::ProjectResource;
use zexium_ecs::systems::{ActiveObject, CapturedObjects};
use zexium_ecs::types::Value;
use zexium_effects as effects;
use zexium_foundation::config;
use zexium_infra::hot_reload::{self as hot_reload_crate, ReloadEvent};
use zexium_object_api::{IMAGE_STABLE_ID, UNIT_SIZE_PX, VIDEO_STABLE_ID};
use zexium_objects::{by_kind_id, registry};

mod bind_layouts;
mod draw;
mod ephekta_path;
mod frame;
mod hot_reload;
mod plugin_effect;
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
    NGPU_STANDARD_BINDINGS, NGPU_VIDEO_BINDINGS,
};
use ngpu::api::{
    Access, AddressMode, Buffer, BufferDesc, BufferFlags, BufferKind, Color, ColorAttachment,
    ComputePipeline, FilterMode, LoadOp, RenderPass, RenderPassDesc, RenderPipeline, RenderTarget,
    ResourceAccess, ResourceUse, Sampler, SamplerDesc, StoreOp, Texture,
};
use shaders::{
    BLEND_VARIANT_COUNT, build_clip_composite_pipeline, build_composite_pipelines,
    build_media_pipelines, build_readback_pipeline, build_reduce_mean_pipeline,
    build_standard_pipelines, build_video_pipelines,
};
use text::{FontSource, RasterTarget};
use textures::{
    create_dummy_map_texture, create_effect_texture, create_render_target, create_texture,
    stable_id_of,
};
pub use zexium_infra::device_lost::{
    install_device_lost_watcher, is_device_lost, reset_device_lost,
};
use zexium_media_api::MediaFrame;

mod compose;
mod uniforms;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ComposeCacheKey {
    Scene(i32),
    FrameBuffer(EntityId),
    EffectMapScene(i32),
}

const STANDARD_UNIFORM_SIZE: u64 = 224;
const MEDIA_UNIFORM_SIZE: u64 = 80;
const MAX_OBJECTS: u64 = config::MAX_SCENE_OBJECTS;

fn create_uniform_buffer(device: &ngpu::api::Device, label: &'static str, stride: u64) -> Buffer {
    device
        .create_buffer(&BufferDesc {
            label: Some(label),
            size: stride * MAX_OBJECTS,
            kind: BufferKind::Scattered,
            element_stride: Some(stride as u32),
            flags: BufferFlags::COPY_DST,
        })
        .expect(&t!("uniformバッファ生成失敗"))
}

fn create_sampler(device: &ngpu::api::Device) -> Sampler {
    device
        .create_sampler(&SamplerDesc {
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            address_mode_w: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        })
        .expect(&t!("サンプラ生成失敗"))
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
    effect_object_pool: Vec<(RenderTarget, Texture)>,
    composite_pipeline: [RenderPipeline; BLEND_VARIANT_COUNT],
    clip_composite_pipeline: RenderPipeline,
    media_pipeline: [RenderPipeline; BLEND_VARIANT_COUNT],
    video_pipeline: [RenderPipeline; BLEND_VARIANT_COUNT],
    lua_system: Option<zexium_lua_runtime::LuaSystem>,
    reduce_mean_pipeline: ComputePipeline,
    reduce_mean_buffer: Buffer,
    readback_pipeline: ComputePipeline,
    scene_texture_cache: HashMap<ComposeCacheKey, Texture>,
    dummy_map_texture: Texture,
    hot_reload_rx: Option<std::sync::mpsc::Receiver<ReloadEvent>>,
    scripts_dir: std::path::PathBuf,
    ephekta_chain: Option<zexium_ephekta::EphektaChain>,
    plugin_pipelines: HashMap<String, RenderPipeline>,
    plugin_compute_pipelines: HashMap<String, ngpu::api::ComputePipeline>,
    lua_computes: Vec<zexium_lua_runtime::ComputeDef>,
}

impl RenderEngine {
    pub fn new(
        device: ngpu::api::Device,
        queue: ngpu::api::Queue,
        width: u32,
        height: u32,
    ) -> Self {
        install_device_lost_watcher(&device);
        zexium_media_runtime::set_shared_ngpu_device(device.clone(), queue.clone());
        let scripts_dir = zexium_effects::default_effects_lua_dir();
        let hot_reload_rx = if config::SYSTEM_DEFAULT_HOT_RELOAD_ENABLED {
            Some(hot_reload_crate::spawn_watcher(
                zexium_objects::default_objects_dir(),
                zexium_effects::default_effects_dir(),
                scripts_dir.clone(),
            ))
        } else {
            None
        };
        let lua_system = match zexium_lua_runtime::LuaSystem::new() {
            Ok(sys) => {
                if let Some(bridge) = zexium_foundation::script_bridge::script_bridge() {
                    sys.set_script_bridge(bridge);
                }
                sys.load_dir(&scripts_dir);
                Some(sys)
            }
            Err(err) => {
                eprintln!(
                    "{}",
                    t!(
                        "[Zexium] LuaSystem初期化失敗、system拡張を無効化: %{arg0}",
                        arg0 = format!("{err}")
                    )
                );
                None
            }
        };
        let lua_computes = lua_system
            .as_ref()
            .map(|sys| sys.drain_computes())
            .unwrap_or_default();
        let reduce_mean_buffer = device
            .create_buffer(&BufferDesc {
                label: Some("Reduce Mean Accumulator"),
                size: 20,
                kind: BufferKind::Scattered,
                element_stride: Some(4),
                flags: BufferFlags::COPY_DST,
            })
            .expect(&t!("reduceバッファ生成失敗"));
        Self {
            target: create_render_target(&device, width, height),
            texture: create_texture(&device, "Main Texture", width, height),
            uniform_buffer: create_uniform_buffer(
                &device,
                "Standard Object Uniform Buffer",
                STANDARD_UNIFORM_SIZE,
            ),
            media_uniform_buffer: create_uniform_buffer(
                &device,
                "Media Uniform Buffer",
                MEDIA_UNIFORM_SIZE,
            ),
            font_source: FontSource::system(),
            fonts: HashMap::new(),
            raster_targets: HashMap::new(),
            render_width: width,
            render_height: height,
            usage: Usage::default(),
            pipelines: build_standard_pipelines(&device),
            sampler: create_sampler(&device),
            effect_ping: create_effect_texture(&device, width, height),
            effect_pong: create_effect_texture(&device, width, height),
            effect_object_pool: Vec::new(),
            composite_pipeline: build_composite_pipelines(&device),
            clip_composite_pipeline: build_clip_composite_pipeline(&device),
            media_pipeline: build_media_pipelines(&device),
            video_pipeline: build_video_pipelines(&device),
            lua_system,
            reduce_mean_pipeline: build_reduce_mean_pipeline(&device),
            reduce_mean_buffer,
            readback_pipeline: build_readback_pipeline(&device),
            scene_texture_cache: HashMap::new(),
            dummy_map_texture: create_dummy_map_texture(&device, &queue),
            hot_reload_rx,
            scripts_dir,
            ephekta_chain: None,
            plugin_pipelines: HashMap::new(),
            plugin_compute_pipelines: HashMap::new(),
            lua_computes,
            device,
            queue,
        }
    }

    /// 新しいngpuデバイス／キューで全リソースを作り直す。
    pub fn reconfigure_accelerator(
        &mut self,
        new_device: ngpu::api::Device,
        new_queue: ngpu::api::Queue,
        backend_kind: zexium_shared_abi::AcceleratorBackend,
        host_table_id: u64,
    ) {
        install_device_lost_watcher(&new_device);
        reset_device_lost();
        zexium_media_runtime::set_shared_ngpu_device(new_device.clone(), new_queue.clone());
        let (width, height) = (self.render_width, self.render_height);
        self.target = create_render_target(&new_device, width, height);
        self.texture = create_texture(&new_device, "Main Texture", width, height);
        self.uniform_buffer = create_uniform_buffer(
            &new_device,
            "Standard Object Uniform Buffer",
            STANDARD_UNIFORM_SIZE,
        );
        self.media_uniform_buffer =
            create_uniform_buffer(&new_device, "Media Uniform Buffer", MEDIA_UNIFORM_SIZE);
        self.pipelines = build_standard_pipelines(&new_device);
        self.sampler = create_sampler(&new_device);
        self.effect_ping = create_effect_texture(&new_device, width, height);
        self.effect_pong = create_effect_texture(&new_device, width, height);
        self.effect_object_pool.clear();
        self.composite_pipeline = build_composite_pipelines(&new_device);
        self.clip_composite_pipeline = build_clip_composite_pipeline(&new_device);
        self.media_pipeline = build_media_pipelines(&new_device);
        self.video_pipeline = build_video_pipelines(&new_device);
        self.reduce_mean_pipeline = build_reduce_mean_pipeline(&new_device);
        self.readback_pipeline = build_readback_pipeline(&new_device);
        self.dummy_map_texture = create_dummy_map_texture(&new_device, &new_queue);
        self.scene_texture_cache.clear();
        self.raster_targets.clear();
        self.ephekta_chain = None;
        self.plugin_pipelines.clear();
        self.plugin_compute_pipelines.clear();
        self.device = new_device;
        self.queue = new_queue;
        let handle = zexium_shared_abi::AcceleratorHandleV2::new(backend_kind, host_table_id);
        zexium_infra::gpu_shared::broadcast_accelerator_v2(&handle);
    }

    pub fn reconfigure_from_shared_gpu(
        &mut self,
        shared_gpu: &zexium_infra::gpu_shared::SharedGpu,
    ) {
        self.reconfigure_accelerator(
            shared_gpu.device.clone(),
            shared_gpu.queue.clone(),
            shared_gpu.backend_kind(),
            shared_gpu.host_table_id(),
        );
    }

    pub(super) fn submit(&self, encoder: ngpu::api::CommandEncoder) {
        match encoder.finish() {
            Ok(buffer) => {
                if let Err(err) = self.queue.submit([buffer]) {
                    zexium_infra::device_lost::observe_ngpu_error(&err);
                    eprintln!(
                        "{}",
                        t!("[Zexium] submit失敗: %{arg0}", arg0 = err.to_string())
                    );
                }
            }
            Err(err) => {
                zexium_infra::device_lost::observe_ngpu_error(&err);
                eprintln!(
                    "{}",
                    t!("[Zexium] コマンド記録失敗: %{arg0}", arg0 = err.to_string())
                );
            }
        }
    }

    pub fn resize_render_target(&mut self, width: u32, height: u32) {
        self.render_width = width;
        self.render_height = height;
        self.target = create_render_target(&self.device, width, height);
        self.texture = create_texture(&self.device, "Main Texture", width, height);
        self.effect_ping = create_effect_texture(&self.device, width, height);
        self.effect_pong = create_effect_texture(&self.device, width, height);
        self.effect_object_pool.clear();
        eprintln!(
            "{}",
            t!(
                "[Zexium] レンダーターゲット変更: %{arg0}×%{arg1}",
                arg0 = format!("{width}"),
                arg1 = format!("{height}")
            )
        );
    }

    fn ensure_effect_object_target(&mut self, index: usize) -> Texture {
        while self.effect_object_pool.len() <= index {
            let target = create_render_target(&self.device, self.render_width, self.render_height);
            let texture = create_texture(
                &self.device,
                "Effect Object Texture",
                self.render_width,
                self.render_height,
            );
            self.effect_object_pool.push((target, texture));
        }
        self.effect_object_pool[index].1.clone()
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
                load: match clear {
                    Some(color) => LoadOp::Clear(color),
                    None => LoadOp::Load,
                },
                store: StoreOp::Store,
            }],
            depth_clear: clear.map(|_| 1.0),
        })
    }
}
