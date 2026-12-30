use crate::EcsWorld;
use crate::effects::{self, EffectStack};
use shipyard::{Get, View, ViewMut};
use zexium_foundation::types::EffectInstance;
use zexium_foundation::types::Keyframe;

impl EcsWorld {
    /// 末尾に足しても次元がつながるか。
    #[must_use]
    pub fn accepts_effect(&self, object_id: usize, effect_id: &str) -> bool {
        let mut effects = self.effect_stack_of(object_id);
        effects.push(EffectInstance::new(effect_id.to_owned()));
        effects::well_typed(&effects)
    }

    /// # Errors
    /// 次元がつながらない。
    pub fn add_effect(&mut self, object_id: usize, effect_id: &str) -> Result<(), String> {
        if effects::find_effect(effect_id).is_none() {
            return Ok(());
        }
        let Some(entity) = self.find_entity(object_id) else {
            return Ok(());
        };
        let clip_start =
            self.world
                .run(|ranges: View<zexium_foundation::components::TimeRange>| {
                    ranges.get(entity).ok().map_or(0, |r| r.start_frame)
                });
        self.edit_effects(object_id, |stack| stack.push(effect_id, clip_start))
    }

    /// # Errors
    /// 次元がつながらない。
    pub fn reorder_effect(
        &mut self,
        object_id: usize,
        from: usize,
        to: usize,
    ) -> Result<(), String> {
        self.edit_effects(object_id, |stack| {
            if from < stack.0.len() && to < stack.0.len() {
                let item = stack.0.remove(from);
                stack.0.insert(to, item);
            }
        })
    }

    /// # Errors
    /// 次元がつながらない。
    pub fn set_effect_enabled(
        &mut self,
        object_id: usize,
        index: usize,
        enabled: bool,
    ) -> Result<(), String> {
        self.edit_effects(object_id, |stack| stack.set_enabled(index, enabled))
    }

    /// # Errors
    /// 次元がつながらない。
    pub fn remove_effect(&mut self, object_id: usize, index: usize) -> Result<(), String> {
        self.edit_effects(object_id, |stack| stack.remove(index))
    }

    /// エフェクトの並びを変える。次元がつながらなくなる変更は適用しない。
    fn edit_effects(
        &mut self,
        object_id: usize,
        edit: impl FnOnce(&mut EffectStack),
    ) -> Result<(), String> {
        let Some(entity) = self.find_entity(object_id) else {
            return Ok(());
        };
        let before = self.effect_stack_of(object_id);
        let mut after = EffectStack(before.clone());
        edit(&mut after);
        // 読み込んだ並びが壊れている場合は、直す操作を止めない。
        if effects::well_typed(&before) && !effects::well_typed(&after.0) {
            return Err("3Dエフェクトの後に2Dエフェクトは置けません".to_owned());
        }
        self.world.run(|mut stacks: ViewMut<EffectStack>| {
            if let Ok(mut stack) = (&mut stacks).get(entity) {
                *stack = after;
            }
        });
        self.touch();
        Ok(())
    }

    pub fn set_effect_param(&mut self, object_id: usize, index: usize, key: &str, value: f32) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut stacks: ViewMut<EffectStack>| {
            if let Ok(mut stack) = (&mut stacks).get(entity) {
                stack.set_param_f32(index, key, value);
            }
        });
        self.touch();
    }

    pub fn set_effect_param_bool(
        &mut self,
        object_id: usize,
        index: usize,
        key: &str,
        value: bool,
    ) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut stacks: ViewMut<EffectStack>| {
            if let Ok(mut stack) = (&mut stacks).get(entity) {
                stack.set_param_bool(index, key, value);
            }
        });
        self.touch();
    }

    pub fn set_effect_param_text(
        &mut self,
        object_id: usize,
        index: usize,
        key: &str,
        value: String,
    ) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut stacks: ViewMut<EffectStack>| {
            if let Ok(mut stack) = (&mut stacks).get(entity) {
                stack.set_param_text(index, key, value);
            }
        });
        self.touch();
    }

    pub fn set_effect_param_path(
        &mut self,
        object_id: usize,
        index: usize,
        key: &str,
        value: String,
    ) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut stacks: ViewMut<EffectStack>| {
            if let Ok(mut stack) = (&mut stacks).get(entity) {
                stack.set_param_path(index, key, value);
            }
        });
        self.touch();
    }

    pub fn set_effect_param_enum(&mut self, object_id: usize, index: usize, key: &str, value: u32) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut stacks: ViewMut<EffectStack>| {
            if let Ok(mut stack) = (&mut stacks).get(entity) {
                stack.set_param_enum(index, key, value);
            }
        });
        self.touch();
    }

    pub fn set_effect_param_track_ref(
        &mut self,
        object_id: usize,
        index: usize,
        key: &str,
        value: i32,
    ) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut stacks: ViewMut<EffectStack>| {
            if let Ok(mut stack) = (&mut stacks).get(entity) {
                stack.set_param_track_ref(index, key, value);
            }
        });
        self.touch();
    }

    pub fn set_effect_keyframe(
        &mut self,
        object_id: usize,
        index: usize,
        key: &str,
        keyframe: Keyframe,
    ) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut stacks: ViewMut<EffectStack>| {
            if let Ok(mut stack) = (&mut stacks).get(entity) {
                stack.set_keyframe(
                    index,
                    key,
                    keyframe.frame,
                    keyframe.value,
                    keyframe.engine_id,
                    keyframe.engine_payload,
                );
            }
        });
        self.touch();
    }

    pub fn replace_effect_keyframes(
        &mut self,
        object_id: usize,
        index: usize,
        key: &str,
        keys: Vec<zexium_foundation::types::Keyframe>,
    ) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut stacks: ViewMut<EffectStack>| {
            if let Ok(mut stack) = (&mut stacks).get(entity)
                && let Some(param) = stack
                    .0
                    .get_mut(index)
                    .and_then(|effect| effect.params.get_mut(key))
            {
                param.keyframes = keys;
            }
        });
        self.touch();
    }

    pub fn get_effect_keyframes(
        &self,
        object_id: usize,
        index: usize,
        key: &str,
    ) -> Vec<zexium_foundation::types::Keyframe> {
        let Some(entity) = self.find_entity(object_id) else {
            return Vec::new();
        };
        self.world.run(|stacks: View<EffectStack>| {
            stacks
                .get(entity)
                .ok()
                .and_then(|s| s.0.get(index))
                .and_then(|e| e.params.get(key))
                .map_or_default(|p| p.keyframes.clone())
        })
    }

    pub fn effect_stack_of(
        &self,
        object_id: usize,
    ) -> Vec<zexium_foundation::types::EffectInstance> {
        let Some(entity) = self.find_entity(object_id) else {
            return Vec::new();
        };
        self.world
            .run(|stacks: View<EffectStack>| stacks.get(entity).map_or_default(|s| s.0.clone()))
    }

    pub fn effect_param_f32(&self, object_id: usize, index: usize, key: &str) -> Option<f32> {
        let entity = self.find_entity(object_id)?;
        self.world.run(|stacks: View<EffectStack>| {
            match stacks
                .get(entity)
                .ok()?
                .0
                .get(index)?
                .params
                .get(key)?
                .static_value
            {
                zexium_foundation::types::Value::Number(v) => Some(v),
                _ => None,
            }
        })
    }
}
