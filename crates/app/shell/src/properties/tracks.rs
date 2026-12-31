//! 中間点を持つ値の行。

use super::{
    NAME_W, PAD, Param, ROW, Rows, TRACK_H, ends, keys, object_track, owner, param, span, spec,
};
use crate::command::Command;
use crate::control::{Choice, NumberSpec, Setting, Target};
use crate::surface::Part;
use contixion::icons::IconName;
use contixion::widgets::view::View;
use zexium_actions::TrackRef;
use zexium_ecs::object_schema::{ParamSchema, is_visible, resolve_range};
use zexium_foundation::components::ParamAccess;
use zexium_foundation::num;
use zexium_foundation::types::Keyframe;
use zexium_infra::localization::tr;
use zexium_shared_abi::ParamKind;

impl Rows<'_, '_> {
    pub(super) fn schema(&mut self, id: usize, schema: &[ParamSchema], stage: [f32; 2]) {
        let world = self.world;
        let value = |key: &str| ends(world, &object_track(id, key)).map_or(0.0, |(start, _)| start);
        for row in schema.iter().filter(|row| is_visible(row, value)) {
            let target = object_track(id, row.key);
            if row.kind == ParamKind::Float {
                let (min, max) = resolve_range(row.range, stage[0], stage[1]);
                self.animated(&target, &tr(row.label), min, max);
            } else if row.kind != ParamKind::Text {
                self.flat(row, stage, value(row.key), Param::Track(target));
            }
        }
    }

    /// 中間点を持たない値の一覧。
    pub(super) fn plain(
        &mut self,
        schema: &[ParamSchema],
        stage: [f32; 2],
        params: &impl ParamAccess,
        make: impl Fn(&'static str) -> Param,
    ) {
        let value = |key: &str| params.get_param(key).unwrap_or(0.0);
        for row in schema.iter().filter(|row| is_visible(row, value)) {
            self.flat(row, stage, value(row.key), make(row.key));
        }
    }

    fn flat(&mut self, row: &ParamSchema, stage: [f32; 2], value: f32, to: Param) {
        let target = param(to);
        match row.kind {
            ParamKind::Bool | ParamKind::CheckSection => {
                self.labeled(tr(row.label), |p, size| p.toggle(target, value > 0.5, size));
            }
            ParamKind::Enum => {
                let choice = Choice {
                    options: row.enum_options.iter().map(|name| tr(name)).collect(),
                    selected: num::floor(value.max(0.0)),
                };
                self.labeled(tr(row.label), |p, size| p.choice(target, choice, size));
            }
            _ => {
                let (min, max) = resolve_range(row.range, stage[0], stage[1]);
                let whole = row.key.starts_with("layer_count") || row.key == "camera_target_layer";
                let spec = spec(value, min, max, whole);
                self.labeled(tr(row.label), |p, size| p.number(target, &spec, size));
            }
        }
    }

    /// 開始値・名前 (イージング)・終了値の行と、中間点の帯。
    pub(super) fn animated(&mut self, target: &TrackRef, label: &str, min: f32, max: f32) {
        let world = self.world;
        let Some((start, end)) = ends(world, target) else {
            return;
        };
        self.row(ROW, |p, w| {
            let side = [(w - NAME_W) / 2.0 - 4.0, ROW];
            let field = |end| Target::Param {
                param: Param::Track(target.clone()),
                end,
            };
            let from = p.number(field(false), &spec(start, min, max, false), side);
            let to = p.number(
                field(true),
                &spec(end.unwrap_or(start), min, max, false),
                side,
            );
            let name = p.button(
                label,
                Command::EasingMenu(target.clone()),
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
        let keys = keys(world, target);
        if let (2.., Some(span)) = (keys.len(), span(world, owner(target))) {
            self.track(target, &keys, span);
        }
    }

    pub(super) fn track(&mut self, target: &TrackRef, keys: &[Keyframe], span: (i32, i32)) {
        let frame = self.world.current_frame();
        self.row(TRACK_H, |p, w| {
            let style = p.style;
            let bar = [PAD, w - TRACK_H];
            let x = |frame: i32| {
                let ratio =
                    num::real_signed(frame - span.0) / num::real_signed((span.1 - span.0).max(1));
                ratio.clamp(0.0, 1.0) * bar[1]
            };
            let track = View::boxed()
                .size(w, TRACK_H)
                .with(
                    View::boxed()
                        .size(bar[1], 2.0)
                        .fill(style.hover())
                        .at(TRACK_H / 2.0, TRACK_H / 2.0 - 1.0),
                )
                .with(
                    View::boxed()
                        .size(1.0, TRACK_H)
                        .fill(style.accent())
                        .at(x(frame) + TRACK_H / 2.0, 0.0),
                )
                .target(p.surface.tag(Part::Track {
                    target: target.clone(),
                    span,
                    bar,
                }));
            keys.iter().fold(track, |track, key| {
                track.with(
                    View::boxed()
                        .size(8.0, 8.0)
                        .radius(4.0)
                        .fill(style.text())
                        .at(x(key.frame) + TRACK_H / 2.0 - 4.0, 3.0)
                        .target(p.surface.tag(Part::Key {
                            target: target.clone(),
                            span,
                            bar,
                            frame: key.frame,
                        })),
                )
            })
        });
    }

    pub(super) fn time_remap(&mut self, id: usize) {
        let remap = self.world.time_remap_of(id);
        let last = self.world.total_frames();
        let toggle = param(Param::Freeze(id));
        self.labeled(tr("フレームを固定"), |p, [w, h]| {
            let value = remap.freeze_frame.map(|frame| {
                p.number(
                    toggle.clone(),
                    &NumberSpec::integer(frame.into(), 0, last.into()),
                    [w - h, h],
                )
            });
            View::row()
                .size(w, h)
                .with(p.toggle(toggle.clone(), remap.freeze_frame.is_some(), [w, h]))
                .with_all(value)
        });
        for key in &remap.keyframes {
            let target = param(Param::Remap {
                id,
                frame: key.frame,
            });
            let value =
                NumberSpec::integer(num::nearest(f64::from(key.value).trunc()), 0, last.into());
            self.labeled(format!("{} f", key.frame), |p, [w, h]| {
                let remove = Command::Set(target.clone(), Setting::Toggle(false));
                View::row()
                    .size(w, h)
                    .with(p.number(target, &value, [w - h, h]))
                    .with(p.icon(IconName::Delete, remove, [h, h], false))
            });
        }
        let frame = self.world.current_frame();
        let add = Command::Set(
            param(Param::Remap { id, frame }),
            Setting::Number(f64::from(frame)),
        );
        self.row(ROW, |p, w| {
            p.button(tr("現在位置に点を追加"), add, [w, ROW], false)
        });
    }
}
