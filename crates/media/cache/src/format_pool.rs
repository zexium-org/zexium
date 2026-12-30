use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use ngpu::api::{
    Device, Maintain, Queue, SubmissionIndex, Texture, TextureDesc, TextureFlags, TextureFormat,
    TextureKind,
};
use zexium_media_core::{PixelFormat, PoolError, PooledTexture};

use super::pool_types::{
    ConsumerQuota, RECENT_DURATION_SAMPLES, STALL_MEDIAN_MULTIPLIER, Slot, SlotState,
};

pub(super) struct FormatPool {
    format: PixelFormat,
    width: u32,
    height: u32,
    pub(super) slots: Vec<Slot>,
    recent_write_durations_micros: Vec<u64>,
}

static NEXT_SLOT_ID: AtomicU64 = AtomicU64::new(1);

/// プールは単一平面RGBAのみ。平面（NV12/P010等）は
/// `PlanarVideoFrame`／ephekta import側で扱い、プール対象外。
fn ngpu_texture_format(format: PixelFormat) -> Result<TextureFormat, PoolError> {
    match format {
        PixelFormat::Rgba8 => Ok(TextureFormat::Rgba8Unorm),
        PixelFormat::Rgba16Float => Ok(TextureFormat::Rgba16Float),
        PixelFormat::Nv12
        | PixelFormat::P010
        | PixelFormat::P012
        | PixelFormat::P016
        | PixelFormat::Yuv444
        | PixelFormat::Yuv420p => Err(PoolError::UnsupportedFormat(format)),
    }
}

fn create_texture(
    device: &Device,
    format: PixelFormat,
    width: u32,
    height: u32,
) -> Result<Texture, PoolError> {
    device
        .create_texture(&TextureDesc {
            label: Some("zexium-media-cache-slot"),
            width: width.max(1),
            height: height.max(1),
            format: ngpu_texture_format(format)?,
            kind: TextureKind::DirectInterpolated,
            flags: TextureFlags::COPY_DST | TextureFlags::COPY_SRC,
            mip_levels: 1,
        })
        .map_err(|_| PoolError::Exhausted)
}

pub(super) struct AcquireWriteRequest<'a> {
    pub(super) device: &'a Device,
    pub(super) queue: &'a Queue,
    pub(super) capacity: usize,
    pub(super) kind_id: u8,
    pub(super) quotas: &'a [ConsumerQuota],
    pub(super) acquire_seq: u64,
    pub(super) clip_key_hint: &'a str,
}

impl FormatPool {
    pub(super) fn new(format: PixelFormat, width: u32, height: u32) -> Self {
        Self {
            format,
            width,
            height,
            slots: Vec::new(),
            recent_write_durations_micros: Vec::with_capacity(RECENT_DURATION_SAMPLES),
        }
    }

    fn reclaim_completed(&mut self, queue: &Queue) {
        for slot in self.slots.iter_mut() {
            if slot.state != SlotState::Reading {
                continue;
            }
            let Some(fence) = slot.fence else {
                continue;
            };
            if queue.is_complete(fence) {
                slot.state = SlotState::Free;
                slot.fence = None;
            }
        }
    }

    fn record_write_duration(&mut self, micros: u64) {
        if self.recent_write_durations_micros.len() >= RECENT_DURATION_SAMPLES {
            self.recent_write_durations_micros.remove(0);
        }
        self.recent_write_durations_micros.push(micros);
    }

    fn median_write_duration_micros(&self) -> Option<u64> {
        if self.recent_write_durations_micros.is_empty() {
            return None;
        }
        let mut sorted = self.recent_write_durations_micros.clone();
        sorted.sort_unstable();
        Some(sorted[sorted.len() / 2])
    }

    fn detect_stalled_writers(&self, clip_key_hint: &str) {
        let Some(median) = self.median_write_duration_micros() else {
            return;
        };
        let threshold = median.saturating_mul(STALL_MEDIAN_MULTIPLIER as u64);
        for slot in self.slots.iter() {
            if slot.state != SlotState::Writing {
                continue;
            }
            let Some(started) = slot.write_started_at else {
                continue;
            };
            let elapsed_micros = started.elapsed().as_micros() as u64;
            if elapsed_micros > threshold && threshold > 0 {
                eprintln!(
                    "[zexium-media-cache][異常検知] {clip_key_hint} writing状態滞留 経過={elapsed_micros}us 閾値={threshold}us(中央値{median}us x{STALL_MEDIAN_MULTIPLIER})"
                );
            }
        }
    }

    fn kind_usage_count(&self, kind_id: u8) -> usize {
        self.slots
            .iter()
            .filter(|s| s.kind_id == kind_id && s.state != SlotState::Free)
            .count()
    }

