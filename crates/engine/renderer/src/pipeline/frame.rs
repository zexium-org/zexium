//! フレーム描画（段5 sliceB: ngpu）。
//!
//! セグメント構成・エフェクト／クリップのオフスクリーン経路は
//! 従来どおり。mediaフレームは境界ブリッジ経由でngpuテクスチャ化し、
//! テキストはtext.rsがngpuテクスチャ化する。

use super::composite::Depth;
use super::extrude::Extrusion;
use super::plugin_effect::{EffectContext, screen, screen_bounds};
use super::prepare::Prepared;
use super::shaders::EffectObjectDrawKind;
use super::{
    ActiveObject, CapturedObjects, Color, ProjectResource, RenderEngine, Texture, UNIT_SIZE_PX,
    by_kind_id, encoder, is_device_lost,
};
use zexium_foundation::num::real_u32;

/// 1 回の合成に共通する情報。
#[derive(Clone, Copy)]
pub(super) struct Scope<'a> {
    pub world: &'a zexium_ecs::EcsWorld,
    pub captured: &'a CapturedObjects,
    pub timeline_frame: i32,
    /// 入れ子の段数。0 は画面。
    pub depth: u32,
}

impl Scope<'_> {
    pub(super) const fn nested(self) -> Self {
        Self {
            depth: self.depth.saturating_add(1),
            ..self
        }
    }

    /// 画面は背景色で、入れ子の合成は透明で消す。
    const fn clear_color(&self) -> Color {
        let [r, g, b, a] = if self.depth == 0 {
            [0.05, 0.05, 0.07, 1.0]
        } else {
            [0.0; 4]
        };
        Color { r, g, b, a }
    }
}

impl<'d> RenderEngine<'d> {
    pub fn render(
        &mut self,
        world: &zexium_ecs::EcsWorld,
        active_objects: &[ActiveObject],
        captured: &CapturedObjects,
        project: &ProjectResource,
    ) {
        self.scene_texture_cache.clear();
        // 前のフレームで描かなかった立体は捨てる。
        self.solids
            .retain(|_, solid| std::mem::take(&mut solid.drawn));
        if self.solids.is_empty() {
            self.extrude_target = None;
        }
        self.drain_hot_reload_events();
        let scope = Scope {
            world,
            captured,
            timeline_frame: world.current_frame(),
            depth: 0,
        };
        self.render_at(scope, active_objects, project);
    }

    #[must_use]
    pub fn read_frame_rgba8(&self) -> Vec<u8> {
        let pixels = self.read_texture_f32(&self.texture, self.render_width, self.render_height);
        pixels.iter().map(|&v| super::to_byte(v)).collect()
    }

    pub(super) fn render_at(
        &mut self,
        scope: Scope<'_>,
        objects: &[ActiveObject],
        project: &ProjectResource,
    ) {
        if is_device_lost() {
            return;
        }
        let prepared = self.prepare(scope, objects, project);
        // 画面を消すのは、最初に描くときだけ。
        let mut clear = Some(scope.clear_color());
        // 描き先を持つオブジェクトは 1 つずつ、他は連続する分をまとめて描く。
        for group in prepared.chunk_by(|a, b| a.pool.is_none() && b.pool.is_none()) {
            match group {
                [
                    item @ Prepared {
                        pool: Some(pool), ..
                    },
                ] => {
                    if self.draw_effect_object(item, *pool, project.fps, clear) {
                        clear = None;
                    }
                }
                _ => self.draw_segment(group, clear.take()),
            }
        }
        if clear.is_some() {
            self.draw_segment(&[], clear);
        }
        self.sync_texture();
    }

    fn draw_segment(&self, items: &[Prepared<'d, '_>], clear: Option<Color>) {
        let mut encoder = encoder(&self.device, "Render Segment Encoder");
        {
            // 最初のパイプライン設定で typestate を進める。描画ごとに張り替える。
            let Some(first) = self.media_pipeline.first() else {
                return;
            };
            let mut pass = self
                .begin_main_pass(&mut encoder, "Render Pass Segment", clear)
                .set_pipeline(first);
            for item in items {
                if let Some(index) = item.standard {
                    pass = self.draw_standard_pass(pass, item.obj, index);
                }
                if let (Some(texture), Some(index)) = (&item.frame, item.media) {
                    pass = self.draw_media_pass(pass, texture, index, item.obj.blend_mode);
                }
                if let Some(draw) = &item.raster {
                    pass = self.draw_text_pass(
                        pass,
                        draw.clip_instance,
                        draw.index,
                        item.obj.blend_mode,
                    );
                }
            }
            drop(pass);
        }
        self.submit(encoder);
    }

