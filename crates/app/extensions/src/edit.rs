//! 拡張の編集操作を本体の Action へ変換する。

use zexium_actions::{
    AnyAction, CommandId, EffectValue, PropertyAction, SessionAction, SettingsAction,
    TimelineAction,
};
use zexium_foundation::components::ParamAccess;
use zexium_foundation::types::Value;
use zexium_object_api::TEXT_STABLE_ID;
use zexium_sdk::extension::{EditSession, EffectInfo, ObjectInfo, ProjectInfo};
use zexium_session::{Workspace, object_kind};

/// 1 回の呼び出しの間の編集。変更は 1 件の履歴になる。
pub(crate) struct Session<'a> {
    workspace: &'a mut Workspace,
    grouped: bool,
}

impl<'a> Session<'a> {
    pub(crate) fn new(workspace: &'a mut Workspace) -> Self {
        Self {
            workspace,
            grouped: false,
        }
    }

    fn apply(&mut self, action: AnyAction) -> Result<(), String> {
        self.workspace.apply(action).map(drop)
    }

    fn edit(&mut self, action: AnyAction) -> Result<(), String> {
        // 呼び出し元がまとめている最中は、そのまとまりに含める。
        if !self.grouped && !self.workspace.active().grouping() {
            self.apply(AnyAction::Session(SessionAction::BeginEditGroup))?;
            self.grouped = true;
        }
        self.apply(action)
    }

    fn property(&mut self, action: PropertyAction) -> Result<(), String> {
        self.edit(AnyAction::Property(action))
    }

    fn timeline(&mut self, action: TimelineAction) -> Result<(), String> {
        self.edit(AnyAction::Timeline(action))
    }

    fn ids(&self) -> Vec<usize> {
        self.workspace
            .active()
            .world()
            .get_timeline_objects()
            .iter()
            .filter_map(|o| usize::try_from(o.id).ok())
            .collect()
    }

    /// `action` が追加したオブジェクトに長さを与えて返す。
    fn add(
        &mut self,
        action: TimelineAction,
        layer: i32,
        start: i32,
        duration: Option<i32>,
    ) -> Result<usize, String> {
        let before = self.ids();
        self.timeline(action)?;
        let id = self
            .ids()
            .into_iter()
            .find(|id| !before.contains(id))
            .ok_or_else(|| "オブジェクトを追加できません".to_owned())?;
        if let Some(duration) = duration {
            self.timeline(TimelineAction::TrimObject {
                id,
                start_frame: start,
                end_frame: start + duration.max(1),
                ripple: false,
                snap: false,
            })?;
            self.timeline(TimelineAction::MoveObject {
                id,
                start_frame: start,
                layer,
                ripple: false,
            })?;
        }
        Ok(id)
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        if self.grouped
            && let Err(err) = self.apply(AnyAction::Session(SessionAction::EndEditGroup))
        {
            eprintln!("[Zexium] 編集のまとまりを終えられません: {err}");
        }
    }
}

