//! 描画パス（ABI v2）。
//!
//! エフェクトチェーンは1件ずつ実行する。ephekta のエフェクトは
//! ephekta、それ以外はプラグイン公開Slang（フラグメント／
//! `compute_slang／custom_render`）をngpuで実行する。

use super::composite::ObjectTarget;
use super::plugin_effect::{EffectContext, screen};
use super::shaders::EffectObjectDrawKind;
use super::{
    ActiveObject, BoundPass, BufferUse, Color, ColorAttachment, HashMap, HashSet, LoadOp,
    NGPU_MEDIA_BINDINGS, NGPU_STANDARD_BINDINGS, PushWords, RenderEngine, RenderPassDesc,
    ResourceAccess, ResourceUse, StoreOp, Texture, TextureUse, Value, by_kind_id, effects, encoder,
};
use ngpu::api::encoder::DrawRange;
use ngpu::api::resource::{BufferSlice, FrameBindlessId};
use zexium_foundation::components::BlendMode;

/// 合成モードに対応するパイプライン。
pub(super) fn variant<T>(pipelines: &[T], mode: BlendMode) -> Option<&T> {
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

impl<'d> RenderEngine<'d> {
    pub(super) fn apply_effect_chain(
        &mut self,
        src: &Texture<'d>,
        dst: &Texture<'d>,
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
                    context.bounds = source
                        .bounds(&values, context.bounds)
                        .unwrap_or(context.bounds);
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
            // 範囲を宣言しないエフェクトの後は、画面のどこにでも画素があり得る。
            let bounded = effects::loader::by_id(effect_id).and_then(|source| {
                source.bounds(&zexium_ecs::systems::numeric_params(params), context.drawn)
            });
            context.drawn = bounded.unwrap_or_else(|| {
                let [width, height] =
                    [self.render_width, self.render_height].map(zexium_foundation::num::real_u32);
                screen(width, height)
            });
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

    pub(super) fn draw_standard_pass<'a>(
        &self,
        pass: BoundPass<'d, 'a, 1>,
        obj: &ActiveObject,
        index: u32,
    ) -> BoundPass<'d, 'a, 1> {
        let Some((pipelines, vertex_count)) = self.pipelines.get(&obj.kind_id) else {
            return pass;
        };
        let Some(pipeline) = variant(pipelines, obj.blend_mode) else {
            return pass;
        };
        let mut pass = pass.set_pipeline(pipeline);
        if let Some(uniforms) = self.uniform_buffer.bindless_id(ResourceAccess::Read) {
            pass.declare_uses(&[ResourceUse::buffer(
                &self.uniform_buffer,
                BufferUse::FRAGMENT_UNIFORM_READ,
            )]);
            debug_assert_eq!(NGPU_STANDARD_BINDINGS.len(), 1);
            pass.set_bindings(&[uniforms], PushWords::new([index]));
            pass.draw(DrawRange::count(*vertex_count), DrawRange::ONE);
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
        pass
    }

    pub(super) fn draw_media_pass<'a>(
        &self,
        pass: BoundPass<'d, 'a, 1>,
        texture: &Texture<'d>,
        index: u32,
        blend_mode: BlendMode,
    ) -> BoundPass<'d, 'a, 1> {
        let Some(uniforms) = self.media_uniform_buffer.bindless_id(ResourceAccess::Read) else {
            return pass;
        };
        let Some(sampler) = self.sampler.bindless_id().map(FrameBindlessId::erase_kind) else {
            return pass;
        };
        let Some(pipeline) = variant(&self.media_pipeline, blend_mode) else {
            return pass;
        };
        let mut pass = pass.set_pipeline(pipeline);
        if let Some(tex_id) = texture.bindless_id(ResourceAccess::Read, 0) {
            pass.declare_uses(&[
                ResourceUse::buffer(&self.media_uniform_buffer, BufferUse::FRAGMENT_UNIFORM_READ),
                ResourceUse::texture(texture, TextureUse::FRAGMENT_SAMPLED_READ),
            ]);
            debug_assert_eq!(NGPU_MEDIA_BINDINGS.len(), 3);
            pass.set_bindings(&[tex_id, sampler, uniforms], PushWords::new([index]));
            pass.draw(DrawRange::count(6), DrawRange::ONE);
        }
        pass
    }

    pub(super) fn draw_text_pass<'a>(
        &self,
        pass: BoundPass<'d, 'a, 1>,
        clip_instance: u64,
        index: u32,
        blend_mode: BlendMode,
    ) -> BoundPass<'d, 'a, 1> {
        let Some(texture) = self
            .raster_targets
            .get(&clip_instance)
            .map(|target| &target.texture)
        else {
            return pass;
        };
        self.draw_media_pass(pass, texture, index, blend_mode)
    }

    pub(super) fn render_effect_object_offscreen(
        &self,
        pool_index: usize,
        draw_kind: &EffectObjectDrawKind<'d, '_>,
    ) {
        let Some(ObjectTarget {
            target,
            texture,
            depth,
        }) = self.effect_object_pool.get(pool_index)
        else {
            return;
        };
        let mut encoder = encoder(&self.device, "Effect Object Encoder");
        {
            // 最初のパイプライン設定で typestate を進める。描画ごとに張り替える。
            let Some(first) = self.media_pipeline.first() else {
                return;
            };
            let pass = encoder
                .begin_render_pass(&RenderPassDesc {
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
                    proof: None,
                })
                .set_pipeline(first);
            let _pass = match *draw_kind {
                EffectObjectDrawKind::Standard { obj, index } => {
                    self.draw_standard_pass(pass, obj, index)
                }
                EffectObjectDrawKind::Media {
                    texture,
                    index,
                    blend_mode,
                } => self.draw_media_pass(pass, texture, index, blend_mode),
                EffectObjectDrawKind::Raster {
                    clip_instance,
                    index,
                    blend_mode,
                } => self.draw_text_pass(pass, clip_instance, index, blend_mode),
            };
        }
        encoder.copy_render_target_to_texture(target, texture);
        // 深度を書くのは図形だけ。他は合成で面の深度を使う。
        if matches!(draw_kind, EffectObjectDrawKind::Standard { .. }) {
            encoder.copy_render_target_depth_to_buffer(target, &BufferSlice::whole(depth));
        }
        self.submit(encoder);
    }
}
