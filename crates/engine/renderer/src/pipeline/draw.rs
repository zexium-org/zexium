//! 描画パス（ABI v2）。
//!
//! エフェクトチェーンは1件ずつ実行する。ephekta のエフェクトは
//! ephekta、それ以外はプラグイン公開Slang（フラグメント／
//! `compute_slang／custom_render／Lua` compute）をngpuで実行する。
//! ROI scissorはngpuにscissor APIが無いため適用しない。

use super::plugin_effect::EffectContext;
use super::shaders::EffectObjectDrawKind;
use super::{
    Access, ActiveObject, Color, ColorAttachment, HashMap, HashSet, LoadOp, MediaFrame,
    NGPU_CLIP_COMPOSITE_BINDINGS, NGPU_COMPOSITE_BINDINGS, NGPU_MEDIA_BINDINGS,
    NGPU_STANDARD_BINDINGS, NGPU_VIDEO_BINDINGS, RenderEngine, RenderPass, RenderPassDesc,
    ResourceAccess, ResourceUse, StoreOp, Texture, Value, by_kind_id, effects,
};
use zexium_ecs::systems::ClipTargetInfo;
use zexium_foundation::components::BlendMode;

/// 合成モードに対応するパイプライン。
fn variant<T>(pipelines: &[T], mode: BlendMode) -> Option<&T> {
    pipelines.get(usize::try_from(mode.pipeline_index()).ok()?)
}

fn log_skipped_effect_once(effect_id: &str) {
    use std::sync::{Mutex, OnceLock};
    static LOGGED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let logged = LOGGED.get_or_init(|| Mutex::new(HashSet::new()));
    let mut guard = logged
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard.insert(effect_id.to_owned()) {
        eprintln!(
            "{}",
            t!(
                "[Zexium] エフェクト %{arg0} は実行経路が無いため未実行",
                arg0 = effect_id.to_string()
            )
        );
    }
}

impl RenderEngine {
    pub(super) fn apply_effect_chain(
        &mut self,
        src: &Texture,
        dst: &Texture,
        chain: &[(String, HashMap<String, Value>)],
        context: EffectContext,
    ) {
        if chain.is_empty() {
            self.copy_texture(src, dst, self.render_width, self.render_height);
            return;
        }
        let mut context = context;
        // 1件ずつ ping-pong 実行する（ephekta または プラグインSlang）。
        self.copy_texture(
            src,
            &self.effect_ping.clone(),
            self.render_width,
            self.render_height,
        );
        let mut current_is_ping = true;
        for (effect_id, params) in chain {
            // 画素を変えないもの。合成の設定は合成が読む。
            if zexium_ephekta::is_passthrough(effect_id) {
                continue;
            }
            if let Some(source) = effects::loader::by_id(effect_id) {
                if source.kind() == zexium_effect_api::EffectKind::Audio {
                    continue;
                }
                // 配置は行列へ反映済み。外接矩形の変更は後続のエフェクトへ渡す。
                if source.is_geometry_only() {
                    let values = zexium_ecs::systems::numeric_params(params);
                    context.bounds = source.bounds(&values, context.bounds);
                    continue;
                }
            }
            let (step_src, step_dst) = if current_is_ping {
                (self.effect_ping.clone(), self.effect_pong.clone())
            } else {
                (self.effect_pong.clone(), self.effect_ping.clone())
            };
            let done = if zexium_ephekta::is_host_effect(effect_id) {
                self.run_host_effect(effect_id, params, &step_src, &step_dst)
            } else {
                self.run_plugin_effect(effect_id, params, &context, &step_src, &step_dst)
            };
            if done {
                current_is_ping = !current_is_ping;
            } else {
                log_skipped_effect_once(effect_id);
            }
        }
        let current = if current_is_ping {
            self.effect_ping.clone()
        } else {
            self.effect_pong.clone()
        };
        self.copy_texture(&current, dst, self.render_width, self.render_height);
    }