impl EditSession for Session<'_> {
    fn project_info(&self) -> ProjectInfo {
        let world = self.workspace.active().world();
        let project = world.get_project();
        ProjectInfo {
            name: project.name,
            dir: project
                .dir
                .map_or_else(String::new, |d| d.to_string_lossy().into_owned()),
            fps: project.fps,
            width: project.width,
            height: project.height,
            audio_sample_rate: project.audio_sample_rate,
            audio_channels: project.audio_channels,
            active_scene_id: world.active_scene(),
        }
    }

    fn cursor_frame(&self) -> i32 {
        self.workspace.active().world().current_frame()
    }

    fn total_frames(&self) -> i32 {
        self.workspace.active().world().total_frames()
    }

    fn selected_object_ids(&self) -> Vec<usize> {
        self.workspace.active().selection()
    }

    fn find_objects_at(&self, layer: i32, frame: i32) -> Vec<ObjectInfo> {
        self.ids()
            .into_iter()
            .filter_map(|id| self.get_object(id))
            .filter(|o| o.layer == layer && (o.start_frame..o.end_frame).contains(&frame))
            .collect()
    }

    fn get_object(&self, id: usize) -> Option<ObjectInfo> {
        let world = self.workspace.active().world();
        let data = world
            .get_timeline_objects()
            .into_iter()
            .find(|o| usize::try_from(o.id) == Ok(id))?;
        let registry = zexium_objects::registry();
        let plugin = usize::try_from(data.kind)
            .ok()
            .and_then(|kind| registry.get(kind))?;
        Some(ObjectInfo {
            id,
            scene_id: world.active_scene(),
            kind_stable_id: plugin.stable_id.clone(),
            name: plugin.name.clone(),
            layer: data.layer,
            start_frame: data.start_frame,
            duration: data.end_frame - data.start_frame,
            end_frame: data.end_frame,
        })
    }

    fn get_object_effects(&self, object_id: usize) -> Vec<EffectInfo> {
        self.workspace
            .active()
            .world()
            .effect_stack_of(object_id)
            .iter()
            .enumerate()
            .map(|(index, effect)| EffectInfo {
                index,
                effect_id: effect.effect_id.clone(),
                name: effect_name(&effect.effect_id),
                enabled: effect.enabled,
            })
            .collect()
    }

    fn get_param_float(
        &self,
        object_id: usize,
        effect_idx: Option<usize>,
        key: &str,
    ) -> Option<f32> {
        let world = self.workspace.active().world();
        match effect_idx {
            Some(index) => match world
                .effect_stack_of(object_id)
                .get(index)?
                .params
                .get(key)?
                .static_value
            {
                Value::Number(value) => Some(value),
                _ => None,
            },
            None => world
                .get_transform(object_id)
                .and_then(|p| p.get_param(key))
                .or_else(|| world.get_text(object_id).and_then(|p| p.get_param(key)))
                .or_else(|| world.get_shape(object_id).and_then(|p| p.get_param(key))),
        }
    }

    fn get_param_string(
        &self,
        object_id: usize,
        effect_idx: Option<usize>,
        key: &str,
    ) -> Option<String> {
        let world = self.workspace.active().world();
        match effect_idx {
            Some(index) => match &world
                .effect_stack_of(object_id)
                .get(index)?
                .params
                .get(key)?
                .static_value
            {
                Value::Text(value) | Value::FilePath(value) => Some(value.clone()),
                _ => None,
            },
            None => world
                .get_text(object_id)
                .filter(|_| key == "text")
                .map(|t| t.text),
        }
    }

    fn set_cursor_frame(&mut self, frame: i32) {
        if let Err(err) = self.apply(AnyAction::Timeline(TimelineAction::Seek { frame })) {
            eprintln!("[Zexium] 再生位置を移動できません: {err}");
        }
    }

    fn select_object(&mut self, id: usize, clear_others: bool) {
        let mut ids = if clear_others {
            Vec::new()
        } else {
            self.selected_object_ids()
        };
        ids.push(id);
        if let Err(err) = self.apply(AnyAction::Timeline(TimelineAction::SelectObjects { ids })) {
            eprintln!("[Zexium] 選択できません: {err}");
        }
    }

    fn clear_selection(&mut self) {
        if let Err(err) = self.apply(AnyAction::Timeline(TimelineAction::ClearSelection)) {
            eprintln!("[Zexium] 選択を解除できません: {err}");
        }
    }

    fn create_object(
        &mut self,
        stable_id: &str,
        layer: i32,
        start_frame: i32,
        duration: i32,
    ) -> Result<usize, String> {
        let kind = object_kind(stable_id)
            .ok_or_else(|| format!("未知のオブジェクト種別です: {stable_id}"))?;
        let action = TimelineAction::AddObject {
            frame: start_frame,
            layer,
            kind,
        };
        self.add(action, layer, start_frame, Some(duration))
    }

    fn create_text_object(
        &mut self,
        text: &str,
        layer: i32,
        start_frame: i32,
        duration: i32,
    ) -> Result<usize, String> {
        let id = self.create_object(TEXT_STABLE_ID, layer, start_frame, duration)?;
        self.set_param_string(id, None, "text", text)?;
        Ok(id)
    }

    fn create_media_object(
        &mut self,
        file_path: &str,
        layer: i32,
        start_frame: i32,
        duration: Option<i32>,
    ) -> Result<usize, String> {
        let action = TimelineAction::AddMedia {
            frame: start_frame,
            layer,
            path: file_path.to_owned(),
        };
        self.add(action, layer, start_frame, duration)
    }

    fn move_object(
        &mut self,
        id: usize,
        new_layer: i32,
        new_start_frame: i32,
    ) -> Result<(), String> {
        self.timeline(TimelineAction::MoveObject {
            id,
            start_frame: new_start_frame,
            layer: new_layer,
            ripple: false,
        })
    }

    fn resize_object(&mut self, id: usize, new_duration: i32) -> Result<(), String> {
        let start = self
            .get_object(id)
            .ok_or_else(|| format!("存在しないオブジェクトです: {id}"))?
            .start_frame;
        self.timeline(TimelineAction::TrimObject {
            id,
            start_frame: start,
            end_frame: start + new_duration.max(1),
            ripple: false,
            snap: false,
        })
    }

    fn delete_object(&mut self, id: usize) -> Result<(), String> {
        let mut keep = self.selected_object_ids();
        self.timeline(TimelineAction::SelectObjects { ids: vec![id] })?;
        self.edit(AnyAction::Command(CommandId::DeleteSelected))?;
        keep.retain(|&other| other != id);
        self.timeline(TimelineAction::SelectObjects { ids: keep })
    }

    fn add_effect(&mut self, object_id: usize, effect_id: &str) -> Result<usize, String> {
        self.property(PropertyAction::AddEffect {
            id: object_id,
            effect_id: effect_id.to_owned(),
        })?;
        Ok(self.get_object_effects(object_id).len().saturating_sub(1))
    }

    fn remove_effect(&mut self, object_id: usize, effect_idx: usize) -> Result<(), String> {
        self.property(PropertyAction::RemoveEffect {
            id: object_id,
            index: effect_idx,
        })
    }

    fn set_effect_enabled(
        &mut self,
        object_id: usize,
        effect_idx: usize,
        enabled: bool,
    ) -> Result<(), String> {
        self.property(PropertyAction::SetEffectEnabled {
            id: object_id,
            index: effect_idx,
            enabled,
        })
    }

    fn set_param_float(
        &mut self,
        object_id: usize,
        effect_idx: Option<usize>,
        key: &str,
        value: f32,
    ) -> Result<(), String> {
        let key = key.to_owned();
        if let Some(index) = effect_idx {
            return self.property(PropertyAction::SetEffectParam {
                id: object_id,
                index,
                key,
                value: EffectValue::Number(value),
            });
        }
        let world = self.workspace.active().world();
        let id = object_id;
        let action = if world.get_text(id).and_then(|p| p.get_param(&key)).is_some() {
            PropertyAction::SetTextParam { id, key, value }
        } else if world
            .get_shape(id)
            .and_then(|p| p.get_param(&key))
            .is_some()
        {
            PropertyAction::SetShapeParam { id, key, value }
        } else {
            PropertyAction::SetTransformParam { id, key, value }
        };
        self.property(action)
    }

    fn set_param_string(
        &mut self,
        object_id: usize,
        effect_idx: Option<usize>,
        key: &str,
        value: &str,
    ) -> Result<(), String> {
        if let Some(index) = effect_idx {
            let is_path = matches!(
                self.workspace
                    .active()
                    .world()
                    .effect_stack_of(object_id)
                    .get(index)
                    .and_then(|e| e.params.get(key))
                    .map(|p| &p.static_value),
                Some(Value::FilePath(_))
            );
            let value = if is_path {
                EffectValue::FilePath(value.to_owned())
            } else {
                EffectValue::Text(value.to_owned())
            };
            return self.property(PropertyAction::SetEffectParam {
                id: object_id,
                index,
                key: key.to_owned(),
                value,
            });
        }
        let content = self
            .workspace
            .active()
            .world()
            .get_text(object_id)
            .filter(|_| key == "text")
            .ok_or_else(|| format!("文字列のパラメータがありません: {key}"))?;
        self.property(PropertyAction::SetText {
            id: object_id,
            text: value.to_owned(),
            font_size: content.font_size,
        })
    }

    fn create_scene(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        fps: u32,
    ) -> Result<i32, String> {
        let world = self.workspace.active().world();
        let grid = world
            .get_scene(world.active_scene())
            .ok_or("シーンがありません")?;
        self.edit(AnyAction::Settings(SettingsAction::SetSceneSettings {
            scene_id: None,
            name: name.to_owned(),
            width,
            height,
            fps,
            grid_mode: grid.grid_mode,
            grid_bpm: grid.grid_bpm,
            grid_offset: grid.grid_offset,
            grid_interval: grid.grid_interval,
            grid_subdivision: grid.grid_subdivision,
            enable_snap: grid.enable_snap,
            magnetic_snap_range: grid.magnetic_snap_range,
        }))?;
        Ok(self.workspace.active().world().active_scene())
    }

    fn switch_scene(&mut self, scene_id: i32) -> Result<(), String> {
        self.apply(AnyAction::Timeline(TimelineAction::SwitchScene {
            id: scene_id,
        }))
    }
}

fn effect_name(effect_id: &str) -> String {
    zexium_effects::loader::by_id(effect_id)
        .map_or_else(|| effect_id.to_owned(), |effect| effect.name.clone())
}
