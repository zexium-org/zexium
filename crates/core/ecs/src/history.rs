use shipyard::{Get, IntoIter, Unique, View, ViewMut, World};

pub trait HistoryCommand: Send + Sync {
    fn description(&self) -> &str {
        "Command"
    }
    fn apply(&mut self, world: &mut World);
    fn revert(&mut self, world: &mut World);
}

#[derive(Unique)]
pub struct HistoryStack {
    done: Vec<Box<dyn HistoryCommand>>,
    undone: Vec<Box<dyn HistoryCommand>>,
    max_depth: usize,
}

impl HistoryStack {
    pub fn new() -> Self {
        Self::with_max_depth(zexium_foundation::config::UNDO_HISTORY_LIMIT)
    }

    pub fn with_max_depth(max_depth: usize) -> Self {
        Self {
            done: Vec::new(),
            undone: Vec::new(),
            max_depth: max_depth.max(1),
        }
    }

    pub fn push(&mut self, command: Box<dyn HistoryCommand>) {
        self.done.push(command);
        if self.done.len() > self.max_depth {
            self.done.remove(0);
        }
        self.undone.clear();
    }

    pub fn pop_done(&mut self) -> Option<Box<dyn HistoryCommand>> {
        self.done.pop()
    }

    pub fn pop_undone(&mut self) -> Option<Box<dyn HistoryCommand>> {
        self.undone.pop()
    }

    pub fn push_done(&mut self, command: Box<dyn HistoryCommand>) {
        self.done.push(command);
        if self.done.len() > self.max_depth {
            self.done.remove(0);
        }
    }

    pub fn push_undone(&mut self, command: Box<dyn HistoryCommand>) {
        self.undone.push(command);
    }

