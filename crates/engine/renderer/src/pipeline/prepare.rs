//! 合成の前に、各オブジェクトの画像と uniform を揃える。

use super::frame::{Scope, anchored, frame_size, is_text, text_mvp};
use super::spectrum::spectrum_shape;
use super::{
    ActiveObject, ComposeCacheKey, HashSet, IMAGE_STABLE_ID, MAX_OBJECTS, MediaFrame,
    ProjectResource, RenderEngine, Texture, VIDEO_STABLE_ID, config, stable_id_of,
};
use zexium_foundation::components::TextContent;
use zexium_foundation::num::real_u32;
use zexium_media_api::ColorMeta;

/// 描画に使う値を揃えたオブジェクト。
pub(super) struct Prepared<'a> {
    pub obj: &'a ActiveObject,
    /// 動画・画像・合成結果。
    pub frame: Option<MediaFrame>,
    /// 型抜きに使う画像。
    pub mold: Option<Texture>,
    /// 基準点を反映した行列。
    pub mvp: [f32; 16],
    pub media: Option<u32>,
    pub standard: Option<u32>,
    pub raster: Option<RasterDraw>,
    /// エフェクトや型抜きを掛けるための、描き先の番号。
    pub pool: Option<usize>,
}

/// テキストやスペクトラムの画像を描く情報。
#[derive(Clone, Copy)]
pub(super) struct RasterDraw {
    pub clip_instance: u64,
    pub index: u32,
    pub mvp: [f32; 16],
    pub size: [f32; 2],
}

/// uniform の番号を順に払い出す。
#[derive(Default)]
struct Slots(u32);

impl Slots {
    fn available(&self) -> bool {
        u64::from(self.0) < MAX_OBJECTS
    }

    fn take(&mut self) -> Option<u32> {
        let slot = self.available().then_some(self.0)?;
        self.0 = self.0.saturating_add(1);
        Some(slot)
    }
}

