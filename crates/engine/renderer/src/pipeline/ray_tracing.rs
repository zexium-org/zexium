//! レイトレーシングオブジェクトの合成。
//!
//! 対象のオブジェクトを 1 枚ずつ画面の画像にし、行列から求めた奥行き・傾き・速度を
//! 付けて ephekta の深度平面として合成する。

use super::host_effect::request;
use super::{ActiveObject, CapturedObjects, ComposeCacheKey, RenderEngine, create_texture};
use ngpu::api::Texture;
use zexium_ephekta::{
    Blend, DepthOfField, Light, MAX_PLANES, MotionBlur, Plane, PlaneLighting, Request, Scene,
    Surface,
};
use zexium_foundation::components::BlendMode;
use zexium_foundation::num::{floor, real};
use zexium_object_api::UNIT_SIZE_PX;

mod geometry;

/// 影を作る光線の数。光源に大きさがある場合に使う。
const SHADOW_SAMPLES: u32 = 16;
/// 発光するレイヤーへ向ける光線の数。
const EMISSIVE_SAMPLES: u32 = 64;

/// オブジェクトのエフェクトから読む合成設定。
#[derive(Default)]
struct Settings {
    lights: Vec<Request>,
    depth_of_field: Option<Request>,
    motion_blur: Option<Request>,
}

fn settings(obj: &ActiveObject) -> Settings {
    let mut settings = Settings::default();
    for (id, params) in &obj.effects {
        match id.as_str() {
            "rt_light" => settings.lights.push(request(id, params)),
            "rt_depth_of_field" => settings.depth_of_field = Some(request(id, params)),
            "rt_motion_blur" => settings.motion_blur = Some(request(id, params)),
            _ => {}
        }
    }
    settings
}

/// 発光と反射の強さ。
fn material(obj: &ActiveObject) -> [f32; 2] {
    // 画像化より前の材質は、画像に戻した時点で失われる。
    obj.effects
        .iter()
        .rev()
        .take_while(|(id, _)| id != "flatten")
        .find(|(id, _)| id == "rt_material")
        .map_or([0.0; 2], |(id, params)| {
            let values = request(id, params).values;
            ["emissive", "reflectivity"].map(|key| values.get(key).copied().unwrap_or(0.0))
        })
}

fn blend(mode: BlendMode) -> Blend {
    match mode {
        BlendMode::Normal => Blend::Normal,
        BlendMode::Add => Blend::Add,
        BlendMode::Multiply => Blend::Multiply,
        BlendMode::Screen => Blend::Screen,
        BlendMode::Overlay => Blend::Overlay,
        BlendMode::Darken => Blend::Darken,
        BlendMode::Lighten => Blend::Lighten,
        BlendMode::Difference => Blend::Difference,
        BlendMode::Exclusion => Blend::Exclusion,
    }
}

impl RenderEngine {
    /// 単独の立体のメッシュと奥行き。画像化した後とまとめて描く分は平面になる。
    fn solid_surface(&self, group: &[ActiveObject]) -> Option<Surface> {
        let [obj] = group else {
            return None;
        };
        obj.effects
            .iter()
            .rev()
            .take_while(|(id, _)| id != "flatten")
            .any(|(id, _)| id == "extrude")
            .then(|| self.surface(obj.clip_instance))?
    }

