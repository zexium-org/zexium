use crate::EcsWorld;
use shipyard::{Get, IntoIter, View, ViewMut};
#[cfg(test)]
use zexium_foundation::components::Layer;
use zexium_foundation::components::{ClipTarget, GroupControl, MediaSource, ObjectId};
use zexium_foundation::transform::Camera;

mod add;
mod clipboard;

const TRANSFORM_KEYS: [&str; 9] = [
    "x", "y", "z", "scale_x", "scale_y", "rot_x", "rot_y", "rot_z", "opacity",
];

impl EcsWorld {
    pub fn set_camera_params(&mut self, object_id: usize, camera: Camera) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut cameras: ViewMut<Camera>| {
            if let Ok(mut slot) = (&mut cameras).get(entity) {
                *slot = camera;
            }
        });
        self.touch();
    }

    pub fn get_camera_params(&self, object_id: usize) -> Option<Camera> {
        let entity = self.find_entity(object_id)?;
        self.world
            .run(|cameras: View<Camera>| cameras.get(entity).copied().ok())
    }

    pub fn set_group_control(&mut self, object_id: usize, gc: GroupControl) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut controls: ViewMut<GroupControl>| {
            if let Ok(mut slot) = (&mut controls).get(entity) {
                *slot = gc;
            }
        });
        self.touch();
    }

    pub fn set_clip_target(&mut self, object_id: usize, ct: ClipTarget) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        if self
            .world
            .run(|targets: View<ClipTarget>| targets.get(entity).is_ok())
        {
            self.world.run(|mut targets: ViewMut<ClipTarget>| {
                if let Ok(mut slot) = (&mut targets).get(entity) {
                    *slot = ct;
                }
            });
        } else {
            self.world.add_component(entity, ct);
        }
        self.touch();
    }

    pub fn get_clip_target(&self, object_id: usize) -> ClipTarget {
        let Some(entity) = self.find_entity(object_id) else {
            return ClipTarget::default();
        };
        self.world
            .run(|targets: View<ClipTarget>| targets.get(entity).copied().unwrap_or_default())
    }

    #[cfg(test)]

    pub fn set_layer(&mut self, object_id: usize, layer: i32) {
        let Some(entity) = self.find_entity(object_id) else {
            return;
        };
        self.world.run(|mut layers: ViewMut<Layer>| {
            if let Ok(mut slot) = (&mut layers).get(entity) {
                *slot = Layer(layer);
            }
        });
    }

    pub fn release_media_instance(&self, entity: shipyard::EntityId) {
        self.world.run(
            |media_sources: View<MediaSource>, object_ids: View<ObjectId>| {
                if let (Ok(src), Ok(obj_id)) = (media_sources.get(entity), object_ids.get(entity)) {
                    zexium_media_runtime::cache::global()
                        .release_instance(&src.path, obj_id.0 as u64);
                }
            },
        );
    }

    pub fn delete_object(&mut self, id: usize) {
        let mut target_entity = None;
        self.world.run(|object_ids: View<ObjectId>| {
            for (entity, obj_id) in object_ids.iter().with_id() {
                if obj_id.0 == id {
                    target_entity = Some(entity);
                    break;
                }
            }
        });

        if let Some(entity) = target_entity {
            self.release_media_instance(entity);
            self.world.delete_entity(entity);
            self.drop_dangling_links();
            self.update_total_frames();
        }
        self.touch();
    }

    pub fn delete_objects(&mut self, ids: &[usize]) {
        for &id in ids {
            let mut target_entity = None;
            self.world.run(|object_ids: View<ObjectId>| {
                for (entity, obj_id) in object_ids.iter().with_id() {
                    if obj_id.0 == id {
                        target_entity = Some(entity);
                        break;
                    }
                }
            });
            if let Some(entity) = target_entity {
                self.release_media_instance(entity);
                self.world.delete_entity(entity);
            }
        }
        self.drop_dangling_links();
        self.update_total_frames();
        self.touch();
    }
}