impl RenderEngine {
    /// 入れ子の合成を済ませてから、uniform を書き込む。
    pub(super) fn prepare<'a>(
        &mut self,
        scope: Scope<'_>,
        objects: &'a [ActiveObject],
        project: &ProjectResource,
    ) -> Vec<Prepared<'a>> {
        let frames: Vec<(Option<MediaFrame>, ColorMeta)> = objects
            .iter()
            .map(|obj| self.source_frame(scope, obj))
            .collect();
        let molds: Vec<Option<Texture>> = objects
            .iter()
            .map(|obj| self.mold_frame(scope, obj))
            .collect();

        let mut media_slots = Slots::default();
        let mut standard_slots = Slots::default();
        let mut pools = 0..config::MAX_EFFECT_OBJECTS;
        let mut prepared: Vec<Prepared<'a>> = objects
            .iter()
            .zip(frames)
            .zip(molds)
            .map(|((obj, (frame, color_meta)), mold)| {
                // 外接矩形の大きさが分かるここで、基準点を行列へ反映する。遅延描画は配置前の行列で描く。
                let base = obj.lazy.map_or(obj.mvp, |lazy| lazy.source);
                let mvp = anchored(obj, base, frame_size(frame.as_ref()));
                let media = frame
                    .as_ref()
                    .and_then(|_| media_slots.take())
                    .inspect(|&index| self.write_media_uniform(index, obj, &mvp, color_meta));
                let standard = (self.pipelines.contains_key(&obj.kind_id)
                    && spectrum_shape(obj.shape_params.as_ref()).is_none())
                .then(|| standard_slots.take())
                .flatten()
                .inspect(|&index| self.write_standard_uniform(index, obj, &mvp));
                let pool = (!obj.effects.is_empty() || obj.clip_target.is_some())
                    .then(|| pools.next())
                    .flatten();
                Prepared {
                    obj,
                    frame,
                    mold,
                    mvp,
                    media,
                    standard,
                    raster: None,
                    pool,
                }
            })
            .collect();

        // テキストとスペクトラムは、画像と同じ uniform の列を使う。
        let mut seen: HashSet<u64> = HashSet::with_capacity(objects.len());
        for item in &mut prepared {
            if !media_slots.available() {
                break;
            }
            let Some(size) = self.render_raster(scope, item.obj, project) else {
                continue;
            };
            let Some(index) = media_slots.take() else {
                break;
            };
            seen.insert(item.obj.clip_instance);
            let base = item.obj.lazy.map_or(item.obj.mvp, |lazy| lazy.source);
            let mvp = anchored(item.obj, text_mvp(base, size), size);
            self.write_media_uniform_raw(index, &mvp, item.obj.opacity);
            item.raster = Some(RasterDraw {
                clip_instance: item.obj.clip_instance,
                index,
                mvp,
                size,
            });
        }
        self.raster_targets.retain(|k, _| seen.contains(k));
        prepared
    }

    /// テキストやスペクトラムを画像にして、その画素数を返す。
    fn render_raster(
        &mut self,
        scope: Scope<'_>,
        obj: &ActiveObject,
        project: &ProjectResource,
    ) -> Option<[f32; 2]> {
        let (width, height) = if let Some(shape) = spectrum_shape(obj.shape_params.as_ref()) {
            self.render_spectrum_target(
                scope.world,
                scope.timeline_frame,
                obj.clip_instance,
                shape,
            )?
        } else if is_text(obj) {
            let tc = obj.text_content.as_ref()?;
            // 時刻表示は、本文をクリップ内の時刻に置き換える。
            let elapsed = f64::from(obj.span.local_frame) / f64::from(project.fps.max(1));
            let timed = tc
                .timer_text(elapsed)
                .map(|text| TextContent { text, ..tc.clone() });
            self.render_text_target(obj.clip_instance, timed.as_ref().unwrap_or(tc))?
        } else {
            return None;
        };
        Some([width, height].map(real_u32))
    }

    /// オブジェクトが画像として持つ内容。
    fn source_frame(
        &mut self,
        scope: Scope<'_>,
        obj: &ActiveObject,
    ) -> (Option<MediaFrame>, ColorMeta) {
        let stable_id = stable_id_of(obj.kind_id);
        if matches!(stable_id, Some(VIDEO_STABLE_ID | IMAGE_STABLE_ID)) {
            return self.media_frame(obj);
        }
        let composed = match obj.compose_source {
            Some(zexium_ecs::systems::ComposeSource::NestedScene {
                target_scene,
                local_frame,
            }) => scope.world.get_scene(target_scene).and_then(|scene| {
                let (nested, nested_captured) = zexium_ecs::systems::get_active_objects_system_at(
                    scope.world,
                    target_scene,
                    local_frame,
                );
                let nested_scope = Scope {
                    captured: &nested_captured,
                    ..scope.nested()
                };
                self.render_composed_texture(
                    nested_scope,
                    &nested,
                    [scene.width, scene.height],
                    ComposeCacheKey::Scene(target_scene),
                )
            }),
            Some(zexium_ecs::systems::ComposeSource::FrameBuffer {
                controller,
                kind: zexium_ecs::systems::FrameBufferKind::Group,
            }) => {
                let objects = scope
                    .captured
                    .get(&controller)
                    .map_or(&[][..], Vec::as_slice);
                if stable_id == Some(zexium_object_api::RAY_TRACING_STABLE_ID) {
                    self.render_ray_traced(scope, obj, objects)
                } else {
                    self.render_composed_texture(
                        scope.nested(),
                        objects,
                        [self.render_width, self.render_height],
                        ComposeCacheKey::FrameBuffer(controller),
                    )
                }
            }
            None => None,
        };
        (composed.map(MediaFrame::Rgba), ColorMeta::default())
    }

    fn media_frame(&self, obj: &ActiveObject) -> (Option<MediaFrame>, ColorMeta) {
        let Some(src) = &obj.media_source else {
            return (None, ColorMeta::default());
        };
        let cache = zexium_media_runtime::cache::global();
        let color_meta = cache.color_meta_at(&src.path, obj.clip_instance, obj.source_frame);
        let frame = cache
            .frame_at(
                &src.path,
                obj.clip_instance,
                obj.source_frame,
                &self.device,
                &self.queue,
            )
            .inspect_err(|err| {
                eprintln!(
                    "{}",
                    t!(
                        "[Zexium] フレーム取得失敗 kind_id=%{arg0} clip_instance=%{arg4} path=%{arg1} frame=%{arg2}: %{arg3}",
                        arg0 = format!("{}", obj.kind_id),
                        arg1 = format!("{}", src.path.display()),
                        arg2 = format!("{}", obj.source_frame),
                        arg3 = err.clone(),
                        arg4 = format!("{}", obj.clip_instance)
                    )
                );
            })
            .ok();
        (frame, color_meta)
    }

    fn mold_frame(&mut self, scope: Scope<'_>, obj: &ActiveObject) -> Option<Texture> {
        let info = obj.clip_target?;
        let objects = scope
            .captured
            .get(&info.controller)
            .map_or(&[][..], Vec::as_slice);
        self.render_composed_texture(
            scope.nested(),
            objects,
            [self.render_width, self.render_height],
            ComposeCacheKey::FrameBuffer(info.controller),
        )
    }
}
