use crate::EcsWorld;
use crate::components::{ParamAccess, ShapeParams, TextContent};
use crate::effects::EffectStack;
use crate::types::EffectInstance;
use shipyard::{Get, View, ViewMut};

impl EcsWorld {
    pub fn get_effects(&self, object_id: usize) -> Vec<EffectInstance> {
        let Some(entity) = self.find_entity(object_id) else {
            return Vec::new();
        };
        self.world.run(|stacks: View<EffectStack>| {
            stacks.get(entity).map(|s| s.0.clone()).unwrap_or_default()
        })
    }

    pub fn get_text(&self, object_id: usize) -> Option<TextContent> {
        let entity = self.find_entity(object_id)?;
        self.world
            .run(|texts: View<TextContent>| texts.get(entity).ok().cloned())
    }

    fn sync_text_tracks(&mut self, object_id: usize) {
        if let Some(text) = self.get_text(object_id) {
            self.sync_constant_tracks(object_id, &text);
        }
    }

    pub fn set_text(&mut self, object_id: usize, text: String, font_size: f32) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut texts: ViewMut<TextContent>| {
            if let Ok(mut slot) = (&mut texts).get(entity) {
                slot.text = text;
                slot.font_size = font_size;
            }
        });
        self.sync_text_tracks(object_id);
        self.touch();
    }

    pub fn set_text_param(&mut self, object_id: usize, key: &str, value: f32) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut texts: ViewMut<TextContent>| {
            if let Ok(mut slot) = (&mut texts).get(entity) {
                ParamAccess::set_param(&mut *slot, key, value);
            }
        });
        self.sync_text_tracks(object_id);
        self.touch();
    }

    pub fn set_text_font_stack(&mut self, object_id: usize, stack: Vec<String>) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut texts: ViewMut<TextContent>| {
            if let Ok(mut slot) = (&mut texts).get(entity) {
                slot.font_family_stack = if stack.is_empty() {
                    vec![String::new()]
                } else {
                    stack
                };
            }
        });
        self.touch();
    }

    pub fn get_shape(&self, object_id: usize) -> Option<ShapeParams> {
        let entity = self.find_entity(object_id)?;
        self.world
            .run(|shapes: View<ShapeParams>| shapes.get(entity).ok().copied())
    }

    pub fn set_shape_param(&mut self, object_id: usize, key: &str, value: f32) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut shapes: ViewMut<ShapeParams>| {
            if let Ok(mut slot) = (&mut shapes).get(entity) {
                ParamAccess::set_param(&mut *slot, key, value);
            }
        });
        if let Some(shape) = self.get_shape(object_id) {
            self.sync_constant_tracks(object_id, &shape);
        }
        self.touch();
    }
}
