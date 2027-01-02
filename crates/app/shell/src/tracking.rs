//! モーショントラッキングの解析。画面の画素から矩形の移動と拡大を追う。

use std::collections::HashMap;
use zexium_foundation::num;

use contixion::gpu::{Device, Queue};
use zexium_actions::{AnyAction, PropertyAction, TrackRef};
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::{get_active_objects_system_at, numeric_params};
use zexium_renderer::RenderEngine;

use crate::properties::zexium_easing_id;
use crate::timeline::Placement;

/// クリップの全フレームを描いて追跡し、結果をキーフレームにする編集を返す。
///
/// 追跡対象は、下のレイヤーの画面かオブジェクト自身。描き終わるまで戻らない。
pub fn analyze<'d>(
    (device, queue): (Device<'d>, Queue<'d>),
    world: &EcsWorld,
    id: usize,
    index: usize,
    placement: Placement,
) -> Vec<AnyAction> {
    let Some(effect) = world.effect_stack_of(id).into_iter().nth(index) else {
        return Vec::new();
    };
    let values: HashMap<_, _> = effect
        .params
        .iter()
        .map(|(key, param)| (key.clone(), param.static_value.clone()))
        .collect();
    let values = numeric_params(&values);
    let get = |key: &str, default: f32| values.get(key).copied().unwrap_or(default);
    let project = world.get_project();
    let [width, height] = [project.width as usize, project.height as usize];
    let area = Area {
        center: [
            num::real_u32(project.width) / 2.0 + get("rect_x", 0.0),
            num::real_u32(project.height) / 2.0 + get("rect_y", 0.0),
        ],
        size: [get("rect_width", 100.0), get("rect_height", 100.0)].map(|v| v.max(1.0)),
    };
    let own = get("target", 0.0) > 0.5;
    let mut engine = match RenderEngine::new(device, queue, project.width, project.height) {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("[Zexium] {error}");
            return Vec::new();
        }
    };
    engine.wait_for_media = true;
    let scene = world.active_scene();
    let mut tracker: Option<Tracker> = None;
    let mut tracks: [Vec<f32>; 3] = Default::default();
    for frame in placement.start..placement.end {
        let (mut active, captured) = get_active_objects_system_at(world, scene, frame);
        active.retain_mut(|object| {
            if own {
                object.effects.clear();
                object.layer == placement.layer
            } else {
                object.layer < placement.layer
            }
        });
        engine.render(world, &active, &captured, &project);
        let image = Gray::from_rgba8(&engine.read_frame_rgba8(), width, height);
        let (center, scale) = if let Some(tracker) = &mut tracker {
            tracker.advance(&image)
        } else {
            tracker = Some(Tracker::new(&image, area));
            (area.center, 1.0)
        };
        let found = [
            center[0] - area.center[0],
            center[1] - area.center[1],
            scale * 100.0,
        ];
        for (track, value) in tracks.iter_mut().zip(found) {
            track.push(value);
        }
    }
    let radius = num::floor(get("smooth", 0.0).max(0.0));
    ["x", "y", "zoom"]
        .into_iter()
        .zip(tracks)
        .flat_map(|(key, track)| {
            (placement.start..)
                .zip(smooth(&track, radius))
                .map(move |(frame, value)| {
                    AnyAction::Property(PropertyAction::SetKeyframe {
                        target: TrackRef::Effect {
                            id,
                            index,
                            key: key.to_owned(),
                        },
                        frame,
                        value,
                        engine_id: zexium_easing_id().to_owned(),
                        engine_payload: Vec::new(),
                    })
                })
        })
        .collect()
}

/// 1 画素を明るさにした画像。
pub struct Gray {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

impl Gray {
    pub(crate) fn from_rgba8(rgba: &[u8], width: usize, height: usize) -> Self {
        let values = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                0.114f32.mul_add(
                    f32::from(p[2]),
                    0.587f32.mul_add(f32::from(p[1]), 0.299 * f32::from(p[0])),
                )
            })
            .collect();
        Self {
            width,
            height,
            values,
        }
    }

    /// 範囲外は端の値。
    fn at(&self, x: f32, y: f32) -> f32 {
        let clamp = |v: f32, size: usize| num::floor(v.max(0.0)).min(size.saturating_sub(1));
        let index = clamp(y, self.height) * self.width + clamp(x, self.width);
        self.values.get(index).copied().unwrap_or(0.0)
    }
}

/// 追跡する矩形。中心と寸法は画像の画素。
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub(crate) center: [f32; 2],
    pub(crate) size: [f32; 2],
}

/// 比較に使う格子の 1 辺。
const GRID: usize = 32;

