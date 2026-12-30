//! uniform の書き込み。

use super::{MEDIA_UNIFORM_SIZE, RenderEngine, STANDARD_UNIFORM_SIZE};
use zexium_ecs::systems::ActiveObject;

impl RenderEngine {
    pub(super) fn write_standard_uniform(
        &self,
        index: u64,
        obj: &ActiveObject,
        mvp: &[f32; 16],
    ) -> u32 {
        let mut data = [0u8; STANDARD_UNIFORM_SIZE as usize];
        data[0..64].copy_from_slice(bytemuck::cast_slice(mvp));
        data[64..68].copy_from_slice(&obj.opacity.to_le_bytes());
        let shape = obj.shape_params.unwrap_or_default();
        data[68..72].copy_from_slice(&(shape.sides as f32).to_le_bytes());
        data[72..76].copy_from_slice(&shape.extrude_depth.to_le_bytes());
        data[76..80].copy_from_slice(&f32::from(shape.figure).to_le_bytes());
        data[80..96].copy_from_slice(bytemuck::cast_slice(&shape.fill_color));
        data[96..100].copy_from_slice(&shape.stroke_width.to_le_bytes());
        data[100..104].copy_from_slice(&(obj.span.local_frame as f32).to_le_bytes());
        data[112..112 + size_of_val(&shape.figure_params)]
            .copy_from_slice(bytemuck::cast_slice(&shape.figure_params));
        let _ = self
            .queue
            .write_buffer(&self.uniform_buffer, index * STANDARD_UNIFORM_SIZE, &data);
        index as u32
    }

    const COLOR_MATRIX_BT709: u32 = 1;
    const COLOR_RANGE_LIMITED: u32 = 0;

    pub(super) fn write_media_uniform_raw(&self, index: u64, mvp: &[f32; 16], opacity: f32) -> u32 {
        self.write_video_uniform_raw(
            index,
            mvp,
            opacity,
            Self::COLOR_MATRIX_BT709,
            Self::COLOR_RANGE_LIMITED,
        )
    }

    fn write_video_uniform_raw(
        &self,
        index: u64,
        mvp: &[f32; 16],
        opacity: f32,
        color_matrix: u32,
        color_range: u32,
    ) -> u32 {
        let mut data = [0u8; MEDIA_UNIFORM_SIZE as usize];
        data[0..64].copy_from_slice(bytemuck::cast_slice(mvp));
        data[64..68].copy_from_slice(&opacity.to_le_bytes());
        data[68..72].copy_from_slice(&color_matrix.to_le_bytes());
        data[72..76].copy_from_slice(&color_range.to_le_bytes());
        let _ = self.queue.write_buffer(
            &self.media_uniform_buffer,
            index * MEDIA_UNIFORM_SIZE,
            &data,
        );
        index as u32
    }

    pub(super) fn write_media_uniform(
        &self,
        index: u64,
        obj: &ActiveObject,
        mvp: &[f32; 16],
        color_meta: zexium_media_api::ColorMeta,
    ) -> u32 {
        self.write_video_uniform_raw(
            index,
            mvp,
            obj.opacity,
            color_meta.color_matrix,
            color_meta.color_range,
        )
    }
}
