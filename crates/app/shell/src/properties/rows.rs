//! 行の組み立てと、オブジェクトの項目。

use super::write::scene_candidates;
use super::{
    BLEND_MODES, BODY_H, GAP, HEADER, NAME_W, PICKER_H, Param, ROW, Rows, channels, color_ends,
    keys, object_track, owner, param, span, spec,
};
use crate::color::to_hex;
use crate::command::Command;
use crate::control::{Choice, Painter, Target};
use crate::timeline::clip_name;
use crate::widgets::ColorDrag;
use contixion::widgets::view::View;
use zexium_actions::TrackRef;
use zexium_ecs::object_schema::{
    AUDIO_SCHEMA, CLIP_TARGET_SCHEMA, ColorParamSchema, GROUP_CONTROL_SCHEMA, SHAPE_COLOR_SCHEMA,
    SHAPE_SCHEMA, TEXT_COLOR_SCHEMA, TEXT_SCHEMA, TRANSFORM_SCHEMA,
};
use zexium_foundation::num;
use zexium_infra::localization::tr;

impl Rows<'_, '_> {
    pub(super) fn row(&mut self, h: f32, build: impl FnOnce(&mut Painter, f32) -> View) {
        let row = build(self.painter, self.width);
        self.lines.push(View::boxed().size(self.width, h).with(row));
    }

    pub(super) fn caption(&mut self, text: String) {
        self.row(ROW, |p, w| p.caption(text, [w, ROW]));
    }

    /// 見出し。開いていれば `true`。
    pub(super) fn header(&mut self, key: &str, title: String) -> bool {
        let open = !self.closed.contains(key);
        self.row(HEADER, |p, w| {
            let style = p.style;
            let header = p.disclosure(key.to_owned(), title, open, style.text());
            View::row()
                .size(w, HEADER)
                .fill(style.raised())
                .radius(3.0)
                .align_center()
                .pad_x(6.0)
                .with(header)
        });
        open
    }

    pub(super) fn labeled(
        &mut self,
        label: String,
        build: impl FnOnce(&mut Painter, [f32; 2]) -> View,
    ) {
        self.row(ROW, |p, w| {
            View::row()
                .size(w, ROW)
                .with(p.caption(label, [NAME_W, ROW]))
                .with(build(p, [w - NAME_W, ROW]))
        });
    }

    pub(super) fn object(&mut self, id: usize) {
        let world = self.world;
        let project = world.get_project();
        let stage = [num::real_u32(project.width), num::real_u32(project.height)];
        self.source(id);
        if world.get_transform(id).is_some() && self.header("transform", tr("変形")) {
            self.schema(id, TRANSFORM_SCHEMA, stage);
        }
        if let Some(text) = world.get_text(id)
            && self.header("text", tr("テキスト"))
        {
            let body = Param::Body(id);
            self.row(BODY_H, |p, w| {
                p.multiline(body, text.text.clone(), [w, BODY_H])
            });
            let fonts = text.font_family_stack.join(", ");
            self.labeled(tr("フォント"), |p, size| {
                p.text(param(Param::Fonts(id)), fonts, size)
            });
            self.schema(id, TEXT_SCHEMA, stage);
            self.colors(id, TEXT_COLOR_SCHEMA);
        }
        if world.get_shape(id).is_some() && self.header("shape", tr("図形")) {
            self.schema(id, SHAPE_SCHEMA, stage);
            self.colors(id, SHAPE_COLOR_SCHEMA);
        }
        if world.is_audio_object(id) && self.header("audio", tr("オーディオ")) {
            self.schema(id, AUDIO_SCHEMA, stage);
        }
        let ray_tracing = world.is_ray_tracing_object(id);
        let title = if ray_tracing {
            tr("レイトレーシング")
        } else {
            tr("グループ制御")
        };
        if let Some(control) = world.get_group_control(id)
            && self.header("group", title)
        {
            // レイトレーシングは対象を常に取り込んで隠すため、その 2 項目を出さない。
            let hidden = if ray_tracing { 2..4 } else { 0..0 };
            for schema in [
                GROUP_CONTROL_SCHEMA.get(..hidden.start).unwrap_or_default(),
                GROUP_CONTROL_SCHEMA.get(hidden.end..).unwrap_or_default(),
            ] {
                self.plain(schema, stage, &control, |key| Param::Group { id, key });
            }
        }
        if !world.is_audio_object(id) && self.header("compositing", tr("合成")) {
            let mode = format!("{:?}", world.blend_mode_of(id));
            let choice = Choice {
                options: BLEND_MODES.map(tr).to_vec(),
                selected: BLEND_MODES
                    .iter()
                    .position(|name| *name == mode)
                    .unwrap_or(0),
            };
            self.labeled(tr("合成モード"), |p, size| {
                p.choice(param(Param::Blend(id)), choice, size)
            });
            let target = world.get_clip_target(id);
            let schema = if target.enabled {
                CLIP_TARGET_SCHEMA
            } else {
                CLIP_TARGET_SCHEMA.get(..1).unwrap_or_default()
            };
            self.plain(schema, stage, &target, |key| Param::ClipTarget { id, key });
            self.links(id);
        }
        if self.header("remap", tr("タイムリマップ")) {
            self.time_remap(id);
        }
        self.effects(id);
        if world.is_audio_object(id) {
            self.plugins(id);
        }
    }

