use crate::project::Project;
use std::path::PathBuf;
use zexium_foundation::num;

use zexium_actions::TimelineAction;
use zexium_ecs::{EcsWorld, Placement};
use zexium_foundation::components::{GroupControl, MediaSource, ShapeParams, TextContent};
use zexium_foundation::transform::Camera;
use zexium_media_runtime::MediaKind;
use zexium_object_api::{
    AUDIO_STABLE_ID, CAMERA_STABLE_ID, GROUP_CONTROL_STABLE_ID, IMAGE_STABLE_ID,
    RAY_TRACING_STABLE_ID, SCENE_STABLE_ID, SHAPE_STABLE_ID, TEXT_STABLE_ID, VIDEO_STABLE_ID,
};

use crate::Workspace;
use crate::command::enter_scene;

const DEFAULT_DURATION: i32 = 90;

/// アクティブシーン上の配置。
pub struct Clip {
    pub(crate) id: usize,
    pub(crate) start: i32,
    pub(crate) end: i32,
    layer: i32,
}

/// アクティブシーンの全配置を開始順で返す。
pub fn clips(world: &EcsWorld) -> Vec<Clip> {
    let mut clips: Vec<Clip> = world
        .get_timeline_objects()
        .iter()
        .filter_map(|o| {
            Some(Clip {
                id: usize::try_from(o.id).ok()?,
                start: o.start_frame,
                end: o.end_frame,
                layer: o.layer,
            })
        })
        .collect();
    clips.sort_by_key(|clip| (clip.start, clip.id));
    clips
}

pub fn require_object(world: &EcsWorld, id: usize) -> Result<(), String> {
    if world.object_exists(id) {
        Ok(())
    } else {
        Err(format!("存在しないオブジェクトです: {id}"))
    }
}

fn require_objects(world: &EcsWorld, ids: &[usize]) -> Result<(), String> {
    if ids.is_empty() {
        return Err("対象オブジェクトが空です".to_owned());
    }
    ids.iter().try_for_each(|&id| require_object(world, id))
}

fn require_range(start: i32, end: i32) -> Result<(), String> {
    if start < end {
        Ok(())
    } else {
        Err(format!("範囲が不正です: {start}..{end}"))
    }
}

fn object_id(world: &EcsWorld, id: i32) -> Result<usize, String> {
    let id = usize::try_from(id).map_err(|_| format!("オブジェクトidが不正です: {id}"))?;
    require_object(world, id)?;
    Ok(id)
}

impl Workspace {
    pub(crate) fn timeline(&mut self, action: TimelineAction) -> Result<(), String> {
        let project = self.active_mut();
        match action {
            TimelineAction::Seek { frame } => project.seek(frame),
            TimelineAction::SetZoom { percent } => {
                project.world.set_zoom(num::real_signed(percent) / 100.0);
            }
            TimelineAction::AddObject {
                frame,
                layer,
                kind,
                duration,
            } => {
                let length = scene_target(&project.world, kind)
                    .and_then(|target| project.world.scene_length(target));
                let duration = clip_duration(duration, length);
                let place = free_place(&project.world, frame, layer, duration);
                let id = project.edit(|world| add_object(world, place, kind))?;
                project.world.select_id(id, true);
            }
            TimelineAction::AddMedia {
                frame,
                layer,
                path,
                duration,
            } => {
                let media = media_source(path.into())?;
                let length = project.world.media_length(&media, 1.0);
                let duration = clip_duration(duration, length);
                let place = free_place(&project.world, frame, layer, duration);
                let id = project.edit(|world| add_media(world, place, media))?;
                project.world.select_id(id, true);
            }
            TimelineAction::DeleteRange { start, end, pack } => {
                project.edit(|world| {
                    require_range(start, end)?;
                    remove_range(world, start, end);
                    if pack {
                        pull_followers(world, None, end, end - start);
                    }
                    Ok(())
                })?;
                if pack {
                    project.selection_range = None;
                }
            }
            TimelineAction::PackLeft { ids } => project.edit(|world| {
                require_objects(world, &ids)?;
                pack_left(world, &ids);
                Ok(())
            })?,
            TimelineAction::CutAndPack { ids } => {
                self.clipboard = self.active_mut().edit(|world| {
                    require_objects(world, &ids)?;
                    let removed: Vec<Clip> = clips(world)
                        .into_iter()
                        .filter(|clip| ids.contains(&clip.id))
                        .collect();
                    let docs = world.cut_objects(&ids);
                    // 後方から詰め、未処理の切除位置をずらさない。
                    for clip in removed.iter().rev() {
                        pull_followers(world, Some(clip.layer), clip.end, clip.end - clip.start);
                    }
                    Ok(docs)
                })?;
            }
            TimelineAction::ExtractSelection {
                ids,
                range: (start, end),
            } => project.edit(|world| {
                require_objects(world, &ids)?;
                require_range(start, end)?;
                for &id in &ids {
                    keep_range(world, id, start, end);
                }
                Ok(())
            })?,
            TimelineAction::MoveKeyframe {
                id,
                old_frame,
                new_frame,
            } => project.edit(|world| {
                let id = object_id(world, id)?;
                move_keyframes(world, id, old_frame, new_frame)
            })?,
            TimelineAction::SwitchScene { id } => enter_scene(&mut project.world, id)?,
            TimelineAction::CloseScene { id } => project.edit(|world| close_scene(world, id))?,
            action @ (TimelineAction::SetAllLayersVisible { .. }
            | TimelineAction::ShiftLayers { .. }
            | TimelineAction::ToggleLayerVisible { .. }
            | TimelineAction::ToggleLayerLocked { .. }
            | TimelineAction::SelectLayer { .. }) => edit_layers(project, &action)?,
            action @ (TimelineAction::SelectObjects { .. }
            | TimelineAction::SelectObject { .. }
            | TimelineAction::ToggleObjectSelection { .. }
            | TimelineAction::ClearSelection
            | TimelineAction::SetSelectionRange { .. }) => edit_selection(project, action)?,
            action @ (TimelineAction::PlaceObjects { .. }
            | TimelineAction::MoveObject { .. }
            | TimelineAction::TrimObject { .. }) => edit_placement(project, action)?,
        }
        Ok(())
    }
}

