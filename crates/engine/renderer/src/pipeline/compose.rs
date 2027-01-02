//! テクスチャの複写・読み戻し・合成。

use super::bind_layouts::NGPU_READBACK_BINDINGS;
use super::frame::Scope;
use super::{
    BufferUse, ComposeCacheKey, PushWords, RenderEngine, ResourceAccess, ResourceUse, Texture,
    TextureUse, create_scattered_buffer, encoder,
};
use ngpu::api::encoder::{ComputePassDesc, WorkgroupCount};
use ngpu::api::resource::{TextureDataLayout, TextureRegion};
use zexium_ecs::systems::ActiveObject;
use zexium_foundation::config;

impl<'d> RenderEngine<'d> {
    pub(crate) fn copy_texture(
        &self,
        src: &Texture<'d>,
        dst: &Texture<'d>,
        width: u32,
        height: u32,
    ) {
        if std::ptr::eq(src, dst) {
            return;
        }
        let layout = TextureDataLayout {
            mip_level: 0,
            x: 0,
            y: 0,
            width,
            height,
        };
        let (Ok(src_region), Ok(dst_region)) = (
            TextureRegion::new(src, layout),
            TextureRegion::new(dst, layout),
        ) else {
            return;
        };
        let mut encoder = encoder(&self.device, "Texture Copy");
        encoder.copy_texture_to_texture(&src_region, &dst_region);
        self.submit(encoder);
    }

    /// `target` の色を `texture` へ同期する。
    pub(crate) fn sync_texture(&self) {
        let mut encoder = encoder(&self.device, "Target Sync");
        encoder.copy_render_target_to_texture(&self.target, &self.texture);
        self.submit(encoder);
    }

    /// テクスチャをf32 RGBA（フラット）で読み戻す。
    pub(crate) fn read_texture_f32(
        &self,
        texture: &Texture<'d>,
        width: u32,
        height: u32,
    ) -> Vec<f32> {
        let count =
            usize::try_from(u64::from(width).saturating_mul(u64::from(height))).unwrap_or(0);
        let Ok(buffer) = create_scattered_buffer(
            &self.device,
            "Texture Readback",
            u64::try_from(count.saturating_mul(16)).unwrap_or(u64::MAX),
            16,
        ) else {
            return vec![0.0; count.saturating_mul(4)];
        };
        let mut encoder = encoder(&self.device, "Readback Encoder");
        {
            let mut pass = encoder
                .begin_compute_pass(&ComputePassDesc {
                    label: Some("Texture Readback"),
                })
                .set_pipeline(&self.readback_pipeline);
            let bindings = [
                texture.bindless_id(ResourceAccess::Read, 0),
                buffer.bindless_id(ResourceAccess::ReadWrite),
            ];
            if let [Some(src), Some(dst)] = bindings {
                pass.declare_uses(&[
                    ResourceUse::texture(texture, TextureUse::COMPUTE_SAMPLED_READ),
                    ResourceUse::buffer(&buffer, BufferUse::COMPUTE_STORAGE_WRITE),
                ]);
                debug_assert_eq!(NGPU_READBACK_BINDINGS.len(), 2);
                pass.set_bindings(&[src, dst], PushWords::new([width, height]));
                let groups = |side: u32| {
                    WorkgroupCount::from_u32(side.div_ceil(8).min(WorkgroupCount::MAX))
                        .unwrap_or(WorkgroupCount::ONE)
                };
                pass.dispatch_workgroups(groups(width), groups(height), WorkgroupCount::ONE);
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
    ) -> Option<Texture<'d>> {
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
        let (target, texture, effects) = self
            .create_targets("Composed Texture", width, height)
            .inspect_err(|error| eprintln!("[Zexium] {error}"))
            .ok()?;
        let saved_size = [self.render_width, self.render_height];
        let saved_target = self.target.clone();
        let saved_texture = self.texture.clone();
        let saved_effects = [self.effect_ping.clone(), self.effect_pong.clone()];
        let saved_pool = std::mem::take(&mut self.effect_object_pool);

        [self.render_width, self.render_height] = [width, height];
        self.target = target;
        self.texture = texture;
        [self.effect_ping, self.effect_pong] = effects;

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
