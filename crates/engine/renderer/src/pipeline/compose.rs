//! テクスチャの複写・読み戻し・合成。

use super::bind_layouts::{NGPU_READBACK_BINDINGS, NGPU_REDUCE_MEAN_BINDINGS};
use super::textures::{create_effect_texture, create_render_target, create_texture};
use super::{ComposeCacheKey, RenderEngine};
use ngpu::api::{
    Access, BufferDesc, BufferFlags, BufferKind, Color, ResourceAccess, ResourceUse, Texture,
    TextureCopyRegion,
};
use zexium_ecs::systems::{ActiveObject, CapturedObjects};
use zexium_foundation::config;

impl RenderEngine {
    pub(crate) fn copy_texture(&self, src: &Texture, dst: &Texture, width: u32, height: u32) {
        if std::ptr::eq(src, dst) {
            return;
        }
        let mut encoder = self.device.create_command_encoder(Some("Texture Copy"));
        encoder.copy_texture_to_texture(
            src,
            dst,
            &TextureCopyRegion {
                src_x: 0,
                src_y: 0,
                dst_x: 0,
                dst_y: 0,
                width,
                height,
            },
        );
        self.submit(encoder);
    }

    /// `target` の色を `texture` へ同期する。
    pub(crate) fn sync_texture(&self) {
        let mut encoder = self.device.create_command_encoder(Some("Target Sync"));
        encoder.copy_render_target_to_texture(&self.target, &self.texture);
        self.submit(encoder);
    }

    /// テクスチャをf32 RGBA（フラット）で読み戻す。
    pub(crate) fn read_texture_f32(&self, texture: &Texture, width: u32, height: u32) -> Vec<f32> {
        let count = (width * height) as usize;
        let buffer = match self.device.create_buffer(&BufferDesc {
            label: Some("Texture Readback"),
            size: (count * 16) as u64,
            kind: BufferKind::Scattered,
            element_stride: Some(16),
            flags: BufferFlags::COPY_DST,
        }) {
            Ok(buffer) => buffer,
            Err(_) => return vec![0.0; count * 4],
        };
        let mut encoder = self.device.create_command_encoder(Some("Readback Encoder"));
        {
            let mut pass = encoder.begin_compute_pass(Some("Texture Readback"));
            pass.declare_uses(&[
                ResourceUse::texture(texture, Access::READ | Access::SAMPLED),
                ResourceUse::buffer(&buffer, Access::WRITE),
            ]);
            pass.set_pipeline(&self.readback_pipeline);
            let bindings = [
                texture.bindless_id(ResourceAccess::Read, 0),
                buffer.bindless_id(ResourceAccess::ReadWrite),
            ];
            if let [Some(src), Some(dst)] = bindings {
                debug_assert_eq!(NGPU_READBACK_BINDINGS.len(), 2);
                pass.set_bindings(&[src, dst], &[width, height]);
                pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
            }
        }
        self.submit(encoder);
        let mut bytes = vec![0u8; count * 16];
        if self.queue.read_buffer(&buffer, 0, &mut bytes).is_err() {
            return vec![0.0; count * 4];
        }
        bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    pub fn reduce_source_mean(&self) -> [f32; 4] {
        let _ = self
            .queue
            .write_buffer(&self.reduce_mean_buffer, 0, &[0u8; 20]);
        let mut encoder = self
            .device
            .create_command_encoder(Some("Reduce Mean Encoder"));
        {
            let mut pass = encoder.begin_compute_pass(Some("Reduce Mean Pass"));
            pass.declare_uses(&[
                ResourceUse::texture(&self.texture, Access::READ | Access::SAMPLED),
                ResourceUse::buffer(&self.reduce_mean_buffer, Access::READ | Access::WRITE),
            ]);
            pass.set_pipeline(&self.reduce_mean_pipeline);
            let bindings = [
                self.texture.bindless_id(ResourceAccess::Read, 0),
                self.reduce_mean_buffer
                    .bindless_id(ResourceAccess::ReadWrite),
            ];
            if let [Some(src), Some(acc)] = bindings {
                debug_assert_eq!(NGPU_REDUCE_MEAN_BINDINGS.len(), 2);
                pass.set_bindings(&[src, acc], &[self.render_width, self.render_height]);
                pass.dispatch_workgroups(
                    self.render_width.div_ceil(8),
                    self.render_height.div_ceil(8),
                    1,
                );
            }
        }
        self.submit(encoder);
        let mut bytes = [0u8; 20];
        if self
            .queue
            .read_buffer(&self.reduce_mean_buffer, 0, &mut bytes)
            .is_err()
        {
            return [0.0; 4];
        }
        let raw: Vec<u32> = bytes
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        let count = raw[4].max(1) as f32;
        const SCALE: f32 = 1_000_000.0;
        [
            raw[0] as f32 / SCALE / count,
            raw[1] as f32 / SCALE / count,
            raw[2] as f32 / SCALE / count,
            raw[3] as f32 / SCALE / count,
        ]
    }

    pub fn run_lua_reduce_hooks(&self) {
        if let Some(sys) = &self.lua_system {
            let values = self.reduce_source_mean();
            sys.publish_reduce_result("source_mean", &values);
        }
    }

    pub(super) fn render_composed_texture(
        &mut self,
        world: &zexium_ecs::EcsWorld,
        objects: &[ActiveObject],
        captured: &CapturedObjects,
        width: u32,
        height: u32,
        cache_key: ComposeCacheKey,
        depth: u32,
        clear_override: Option<Color>,
        timeline_frame: i32,
    ) -> Option<Texture> {
        if depth >= config::MAX_SCENE_NESTING_DEPTH {
            eprintln!(
                "{}",
                t!(
                    "[Zexium] 合成ネスト深度上限(%{arg0})到達: 非描画",
                    arg0 = format!("{}", config::MAX_SCENE_NESTING_DEPTH)
                )
            );
            return None;
        }
        if let Some(cached) = self.scene_texture_cache.get(&cache_key) {
            return Some(cached.clone());
        }
        let saved_width = self.render_width;
        let saved_height = self.render_height;
        let saved_target = self.target.clone();
        let saved_texture = self.texture.clone();
        let saved_effect_ping = self.effect_ping.clone();
        let saved_effect_pong = self.effect_pong.clone();
        let saved_pool = std::mem::take(&mut self.effect_object_pool);

        self.render_width = width;
        self.render_height = height;
        self.target = create_render_target(&self.device, width, height);
        self.texture = create_texture(&self.device, "Composed Texture", width, height);
        self.effect_ping = create_effect_texture(&self.device, width, height);
        self.effect_pong = create_effect_texture(&self.device, width, height);
        self.effect_object_pool.clear();

        let project = world.get_project();
        self.render_at(
            world,
            objects,
            captured,
            &project,
            depth,
            clear_override,
            timeline_frame,
        );
        let texture = self.texture.clone();

        self.render_width = saved_width;
        self.render_height = saved_height;
        self.target = saved_target;
        self.texture = saved_texture;
        self.effect_ping = saved_effect_ping;
        self.effect_pong = saved_effect_pong;
        self.effect_object_pool = saved_pool;

        self.scene_texture_cache.insert(cache_key, texture.clone());
        Some(texture)
    }
}
