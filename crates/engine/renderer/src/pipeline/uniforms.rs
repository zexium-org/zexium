//! uniform の書き込み。

use super::{MEDIA_UNIFORM_SIZE, RenderEngine, STANDARD_UNIFORM_SIZE};
use zexium_ecs::systems::ActiveObject;
use zexium_foundation::num::{real_signed, real_u32};

const STANDARD_UNIFORM_BYTES: usize = 224;
const MEDIA_UNIFORM_BYTES: usize = 80;
const _: () = assert!(STANDARD_UNIFORM_BYTES as u64 == STANDARD_UNIFORM_SIZE);
const _: () = assert!(MEDIA_UNIFORM_BYTES as u64 == MEDIA_UNIFORM_SIZE);

fn offset(index: u32, stride: u64) -> u64 {
    u64::from(index).saturating_mul(stride)
}

/// `data` の `at` バイト目から `bytes` を置く。
fn put(data: &mut [u8], at: usize, bytes: &[u8]) {
    for (slot, byte) in data.iter_mut().skip(at).zip(bytes) {
        *slot = *byte;
    }
}

impl RenderEngine {
    pub(super) fn write_standard_uniform(&self, index: u32, obj: &ActiveObject, mvp: &[f32; 16]) {
        let mut data = [0u8; STANDARD_UNIFORM_BYTES];
        put(&mut data, 0, bytemuck::cast_slice(mvp));
        put(&mut data, 64, &obj.opacity.to_le_bytes());
        let shape = obj.shape_params.unwrap_or_default();
        put(&mut data, 68, &real_u32(shape.sides).to_le_bytes());
        put(&mut data, 72, &shape.extrude_depth.to_le_bytes());
        put(&mut data, 76, &f32::from(shape.figure).to_le_bytes());
        put(&mut data, 80, bytemuck::cast_slice(&shape.fill_color));
        put(&mut data, 96, &shape.stroke_width.to_le_bytes());
        put(
            &mut data,
            100,
            &real_signed(obj.span.local_frame).to_le_bytes(),
        );
        put(&mut data, 112, bytemuck::cast_slice(&shape.figure_params));
        let _ = self.queue.write_buffer(
            &self.uniform_buffer,
            offset(index, STANDARD_UNIFORM_SIZE),
            &data,
        );
    }

    const COLOR_MATRIX_BT709: u32 = 1;
    const COLOR_RANGE_LIMITED: u32 = 0;

    pub(super) fn write_media_uniform_raw(&self, index: u32, mvp: &[f32; 16], opacity: f32) {
        self.write_video_uniform_raw(
            index,
            mvp,
            opacity,
            Self::COLOR_MATRIX_BT709,
            Self::COLOR_RANGE_LIMITED,
        );
    }

    fn write_video_uniform_raw(
        &self,
        index: u32,
        mvp: &[f32; 16],
        opacity: f32,
        color_matrix: u32,
        color_range: u32,
    ) {
        let mut data = [0u8; MEDIA_UNIFORM_BYTES];
        put(&mut data, 0, bytemuck::cast_slice(mvp));
        put(&mut data, 64, &opacity.to_le_bytes());
        put(&mut data, 68, &color_matrix.to_le_bytes());
        put(&mut data, 72, &color_range.to_le_bytes());
        let _ = self.queue.write_buffer(
            &self.media_uniform_buffer,
            offset(index, MEDIA_UNIFORM_SIZE),
            &data,
        );
    }

    pub(super) fn write_media_uniform(
        &self,
        index: u32,
        obj: &ActiveObject,
        mvp: &[f32; 16],
        color_meta: zexium_media_api::ColorMeta,
    ) {
        self.write_video_uniform_raw(
            index,
            mvp,
            obj.opacity,
            color_meta.color_matrix,
            color_meta.color_range,
        );
    }
}
