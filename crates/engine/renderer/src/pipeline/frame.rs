//! フレーム描画（段5 sliceB: ngpu）。
//!
//! セグメント構成・エフェクト／クリップのオフスクリーン経路は
//! 従来どおり。mediaフレームは境界ブリッジ経由でngpuテクスチャ化し、
//! テキストはtext.rsがngpuテクスチャ化する。

use super::extrude::Extrusion;
use super::plugin_effect::{EffectContext, screen_bounds};
use super::shaders::EffectObjectDrawKind;
use super::spectrum::spectrum_shape;
use super::*;
use zexium_foundation::components::TextContent;
use zexium_foundation::num::real;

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
        // 前のフレームで描かなかった立体は捨てる。
        self.solids
            .retain(|_, solid| std::mem::take(&mut solid.drawn));
        self.drain_hot_reload_events();
        self.render_at(
            world,
            active_objects,
            captured,
            project,
            0,
            None,
            timeline_frame,
        );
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
                        if stable_id == Some(zexium_object_api::RAY_TRACING_STABLE_ID) {
                            self.render_ray_traced(
                                world,
                                obj,
                                objects,
                                captured,
                                depth,
                                timeline_frame,
                            )
                        } else {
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
        // 外接矩形の大きさが分かるここで、基準点を行列へ反映する。遅延描画は配置前の行列で描く。
        let drawn: Vec<[f32; 16]> = active_objects
            .iter()
            .zip(&media_frames)
            .map(|(obj, frame)| {
                let base = obj.lazy.map_or(obj.mvp, |lazy| lazy.source);
                anchored(obj, base, frame_size(frame.as_ref()))
            })
            .collect();
        let mut media_indices: Vec<Option<u32>> = Vec::with_capacity(active_objects.len());
        let mut media_next_index = 0u64;
        for (((obj, tex), color_meta), mvp) in active_objects
            .iter()
            .zip(media_frames.iter())
            .zip(media_color_metas.iter())
            .zip(&drawn)
        {
            if tex.is_some() && media_next_index < MAX_OBJECTS {
                let index = self.write_media_uniform(media_next_index, obj, mvp, *color_meta);
                media_indices.push(Some(index));
                media_next_index += 1;
            } else {
                media_indices.push(None);
            }
        }

        let mut indices: Vec<Option<u32>> = Vec::with_capacity(active_objects.len());
        let mut next_index = 0u64;
        for (obj, mvp) in active_objects.iter().zip(&drawn) {
            if self.pipelines.contains_key(&obj.kind_id)
                && spectrum_shape(obj.shape_params.as_ref()).is_none()
                && next_index < MAX_OBJECTS
            {
                let index = self.write_standard_uniform(next_index, obj, mvp);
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

        let mut raster_draws: Vec<(usize, RasterDraw)> = Vec::new();
        {
            let mut seen: HashSet<u64> = HashSet::with_capacity(active_objects.len());
            for (obj_index, obj) in active_objects.iter().enumerate() {
                if media_next_index >= MAX_OBJECTS {
                    continue;
                }
                let drawn_size = if let Some(shape) = spectrum_shape(obj.shape_params.as_ref()) {
                    self.render_spectrum_target(world, timeline_frame, obj.clip_instance, shape)
                } else if is_text(obj) {
                    obj.text_content.as_ref().and_then(|tc| {
                        // 時刻表示は、本文をクリップ内の時刻に置き換える。
                        let elapsed =
                            f64::from(obj.span.local_frame) / f64::from(project.fps.max(1));
                        let timed = tc
                            .timer_text(elapsed)
                            .map(|text| TextContent { text, ..tc.clone() });
                        self.render_text_target(obj.clip_instance, timed.as_ref().unwrap_or(tc))
                    })
                } else {
                    None
                };
                let Some((tex_w, tex_h)) = drawn_size else {
                    continue;
                };
                seen.insert(obj.clip_instance);
                let size =
                    [tex_w, tex_h].map(|side| real(usize::try_from(side).unwrap_or(usize::MAX)));
                let base = obj.lazy.map_or(obj.mvp, |lazy| lazy.source);
                let mvp = anchored(obj, text_mvp(base, size), size);
                let index = self.write_media_uniform_raw(media_next_index, &mvp, obj.opacity);
                media_next_index += 1;
                raster_draws.push((
                    obj_index,
                    RasterDraw {
                        clip_instance: obj.clip_instance,
                        index,
                        mvp,
                        size,
                    },
                ));
            }
            self.raster_targets.retain(|k, _| seen.contains(k));
        }

        let raster_draw_by_index: HashMap<usize, RasterDraw> = raster_draws.into_iter().collect();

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
                } else if let Some(draw) = raster_draw_by_index.get(&idx) {
                    EffectObjectDrawKind::Raster {
                        clip_instance: draw.clip_instance,
                        index: draw.index,
                        blend_mode: obj.blend_mode,
                    }
                } else {
                    idx += 1;
                    continue;
                };

                let pool_tex = self.ensure_effect_object_target(pool_idx);
                let text = raster_draw_by_index.get(&idx);
                let unplaced = drawn.get(idx).copied().unwrap_or(obj.mvp);
                let drawn_mvp = text.map_or(unplaced, |draw| draw.mvp);
                let size = [self.render_width, self.render_height]
                    .map(|side| real(usize::try_from(side).unwrap_or(usize::MAX)));
                let context = EffectContext {
                    span: obj.span,
                    fps: project.fps,
                    seed: obj.clip_instance as u16,
                    usage: self.usage,
                    bounds: screen_bounds(&drawn_mvp, size[0], size[1]),
                };
                self.render_effect_object_offscreen(pool_idx, draw_kind);
                if let Some(lazy) = obj.lazy {
                    let placed = |base: [f32; 16]| {
                        if let Some(draw) = text {
                            return anchored(obj, text_mvp(base, draw.size), draw.size);
                        }
                        let frame = media_frames.get(idx).and_then(Option::as_ref);
                        anchored(obj, base, frame_size(frame))
                    };
                    let (baked, last) = (placed(lazy.baked), placed(obj.mvp));
                    let (before, after) = obj.effects.split_at(lazy.at.min(obj.effects.len()));
                    if !before.is_empty() {
                        self.apply_effect_chain(&pool_tex, &pool_tex, before, context);
                    }
                    let extrusion = extrusion(obj, lazy.at);
                    // 立体化は配置を済ませて画面の画像にするので、後のエフェクトは画面上で掛ける。
                    let placement = if let Some(extrusion) = &extrusion {
                        self.extrude(obj.clip_instance, &pool_tex, &drawn_mvp, &last, extrusion);
                        last
                    } else {
                        self.warp_placement(&pool_tex, &drawn_mvp, &baked);
                        baked
                    };
                    if !after.is_empty() {
                        let context = EffectContext {
                            bounds: screen_bounds(&placement, size[0], size[1]),
                            ..context
                        };
                        self.apply_effect_chain(&pool_tex, &pool_tex, after, context);
                    }
                    self.warp_placement(&pool_tex, &placement, &last);
                } else if !obj.effects.is_empty() {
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
                            obj.blend_mode,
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
                    if let Some(draw) = raster_draw_by_index.get(&i) {
                        self.draw_text_pass(
                            &mut pass,
                            draw.clip_instance,
                            draw.index,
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

/// テキストやスペクトラムの画像を描く情報。
#[derive(Clone, Copy)]
struct RasterDraw {
    clip_instance: u64,
    index: u32,
    mvp: [f32; 16],
    size: [f32; 2],
}

/// 画像の画素数。画像を持たない図形はオブジェクトの 1 単位。
fn frame_size(frame: Option<&MediaFrame>) -> [f32; 2] {
    let size = |texture: &Texture| {
        [texture.width(), texture.height()]
            .map(|side| real(usize::try_from(side).unwrap_or(usize::MAX)))
    };
    match frame {
        Some(MediaFrame::Rgba(texture)) => size(texture),
        Some(MediaFrame::Planar { y, .. }) => size(y),
        None => [UNIT_SIZE_PX; 2],
    }
}

/// テキストの行列は、画像の画素数に合わせて拡大する。
fn text_mvp(mut mvp: [f32; 16], [width, height]: [f32; 2]) -> [f32; 16] {
    let (x, rest) = mvp.split_at_mut(4);
    let (y, _) = rest.split_at_mut(4);
    for (column, side) in [(x, width), (y, height)] {
        for v in column {
            *v *= side / UNIT_SIZE_PX;
        }
    }
    mvp
}

fn anchored(obj: &ActiveObject, mut mvp: [f32; 16], size: [f32; 2]) -> [f32; 16] {
    obj.anchor.apply(&mut mvp, &obj.view_projection, size);
    mvp
}

/// `at` のエフェクトが押し出しなら、その指定。
fn extrusion(obj: &ActiveObject, at: usize) -> Option<Extrusion> {
    let (id, params) = obj.effects.get(at)?;
    (id == "extrude").then(|| {
        let values = zexium_ecs::systems::numeric_params(params);
        let get = |key: &str, default| values.get(key).copied().unwrap_or(default);
        Extrusion {
            depth: get("depth", 50.0),
            shade: get("side", 0.6),
            opacity: obj.opacity,
        }
    })
}

fn is_text(obj: &ActiveObject) -> bool {
    by_kind_id(obj.kind_id).is_some_and(|plugin| {
        // Safety: `meta` はプラグインの静的な記述を指す。
        let meta = unsafe { &*((plugin.vtable.meta)()) };
        // Safety: `stable_id` はプラグインが生きる間有効な文字列。
        let id = unsafe { meta.stable_id.try_as_str() };
        id == Some(zexium_object_api::TEXT_STABLE_ID)
    })
}
