//! フレーム描画（段5 sliceB: ngpu）。
//!
//! セグメント構成・エフェクト／クリップのオフスクリーン経路は
//! 従来どおり。mediaフレームは境界ブリッジ経由でngpuテクスチャ化し、
//! テキストはtext.rsがngpuテクスチャ化する。

use super::plugin_effect::{EffectContext, screen_bounds};
use super::shaders::EffectObjectDrawKind;
use super::*;
use zexium_ecs::components::TextContent;

impl RenderEngine {
    pub fn render(
        &mut self,
        world: &zexium_ecs::EcsWorld,
        active_objects: &[ActiveObject],
        captured: &CapturedObjects,
        project: &ProjectResource,
    ) {
        let timeline_frame = world.current_frame();
        self.scene_texture_cache.clear();
        self.drain_hot_reload_events();
        if let Some(sys) = &self.lua_system
            && let Err(err) = sys.run_pre_render_hooks()
        {
            eprintln!(
                "{}",
                t!(
                    "[Zexium] system.on_pre_render フック実行失敗: %{arg0}",
                    arg0 = format!("{err}")
                )
            );
        }
        self.render_at(
            world,
            active_objects,
            captured,
            project,
            0,
            None,
            timeline_frame,
        );
        self.run_lua_reduce_hooks();
    }

