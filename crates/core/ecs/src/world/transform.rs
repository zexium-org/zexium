use crate::EcsWorld;
use shipyard::{Get, UniqueViewMut, View, ViewMut};
use zexium_foundation::components::ParamAccess;
use zexium_foundation::transform::{Camera, Transform};

impl EcsWorld {
    pub fn set_transform_param(&mut self, object_id: usize, key: &str, value: f32) {
        if let Some(mut transform) = self.get_transform(object_id)
            && transform.set_param(key, value)
        {
            self.set_transform(object_id, transform);
        }
    }

    pub fn get_transform(&self, object_id: usize) -> Option<Transform> {
        let entity = self.find_entity(object_id)?;
        self.world
            .run(|transforms: View<Transform>| transforms.get(entity).ok().copied())
    }

    pub fn set_transform(&mut self, object_id: usize, t: Transform) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut transforms: ViewMut<Transform>| {
            if let Ok(mut slot) = (&mut transforms).get(entity) {
                *slot = t;
            }
        });
        self.sync_constant_tracks(object_id, &t);
        self.touch();
    }

    pub fn set_camera(&mut self, camera: Camera) {
        self.world
            .run(|mut slot: UniqueViewMut<Camera>| *slot = camera);
        self.touch();
    }
}
