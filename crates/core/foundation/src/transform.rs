use crate::components::ParamAccess;
use shipyard::Component;
use zexium_object_api::UNIT_SIZE_PX;

mod camera;
mod matrix;

pub use camera::{
    Camera, DEFAULT_FOV_DEG, Projection, TargetLayerMode, compute_mvp, compute_perspective_matrix,
    compute_view_matrix, view_space_depth,
};
pub use matrix::{
    compute_chained_matrix, compute_global_matrix, compute_relative_matrix, mat4_inverse, mat4_mul,
    translation_of,
};

#[derive(Clone, Copy, Debug, Component)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rot_x: f32,
    pub rot_y: f32,
    pub rot_z: f32,
    pub opacity: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub center_z: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rot_x: 0.0,
            rot_y: 0.0,
            rot_z: 0.0,
            opacity: 1.0,
            center_x: 0.0,
            center_y: 0.0,
            center_z: 0.0,
        }
    }
}

impl ParamAccess for Transform {
    fn get_param(&self, key: &str) -> Option<f32> {
        Some(match key {
            "x" => self.x,
            "y" => self.y,
            "z" => self.z,
            "scale_x" => self.scale_x,
            "scale_y" => self.scale_y,
            "rot_x" => self.rot_x,
            "rot_y" => self.rot_y,
            "rot_z" => self.rot_z,
            "opacity" => self.opacity,
            "center_x" => self.center_x,
            "center_y" => self.center_y,
            "center_z" => self.center_z,
            _ => return None,
        })
    }
    fn set_param(&mut self, key: &str, value: f32) -> bool {
        match key {
            "x" => self.x = value,
            "y" => self.y = value,
            "z" => self.z = value,
            "scale_x" => self.scale_x = value,
            "scale_y" => self.scale_y = value,
            "rot_x" => self.rot_x = value,
            "rot_y" => self.rot_y = value,
            "rot_z" => self.rot_z = value,
            "opacity" => self.opacity = value,
            "center_x" => self.center_x = value,
            "center_y" => self.center_y = value,
            "center_z" => self.center_z = value,
            _ => return false,
        }
        true
    }
}

#[derive(Clone, Copy, Debug, Component)]
pub struct GlobalMatrix(pub [f32; 16]);

impl Default for GlobalMatrix {
    fn default() -> Self {
        compute_global_matrix(&Transform::default())
    }
}

impl From<&Transform> for zexium_schema::Transform {
    fn from(value: &Transform) -> Self {
        Self {
            x: value.x,
            y: value.y,
            z: value.z,
            scale_x: value.scale_x,
            scale_y: value.scale_y,
            rot_x: value.rot_x,
            rot_y: value.rot_y,
            rot_z: value.rot_z,
            opacity: value.opacity,
            center_x: value.center_x,
            center_y: value.center_y,
            center_z: value.center_z,
        }
    }
}

impl TryFrom<&zexium_schema::Transform> for Transform {
    type Error = String;

    fn try_from(value: &zexium_schema::Transform) -> Result<Self, Self::Error> {
        Ok(Self {
            x: value.x,
            y: value.y,
            z: value.z,
            scale_x: value.scale_x,
            scale_y: value.scale_y,
            rot_x: value.rot_x,
            rot_y: value.rot_y,
            rot_z: value.rot_z,
            opacity: value.opacity,
            center_x: value.center_x,
            center_y: value.center_y,
            center_z: value.center_z,
        })
    }
}

pub fn rescale_for_source(global: &GlobalMatrix, source_w: f32, source_h: f32) -> GlobalMatrix {
    let mut m = global.0;
    let ratio_w = source_w / UNIT_SIZE_PX;
    let ratio_h = source_h / UNIT_SIZE_PX;
    for value in m.iter_mut().take(4) {
        *value *= ratio_w;
    }
    for value in m.iter_mut().skip(4).take(4) {
        *value *= ratio_h;
    }
    GlobalMatrix(m)
}

pub fn scale_to_pixels(global: &GlobalMatrix, width_px: f32, height_px: f32) -> GlobalMatrix {
    let mut m = global.0;
    for value in m.iter_mut().take(4) {
        *value *= width_px;
    }
    for value in m.iter_mut().skip(4).take(4) {
        *value *= height_px;
    }
    GlobalMatrix(m)
}
