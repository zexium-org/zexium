use crate::EcsWorld;
use crate::history::HistoryStack;
use crate::resources;
use crate::resources::{
    LayerStates, ProjectResource, SceneResource, SystemSettingsResource, TimelineResource,
};
use shipyard::{AddComponent, Get, UniqueView, UniqueViewMut, World};
use zexium_foundation::transform::Camera;

impl Default for EcsWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl EcsWorld {
    #[must_use]
    pub fn new() -> Self {
        let world = World::new();
        world.add_unique(TimelineResource::new());
        world.add_unique(ProjectResource::new());
        world.add_unique(LayerStates::new(resources::DEFAULT_LAYER_COUNT));
        world.add_unique(SceneResource::new());
        world.add_unique(SystemSettingsResource::new());
        world.add_unique(Camera::default());
        world.add_unique(HistoryStack::new());
        Self {
            world,
            selected_ids: std::collections::HashSet::new(),
            revision: 0,
        }
    }

    pub fn touch(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn set_selected_ids(&mut self, ids: std::collections::HashSet<usize>) {
        self.selected_ids = ids;
    }

    pub fn selected_ids(&self) -> &std::collections::HashSet<usize> {
        &self.selected_ids
    }

    pub fn clear_selection(&mut self) {
        self.selected_ids.clear();
    }

    pub fn select_id(&mut self, id: usize, clear_others: bool) {
        if clear_others {
            self.selected_ids.clear();
        }
        self.selected_ids.insert(id);
    }

    pub fn is_selected(&self, id: usize) -> bool {
        self.selected_ids.contains(&id)
    }

    pub fn undo(&mut self) -> bool {
        self.undo_internal()
    }

    pub fn redo(&mut self) -> bool {
        self.redo_internal()
    }

    pub fn can_undo(&self) -> bool {
        self.world
            .borrow::<UniqueView<HistoryStack>>()
            .is_ok_and(|s| s.can_undo())
    }

    pub fn can_redo(&self) -> bool {
        self.world
            .borrow::<UniqueView<HistoryStack>>()
            .is_ok_and(|s| s.can_redo())
    }

    pub fn history_done_len(&self) -> usize {
        self.world
            .borrow::<UniqueView<HistoryStack>>()
            .map_or(0, |s| s.done_len())
    }

    pub fn history_undone_len(&self) -> usize {
        self.world
            .borrow::<UniqueView<HistoryStack>>()
            .map_or(0, |s| s.undone_len())
    }

    fn undo_internal(&mut self) -> bool {
        let cmd = match self.world.borrow::<UniqueViewMut<HistoryStack>>() {
            Ok(mut stack) => stack.pop_done(),
            Err(_) => return false,
        };

        if let Some(mut command) = cmd {
            command.revert(&mut self.world);
            if let Ok(mut stack) = self.world.borrow::<UniqueViewMut<HistoryStack>>() {
                stack.push_undone(command);
            }
            self.touch();
            true
        } else {
            false
        }
    }

    fn redo_internal(&mut self) -> bool {
        let cmd = match self.world.borrow::<UniqueViewMut<HistoryStack>>() {
            Ok(mut stack) => stack.pop_undone(),
            Err(_) => return false,
        };

        if let Some(mut command) = cmd {
            command.apply(&mut self.world);
            if let Ok(mut stack) = self.world.borrow::<UniqueViewMut<HistoryStack>>() {
                stack.push_done(command);
            }
            self.touch();
            true
        } else {
            false
        }
    }

    pub fn set_property_expression(
        &mut self,
        object_id: usize,
        prop_key: &str,
        script: &str,
        enabled: bool,
    ) -> bool {
        let Some(entity) = self.find_entity(object_id) else {
            return false;
        };

        let success = self.world.run(
            |mut exprs: shipyard::ViewMut<zexium_foundation::components::PropertyExpressions>| {
                if let Ok(mut comp) = (&mut exprs).get(entity) {
                    comp.set_expression(prop_key, script, enabled)
                } else {
                    let mut comp = zexium_foundation::components::PropertyExpressions::new();
                    let ok = comp.set_expression(prop_key, script, enabled);
                    if ok {
                        let () = exprs.add_component_unchecked(entity, comp);
                    }
                    ok
                }
            },
        );

        if success {
            self.touch();
        }
        success
    }

    pub fn get_property_expression(
        &self,
        object_id: usize,
        prop_key: &str,
    ) -> Option<(String, bool)> {
        let entity = self.find_entity(object_id)?;
        self.world.run(
            |exprs: shipyard::View<zexium_foundation::components::PropertyExpressions>| {
                let comp = exprs.get(entity).ok()?;
                let (script, enabled) = comp.get_expression(prop_key)?;
                Some((script.to_string(), enabled))
            },
        )
    }

    pub fn remove_property_expression(&mut self, object_id: usize, prop_key: &str) -> bool {
        let Some(entity) = self.find_entity(object_id) else {
            return false;
        };

        let removed = self.world.run(
            |mut exprs: shipyard::ViewMut<zexium_foundation::components::PropertyExpressions>| {
                if let Ok(mut comp) = (&mut exprs).get(entity) {
                    comp.remove_expression(prop_key)
                } else {
                    false
                }
            },
        );

        if removed {
            self.touch();
        }
        removed
    }

    pub fn evaluate_expressions(&mut self, frame: i32, fps: f32) -> usize {
        let count =
            crate::systems::expression::evaluate_expressions_for_world(&mut self.world, frame, fps);
        if count > 0 {
            self.touch();
        }
        count
    }
}