    pub fn undo(&mut self, world: &mut World) -> bool {
        if let Some(mut command) = self.done.pop() {
            command.revert(world);
            self.undone.push(command);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self, world: &mut World) -> bool {
        if let Some(mut command) = self.undone.pop() {
            command.apply(world);
            self.done.push(command);
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub fn done_len(&self) -> usize {
        self.done.len()
    }

    pub fn undone_len(&self) -> usize {
        self.undone.len()
    }

    pub fn clear(&mut self) {
        self.done.clear();
        self.undone.clear();
    }
}

impl Default for HistoryStack {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct PropertyChangeCommand {
    pub object_id: usize,
    pub effect_index: usize,
    pub key: String,
    pub old_value: f32,
    pub new_value: f32,
    pub desc: String,
}

impl PropertyChangeCommand {
    pub fn new(
        object_id: usize,
        effect_index: usize,
        key: impl Into<String>,
        old_value: f32,
        new_value: f32,
    ) -> Self {
        let key = key.into();
        let desc = format!("Change {} to {}", key, new_value);
        Self {
            object_id,
            effect_index,
            key,
            old_value,
            new_value,
            desc,
        }
    }
}

impl HistoryCommand for PropertyChangeCommand {
    fn description(&self) -> &str {
        &self.desc
    }

    fn apply(&mut self, world: &mut World) {
        set_param_internal(
            world,
            self.object_id,
            self.effect_index,
            &self.key,
            self.new_value,
        );
        notify_object_effect(world, self.object_id, self.effect_index, false);
    }

    fn revert(&mut self, world: &mut World) {
        set_param_internal(
            world,
            self.object_id,
            self.effect_index,
            &self.key,
            self.old_value,
        );
        notify_object_effect(world, self.object_id, self.effect_index, true);
    }
}

use zexium_foundation::components::ObjectId;

fn set_param_internal(
    world: &mut World,
    object_id: usize,
    effect_index: usize,
    key: &str,
    value: f32,
) {
    world.run(
        |ids: View<ObjectId>, mut stacks: ViewMut<crate::effects::EffectStack>| {
            for (entity, id) in ids.iter().with_id() {
                if id.0 == object_id {
                    if let Ok(mut stack) = (&mut stacks).get(entity) {
                        if let Some(inst) = stack.0.get_mut(effect_index) {
                            if let Some(param) = inst.params.get_mut(key) {
                                param.static_value = zexium_foundation::types::Value::Number(value);
                            }
                        }
                    }
                    break;
                }
            }
        },
    );
}

fn effect_params_f32(
    effect_id: &str,
    params: &std::collections::HashMap<String, zexium_foundation::types::EffectParam>,
) -> Vec<f32> {
    let Some(source) = zexium_effects::loader::by_id(effect_id) else {
        return Vec::new();
    };
    source
        .param_schema()
        .iter()
        .map(|schema| {
            params
                .get(&schema.key)
                .map_or(schema.default_float, |p| match &p.static_value {
                    zexium_foundation::types::Value::Number(v) => *v,
                    zexium_foundation::types::Value::Bool(v) => u8::from(*v) as f32,
                    zexium_foundation::types::Value::Enum(v) => *v as f32,
                    _ => schema.default_float,
                })
        })
        .collect()
}

fn notify_object_effect(world: &World, object_id: usize, effect_index: usize, restored: bool) {
    let effect = world.run(
        |ids: View<ObjectId>, stacks: View<crate::effects::EffectStack>| {
            for (entity, id) in ids.iter().with_id() {
                if id.0 == object_id {
                    return stacks.get(entity).ok().and_then(|s| {
                        s.0.get(effect_index).map(|e| {
                            (
                                e.effect_id.clone(),
                                effect_params_f32(&e.effect_id, &e.params),
                            )
                        })
                    });
                }
            }
            None
        },
    );
    if let Some((id, values)) = effect {
        notify_effect_params(&id, &values, restored);
    }
}

pub fn notify_effect_params(effect_id: &str, values: &[f32], restored: bool) {
    let Some(source) = zexium_effects::loader::by_id(effect_id) else {
        return;
    };
    let plugin = source.as_ref();
    unsafe {
        if restored {
            if let Some(f) = plugin.vtable.on_property_restored {
                f(values.as_ptr(), values.len() as u32);
            }
        } else if let Some(f) = plugin.vtable.on_property_edited {
            f(values.as_ptr(), values.len() as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shipyard::{UniqueView, UniqueViewMut};

    #[test]
    fn history_stack_push_undo_redo_max_depth() {
        let mut world = World::new();
        let mut stack = HistoryStack::with_max_depth(2);

        #[derive(Default, Unique)]
        struct Counter(i32);
        world.add_unique(Counter(0));

        struct AddCmd(i32);
        impl HistoryCommand for AddCmd {
            fn apply(&mut self, world: &mut World) {
                world.run(|mut c: UniqueViewMut<Counter>| c.0 += self.0);
            }
            fn revert(&mut self, world: &mut World) {
                world.run(|mut c: UniqueViewMut<Counter>| c.0 -= self.0);
            }
        }

        let mut cmd1 = AddCmd(10);
        cmd1.apply(&mut world);
        stack.push(Box::new(cmd1));

        let mut cmd2 = AddCmd(20);
        cmd2.apply(&mut world);
        stack.push(Box::new(cmd2));

        assert_eq!(world.run(|c: UniqueView<Counter>| c.0), 30);
        assert_eq!(stack.done_len(), 2);

        assert!(stack.undo(&mut world));
        assert_eq!(world.run(|c: UniqueView<Counter>| c.0), 10);
        assert_eq!(stack.done_len(), 1);
        assert_eq!(stack.undone_len(), 1);

        assert!(stack.redo(&mut world));
        assert_eq!(world.run(|c: UniqueView<Counter>| c.0), 30);
        assert_eq!(stack.done_len(), 2);
        assert_eq!(stack.undone_len(), 0);

        let mut cmd3 = AddCmd(30);
        cmd3.apply(&mut world);
        stack.push(Box::new(cmd3));

        let mut cmd4 = AddCmd(40);
        cmd4.apply(&mut world);
        stack.push(Box::new(cmd4));

        assert_eq!(stack.done_len(), 2);
    }
}