    pub(super) fn draw_standard_pass(
        &self,
        pass: &mut RenderPass<'_>,
        obj: &ActiveObject,
        index: u32,
    ) {
        let Some((pipelines, vertex_count)) = self.pipelines.get(&obj.kind_id) else {
            return;
        };
        pass.declare_uses(&[ResourceUse::buffer(
            &self.uniform_buffer,
            Access::READ | Access::UNIFORM,
        )]);
        let Some(pipeline) = variant(pipelines, obj.blend_mode) else {
            return;
        };
        pass.set_pipeline(pipeline);
        if let Some(uniforms) = self.uniform_buffer.bindless_id(ResourceAccess::Read) {
            debug_assert_eq!(NGPU_STANDARD_BINDINGS.len(), 1);
            pass.set_bindings(&[uniforms], &[index]);
            pass.draw(0..*vertex_count, 0..1);
        }
        // ABI v2 renderフック（描画宣言はプラグインSlang、ここは通知）。
        if let Some(plugin) = by_kind_id(obj.kind_id) {
            let ctx = zexium_object_api::RenderContext {
                version: zexium_object_api::RenderContext::CURRENT_VERSION,
                vertex_count: *vertex_count,
                mvp_matrix: obj.mvp,
                opacity: obj.opacity,
                depth_enabled: true,
                ref_layer_texture_count: 0,
            };
            unsafe { (plugin.vtable.render)(&raw const ctx) };
        }
    }

    pub(super) fn draw_media_pass(
        &self,
        pass: &mut RenderPass<'_>,
        texture: &MediaFrame,
        index: u32,
        blend_mode: BlendMode,
    ) {
        let Some(uniforms) = self.media_uniform_buffer.bindless_id(ResourceAccess::Read) else {
            return;
        };
        let Some(sampler) = self.sampler.bindless_id() else {
            return;
        };
        match texture {
            MediaFrame::Planar { y, uv } => {
                pass.declare_uses(&[
                    ResourceUse::buffer(&self.media_uniform_buffer, Access::READ | Access::UNIFORM),
                    ResourceUse::texture(y, Access::READ | Access::SAMPLED),
                    ResourceUse::texture(uv, Access::READ | Access::SAMPLED),
                ]);
                let Some(pipeline) = variant(&self.video_pipeline, blend_mode) else {
                    return;
                };
                pass.set_pipeline(pipeline);
                if let (Some(y_id), Some(uv_id)) = (
                    y.bindless_id(ResourceAccess::Read, 0),
                    uv.bindless_id(ResourceAccess::Read, 0),
                ) {
                    debug_assert_eq!(NGPU_VIDEO_BINDINGS.len(), 4);
                    pass.set_bindings(&[y_id, uv_id, sampler, uniforms], &[index]);
                    pass.draw(0..6, 0..1);
                }
            }
            MediaFrame::Rgba(texture) => {
                pass.declare_uses(&[
                    ResourceUse::buffer(&self.media_uniform_buffer, Access::READ | Access::UNIFORM),
                    ResourceUse::texture(texture, Access::READ | Access::SAMPLED),
                ]);
                let Some(pipeline) = variant(&self.media_pipeline, blend_mode) else {
                    return;
                };
                pass.set_pipeline(pipeline);
                if let Some(tex_id) = texture.bindless_id(ResourceAccess::Read, 0) {
                    debug_assert_eq!(NGPU_MEDIA_BINDINGS.len(), 3);
                    pass.set_bindings(&[tex_id, sampler, uniforms], &[index]);
                    pass.draw(0..6, 0..1);
                }
            }
        }
    }

    pub(super) fn draw_text_pass(
        &self,
        pass: &mut RenderPass<'_>,
        clip_instance: u64,
        index: u32,
        blend_mode: BlendMode,
    ) {
        let Some(texture) = self
            .raster_targets
            .get(&clip_instance)
            .map(|target| &target.texture)
        else {
            return;
        };
        let media = MediaFrame::Rgba(texture.clone());
        self.draw_media_pass(pass, &media, index, blend_mode);
    }

