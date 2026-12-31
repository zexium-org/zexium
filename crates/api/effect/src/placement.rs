//! 画素ではなく、オブジェクトの配置を変えるエフェクトの ABI。
//!
//! ホストは行列を作る前に、エフェクトの並び順で `Placement` を書き換えさせる。
//! 座標は画素で、y は上、z は手前が正。

/// ビルボードの向き。
pub const BILLBOARD_NONE: u32 = 0;
pub const BILLBOARD_SPHERICAL: u32 = 1;
pub const BILLBOARD_CYLINDRICAL: u32 = 2;

/// `lazy` のビット。ここまでの配置のうち、この位置で画像へ反映する成分。
pub const LAZY_POSITION: u32 = 1;
pub const LAZY_ZOOM: u32 = 2;
pub const LAZY_ROTATION: u32 = 4;
pub const LAZY_CAMERA: u32 = 8;
/// 遅延描画があることを示す。反映する成分が無くても立てる。
pub const LAZY_ACTIVE: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// カメラの前に世界座標へ掛ける行列（列優先）。
    pub world: [f32; 16],
    /// 回転・拡大の基準点。外接矩形の中心が原点で、幅と高さを 1 とする割合。
    pub anchor_unit: [f32; 2],
    /// 基準点へ加える画素数。
    pub anchor_px: [f32; 2],
    /// 基準点を移しても、画像の見た目の位置を変えない。
    pub keep_position: u32,
    /// 視野角（度）。
    pub fov_deg: f32,
    /// 視野角の変更に合わせてカメラを前後させ、z = 0 の大きさを保つ。
    pub keep_size: u32,
    pub billboard: u32,
    /// `LAZY_ACTIVE` があれば、この位置までのエフェクトは配置前の画像へ掛ける。
    pub lazy: u32,
    /// 入力: カメラから注視点までの距離（画素）。
    pub camera_distance: f32,
    /// 配置前の画像の拡大率。オブジェクトの中心が基準。
    pub zoom: f32,
}

impl Placement {
    #[must_use]
    pub const fn new(fov_deg: f32, camera_distance: f32) -> Self {
        Self {
            world: IDENTITY,
            anchor_unit: [0.0; 2],
            anchor_px: [0.0; 2],
            keep_position: 0,
            fov_deg,
            keep_size: 0,
            billboard: BILLBOARD_NONE,
            lazy: 0,
            camera_distance,
            zoom: 1.0,
        }
    }

    /// 世界座標の変換を、今までの変換の後に加える。
    pub fn then(&mut self, m: [f32; 16]) {
        self.world = multiply(&m, &self.world);
    }
}

pub const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// 列優先の `a * b`。
#[must_use]
pub fn multiply(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    std::array::from_fn(|i| {
        let (column, row) = (i / 4, i % 4);
        let row_of_a = a.iter().skip(row).step_by(4);
        let column_of_b = b.iter().skip(column * 4);
        row_of_a.zip(column_of_b).map(|(x, y)| x * y).sum()
    })
}

#[must_use]
pub const fn translate([x, y, z]: [f32; 3]) -> [f32; 16] {
    let mut m = IDENTITY;
    m[12] = x;
    m[13] = y;
    m[14] = z;
    m
}

/// `axis` (0: x, 1: y, 2: z) 周りに右ねじ向きへ `degrees` 回し、`pivot` を中心にする。
#[must_use]
pub fn rotate(axis: usize, degrees: f32, pivot: [f32; 3]) -> [f32; 16] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut m = IDENTITY;
    for (index, value) in [
        (a * 4 + a, cos),
        (a * 4 + b, sin),
        (b * 4 + a, -sin),
        (b * 4 + b, cos),
    ] {
        if let Some(slot) = m.get_mut(index) {
            *slot = value;
        }
    }
    multiply(
        &translate(pivot),
        &multiply(&m, &translate(pivot.map(|v| -v))),
    )
}

/// `eye` から `target` を見る向きへの世界座標の回転と移動。上は +y。
#[must_use]
pub fn look_at(eye: [f32; 3], target: [f32; 3]) -> [f32; 16] {
    let normalize = |v: [f32; 3]| {
        let length = v.iter().map(|a| a * a).sum::<f32>().sqrt().max(1e-6);
        v.map(|a| a / length)
    };
    let cross = |[ax, ay, az]: [f32; 3], [bx, by, bz]: [f32; 3]| {
        [
            f32::mul_add(az, -by, ay * bz),
            f32::mul_add(ax, -bz, az * bx),
            f32::mul_add(ay, -bx, ax * by),
        ]
    };
    let ([tx, ty, tz], [ex, ey, ez]) = (target, eye);
    let forward = normalize([tx - ex, ty - ey, tz - ez]);
    let side = normalize(cross(forward, [0.0, 1.0, 0.0]));
    let up = cross(side, forward);
    let mut m = IDENTITY;
    let rows = side.into_iter().zip(up).zip(forward);
    for ([x, y, z, _], ((side, up), forward)) in m.as_chunks_mut::<4>().0.iter_mut().zip(rows) {
        (*x, *y, *z) = (side, up, -forward);
    }
    multiply(&m, &translate(eye.map(|v| -v)))
}

