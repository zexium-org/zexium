use zexium_actions::PreviewAction;
use zexium_ecs::EcsWorld;
use zexium_foundation::transform::Transform;

use crate::Workspace;
use crate::property::require_static;
use crate::timeline::require_object;

impl Workspace {
    pub(crate) fn preview(&mut self, action: PreviewAction) -> Result<(), String> {
        let project = self.active_mut();
        match action {
            PreviewAction::SelectObject { id } => {
                require_object(&project.world, id)?;
                project.world.select_id(id, true);
                Ok(())
            }
            PreviewAction::ClearSelection => {
                project.world.clear_selection();
                Ok(())
            }
            action => project.edit(|world| edit_placement(world, action)),
        }
    }
}

fn edit_placement(world: &mut EcsWorld, action: PreviewAction) -> Result<(), String> {
    match action {
        PreviewAction::MoveObjects { moves } => {
            for &(id, ..) in &moves {
                require_editable(world, id, &["x", "y"])?;
            }
            for (id, x, y) in moves {
                update_transform(world, id, |t| (t.x, t.y) = (x, y));
            }
        }
        PreviewAction::ScaleObject {
            id,
            scale_x,
            scale_y,
        } => {
            require_editable(world, id, &["scale_x", "scale_y"])?;
            update_transform(world, id, |t| (t.scale_x, t.scale_y) = (scale_x, scale_y));
        }
        PreviewAction::RotateObject { id, rot_z } => {
            require_editable(world, id, &["rot_z"])?;
            update_transform(world, id, |t| t.rot_z = rot_z);
        }
        PreviewAction::SetCenterOffset {
            id,
            center_x,
            center_y,
        } => {
            require_editable(world, id, &["center_x", "center_y"])?;
            update_transform(world, id, |t| {
                (t.center_x, t.center_y) = (center_x, center_y);
            });
        }
        PreviewAction::SetCamera { id, camera } => {
            let mut target = world
                .get_camera_params(id)
                .ok_or_else(|| format!("カメラではありません: {id}"))?;
            [target.pos_x, target.pos_y, target.pos_z] = camera.pos;
            [target.target_x, target.target_y, target.target_z] = camera.target;
            target.near = camera.near;
            target.far = camera.far;
            target.tilt_deg = camera.tilt_deg;
            target.fov_deg = camera.fov_deg;
            target.focus_distance = camera.focus_distance;
            target.depth_blur_strength = camera.depth_blur_strength;
            world.set_camera_params(id, target);
        }
        PreviewAction::SelectObject { .. } | PreviewAction::ClearSelection => {}
    }
    Ok(())
}

fn require_editable(world: &EcsWorld, id: usize, keys: &[&str]) -> Result<(), String> {
    require_object(world, id)?;
    keys.iter()
        .try_for_each(|key| require_static(world, id, key, world.get_transform(id)))
}

fn update_transform(world: &mut EcsWorld, id: usize, f: impl FnOnce(&mut Transform)) {
    if let Some(mut transform) = world.get_transform(id) {
        f(&mut transform);
        world.set_transform(id, transform);
    }
}