    /// 素材ファイルか参照シーン。
    fn source(&mut self, id: usize) {
        let world = self.world;
        let media = world.media_source_of(id);
        let scene = world.scene_target_of(id);
        if (media.is_none() && scene.is_none()) || !self.header("source", tr("ソース")) {
            return;
        }
        if let Some(media) = media {
            let path = media.path.display().to_string();
            self.labeled(tr("ファイル"), |p, size| {
                p.file(param(Param::MediaPath(id)), path, false, size)
            });
        }
        if let Some(target) = scene {
            let candidates = scene_candidates(world);
            let choice = Choice {
                options: candidates
                    .iter()
                    .filter_map(|&id| world.get_scene(id).map(|scene| scene.name))
                    .collect(),
                selected: candidates.iter().position(|&id| id == target).unwrap_or(0),
            };
            self.labeled(tr("シーン"), |p, size| {
                p.choice(param(Param::SceneTarget(id)), choice, size)
            });
        }
    }

    /// 親とトラックマット。指定できる相手がある場合だけ出す。
    fn links(&mut self, id: usize) {
        let world = self.world;
        let parent = world.parent_of(id);
        self.link(
            tr("親"),
            Param::Parent(id),
            &world.parent_candidates(id),
            parent,
        );
        let matte = world.track_matte_of(id);
        self.link(
            tr("トラックマット"),
            Param::Matte(id),
            &world.matte_candidates(id),
            matte.map(|matte| matte.source),
        );
        if let Some(matte) = matte {
            let choice = Choice {
                options: ["アルファ", "アルファ反転", "輝度", "輝度反転"]
                    .map(tr)
                    .to_vec(),
                selected: matte.mode as usize,
            };
            self.labeled(tr("マットの種類"), |p, size| {
                p.choice(param(Param::MatteMode(id)), choice, size)
            });
        }
    }

    fn link(&mut self, label: String, target: Param, candidates: &[usize], current: Option<usize>) {
        if candidates.is_empty() && current.is_none() {
            return;
        }
        let world = self.world;
        let objects = world.get_timeline_objects();
        let names = candidates.iter().filter_map(|&id| {
            let object = objects
                .iter()
                .find(|object| usize::try_from(object.id) == Ok(id))?;
            let name = clip_name(world, id, object);
            Some(format!("{name} ({} {})", tr("レイヤー"), object.layer + 1))
        });
        let choice = Choice {
            options: std::iter::once(tr("なし")).chain(names).collect(),
            selected: current
                .and_then(|current| candidates.iter().position(|&id| id == current))
                .map_or(0, |index| index + 1),
        };
        self.labeled(label, |p, size| p.choice(param(target), choice, size));
    }

    fn colors(&mut self, id: usize, schema: &[ColorParamSchema]) {
        for color in schema {
            self.color(object_track(id, color.keys[0]), tr(color.label));
        }
    }

    /// 開始色・名前 (イージング)・終了色の行。見本を押すと下へ選択欄が開く。
    pub(super) fn color(&mut self, red: TrackRef, label: String) {
        let world = self.world;
        let Some((start, end)) = color_ends(world, &red) else {
            return;
        };
        self.row(ROW, |p, w| {
            let side = [(w - NAME_W) / 2.0 - 4.0, ROW];
            let pick = |end| Command::PickColor {
                target: red.clone(),
                end,
            };
            let from = p.swatch(start, pick(false), side);
            let to = p.swatch(end.unwrap_or(start), pick(true), side);
            let name = p.button(
                label,
                Command::EasingMenu(red.clone()),
                [NAME_W, ROW],
                end.is_some(),
            );
            View::row()
                .size(w, ROW)
                .gap(4.0)
                .with(from)
                .with(name)
                .with(to.opacity(if end.is_some() { 1.0 } else { 0.45 }))
        });
        let keys = keys(world, &red);
        if let (2.., Some(span)) = (keys.len(), span(world, owner(&red))) {
            self.track(&red, &keys, span);
        }
        let Some(open) = self.picker.as_mut().filter(|open| open.red == red) else {
            return;
        };
        let at_end = open.end;
        let color = if at_end { end.unwrap_or(start) } else { start };
        let [r, g, b, alpha] = color;
        open.hsv = open.hsv.matching([r, g, b]);
        let drag = ColorDrag {
            target: Target::Param {
                param: Param::Color(red.clone()),
                end: at_end,
            },
            hsv: open.hsv,
            alpha,
        };
        self.picker_rows(red, at_end, color, drag);
    }

    /// 彩度と明度の面、色相の帯、不透明度と 16 進表記。
    fn picker_rows(&mut self, red: TrackRef, end: bool, color: [f32; 4], drag: ColorDrag) {
        let area = drag.clone();
        self.row(PICKER_H, |p, _| p.color_area(area));
        self.row(ROW + GAP, |p, _| p.hue_slider(drag));
        let [_, _, _, alpha_track] = channels(&red);
        self.row(ROW, |p, w| {
            let half = [w / 2.0 - 2.0, ROW];
            let alpha = p.number(
                Target::Param {
                    param: Param::Track(alpha_track),
                    end,
                },
                &spec(color[3], 0.0, 1.0, false),
                half,
            );
            let hex = p.text(
                Target::Param {
                    param: Param::Color(red),
                    end,
                },
                to_hex(color),
                half,
            );
            View::row().size(w, ROW).gap(4.0).with(alpha).with(hex)
        });
    }
}