/// レイヤー。ほかの操作は扱わない。
fn edit_layers(project: &mut Project, action: &TimelineAction) -> Result<(), String> {
    match *action {
        TimelineAction::SetAllLayersVisible { visible } => {
            for layer in 0..project.world.layer_states().len() {
                project.world.set_layer_visible(layer, visible);
            }
        }
        TimelineAction::ShiftLayers { first, last, delta } => {
            project.edit(|world| shift_layers(world, first, last, delta))?;
        }
        TimelineAction::ToggleLayerVisible { layer } => {
            let (index, (visible, _)) = layer_state(&project.world, layer)?;
            project.world.set_layer_visible(index, !visible);
        }
        TimelineAction::ToggleLayerLocked { layer } => {
            let (index, (_, locked)) = layer_state(&project.world, layer)?;
            project.world.set_layer_locked(index, !locked);
        }
        TimelineAction::SelectLayer { layer } => {
            layer_state(&project.world, layer)?;
            project.selected_layer = layer;
        }
        _ => {}
    }
    Ok(())
}

/// 選択。ほかの操作は扱わない。
fn edit_selection(project: &mut Project, action: TimelineAction) -> Result<(), String> {
    match action {
        TimelineAction::SelectObjects { ids } => {
            ids.iter()
                .try_for_each(|&id| require_object(&project.world, id))?;
            project.world.set_selected_ids(ids.into_iter().collect());
        }
        TimelineAction::SelectObject { id, additive } => {
            let id = object_id(&project.world, id)?;
            project.world.select_id(id, !additive);
        }
        TimelineAction::ToggleObjectSelection { id } => {
            let id = object_id(&project.world, id)?;
            let mut ids = project.world.selected_ids().clone();
            if !ids.remove(&id) {
                ids.insert(id);
            }
            project.world.set_selected_ids(ids);
        }
        TimelineAction::ClearSelection => project.world.clear_selection(),
        TimelineAction::SetSelectionRange { range } => {
            if let Some((start, end)) = range {
                require_range(start, end)?;
            }
            project.selection_range = range;
        }
        _ => {}
    }
    Ok(())
}

/// オブジェクトの位置と長さ。ほかの操作は扱わない。
fn edit_placement(project: &mut Project, action: TimelineAction) -> Result<(), String> {
    match action {
        TimelineAction::PlaceObjects { placements } => project.edit(|world| {
            let ids: Vec<usize> = placements.iter().map(|&(id, ..)| id).collect();
            require_objects(world, &ids)?;
            placements
                .iter()
                .try_for_each(|&(_, _, layer)| layer_state(world, layer).map(drop))?;
            if !world.place_objects(&placements) {
                return Err("配置が重なります".to_owned());
            }
            Ok(())
        })?,
        TimelineAction::MoveObject {
            id,
            start_frame,
            layer,
            ripple,
        } => project.edit(|world| {
            require_object(world, id)?;
            if ripple {
                world.ripple_move_object(id, start_frame.max(0));
            } else {
                world.move_object(id, start_frame.max(0), layer);
            }
            Ok(())
        })?,
        TimelineAction::TrimObject {
            id,
            start_frame,
            end_frame,
            ripple,
            snap,
        } => project.edit(|world| {
            require_object(world, id)?;
            require_range(start_frame, end_frame)?;
            if ripple {
                world.ripple_resize_object(id, end_frame);
            } else if snap {
                world.resize_object(id, start_frame, end_frame);
            } else {
                world.set_object_span(id, start_frame, end_frame);
            }
            Ok(())
        })?,
        _ => {}
    }
    Ok(())
}

