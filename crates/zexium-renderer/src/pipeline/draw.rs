//! 描画パス（ABI v2）。
//!
//! エフェクトチェーンは1件ずつ実行する。ephekta写像可能なものは
//! ephekta経路、それ以外はプラグイン公開Slang（フラグメント／
//! compute_slang／custom_render／Lua compute）をngpuで実行する。
//! ROI scissorはngpuにscissor APIが無いため適用しない。

use super::shaders::EffectObjectDrawKind;
use super::*;
use zexium_ecs::components::BlendMode;

fn log_skipped_effect_once(effect_id: &str) {
    use std::sync::{Mutex, OnceLock};
    static LOGGED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let logged = LOGGED.get_or_init(|| Mutex::new(HashSet::new()));
    let mut guard = logged
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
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
        _world: &zexium_ecs::EcsWorld,
        _objects: &[ActiveObject],
        _captured: &CapturedObjects,
        _depth: u32,
        src: &Texture,
        dst: &Texture,
        chain: &[(String, HashMap<String, Value>)],
        _timeline_frame: i32,
        _fps: u32,
        _initial_roi: zexium_shared_abi::Roi,
    ) {
        if chain.is_empty() {
            self.copy_texture(src, dst, self.render_width, self.render_height);
            return;
        }
        let converted: Vec<(String, HashMap<String, f64>)> = chain
            .iter()
            .map(|(id, params)| {
                (
                    id.clone(),
                    params
                        .iter()
                        .filter_map(|(key, value)| match value {
                            Value::Number(n) => Some((key.clone(), *n)),
                            Value::Bool(b) => Some((key.clone(), if *b { 1.0 } else { 0.0 })),
                            Value::Enum(idx) => Some((key.clone(), f64::from(*idx))),
                            Value::Text(_) | Value::FilePath(_) | Value::TrackRef(_) => None,
                        })
                        .collect(),
                )
            })
            .collect();
        if self.run_effect_chain_ephekta(
            &converted,
            src,
            dst,
            self.render_width,
            self.render_height,
        ) {
            return;
        }
        // 1件ずつ ping-pong 実行する（ephekta単体写像→プラグインSlang）。
        self.copy_texture(
            src,
            &self.effect_ping.clone(),
            self.render_width,
            self.render_height,
        );
        let mut current_is_ping = true;
        for ((effect_id, params), converted_one) in chain.iter().zip(converted.iter()) {
            let is_audio = effects::loader::by_id(effect_id).is_some_and(|source| {
                matches!(source.kind(), zexium_effect_api::EffectKind::Audio)
            });
            if is_audio {
                continue;
            }
            let (step_src, step_dst) = if current_is_ping {
                (self.effect_ping.clone(), self.effect_pong.clone())
            } else {
                (self.effect_pong.clone(), self.effect_ping.clone())
            };
            let done = self.run_effect_chain_ephekta(
                std::slice::from_ref(converted_one),
                &step_src,
                &step_dst,
                self.render_width,
                self.render_height,
            ) || self.run_plugin_effect(effect_id, params, &step_src, &step_dst);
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
        pass.set_pipeline(&pipelines[obj.blend_mode.pipeline_index() as usize]);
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
            unsafe { (plugin.vtable.render)(&ctx) };
        }
    }

    pub(super) fn draw_media_pass(
        &self,
        pass: &mut RenderPass<'_>,
        texture: &MediaFrame,
        index: u32,
        blend_mode: BlendMode,
    ) {
        let variant = blend_mode.pipeline_index() as usize;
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
                pass.set_pipeline(&self.video_pipeline[variant]);
                if let (Some(y_id), Some(uv_id)) = (
                    y.bindless_id(ResourceAccess::Read, 0),
                    uv.bindless_id(ResourceAccess::Read, 0),
                ) {
                    debug_assert_eq!(NGPU_VIDEO_BINDINGS.len(), 4);
                    pass.set_bindings(&[uniforms, y_id, uv_id, sampler], &[index]);
                    pass.draw(0..6, 0..1);
                }
            }
            MediaFrame::Rgba(texture) => {
                pass.declare_uses(&[
                    ResourceUse::buffer(&self.media_uniform_buffer, Access::READ | Access::UNIFORM),
                    ResourceUse::texture(texture, Access::READ | Access::SAMPLED),
                ]);
                pass.set_pipeline(&self.media_pipeline[variant]);
                if let Some(tex_id) = texture.bindless_id(ResourceAccess::Read, 0) {
                    debug_assert_eq!(NGPU_MEDIA_BINDINGS.len(), 3);
                    pass.set_bindings(&[uniforms, tex_id, sampler], &[index]);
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
            .text_targets
            .get(&clip_instance)
            .and_then(|target| target.ngpu_texture.as_ref())
        else {
            return;
        };
        let media = MediaFrame::Rgba(texture.clone());
        self.draw_media_pass(pass, &media, index, blend_mode);
    }

    pub(super) fn render_effect_object_offscreen(
        &self,
        pool_index: usize,
        draw_kind: EffectObjectDrawKind<'_>,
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
            match draw_kind {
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
                EffectObjectDrawKind::Text {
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
            pass.set_pipeline(&self.composite_pipeline[blend_mode.pipeline_index() as usize]);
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

    #[allow(clippy::too_many_arguments)]
    pub(super) fn composite_clipped_object(
        &self,
        content_pool_tex: &Texture,
        mold_pool_tex: &Texture,
        mode: zexium_ecs::components::ClipMode,
        chroma_hue: f32,
        chroma_tolerance: f32,
        blend_edge: bool,
        clear_color: Option<Color>,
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
            pass.set_pipeline(&self.clip_composite_pipeline);
            if let (Some(content), Some(mold), Some(sampler)) = (
                content_pool_tex.bindless_id(ResourceAccess::Read, 0),
                mold_pool_tex.bindless_id(ResourceAccess::Read, 0),
                self.sampler.bindless_id(),
            ) {
                debug_assert_eq!(NGPU_CLIP_COMPOSITE_BINDINGS.len(), 3);
                let words = [
                    mode as u8 as u32,
                    chroma_hue.to_bits(),
                    chroma_tolerance.to_bits(),
                    u32::from(blend_edge),
                ];
                pass.set_bindings(&[content, mold, sampler], &words);
                pass.draw(0..3, 0..1);
            }
        }
        self.submit(encoder);
    }
}
