//! 中間点とイージングのメニュー。

use contixion::icons::IconName;
use zexium_actions::{AnyAction, PropertyAction, TrackRef};
use zexium_easing_standard::{CurveKind, FAMILIES, WAYS};
use zexium_ecs::EcsWorld;
use zexium_infra::localization::tr;

use super::property;
use crate::command::{Command, Entry};
use crate::curve::easing_action;
use crate::properties::{keys, number_actions, span};

pub(crate) fn easing(world: &EcsWorld, target: &TrackRef) -> Vec<Entry> {
    let track = keys(world, target);
    let id = match target {
        TrackRef::Object { id, .. } | TrackRef::Effect { id, .. } => *id,
    };
    if track.len() < 2 {
        let value = crate::properties::ends(world, target).map_or(0.0, |(start, _)| start);
        let start = number_actions(world, target, true, value);
        return vec![
            Entry::new(tr("終点を追加して動かす"), Command::Group(start)).icon(IconName::Add),
        ];
    }
    let preset = |label: String, kind| {
        easing_action(world, target, kind).map(|action| Entry::new(label, Command::Act(action)))
    };
    let named = |name: String| preset(name.clone(), CurveKind::standard(name));
    let group = |way: &str| {
        let entries = FAMILIES
            .iter()
            .filter_map(|family| named(format!("ease{way}{family}")))
            .collect();
        Entry::sub(format!("ease{way}"), entries)
    };
    let frame = world.current_frame();
    let clear = track[1..]
        .iter()
        .map(|key| {
            AnyAction::Property(PropertyAction::RemoveKeyframe {
                target: target.clone(),
                frame: key.frame,
            })
        })
        .collect();
    let inside = span(world, id).is_some_and(|(start, end)| start < frame && frame < end);
    preset(tr("直線"), CurveKind::Linear)
        .into_iter()
        .chain(WAYS.iter().map(|way| group(way)))
        .chain([
            Entry::new(tr("曲線を編集…"), Command::EditCurve(target.clone())),
            Entry::Line,
            Entry::new(
                tr("現在位置に中間点を追加"),
                property(PropertyAction::InsertKeyframePoint {
                    target: target.clone(),
                    frame,
                }),
            )
            .icon(IconName::Add)
            .enabled(inside),
            equalize(target),
            Entry::new(tr("動きを解除"), Command::Group(clear)).icon(IconName::Delete),
        ])
        .collect()
}

fn equalize(target: &TrackRef) -> Entry {
    Entry::new(
        tr("中間点を均等に配置"),
        property(PropertyAction::EqualizeKeyframeTrack {
            target: target.clone(),
        }),
    )
}

pub(crate) fn key(target: &TrackRef, frame: i32) -> Vec<Entry> {
    vec![
        Entry::new(
            tr("この点を削除"),
            property(PropertyAction::RemoveKeyframe {
                target: target.clone(),
                frame,
            }),
        )
        .icon(IconName::Delete),
        equalize(target),
    ]
}
