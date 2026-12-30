//! テクスチャの複写・読み戻し・合成。

use super::bind_layouts::NGPU_READBACK_BINDINGS;
use super::frame::Scope;
use super::textures::{create_effect_texture, create_render_target, create_texture};
use super::{ComposeCacheKey, RenderEngine};
use ngpu::api::{
    Access, BufferDesc, BufferFlags, BufferKind, ResourceAccess, ResourceUse, Texture,
    TextureCopyRegion,
};
use zexium_ecs::systems::ActiveObject;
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
        let count =
            usize::try_from(u64::from(width).saturating_mul(u64::from(height))).unwrap_or(0);
        let Ok(buffer) = self.device.create_buffer(&BufferDesc {
            label: Some("Texture Readback"),
            size: u64::try_from(count.saturating_mul(16)).unwrap_or(u64::MAX),
            kind: BufferKind::Scattered,
            element_stride: Some(16),
            flags: BufferFlags::COPY_DST,
        }) else {
            return vec![0.0; count.saturating_mul(4)];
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
        let mut bytes = vec![0u8; count.saturating_mul(16)];
        if self.queue.read_buffer(&buffer, 0, &mut bytes).is_err() {
            return vec![0.0; count.saturating_mul(4)];
        }
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&c| f32::from_le_bytes(c))
            .collect()
    }

    pub(super) fn render_composed_texture(
        &mut self,
        scope: Scope<'_>,
        objects: &[ActiveObject],
        [width, height]: [u32; 2],
        cache_key: ComposeCacheKey,
    ) -> Option<Texture> {
        if scope.depth >= config::MAX_SCENE_NESTING_DEPTH {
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
        let saved_size = [self.render_width, self.render_height];
        let saved_target = self.target.clone();
        let saved_texture = self.texture.clone();
        let saved_effects = [self.effect_ping.clone(), self.effect_pong.clone()];
        let saved_pool = std::mem::take(&mut self.effect_object_pool);

        [self.render_width, self.render_height] = [width, height];
        self.target = create_render_target(&self.device, width, height);
        self.texture = create_texture(&self.device, "Composed Texture", width, height);
        self.effect_ping = create_effect_texture(&self.device, width, height);
        self.effect_pong = create_effect_texture(&self.device, width, height);

        let project = scope.world.get_project();
        self.render_at(scope, objects, &project);
        let texture = self.texture.clone();

        [self.render_width, self.render_height] = saved_size;
        self.target = saved_target;
        self.texture = saved_texture;
        [self.effect_ping, self.effect_pong] = saved_effects;
        self.effect_object_pool = saved_pool;

        self.scene_texture_cache.insert(cache_key, texture.clone());
        Some(texture)
    }
}
