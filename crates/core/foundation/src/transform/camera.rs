//! カメラと投影。

use super::{GlobalMatrix, mat4_mul, translation_of};
use shipyard::{Component, Unique};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    Perspective { fov_deg: f32 },
}

pub const DEFAULT_FOV_DEG: f32 = 45.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetLayerMode {
    Origin,
    CameraRelative,
    Layer(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Component, Unique)]
pub struct Camera {
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub target_z: f32,
    pub near: f32,
    pub far: f32,
    pub tilt_deg: f32,
    pub fov_deg: f32,
    pub target_layer_mode: TargetLayerMode,
    pub zbuffer_enabled: bool,
    pub focus_distance: f32,
    pub depth_blur_strength: f32,
}

impl Camera {
    #[must_use]
    pub fn for_resolution(project_width: f32, project_height: f32) -> Self {
        let half_fov = (DEFAULT_FOV_DEG * 0.5).to_radians();
        let pos_z = (project_height.max(1.0) * 0.5) / half_fov.tan();
        Self {
            pos_x: 0.0,
            pos_y: 0.0,
            pos_z,
            target_x: 0.0,
            target_y: 0.0,
            target_z: 0.0,
            near: (pos_z * 0.01).max(0.1),
            far: (pos_z * 100.0).max(project_width.max(project_height) * 10.0),
            tilt_deg: 0.0,
            fov_deg: DEFAULT_FOV_DEG,
            target_layer_mode: TargetLayerMode::Origin,
            zbuffer_enabled: false,
            focus_distance: pos_z,
            depth_blur_strength: 0.0,
        }
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self::for_resolution(
            u32_to_f32(crate::config::PROJECT_DEFAULT_WIDTH),
            u32_to_f32(crate::config::PROJECT_DEFAULT_HEIGHT),
        )
    }
}

fn u32_to_f32(value: u32) -> f32 {
    value.to_string().parse().unwrap_or(f32::MAX)
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = v[2]
        .mul_add(v[2], v[1].mul_add(v[1], v[0] * v[0]))
        .sqrt()
        .max(1e-6);
    [v[0] / len, v[1] / len, v[2] / len]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[2].mul_add(-b[1], a[1] * b[2]),
        a[0].mul_add(-b[2], a[2] * b[0]),
        a[1].mul_add(-b[0], a[0] * b[1]),
    ]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[2].mul_add(b[2], a[1].mul_add(b[1], a[0] * b[0]))
}

#[must_use]
pub fn compute_view_matrix(cam: &Camera) -> [f32; 16] {
    let eye = [cam.pos_x, cam.pos_y, cam.pos_z];
    let target = [cam.target_x, cam.target_y, cam.target_z];
    let up = [0.0f32, 1.0, 0.0];

    let f = normalize([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]);
    let s0 = normalize(cross(f, up));
    let u0 = cross(s0, f);

    let (st, ct) = cam.tilt_deg.to_radians().sin_cos();
    let s = [
        u0[0].mul_add(st, s0[0] * ct),
        u0[1].mul_add(st, s0[1] * ct),
        u0[2].mul_add(st, s0[2] * ct),
    ];
    let u = [
        s0[0].mul_add(-st, u0[0] * ct),
        s0[1].mul_add(-st, u0[1] * ct),
        s0[2].mul_add(-st, u0[2] * ct),
    ];

    [
        s[0],
        u[0],
        -f[0],
        0.0,
        s[1],
        u[1],
        -f[1],
        0.0,
        s[2],
        u[2],
        -f[2],
        0.0,
        -dot(s, eye),
        -dot(u, eye),
        dot(f, eye),
        1.0,
    ]
}

#[must_use]
pub fn compute_perspective_matrix(fov_deg: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let f = 1.0 / (fov_deg.to_radians() * 0.5).tan();
    let range_inv = 1.0 / (near - far);
    [
        f / aspect,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        far * range_inv,
        -1.0,
        0.0,
        0.0,
        near * far * range_inv,
        0.0,
    ]
}

#[must_use]
pub fn view_space_depth(global: &GlobalMatrix, cam: &Camera) -> f32 {
    let (x, y, z) = translation_of(global);
    let view = compute_view_matrix(cam);
    -(view[10].mul_add(z, view[6].mul_add(y, view[2] * x)) + view[14])
}

#[must_use]
pub fn compute_mvp(
    global: &GlobalMatrix,
    cam: &Camera,
    project_width: f32,
    project_height: f32,
    projection: Projection,
) -> [f32; 16] {
    match projection {
        Projection::Perspective { fov_deg } => {
            let view = compute_view_matrix(cam);
            let aspect = project_width.max(1.0) / project_height.max(1.0);
            let proj = compute_perspective_matrix(fov_deg, aspect, cam.near, cam.far);
            mat4_mul(&proj, &mat4_mul(&view, &global.0))
        }
    }
}
