use zexium_actions::{Action, SessionAction, TimelineAction};
use zexium_ecs::EcsWorld;

use crate::project::Project;
use crate::{Panel, Workspace};

const ZOOM_IN: f32 = 1.25;
const ZOOM_OUT: f32 = 0.8;

impl Workspace {
    pub(crate) fn command(&mut self, action: Action) -> Result<(), String> {
        match action {
            Action::NewProject => {
                let format = self.active().world().get_project();
                self.projects
                    .push(Project::untitled(Some(&format), &self.settings));
                self.active = self.projects.len() - 1;
            }
            Action::OpenProject => self.panel = Panel::OpenProject,
            Action::SaveProject => {
                let dir = self.projects_dir();
                self.active_mut().save(&dir)?;
            }
            Action::SaveProjectAs => self.panel = Panel::SaveProjectAs,
            Action::ExportMedia => self.panel = Panel::Export,
            Action::Quit => self.quit_requested = true,
            Action::Undo => self.active_mut().undo()?,
            Action::Redo => self.active_mut().redo()?,
            Action::TogglePlay => self.playing = !self.playing,
            Action::StepFrameFwd => self.step(1),
            Action::StepFrameBack => self.step(-1),
            Action::SeekHome => self.seek(0),
            Action::SeekEnd => self.seek(i32::MAX),
            Action::ShowTimeline => self.panel = Panel::Timeline,
            Action::ShowProperties => self.panel = Panel::Properties,
            Action::ShowPreview => self.panel = Panel::Preview,
            Action::ShowSystemSettings => self.panel = Panel::SystemSettings,
            Action::ShowProjectSettings => self.panel = Panel::ProjectSettings,
            Action::ShowSceneSettings => self.panel = Panel::SceneSettings,
            Action::ShowKeybindings => self.panel = Panel::Keybindings,
            Action::NextProjectTab => {
                self.session(SessionAction::SwitchProjectTabRelative { delta: 1 })?;
            }
            Action::PrevProjectTab => {
                self.session(SessionAction::SwitchProjectTabRelative { delta: -1 })?;
            }
            Action::CloseProjectTab => {
                let index = self.active;
                self.session(SessionAction::CloseProjectTab { index })?;
            }
            Action::NewScene => self.new_scene()?,
            Action::CloseScene => {
                let id = self.active().world().active_scene();
                self.timeline(TimelineAction::CloseScene { id })?;
            }
            Action::NextScene => self.switch_scene_by(1)?,
            Action::PrevScene => self.switch_scene_by(-1)?,
            Action::DeleteSelected => {
                let ids = self.active().require_selection()?;
                self.active_mut().edit(|world| {
                    world.delete_objects(&ids);
                    Ok(())
                })?;
            }
            Action::SplitAtPlayhead => self.split_at_playhead()?,
            Action::Duplicate => {
                let ids = self.active().require_selection()?;
                let layer = self.active().selected_layer();
                self.active_mut().edit(|world| {
                    world.duplicate_objects(&ids, world.current_frame(), layer);
                    Ok(())
                })?;
            }
            Action::Cut => {
                let ids = self.active().require_selection()?;
                self.clipboard = self
                    .active_mut()
                    .edit(|world| Ok(world.cut_objects(&ids)))?;
            }
            Action::Copy => {
                let ids = self.active().require_selection()?;
                self.clipboard = self.active().world().copy_objects(&ids);
            }
            Action::Paste => self.paste()?,
            Action::ToggleRipple => self.ripple = !self.ripple,
            Action::ZoomIn => self.zoom_by(ZOOM_IN),
            Action::ZoomOut => self.zoom_by(ZOOM_OUT),
            Action::CutRange => self.cut_range(false)?,
            Action::CutRangeAndPack => self.cut_range(true)?,
        }
        Ok(())
    }

    fn step(&mut self, delta: i32) {
        self.seek(self.active().world().current_frame().saturating_add(delta));
    }

    fn seek(&mut self, frame: i32) {
        let world = &mut self.active_mut().world;
        world.set_current_frame(frame.clamp(0, world.total_frames()));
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
            let id = world.add_scene(format!("Scene {}", world.scenes().len() + 1));
            if let Some(mut scene) = world.get_scene(id) {
                (scene.enable_snap, scene.magnetic_snap_range) = snap;
                world.update_scene_settings(id, scene);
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
        self.timeline(TimelineAction::SwitchScene { id: ids[next] })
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
        let project = &mut projects[*active];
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
pub(crate) fn enter_scene(world: &mut EcsWorld, id: i32) -> Result<(), String> {
    if !world.switch_scene(id) {
        return Err(format!("存在しないシーンです: {id}"));
    }
    world.clear_selection();
    world.update_total_frames();
    Ok(())
}