    /// 1 つを専用の描き先へ描き、エフェクトを掛けて合成する。描く内容がなければ false。
    fn draw_effect_object(
        &mut self,
        item: &Prepared<'d, '_>,
        pool: usize,
        fps: u32,
        clear: Option<Color>,
    ) -> bool {
        let obj = item.obj;
        let draw_kind = if let Some(index) = item.standard {
            EffectObjectDrawKind::Standard { obj, index }
        } else if let (Some(texture), Some(index)) = (&item.frame, item.media) {
            EffectObjectDrawKind::Media {
                texture,
                index,
                blend_mode: obj.blend_mode,
            }
        } else if let Some(draw) = &item.raster {
            EffectObjectDrawKind::Raster {
                clip_instance: draw.clip_instance,
                index: draw.index,
                blend_mode: obj.blend_mode,
            }
        } else {
            return false;
        };

        let Ok(pool_tex) = self
            .ensure_effect_object_target(pool)
            .inspect_err(|error| eprintln!("[Zexium] {error}"))
        else {
            return false;
        };
        self.render_effect_object_offscreen(pool, &draw_kind);
        let (placed, per_pixel) = self.apply_object_effects(item, pool, &pool_tex, fps);
        let Some(target) = self.effect_object_pool.get(pool) else {
            return false;
        };
        let depth = Depth::new(target, &placed, per_pixel);
        match &obj.clip_target {
            Some(info) => {
                let mold = item.mold.as_ref().unwrap_or(&pool_tex);
                self.composite_clipped_object(&pool_tex, mold, info, depth, clear, obj.blend_mode);
            }
            None => self.composite_effect_object(&pool_tex, depth, clear, obj.blend_mode),
        }
        true
    }

    /// エフェクトを掛け、合成する面の行列と、画素ごとの深度の有無を返す。
    fn apply_object_effects(
        &mut self,
        item: &Prepared<'d, '_>,
        pool: usize,
        pool_tex: &Texture<'d>,
        fps: u32,
    ) -> ([f32; 16], bool) {
        let obj = item.obj;
        let [width, height] = [self.render_width, self.render_height].map(real_u32);
        let drawn_mvp = item.raster.map_or(item.mvp, |draw| draw.mvp);
        let context = EffectContext {
            span: obj.span,
            fps,
            // 乱数の種は、クリップ番号の下位 16 ビット。
            seed: u16::try_from(obj.clip_instance & u64::from(u16::MAX)).unwrap_or(0),
            usage: self.usage,
            bounds: screen_bounds(&drawn_mvp, width, height),
            // 図形は単位矩形の外へも描く。画像とテキストは矩形の中だけ。
            drawn: if item.standard.is_some() {
                screen(width, height)
            } else {
                screen_bounds(&drawn_mvp, width, height)
            },
        };
        let Some(lazy) = obj.lazy else {
            if !obj.effects.is_empty() {
                self.apply_effect_chain(pool_tex, pool_tex, &obj.effects, context);
            }
            return (drawn_mvp, item.standard.is_some());
        };
        let placed = |base: [f32; 16]| {
            item.raster.map_or_else(
                || anchored(obj, base, frame_size(item.frame.as_ref())),
                |draw| anchored(obj, text_mvp(base, draw.size), draw.size),
            )
        };
        let (baked, last) = (placed(lazy.baked), placed(obj.mvp));
        let (before, after) = obj.effects.split_at(lazy.at.min(obj.effects.len()));
        if !before.is_empty() {
            self.apply_effect_chain(pool_tex, pool_tex, before, context);
        }
        // 立体化は配置を済ませて画面の画像にするので、後のエフェクトは画面上で掛ける。
        let mut per_pixel = false;
        let placement = if let Some(extrusion) = extrusion(obj, lazy.at) {
            per_pixel = self.extrude(
                obj.clip_instance,
                pool,
                pool_tex,
                &drawn_mvp,
                &last,
                &extrusion,
            );
            last
        } else {
            self.warp_placement(pool_tex, &drawn_mvp, &baked);
            baked
        };
        if !after.is_empty() {
            let bounds = screen_bounds(&placement, width, height);
            let context = EffectContext {
                bounds,
                // 立体は矩形の外へも写る。
                drawn: if per_pixel || item.standard.is_some() {
                    screen(width, height)
                } else {
                    bounds
                },
                ..context
            };
            self.apply_effect_chain(pool_tex, pool_tex, after, context);
        }
        self.warp_placement(pool_tex, &placement, &last);
        (last, per_pixel)
    }
}

/// 画像の画素数。画像を持たない図形はオブジェクトの 1 単位。
pub(super) fn frame_size(frame: Option<&Texture<'_>>) -> [f32; 2] {
    frame.map_or([UNIT_SIZE_PX; 2], |texture| {
        [texture.width(), texture.height()].map(real_u32)
    })
}

/// テキストの行列は、画像の画素数に合わせて拡大する。
pub(super) fn text_mvp(mut mvp: [f32; 16], [width, height]: [f32; 2]) -> [f32; 16] {
    let (x, rest) = mvp.split_at_mut(4);
    let (y, _) = rest.split_at_mut(4);
    for (column, side) in [(x, width), (y, height)] {
        for v in column {
            *v *= side / UNIT_SIZE_PX;
        }
    }
    mvp
}

pub(super) fn anchored(obj: &ActiveObject, mut mvp: [f32; 16], size: [f32; 2]) -> [f32; 16] {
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

pub(super) fn is_text(obj: &ActiveObject) -> bool {
    by_kind_id(obj.kind_id).is_some_and(|plugin| {
        // Safety: `meta` はプラグインの静的な記述を指す。
        let meta = unsafe { &*((plugin.vtable.meta)()) };
        // Safety: `stable_id` はプラグインが生きる間有効な文字列。
        let id = unsafe { meta.stable_id.try_as_str() };
        id == Some(zexium_object_api::TEXT_STABLE_ID)
    })
}
