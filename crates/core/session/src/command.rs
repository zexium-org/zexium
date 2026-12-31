use zexium_actions::{CommandId, SessionAction, TimelineAction};
use zexium_ecs::EcsWorld;

use crate::project::Project;
use crate::{Panel, Workspace};

const ZOOM_IN: f32 = 1.25;
const ZOOM_OUT: f32 = 0.8;

impl Workspace {
    pub(crate) fn command(&mut self, action: CommandId) -> Result<(), String> {
        match action {
            CommandId::NewProject => {
                let format = self.active().world().get_project();
                self.projects
                    .push(Project::untitled(Some(&format), &self.settings));
                self.active = self.projects.len() - 1;
            }
            CommandId::OpenProject => self.panel = Panel::OpenProject,
            CommandId::SaveProject => {
                let dir = self.projects_dir();
                self.active_mut().save(&dir)?;
                self.remember_active();
            }
            CommandId::SaveProjectAs => self.panel = Panel::SaveProjectAs,
            CommandId::ExportMedia => self.panel = Panel::Export,
            CommandId::Quit => self.quit_requested = true,
            CommandId::Undo => self.active_mut().undo()?,
            CommandId::Redo => self.active_mut().redo()?,
            CommandId::TogglePlay => {
                self.playing = !self.playing;
                self.playback.stop();
            }
            CommandId::StepFrameFwd => self.step(1),
            CommandId::StepFrameBack => self.step(-1),
            CommandId::SeekHome => self.seek(0),
            CommandId::SeekEnd => self.seek(i32::MAX),
            CommandId::ShowTimeline => self.panel = Panel::Timeline,
            CommandId::ShowProperties => self.panel = Panel::Properties,
            CommandId::ShowPreview => self.panel = Panel::Preview,
            CommandId::ShowSystemSettings => self.panel = Panel::SystemSettings,
            CommandId::ShowProjectSettings => self.panel = Panel::ProjectSettings,
            CommandId::ShowSceneSettings => self.panel = Panel::SceneSettings,
            CommandId::ShowKeybindings => self.panel = Panel::Keybindings,
            CommandId::NextProjectTab => {
                self.session(SessionAction::SwitchProjectTabRelative { delta: 1 })?;
            }
            CommandId::PrevProjectTab => {
                self.session(SessionAction::SwitchProjectTabRelative { delta: -1 })?;
            }
            CommandId::CloseProjectTab => {
                let index = self.active;
                self.session(SessionAction::CloseProjectTab { index })?;
            }
            CommandId::NewScene => self.new_scene()?,
            CommandId::CloseScene => {
                let id = self.active().world().active_scene();
                self.timeline(TimelineAction::CloseScene { id })?;
            }
            CommandId::NextScene => self.switch_scene_by(1)?,
            CommandId::PrevScene => self.switch_scene_by(-1)?,
            CommandId::DeleteSelected => {
                let ids = self.active().require_selection()?;
                self.active_mut().edit(|world| {
                    world.delete_objects(&ids);
                    Ok(())
                })?;
            }
            CommandId::SplitAtPlayhead => self.split_at_playhead()?,
            CommandId::Duplicate => {
                let ids = self.active().require_selection()?;
                let layer = self.active().selected_layer();
                self.active_mut().edit(|world| {
                    world.duplicate_objects(&ids, world.current_frame(), layer);
                    Ok(())
                })?;
            }
            CommandId::Cut => {
                let ids = self.active().require_selection()?;
                self.clipboard = self
                    .active_mut()
                    .edit(|world| Ok(world.cut_objects(&ids)))?;
            }
            CommandId::Copy => {
                let ids = self.active().require_selection()?;
                self.clipboard = self.active().world().copy_objects(&ids);
            }
            CommandId::Paste => self.paste()?,
            CommandId::ToggleRipple => self.ripple = !self.ripple,
            CommandId::ZoomIn => self.zoom_by(ZOOM_IN),
            CommandId::ZoomOut => self.zoom_by(ZOOM_OUT),
            CommandId::CutRange => self.cut_range(false)?,
            CommandId::CutRangeAndPack => self.cut_range(true)?,
        }
        Ok(())
    }

    fn step(&mut self, delta: i32) {
        self.seek(self.active().world().current_frame().saturating_add(delta));
    }

    fn seek(&mut self, frame: i32) {
        self.active_mut().seek(frame);
    }

    fn zoom_by(&mut self, factor: f32) {
        let world = &mut self.active_mut().world;
        world.set_zoom(world.zoom() * factor);
    }

    fn new_scene(&mut self) -> Result<(), String> {
        let snap = (
            self.settings.default_snap,
            self.settings.magnetic_snap_range,
        );
        self.active_mut().edit(|world| {
            let id = world.add_scene(format!("Scene {}", world.scenes().len().saturating_add(1)));
            if let Some(mut scene) = world.get_scene(id) {
                (scene.enable_snap, scene.magnetic_snap_range) = snap;
                world.update_scene_settings(id, &scene);
            }
            enter_scene(world, id)
        })
    }

    fn switch_scene_by(&mut self, delta: i32) -> Result<(), String> {
        let world = self.active().world();
        let active = world.active_scene();
        let ids: Vec<i32> = world.scenes().iter().map(|scene| scene.id).collect();
        let position = ids.iter().position(|&id| id == active).unwrap_or(0);
        let next = if delta < 0 {
            position + ids.len() - 1
        } else {
            position + 1
        } % ids.len();
        let id = *ids.get(next).ok_or("シーンがありません")?;
        self.timeline(TimelineAction::SwitchScene { id })
    }

    fn split_at_playhead(&mut self) -> Result<(), String> {
        let selection = self.active().selection();
        self.active_mut().edit(|world| {
            let frame = world.current_frame();
            let targets: Vec<usize> = crate::timeline::clips(world)
                .into_iter()
                .filter(|clip| clip.start < frame && frame < clip.end)
                .map(|clip| clip.id)
                .filter(|id| selection.is_empty() || selection.contains(id))
                .collect();
            if targets.is_empty() {
                return Err("再生位置で分割できるオブジェクトがありません".to_owned());
            }
            for id in targets {
                world.split_object(id, frame);
            }
            Ok(())
        })
    }

    fn paste(&mut self) -> Result<(), String> {
        if self.clipboard.is_empty() {
            return Err("クリップボードが空です".to_owned());
        }
        let Self {
            projects,
            active,
            clipboard,
            ..
        } = self;
        let project = projects.at_mut(*active);
        let layer = project.selected_layer;
        project.edit(|world| {
            world.paste_objects(clipboard, world.current_frame(), layer);
            Ok(())
        })
    }

    fn cut_range(&mut self, pack: bool) -> Result<(), String> {
        let (start, end) = self
            .active()
            .selection_range
            .ok_or("範囲が選択されていません")?;
        self.timeline(TimelineAction::DeleteRange { start, end, pack })
    }
}

/// シーンを切り替え、選択と総フレーム数を切替先へ合わせる。
pub fn enter_scene(world: &mut EcsWorld, id: i32) -> Result<(), String> {
    if !world.switch_scene(id) {
        return Err(format!("存在しないシーンです: {id}"));
    }
    world.clear_selection();
    world.update_total_frames();
    Ok(())
}