    pub(super) fn render_effect_object_offscreen(
        &self,
        pool_index: usize,
        draw_kind: &EffectObjectDrawKind<'_>,
    ) {
        let Some((target, texture)) = self.effect_object_pool.get(pool_index) else {
            return;
        };
        let mut encoder = self
            .device
            .create_command_encoder(Some("Effect Object Encoder"));
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDesc {
                label: Some("Effect Object Pass"),
                colors: &[ColorAttachment {
                    target,
                    index: 0,
                    load: LoadOp::Clear(Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    }),
                    store: StoreOp::Store,
                }],
                depth_clear: Some(1.0),
            });
            match *draw_kind {
                EffectObjectDrawKind::Standard { obj, index } => {
                    self.draw_standard_pass(&mut pass, obj, index);
                }
                EffectObjectDrawKind::Media {
                    texture,
                    index,
                    blend_mode,
                } => {
                    self.draw_media_pass(&mut pass, texture, index, blend_mode);
                }
                EffectObjectDrawKind::Raster {
                    clip_instance,
                    index,
                    blend_mode,
                } => {
                    self.draw_text_pass(&mut pass, clip_instance, index, blend_mode);
                }
            }
        }
        encoder.copy_render_target_to_texture(target, texture);
        self.submit(encoder);
    }

    pub(super) fn composite_effect_object(
        &self,
        pool_tex: &Texture,
        clear_color: Option<Color>,
        blend_mode: BlendMode,
    ) {
        let mut encoder = self
            .device
            .create_command_encoder(Some("Composite Encoder"));
        {
            let mut pass = self.begin_main_pass(&mut encoder, "Composite Pass", clear_color);
            pass.declare_uses(&[ResourceUse::texture(
                pool_tex,
                Access::READ | Access::SAMPLED,
            )]);
            let Some(pipeline) = variant(&self.composite_pipeline, blend_mode) else {
                return;
            };
            pass.set_pipeline(pipeline);
            if let (Some(src), Some(sampler)) = (
                pool_tex.bindless_id(ResourceAccess::Read, 0),
                self.sampler.bindless_id(),
            ) {
                debug_assert_eq!(NGPU_COMPOSITE_BINDINGS.len(), 2);
                pass.set_bindings(&[src, sampler], &[]);
                pass.draw(0..3, 0..1);
            }
        }
        self.submit(encoder);
    }

    pub(super) fn composite_clipped_object(
        &self,
        content_pool_tex: &Texture,
        mold_pool_tex: &Texture,
        clip: &ClipTargetInfo,
        clear_color: Option<Color>,
        blend_mode: BlendMode,
    ) {
        let mut encoder = self
            .device
            .create_command_encoder(Some("Clip Composite Encoder"));
        {
            let mut pass = self.begin_main_pass(&mut encoder, "Clip Composite Pass", clear_color);
            pass.declare_uses(&[
                ResourceUse::texture(content_pool_tex, Access::READ | Access::SAMPLED),
                ResourceUse::texture(mold_pool_tex, Access::READ | Access::SAMPLED),
            ]);
            let Some(pipeline) = variant(&self.clip_composite_pipeline, blend_mode) else {
                return;
            };
            pass.set_pipeline(pipeline);
            if let (Some(content), Some(mold), Some(sampler)) = (
                content_pool_tex.bindless_id(ResourceAccess::Read, 0),
                mold_pool_tex.bindless_id(ResourceAccess::Read, 0),
                self.sampler.bindless_id(),
            ) {
                debug_assert_eq!(NGPU_CLIP_COMPOSITE_BINDINGS.len(), 3);
                let words = [
                    u32::from(clip.mode as u8),
                    clip.chroma_hue.to_bits(),
                    clip.chroma_tolerance.to_bits(),
                    u32::from(clip.blend_edge),
                ];
                pass.set_bindings(&[content, mold, sampler], &words);
                pass.draw(0..3, 0..1);
            }
        }
        self.submit(encoder);
    }
}