    pub fn read_frame_rgba8(&self) -> Vec<u8> {
        let pixels = self.read_texture_f32(&self.texture, self.render_width, self.render_height);
        pixels
            .iter()
            .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_at(
        &mut self,
        world: &zexium_ecs::EcsWorld,
        active_objects: &[ActiveObject],
        captured: &CapturedObjects,
        project: &ProjectResource,
        depth: u32,
        clear_override: Option<Color>,
        timeline_frame: i32,
    ) {
        if is_device_lost() {
            return;
        }
        let mut media_frames: Vec<Option<MediaFrame>> = Vec::with_capacity(active_objects.len());
        let mut media_color_metas: Vec<zexium_media_api::ColorMeta> =
            Vec::with_capacity(active_objects.len());
        for obj in active_objects {
            let stable_id = stable_id_of(obj.kind_id);
            let is_visual = matches!(stable_id, Some(VIDEO_STABLE_ID | IMAGE_STABLE_ID));
            let tex = if is_visual {
                if let Some(src) = &obj.media_source {
                    let cache = zexium_media_runtime::cache::global();
                    media_color_metas.push(cache.color_meta_at(
                        &src.path,
                        obj.clip_instance,
                        obj.source_frame,
                    ));
                    match cache.frame_at(
                        &src.path,
                        obj.clip_instance,
                        obj.source_frame,
                        &self.device,
                        &self.queue,
                    ) {
                        Ok(texture) => Some(texture),
                        Err(err) => {
                            eprintln!(
                                "{}",
                                t!(
                                    "[Zexium] フレーム取得失敗 kind_id=%{arg0} clip_instance=%{arg4} path=%{arg1} frame=%{arg2}: %{arg3}",
                                    arg0 = format!("{}", obj.kind_id),
                                    arg1 = format!("{}", src.path.display()),
                                    arg2 = format!("{}", obj.source_frame),
                                    arg3 = format!("{err}"),
                                    arg4 = format!("{}", obj.clip_instance)
                                )
                            );
                            None
                        }
                    }
                } else {
                    media_color_metas.push(zexium_media_api::ColorMeta::default());
                    None
                }
            } else {
                media_color_metas.push(zexium_media_api::ColorMeta::default());
                let composed = match obj.compose_source {
                    Some(zexium_ecs::systems::ComposeSource::NestedScene {
                        target_scene,
                        local_frame,
                    }) => world.get_scene(target_scene).and_then(|scene| {
                        let (nested, nested_captured) =
                            zexium_ecs::systems::get_active_objects_system_at(
                                world,
                                target_scene,
                                local_frame,
                            );
                        self.render_composed_texture(
                            world,
                            &nested,
                            &nested_captured,
                            scene.width,
                            scene.height,
                            ComposeCacheKey::Scene(target_scene),
                            depth + 1,
                            None,
                            timeline_frame,
                        )
                    }),
                    Some(zexium_ecs::systems::ComposeSource::FrameBuffer {
                        controller,
                        kind: zexium_ecs::systems::FrameBufferKind::Group,
                    }) => {
                        let empty = Vec::new();
                        let objects = captured.get(&controller).unwrap_or(&empty);
                        self.render_composed_texture(
                            world,
                            objects,
                            captured,
                            self.render_width,
                            self.render_height,
                            ComposeCacheKey::FrameBuffer(controller),
                            depth + 1,
                            None,
                            timeline_frame,
                        )
                    }
                    None => None,
                };
                composed.map(MediaFrame::Rgba)
            };
            media_frames.push(tex);
        }
        let mut mold_frames: Vec<Option<Texture>> = Vec::with_capacity(active_objects.len());
        for obj in active_objects {
            let tex = match obj.clip_target {
                Some(info) => {
                    let empty = Vec::new();
                    let objects = captured.get(&info.controller).unwrap_or(&empty);
                    self.render_composed_texture(
                        world,
                        objects,
                        captured,
                        self.render_width,
                        self.render_height,
                        ComposeCacheKey::FrameBuffer(info.controller),
                        depth + 1,
                        None,
                        timeline_frame,
                    )
                }
                None => None,
            };
            mold_frames.push(tex);
        }
        let mut media_indices: Vec<Option<u32>> = Vec::with_capacity(active_objects.len());
        let mut media_next_index = 0u64;
        for ((obj, tex), color_meta) in active_objects
            .iter()
            .zip(media_frames.iter())
            .zip(media_color_metas.iter())
        {
            if tex.is_some() && media_next_index < MAX_OBJECTS {
                let index = self.write_media_uniform(media_next_index, obj, *color_meta);
                media_indices.push(Some(index));
                media_next_index += 1;
            } else {
                media_indices.push(None);
            }
        }

        let mut indices: Vec<Option<u32>> = Vec::with_capacity(active_objects.len());
        let mut next_index = 0u64;
        for obj in active_objects {
            if self.pipelines.contains_key(&obj.kind_id) && next_index < MAX_OBJECTS {
                let index = self.write_standard_uniform(next_index, obj);
                indices.push(Some(index));
                next_index += 1;
            } else {
                indices.push(None);
            }
        }

        let mut effect_pool_index: Vec<Option<usize>> = Vec::with_capacity(active_objects.len());
        {
            let mut next_pool = 0usize;
            for obj in active_objects {
                if (!obj.effects.is_empty() || obj.clip_target.is_some())
                    && next_pool < config::MAX_EFFECT_OBJECTS
                {
                    effect_pool_index.push(Some(next_pool));
                    next_pool += 1;
                } else {
                    effect_pool_index.push(None);
                }
            }
        }

        let mut text_draws: Vec<(u64, u32, usize, [f32; 16])> = Vec::new();
        {
            let mut seen: HashSet<u64> = HashSet::with_capacity(active_objects.len());
            for (obj_index, obj) in active_objects.iter().enumerate() {
                let Some(plugin) = by_kind_id(obj.kind_id) else {
                    continue;
                };
                let meta = unsafe { &*((plugin.vtable.meta)()) };
                if unsafe { meta.stable_id.try_as_str() } != Some(zexium_object_api::TEXT_STABLE_ID)
                {
                    continue;
                }
                let Some(tc) = obj.text_content.as_ref() else {
                    continue;
                };
                if media_next_index >= MAX_OBJECTS {
                    continue;
                }
                seen.insert(obj.clip_instance);
                // 時刻表示は、本文をクリップ内の時刻に置き換える。
                let elapsed = f64::from(obj.span.local_frame) / f64::from(project.fps.max(1));
                let timed = tc
                    .timer_text(elapsed)
                    .map(|text| TextContent { text, ..tc.clone() });
                let tc = timed.as_ref().unwrap_or(tc);
                let Some((tex_w, tex_h)) = self.render_text_target(obj.clip_instance, tc) else {
                    continue;
                };
                let ratio_w = tex_w as f32 / UNIT_SIZE_PX;
                let ratio_h = tex_h as f32 / UNIT_SIZE_PX;
                let mut mvp = obj.mvp;
                for i in 0..4 {
                    mvp[i] *= ratio_w;
                    mvp[4 + i] *= ratio_h;
                }
                let index = self.write_media_uniform_raw(media_next_index, &mvp, obj.opacity);
                media_next_index += 1;
                text_draws.push((obj.clip_instance, index, obj_index, mvp));
            }
            self.text_targets.retain(|k, _| seen.contains(k));
        }

        let text_draw_by_index: HashMap<usize, (u64, u32, [f32; 16])> = text_draws
            .iter()
            .map(|(clip_instance, index, obj_index, mvp)| {
                (*obj_index, (*clip_instance, *index, *mvp))
            })
            .collect();

        let clear_color = clear_override.unwrap_or(if depth == 0 {
            Color {
                r: 0.05,
                g: 0.05,
                b: 0.07,
                a: 1.0,
            }
        } else {
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }
        });

        let object_count = active_objects.len();
        let mut drawn_any = false;
        let mut idx = 0usize;
        while idx < object_count {
            if let Some(pool_idx) = effect_pool_index[idx] {
                let obj = &active_objects[idx];
                let draw_kind = if let Some(index) = indices[idx] {
                    EffectObjectDrawKind::Standard { obj, index }
                } else if let (Some(texture), Some(index)) =
                    (&media_frames[idx], media_indices[idx])
                {
                    EffectObjectDrawKind::Media {
                        texture,
                        index,
                        blend_mode: obj.blend_mode,
                    }
                } else if let Some((clip_instance, index, _)) = text_draw_by_index.get(&idx) {
                    EffectObjectDrawKind::Text {
                        clip_instance: *clip_instance,
                        index: *index,
                        blend_mode: obj.blend_mode,
                    }
                } else {
                    idx += 1;
                    continue;
                };

                let pool_tex = self.ensure_effect_object_target(pool_idx);
                let drawn_mvp = text_draw_by_index
                    .get(&idx)
                    .map_or(&obj.mvp, |(_, _, mvp)| mvp);
                let context = EffectContext {
                    span: obj.span,
                    fps: project.fps,
                    seed: obj.clip_instance as u16,
                    bounds: screen_bounds(
                        drawn_mvp,
                        self.render_width as f32,
                        self.render_height as f32,
                    ),
                };
                self.render_effect_object_offscreen(pool_idx, draw_kind);
                if !obj.effects.is_empty() {
                    self.apply_effect_chain(&pool_tex, &pool_tex, &obj.effects, context);
                }
                match obj.clip_target {
                    Some(info) => {
                        let mold_tex = mold_frames[idx].as_ref().unwrap_or(&pool_tex);
                        self.composite_clipped_object(
                            &pool_tex,
                            mold_tex,
                            info.mode,
                            info.chroma_hue,
                            info.chroma_tolerance,
                            info.blend_edge,
                            if drawn_any { None } else { Some(clear_color) },
                        );
                    }
                    None => {
                        self.composite_effect_object(
                            &pool_tex,
                            if drawn_any { None } else { Some(clear_color) },
                            obj.blend_mode,
                        );
                    }
                }
                drawn_any = true;
                idx += 1;
                continue;
            }

            let start = idx;
            while idx < object_count && effect_pool_index[idx].is_none() {
                idx += 1;
            }

            let mut encoder = self
                .device
                .create_command_encoder(Some("Render Segment Encoder"));
            {
                let mut pass = self.begin_main_pass(
                    &mut encoder,
                    "Render Pass Segment",
                    if drawn_any { None } else { Some(clear_color) },
                );
                for i in start..idx {
                    if let Some(index) = indices[i] {
                        self.draw_standard_pass(&mut pass, &active_objects[i], index);
                    }
                    if let (Some(texture), Some(index)) = (&media_frames[i], media_indices[i]) {
                        self.draw_media_pass(
                            &mut pass,
                            texture,
                            index,
                            active_objects[i].blend_mode,
                        );
                    }
                    if let Some((clip_instance, index, _)) = text_draw_by_index.get(&i) {
                        self.draw_text_pass(
                            &mut pass,
                            *clip_instance,
                            *index,
                            active_objects[i].blend_mode,
                        );
                    }
                }
            }
            self.submit(encoder);
            drawn_any = true;
        }

        if !drawn_any {
            let mut encoder = self.device.create_command_encoder(Some("Clear Encoder"));
            {
                let _pass = self.begin_main_pass(&mut encoder, "Clear Pass", Some(clear_color));
            }
            self.submit(encoder);
        }
        self.sync_texture();
    }
}