/// 矩形を格子で標本化し、平均を引いた値。
fn sample(image: &Gray, [cx, cy]: [f32; 2], [w, h]: [f32; 2]) -> Vec<f32> {
    let offset = |i: usize, size: f32| ((num::real(i) + 0.5) / num::real(GRID) - 0.5) * size;
    let mut values: Vec<f32> = (0..GRID * GRID)
        .map(|i| image.at(cx + offset(i % GRID, w), cy + offset(i / GRID, h)))
        .collect();
    let mean = values.iter().sum::<f32>() / num::real(values.len());
    for value in &mut values {
        *value -= mean;
    }
    values
}

/// 最初の矩形の見た目を、続く画像で探し続ける。
pub struct Tracker {
    template: Vec<f32>,
    size: [f32; 2],
    center: [f32; 2],
    scale: f32,
}

impl Tracker {
    pub(crate) fn new(first: &Gray, area: Area) -> Self {
        Self {
            template: sample(first, area.center, area.size),
            size: area.size,
            center: area.center,
            scale: 1.0,
        }
    }

    /// 直前の位置の周りを探し、(中心, 拡大率) を返す。
    pub(crate) fn advance(&mut self, image: &Gray) -> ([f32; 2], f32) {
        let longest = self.size[0].max(self.size[1]) * self.scale;
        let reach = (longest / 2.0).clamp(16.0, 96.0);
        // 同じ一致なら、動きと拡大の小さい方を選ぶ。
        let score = |center: [f32; 2], scale: f32| {
            let size = self.size.map(|v| v * scale);
            let difference: f32 = sample(image, center, size)
                .iter()
                .zip(&self.template)
                .map(|(a, b)| (a - b).abs())
                .sum();
            let moved = (center[0] - self.center[0]).hypot(center[1] - self.center[1]);
            moved.mul_add(0.01, difference) + (scale / self.scale - 1.0).abs()
        };
        let mut best = (score(self.center, self.scale), self.center, self.scale);
        let first_step = (reach / 8.0).max(1.0);
        let mut radius = reach;
        // 刻みを 1/4 にしながら、0.5 画素まで絞り込む。
        for step in std::iter::successors(Some(first_step), |step| Some(step / 4.0))
            .take_while(|step| *step >= 0.5)
        {
            let origin = best;
            let count = num::trunc_i32(f64::from((radius / step).ceil()));
            for scale in [0.97, 1.0, 1.03].map(|s| origin.2 * s) {
                for y in -count..=count {
                    for x in -count..=count {
                        let center = [
                            num::real_signed(x).mul_add(step, origin.1[0]),
                            num::real_signed(y).mul_add(step, origin.1[1]),
                        ];
                        let value = score(center, scale);
                        if value < best.0 {
                            best = (value, center, scale);
                        }
                    }
                }
            }
            radius = step;
        }
        (self.center, self.scale) = (best.1, best.2);
        (self.center, self.scale)
    }
}

/// 前後 `radius` 個の移動平均。
pub fn smooth(values: &[f32], radius: usize) -> Vec<f32> {
    (0..values.len())
        .map(|i| {
            let range = i.saturating_sub(radius)..(i + radius + 1).min(values.len());
            let around = values.get(range).unwrap_or_default();
            around.iter().sum::<f32>() / num::real(around.len())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Area, Gray, Tracker, smooth};

    fn scene(cx: usize, cy: usize) -> Gray {
        let (width, height) = (200_usize, 120_usize);
        let rgba: Vec<u8> = (0..width * height)
            .flat_map(|i| {
                let (x, y) = (i % width, i / width);
                let inside = x.abs_diff(cx) < 10 && y.abs_diff(cy) < 10;
                let value = if inside {
                    120 + u8::try_from((x + 200 - cx) * 7 % 100).unwrap_or(u8::MAX)
                } else {
                    20
                };
                [value, value, value, 255]
            })
            .collect();
        Gray::from_rgba8(&rgba, width, height)
    }

    #[test]
    fn follows_a_moving_patch() {
        let area = Area {
            center: [50.0, 60.0],
            size: [28.0, 28.0],
        };
        let mut tracker = Tracker::new(&scene(50, 60), area);
        let mut last = [0.0; 2];
        for step in 1..=5 {
            last = tracker.advance(&scene(50 + step * 9, 60 - step * 3)).0;
        }
        assert!(
            (last[0] - 95.0).abs() < 1.5 && (last[1] - 45.0).abs() < 1.5,
            "{last:?}"
        );
        assert_eq!(smooth(&[0.0, 3.0, 6.0], 1), [1.5, 3.0, 4.5]);
    }
}