fn layer_state(world: &EcsWorld, layer: i32) -> Result<(usize, (bool, bool)), String> {
    usize::try_from(layer)
        .ok()
        .and_then(|index| Some((index, *world.layer_states().get(index)?)))
        .ok_or_else(|| format!("存在しないレイヤーです: {layer}"))
}

/// 移動先が範囲外になる内容があれば、何も動かさず失敗する。
fn shift_layers(world: &mut EcsWorld, first: i32, last: i32, delta: i32) -> Result<(), String> {
    let moved: Vec<Clip> = clips(world)
        .into_iter()
        .filter(|clip| (first..=last).contains(&clip.layer))
        .collect();
    if moved.is_empty() {
        return Err("移動するオブジェクトがありません".to_owned());
    }
    moved
        .iter()
        .try_for_each(|clip| layer_state(world, clip.layer + delta).map(drop))?;
    let ids: Vec<usize> = moved.iter().map(|clip| clip.id).collect();
    let targets: Vec<Placement> = moved
        .iter()
        .map(|clip| Placement {
            start: clip.start,
            end: clip.end,
            layer: clip.layer + delta,
        })
        .collect();
    if world.free_shift(&targets, &ids) != 0 {
        return Err("移動先にオブジェクトがあります".to_owned());
    }
    for clip in moved {
        world.place_object(clip.id, clip.start, clip.layer + delta);
    }
    Ok(())
}

/// 指定が無ければ素材の長さ。素材より長くはしない。
fn clip_duration(requested: Option<i32>, source: Option<i32>) -> i32 {
    requested
        .or(source)
        .unwrap_or(DEFAULT_DURATION)
        .min(source.unwrap_or(i32::MAX))
        .max(1)
}

/// シーンオブジェクトを追加するときの参照先。
fn scene_target(world: &EcsWorld, kind: i32) -> Option<i32> {
    let registry = zexium_objects::registry();
    let plugin = registry.get(usize::try_from(kind).ok()?)?;
    (plugin.stable_id == SCENE_STABLE_ID)
        .then(|| placeable_scene(world))
        .flatten()
}

/// アクティブシーンに置いても循環しない、最初のシーン。
fn placeable_scene(world: &EcsWorld) -> Option<i32> {
    let host = world.active_scene();
    world
        .scenes()
        .iter()
        .map(|scene| scene.id)
        .find(|&id| !world.would_create_scene_cycle(host, id))
}

/// 追加先。埋まっていれば、同じレイヤーの最も近い空き。
fn free_place(world: &EcsWorld, frame: i32, layer: i32, duration: i32) -> Placement {
    let start = frame.max(0);
    let place = Placement {
        start,
        end: start.saturating_add(duration),
        layer: layer.max(0),
    };
    place.shifted(world.free_shift(&[place], &[]))
}

fn add_object(world: &mut EcsWorld, place: Placement, kind: i32) -> Result<usize, String> {
    let registry = zexium_objects::registry();
    let plugin = usize::try_from(kind)
        .ok()
        .and_then(|index| registry.get(index))
        .ok_or_else(|| format!("存在しないオブジェクト種別です: {kind}"))?;
    let (start, layer, kind_id) = (place.start, place.layer, plugin.kind_id);
    let duration = place.end - place.start;
    Ok(match plugin.stable_id.as_str() {
        VIDEO_STABLE_ID | IMAGE_STABLE_ID | AUDIO_STABLE_ID => {
            return Err("メディアはAddMediaでファイルを指定してください".to_owned());
        }
        TEXT_STABLE_ID => world.add_object(
            start,
            duration,
            kind_id,
            layer,
            Some(TextContent::default()),
        ),
        SHAPE_STABLE_ID => {
            world.add_shape_object(start, duration, kind_id, layer, ShapeParams::default())
        }
        SCENE_STABLE_ID => {
            let target = placeable_scene(world).ok_or("配置可能なシーンがありません")?;
            world.add_scene_object(start, duration, kind_id, layer, target)
        }
        GROUP_CONTROL_STABLE_ID => {
            world.add_group_control_object(start, duration, kind_id, layer, GroupControl::default())
        }
        RAY_TRACING_STABLE_ID => world.add_group_control_object(
            start,
            duration,
            kind_id,
            layer,
            // まとめた対象は光線追跡の合成だけに現れる。
            GroupControl {
                generate_framebuffer: true,
                hide_captured: true,
                ..GroupControl::default()
            },
        ),
        CAMERA_STABLE_ID => {
            let project = world.get_project();
            let camera =
                Camera::for_resolution(num::real_u32(project.width), num::real_u32(project.height));
            world.add_camera_object(start, duration, kind_id, layer, camera)
        }
        _ => world.add_object(start, duration, kind_id, layer, None),
    })
}