    fn find_over_quota_victim(
        &self,
        requesting_kind: u8,
        quotas: &[ConsumerQuota],
    ) -> Option<usize> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.kind_id != requesting_kind
                    && matches!(s.state, SlotState::Free | SlotState::Ready)
            })
            .filter(|(_, s)| {
                let reserved = quotas
                    .iter()
                    .find(|q| q.kind_id == s.kind_id)
                    .map(|q| q.min_reserved.load(Ordering::Relaxed))
                    .unwrap_or(0);
                self.kind_usage_count(s.kind_id) > reserved
            })
            .min_by_key(|(_, s)| s.last_used)
            .map(|(i, _)| i)
    }

    pub(super) fn acquire_for_write(
        &mut self,
        ctx: AcquireWriteRequest<'_>,
    ) -> Result<PooledTexture, PoolError> {
        let AcquireWriteRequest {
            device,
            queue,
            capacity,
            kind_id,
            quotas,
            acquire_seq,
            clip_key_hint,
        } = ctx;
        self.reclaim_completed(queue);
        let write_started = Instant::now();

        if let Some(slot) = self.slots.iter_mut().find(|s| s.state == SlotState::Free) {
            slot.state = SlotState::Writing;
            slot.kind_id = kind_id;
            slot.last_used = acquire_seq;
            slot.write_started_at = Some(write_started);
            return Ok(PooledTexture {
                id: slot.id,
                texture: slot.texture.clone(),
            });
        }

        if self.slots.len() < capacity {
            let texture = create_texture(device, self.format, self.width, self.height)?;
            let id = NEXT_SLOT_ID.fetch_add(1, Ordering::Relaxed);
            self.slots.push(Slot {
                id,
                texture: texture.clone(),
                state: SlotState::Writing,
                fence: None,
                kind_id,
                last_used: acquire_seq,
                write_started_at: Some(write_started),
            });
            return Ok(PooledTexture { id, texture });
        }

        let reserved_for_kind = quotas
            .iter()
            .find(|q| q.kind_id == kind_id)
            .map(|q| q.min_reserved.load(Ordering::Relaxed))
            .unwrap_or(0);
        if self.kind_usage_count(kind_id) < reserved_for_kind
            && let Some(idx) = self.find_over_quota_victim(kind_id, quotas)
        {
            let slot = &mut self.slots[idx];
            slot.state = SlotState::Writing;
            slot.kind_id = kind_id;
            slot.last_used = acquire_seq;
            slot.write_started_at = Some(write_started);
            return Ok(PooledTexture {
                id: slot.id,
                texture: slot.texture.clone(),
            });
        }

        self.detect_stalled_writers(clip_key_hint);
        Err(PoolError::Exhausted)
    }

    pub(super) fn mark_ready(&mut self, id: u64, submission_index: Option<SubmissionIndex>) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.matches(id)) {
            slot.state = SlotState::Ready;
            slot.fence = submission_index;
            if let Some(started) = slot.write_started_at.take() {
                self.record_write_duration(started.elapsed().as_micros() as u64);
            }
        }
    }

    /// 外部書き込み完了を確定する。ngpuでは同一テクスチャのまま
    /// Ready化する（旧wgpu-hal再ラップは不要）。
    pub(super) fn finalize_write(
        &mut self,
        pooled: PooledTexture,
        submission: Option<SubmissionIndex>,
    ) -> Result<Texture, PoolError> {
        if !self.slots.iter().any(|s| s.matches(pooled.id)) {
            return Err(PoolError::Exhausted);
        }
        self.mark_ready(pooled.id, submission);
        Ok(pooled.texture)
    }

    pub(super) fn acquire_for_read(
        &mut self,
        queue: &Queue,
        acquire_seq: u64,
    ) -> Option<PooledTexture> {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.state == SlotState::Ready) {
            if let Some(index) = slot.fence {
                let _ = queue.poll(Maintain::WaitForSubmission(index));
            }
            slot.state = SlotState::Reading;
            slot.fence = None;
            slot.last_used = acquire_seq;
            return Some(PooledTexture {
                id: slot.id,
                texture: slot.texture.clone(),
            });
        }
        None
    }

    pub(super) fn release_read(&mut self, id: u64, submission_index: SubmissionIndex) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.matches(id)) {
            slot.state = SlotState::Reading;
            slot.fence = Some(submission_index);
        }
    }

    pub(super) fn release_free(&mut self, id: u64) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.matches(id)) {
            slot.state = SlotState::Free;
            slot.fence = None;
        }
    }
}