/// # Safety
/// `out` は呼び出しの間だけ排他的に書ける `Placement`、`params` は `count` 個の初期化済み `f32`。
pub type PlacementFn = unsafe extern "C" fn(out: *mut Placement, params: *const f32, count: u32);

/// 配置エフェクトのエントリを定義する。`apply` は `fn(&mut Placement, &[f32])`、
/// `roi` は `fn(Roi, &[f32]) -> Roi`。行の形は `fragment_effect!` と同じ。
#[macro_export]
macro_rules! placement_effect {
    (
        id: $id:literal,
        name: $name:literal,
        category: $category:literal,
        $(apply: $apply:path,)?
        $(roi: $roi:path,)?
        params: [$($row:tt),* $(,)?] $(,)?
    ) => {
        static PARAM_SCHEMA: &[$crate::EffectParamSchema] = $crate::param_rows!([] $($row)*);

        static META: $crate::EffectMeta = $crate::EffectMeta {
            id: $crate::StrRef::from_str($id),
            name: $crate::StrRef::from_str($name),
            category: $crate::StrRef::from_str($category),
            param_schema: $crate::FfiSlice::from_static(PARAM_SCHEMA),
            kind: $crate::EffectKind::Image,
            author: $crate::StrRef::from_str("Zexium"),
            description: $crate::StrRef::empty(),
            uuid: $crate::StrRef::from_str($id),
            is_dummy: 0,
            use_composition_camera: 0,
        };

        unsafe extern "C" fn meta() -> *const $crate::EffectMeta {
            &raw const META
        }
        unsafe extern "C" fn slang() -> $crate::SlangSource {
            $crate::SlangSource {
                ptr: std::ptr::null(),
                len: 0,
            }
        }
        unsafe extern "C" fn uniform_size() -> u32 {
            0
        }
        unsafe extern "C" fn pack_uniform(_: *const f32, _: u32, _: *mut u8) {}

        static VTABLE: $crate::EffectVTable = $crate::EffectVTable {
            meta,
            slang,
            uniform_size,
            pack_uniform,
            requires_texture_param: None,
            vertex_slang: None,
            compute_slang: None,
            compute_dispatch: None,
            custom_render: None,
            calc_roi: {
                let roi: Option<
                    unsafe extern "C" fn($crate::Roi, *const f32, u32, i64, f32, f32) -> $crate::Roi,
                > = None;
                $(
                    unsafe extern "C" fn roi_entry(
                        bounds: $crate::Roi,
                        params: *const f32,
                        count: u32,
                        _: i64,
                        _: f32,
                        _: f32,
                    ) -> $crate::Roi {
                        // Safety: ホストは呼び出し中有効な `count` 個の値を渡す。
                        $roi(bounds, unsafe { std::slice::from_raw_parts(params, count as usize) })
                    }
                    let roi: Option<
                        unsafe extern "C" fn($crate::Roi, *const f32, u32, i64, f32, f32) -> $crate::Roi,
                    > = Some(roi_entry);
                )?
                roi
            },
            is_need_render_frame: None,
            audio: None,
            placement: {
                let placement: Option<$crate::placement::PlacementFn> = None;
                $(
                    unsafe extern "C" fn placement_entry(
                        out: *mut $crate::placement::Placement,
                        params: *const f32,
                        count: u32,
                    ) {
                        // Safety: `PlacementFn` の呼び出し規約による。
                        unsafe {
                            $apply(&mut *out, std::slice::from_raw_parts(params, count as usize));
                        }
                    }
                    let placement: Option<$crate::placement::PlacementFn> = Some(placement_entry);
                )?
                placement
            },
            on_property_edited: None,
            on_property_restored: None,
            poll_writeback: None,
            setup_accelerator: None,
        };

        /// ホストが解決するエントリ。返す表は静的領域にあり、ライブラリの生存中有効。
        #[unsafe(no_mangle)]
        pub extern "C" fn zexium_effect_entry_abi2() -> *const $crate::EffectVTable {
            &raw const VTABLE
        }

        const _: $crate::EntryFn = zexium_effect_entry_abi2;
    };
}

#[cfg(test)]
mod tests {
    use super::{multiply, rotate, translate};

    fn apply(m: &[f32; 16], [x, y, z]: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|r| {
            let [first, second, third, offset] =
                [r, 4 + r, 8 + r, 12 + r].map(|i| *m.get(i).unwrap());
            third.mul_add(z, second.mul_add(y, first * x)) + offset
        })
    }

    #[test]
    fn rotation_turns_around_the_pivot() {
        let m = rotate(2, 90.0, [1.0, 0.0, 0.0]);
        let p = apply(&m, [2.0, 0.0, 0.0]);
        assert!((p[0] - 1.0).abs() < 1e-5 && (p[1] - 1.0).abs() < 1e-5);
        let p = apply(&multiply(&translate([0.0, 0.0, 3.0]), &m), [1.0, 0.0, 0.0]);
        assert!((p[0] - 1.0).abs() < 1e-5 && (p[2] - 3.0).abs() < 1e-5);
    }
}