    /// `controller` がまとめた `objects` を光線追跡で合成する。
    pub(super) fn render_ray_traced(
        &mut self,
        world: &zexium_ecs::EcsWorld,
        controller: &ActiveObject,
        objects: &[ActiveObject],
        captured: &CapturedObjects,
        depth: u32,
        timeline_frame: i32,
    ) -> Option<Texture> {
        let settings = settings(controller);
        // 動きは 1 フレーム前の行列との差。
        let previous = settings.motion_blur.as_ref().map(|_| {
            zexium_ecs::systems::get_active_objects_system_at(
                world,
                world.active_scene(),
                timeline_frame.saturating_sub(1),
            )
            .1
        });
        let [width, height] = [self.render_width, self.render_height];
        let screen = [width, height].map(|side| real(usize::try_from(side).unwrap_or(usize::MAX)));
        let mut planes = Vec::new();
        let mut emits = false;
        // 上限を超える分は、最後の 1 枚にまとめて描く。
        let singles = if objects.len() > MAX_PLANES {
            MAX_PLANES.saturating_sub(1)
        } else {
            objects.len()
        };
        let (head, rest) = objects.split_at(singles);
        let groups = head
            .iter()
            .map(std::slice::from_ref)
            .chain((!rest.is_empty()).then_some(rest));
        for group in groups {
            let Some(obj) = group.first() else {
                continue;
            };
            // 単独の平面の合成モードは、平面どうしの合成で適用する。
            let mut drawn = group.to_vec();
            let mut mode = BlendMode::Normal;
            if let [only] = drawn.as_mut_slice() {
                mode = std::mem::replace(&mut only.blend_mode, BlendMode::Normal);
            }
            let image = self.render_composed_texture(
                world,
                &drawn,
                captured,
                width,
                height,
                ComposeCacheKey::Plane(obj.clip_instance),
                depth.saturating_add(1),
                None,
                timeline_frame,
            )?;
            let (center_depth, slope) = geometry::surface(&obj.mvp, screen, UNIT_SIZE_PX);
            let [emissive, reflectivity] = material(obj);
            emits |= emissive > 0.0;
            let before = previous
                .iter()
                .flat_map(|captured| captured.values().flatten())
                .find(|other| other.clip_instance == obj.clip_instance);
            planes.push(Plane {
                slope,
                blend: blend(mode),
                velocity: before.map_or(([[0.0; 2]; 2], [0.0; 2]), |other| {
                    geometry::velocity(&other.mvp, &obj.mvp, screen, UNIT_SIZE_PX)
                }),
                emissive,
                reflectivity,
                surface: self.solid_surface(group),
                ..Plane::new(image, center_depth)
            });
        }

        let view = objects.first().map(|obj| obj.view_projection);
        let target = create_texture(&self.device, "Ray Traced", width, height);
        let scene = Scene {
            lighting: view
                .filter(|_| emits || !settings.lights.is_empty())
                .map(|view| lighting(&settings.lights, &view, screen)),
            depth_of_field: view.zip(settings.depth_of_field.as_ref()).and_then(
                |(view, request)| {
                    let get = |key: &str| request.values.get(key).copied().unwrap_or(0.0);
                    let [_, _, focus_depth] =
                        geometry::project(&view, [0.0, 0.0, get("focus")], screen)?;
                    Some(DepthOfField {
                        focus_depth,
                        aperture: get("aperture"),
                        max_radius: get("max_radius"),
                        blades: count(get("blades")),
                    })
                },
            ),
            motion_blur: settings.motion_blur.as_ref().map(|request| {
                let get = |key: &str| request.values.get(key).copied().unwrap_or(0.0);
                MotionBlur {
                    shutter: get("shutter") / 360.0,
                    samples: count(get("samples").max(2.0)),
                }
            }),
            planes,
        };
        let result = self
            .compositor()
            .and_then(|compositor| compositor.render(scene, &target));
        match result {
            Ok(()) => Some(target),
            Err(err) => {
                eprintln!("{}", t!("[Zexium] ephekta実行失敗: %{arg0}", arg0 = err));
                None
            }
        }
    }
}

/// 四捨五入した個数・番号。
fn count(value: f32) -> u32 {
    u32::try_from(floor(value.round())).unwrap_or(u32::MAX)
}

fn difference([ax, ay, az]: [f32; 3], [bx, by, bz]: [f32; 3]) -> [f32; 3] {
    [ax - bx, ay - by, az - bz]
}

/// 光源のエフェクトを、画面の画素と奥行きで表した光源へ写す。
fn lighting(requests: &[Request], view: &[f32; 16], screen: [f32; 2]) -> PlaneLighting {
    let mut lights = Vec::new();
    let mut ambient = [0.0; 3];
    for request in requests {
        let get = |key: &str| request.values.get(key).copied().unwrap_or(0.0);
        let color = ["color_r", "color_g", "color_b"].map(get);
        let intensity = get("intensity").max(0.0);
        let radius = get("radius").max(0.0);
        let kind = count(get("type"));
        if kind == 2 {
            for (sum, channel) in ambient.iter_mut().zip(color) {
                *sum += channel * intensity;
            }
            continue;
        }
        let Some(position) = geometry::project(view, [get("x"), get("y"), get("z")], screen) else {
            continue;
        };
        if kind == 0 {
            lights.push(Light::Point {
                position,
                color,
                intensity,
                radius,
            });
        } else if let Some(origin) = geometry::project(view, [0.0; 3], screen) {
            // 平行光は、指定位置から原点へ向かう向き。
            lights.push(Light::Directional {
                direction: difference(origin, position),
                color,
                intensity,
                radius,
            });
        }
    }
    lights.truncate(8);
    PlaneLighting {
        lights,
        ambient,
        shadow_samples: SHADOW_SAMPLES,
        emissive_samples: EMISSIVE_SAMPLES,
    }
}