/// `path` を開ける素材として扱う。
pub fn media_source(path: PathBuf) -> Result<MediaSource, String> {
    if !path.is_file() {
        return Err(format!("ファイルがありません: {}", path.display()));
    }
    let kind = zexium_media_runtime::detect_kind(&path)
        .ok_or_else(|| format!("未対応のメディア形式です: {}", path.display()))?;
    Ok(MediaSource {
        path,
        kind,
        trim_in_frame: 0,
    })
}

fn add_media(world: &mut EcsWorld, place: Placement, media: MediaSource) -> Result<usize, String> {
    let stable_id = match media.kind {
        MediaKind::Video => VIDEO_STABLE_ID,
        MediaKind::Image => IMAGE_STABLE_ID,
        MediaKind::Audio => AUDIO_STABLE_ID,
    };
    let kind_id = zexium_objects::loader::by_stable_id(stable_id)
        .ok_or_else(|| format!("プラグイン未登録です: {stable_id}"))?
        .kind_id;
    let duration = place.end - place.start;
    Ok(world.add_media_object(place.start, duration, kind_id, place.layer, media))
}

fn remove_range(world: &mut EcsWorld, start: i32, end: i32) {
    let inside: Vec<usize> = clips(world)
        .into_iter()
        .filter(|clip| clip.start < end && clip.end > start)
        .filter_map(|clip| isolate_range(world, &clip, start, end))
        .collect();
    world.delete_objects(&inside);
}

/// 範囲境界で分割し、範囲内に収まる断片のidを返す。
fn isolate_range(world: &mut EcsWorld, clip: &Clip, start: i32, end: i32) -> Option<usize> {
    let inside = if clip.start < start {
        world.split_object(clip.id, start)?
    } else {
        clip.id
    };
    if clip.end > end {
        world.split_object(inside, end);
    }
    Some(inside)
}

fn keep_range(world: &mut EcsWorld, id: usize, start: i32, end: i32) {
    let Some(clip) = clips(world).into_iter().find(|clip| clip.id == id) else {
        return;
    };
    if clip.start >= end || clip.end <= start {
        world.delete_object(id);
        return;
    }
    if clip.end > end
        && let Some(tail) = world.split_object(id, end)
    {
        world.delete_object(tail);
    }
    if clip.start < start && world.split_object(id, start).is_some() {
        world.delete_object(id);
    }
}

/// `from`以降に始まる配置を`distance`だけ左へ移す。`layer`がNoneなら全レイヤー。
fn pull_followers(world: &mut EcsWorld, layer: Option<i32>, from: i32, distance: i32) {
    for clip in clips(world) {
        if clip.start >= from && layer.is_none_or(|layer| layer == clip.layer) {
            world.place_object(clip.id, clip.start - distance, clip.layer);
        }
    }
}

fn pack_left(world: &mut EcsWorld, ids: &[usize]) {
    let order: Vec<usize> = clips(world)
        .into_iter()
        .map(|clip| clip.id)
        .filter(|id| ids.contains(id))
        .collect();
    for id in order {
        let clips = clips(world);
        let Some(target) = clips.iter().find(|clip| clip.id == id) else {
            continue;
        };
        let start = clips
            .iter()
            .filter(|clip| clip.id != id && clip.layer == target.layer && clip.end <= target.start)
            .map(|clip| clip.end)
            .max()
            .unwrap_or(0);
        world.place_object(id, start, target.layer);
    }
}

fn move_keyframes(world: &mut EcsWorld, id: usize, from: i32, to: i32) -> Result<(), String> {
    let keys: Vec<String> = world
        .copy_objects(&[id])
        .into_iter()
        .flat_map(|doc| doc.keyframes.into_keys())
        .collect();
    let moved = keys
        .iter()
        .filter(|key| world.move_keyframe(id, key, from, to))
        .count();
    if moved == 0 {
        return Err(format!(
            "{from}から{to}へ移動できるキーフレームがありません"
        ));
    }
    Ok(())
}

fn close_scene(world: &mut EcsWorld, id: i32) -> Result<(), String> {
    let scenes = world.scenes();
    if !scenes.iter().any(|scene| scene.id == id) {
        return Err(format!("存在しないシーンです: {id}"));
    }
    let next = scenes
        .iter()
        .map(|scene| scene.id)
        .find(|&other| other != id)
        .ok_or("最後のシーンは閉じられません")?;
    if !world.scenes_referencing(id).is_empty() {
        return Err(format!("他シーンから参照中のため閉じられません: {id}"));
    }
    if world.active_scene() == id {
        enter_scene(world, next)?;
    }
    world.remove_scene(id);
    world.update_total_frames();
    Ok(())
}
