use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use crate::bridge::ffi;

use crate::cache::{GopCache, GopCacheBlock, RamFrameCache};
use crate::frame::VideoFrameStore;

use super::av_errors::{averror_eagain, averror_eof, ignore_send_packet_result};
use super::frame_convert::{compose_output_frame, convert_frame};
use super::hw_device::mark_hw_device_poisoned;
use super::open::{OpenContext, open_input, seek_to_keyframe};
use super::packet_queue::packet_reader_loop;
use super::{Mailbox, VideoMeta, shared_gpu, shared_media_cache};

const GOP_CACHE_CAPACITY: usize = 3;
const FORWARD_DECODE_THRESHOLD: i64 = 120;
const RAM_FRAME_CACHE_MARGIN: usize = 2;

fn rgba16f_frame_bytes(width: u32, height: u32) -> u64 {
    width as u64 * height as u64 * 8
}

fn ram_frame_cache_capacity(width: u32, height: u32) -> usize {
    shared_media_cache()
        .map(|cache| cache.effective_ram_capacity(rgba16f_frame_bytes(width, height)))
        .unwrap_or(zexium_media_cache::RAM_MIN_CAPACITY)
        .saturating_sub(RAM_FRAME_CACHE_MARGIN)
        .max(1)
}

pub(crate) struct WorkerSpawnRequest<F: FnOnce(VideoMeta) + Send + 'static> {
    pub(crate) path: std::path::PathBuf,
    pub(crate) clip_key: String,
    pub(crate) store: Arc<VideoFrameStore>,
    pub(crate) gpu_device: Option<ngpu::api::Device>,
    pub(crate) gpu_queue: Option<ngpu::api::Queue>,
    pub(crate) shared: Arc<(Mutex<Mailbox>, Condvar)>,
    pub(crate) is_ready: Arc<AtomicBool>,
    pub(crate) last_requested_frame: Arc<AtomicI64>,
    pub(crate) on_ready: F,
}

pub(crate) fn run_worker<F: FnOnce(VideoMeta) + Send + 'static>(req: WorkerSpawnRequest<F>) {
    let WorkerSpawnRequest {
        path,
        clip_key,
        store,
        gpu_device,
        gpu_queue: _gpu_queue,
        shared,
        is_ready,
        last_requested_frame,
        on_ready,
    } = req;
    let mut ctx = match open_input(&path, &gpu_device) {
        Ok(ctx) => ctx,
        Err(e) => {
            match crate::probe::probe(&path) {
                Ok(_) => {
                    eprintln!("[zexium-video-decoder] open失敗: {e}");
                }
                Err(failure) => {
                    eprintln!(
                        "[zexium-video-decoder][非対応] probe判定: {} ({failure:?}) open失敗: {e}",
                        failure.message()
                    );
                }
            }
            return;
        }
    };

    {
        let core = ctx.core.clone();
        let queue = ctx.packet_queue.clone();
        let seek_lock = ctx.seek_lock.clone();
        let stop = ctx.reader_stop.clone();
        let join = std::thread::Builder::new()
            .name("zexium-packet-reader".into())
            .spawn(move || packet_reader_loop(core, queue, seek_lock, stop))
            .expect("packet reader thread spawn failed");
        ctx.reader_join = Some(join);
    }

    is_ready.store(true, Ordering::Release);
    on_ready(VideoMeta {
        total_frames: ctx.index.len(),
        fps: ctx.fps,
        width: ctx.width,
        height: ctx.height,
    });

    let mut caches = DecodeCaches {
        ram_cache: RamFrameCache::new(ram_frame_cache_capacity(ctx.width, ctx.height)),
        gop_cache: GopCache::new(GOP_CACHE_CAPACITY),
        last_decoded_frame: -1,
    };

    let (lock, cvar) = &*shared;
    loop {
        let target = {
            let mut guard = lock.lock().expect("mailbox mutex poisoned");
            loop {
                if guard.target_frame.is_some() {
                    break;
                }
                if guard.stopped {
                    return;
                }
                guard = cvar.wait(guard).expect("mailbox condvar poisoned");
            }
            guard.target_frame.take().expect("target_frame must be set")
        };

        decode_task(
            &mut ctx,
            target,
            &clip_key,
            &store,
            &mut caches,
            &last_requested_frame,
        );

        let max_index = (ctx.index.len() - 1).max(0);
        let latest_requested = last_requested_frame.load(Ordering::Acquire);
        let latest_clamped = latest_requested.clamp(0, max_index);
        let dispatched_clamped = target.clamp(0, max_index);
        if latest_requested >= 0 && latest_clamped != dispatched_clamped {
            let mut guard = lock.lock().expect("mailbox mutex poisoned");
            if guard.target_frame.is_none() && !guard.stopped {
                eprintln!(
                    "[zexium-video-decoder][診断][収束再投入] dispatched={dispatched_clamped} latest_requested={latest_clamped}"
                );
                guard.target_frame = Some(latest_clamped);
                cvar.notify_one();
            }
        }
    }
}

struct DecodeCaches {
    ram_cache: RamFrameCache,
    gop_cache: GopCache,
    last_decoded_frame: i64,
}

/// デコード結果→GPU化→store反映→last_good_frame更新を1箇所に統一する。
/// GPUデバイス未取得時はfalseを返し、呼び出し側がフォールバック分岐を判断する。
fn dispatch_frame(
    ctx: &mut OpenContext,
    store: &Arc<VideoFrameStore>,
    clip_key: &str,
    index: i64,
    decoded: &crate::frame::DecodedFrame,
) -> bool {
    let Some(shared) = shared_gpu() else {
        return false;
    };
    if ctx.gpu_device.is_none() || ctx.gpu_queue.is_none() {
        return false;
    }
    let mut chain = shared
        .chain
        .as_ref()
        .map(|chain| chain.lock().unwrap_or_else(PoisonError::into_inner));
    let Some(frame) = compose_output_frame(
        decoded,
        &shared.device,
        &shared.queue,
        &shared.cache,
        chain.as_deref_mut(),
    ) else {
        return false;
    };
    store.set_frame(clip_key, index, frame.clone());
    ctx.last_good_frame = Some(frame);
    true
}

fn decode_task(
    ctx: &mut OpenContext,
    requested_target: i64,
    clip_key: &str,
    store: &Arc<VideoFrameStore>,
    caches: &mut DecodeCaches,
    last_requested_frame: &AtomicI64,
) {
    let DecodeCaches {
        ram_cache,
        gop_cache,
        last_decoded_frame,
    } = caches;
    if ctx.index.is_empty() {
        return;
    }
    let target = requested_target.clamp(0, ctx.index.len() - 1);
    let max_index = (ctx.index.len() - 1).max(0);

    if let Some(ram_frame) = gop_cache.get(target, ram_cache)
        && dispatch_frame(
            ctx,
            store,
            clip_key,
            target,
            &crate::frame::DecodedFrame::Ram(ram_frame),
        )
    {
        eprintln!(
            "[zexium-video-decoder][診断][decode_task終了][gop_cache即応] requested_target={requested_target} target={target}"
        );
        return;
    }
    if let Some(ram_frame) = ram_cache.get(target)
        && dispatch_frame(
            ctx,
            store,
            clip_key,
            target,
            &crate::frame::DecodedFrame::Ram(ram_frame),
        )
    {
        eprintln!(
            "[zexium-video-decoder][診断][decode_task終了][ram_cache即応] requested_target={requested_target} target={target}"
        );
        return;
    }

    let key_index = ctx.index.preceding_keyframe(target);
    let gop_end = ctx.index.gop_end_of(target);

    let contiguous_forward = *last_decoded_frame != -1
        && target > *last_decoded_frame
        && target <= *last_decoded_frame + FORWARD_DECODE_THRESHOLD;
    let need_seek = !contiguous_forward;
    let should_fill_gop = need_seek;

    if need_seek {
        seek_to_keyframe(ctx, key_index);
        *last_decoded_frame = key_index - 1;
    }

    let mut new_gop_block = GopCacheBlock {
        keyframe_index: key_index,
        start: key_index,
        end: gop_end,
        frame_indices: Vec::new(),
    };

    let mut target_dispatched = false;
    let mut decode_budget = (gop_end - key_index + 10).max(500);
    let mut eof = false;
    let mut av_frame = ffi::new_frame();
    let mut frames_since_dispatch: u32 = 0;

    while decode_budget > 0 {
        decode_budget -= 1;

        let mut send_ret = 0;
        if !eof {
            match ctx.packet_queue.pop_blocking(&ctx.reader_stop) {
                Some(mut slot) => {
                    if slot.eof {
                        eof = true;
                    } else if let Some(packet) = slot.packet.as_mut() {
                        let mut core = ctx.core.lock().expect("decoder core mutex poisoned");
                        send_ret = ffi::decoder_send_packet(core.pin_mut(), packet.pin_mut());
                    }
                }
                None => {
                    eof = true;
                }
            }
        }
        if eof {
            let mut core = ctx.core.lock().expect("decoder core mutex poisoned");
            send_ret = ffi::decoder_send_eof(core.pin_mut());
        }
        if send_ret < 0 && !ignore_send_packet_result(send_ret) {
            break;
        }

        loop {
            let recv_ret = {
                let mut core = ctx.core.lock().expect("decoder core mutex poisoned");
                ffi::decoder_receive_frame(core.pin_mut(), av_frame.pin_mut())
            };
            if recv_ret == averror_eagain() {
                break;
            }
            if recv_ret == averror_eof() {
                eof = true;
                break;
            }
            if recv_ret < 0 {
                if ctx.has_hw_device {
                    ctx.hw_poisoned = true;
                    {
                        let mut core = ctx.core.lock().expect("decoder core mutex poisoned");
                        ffi::decoder_set_hw_poisoned(core.pin_mut(), true);
                    }
                    mark_hw_device_poisoned(&ctx.source_path, ctx.hw_device_type);
                    eprintln!(
                        "[zexium-video-decoder][診断][hw_poisoned検出] recv_ret={recv_ret} target={target} hwaccel致命的エラー、以後dec_ctx解放を禁止、backend={}除外登録",
                        ctx.hw_device_type
                    );
                }
                break;
            }

            let pts = ffi::frame_pts(&av_frame);
            let Some(decoded_index) = ctx.index.index_of_pts(pts) else {
                eprintln!(
                    "[zexium-video-decoder][診断] index_of_pts不一致 pts={pts} target={target} (このフレームは破棄される)"
                );
                continue;
            };
            *last_decoded_frame = decoded_index;
            frames_since_dispatch += 1;

            if !ram_cache.contains(decoded_index) {
                if let Some(decoded) = convert_frame(ctx.hw_pix_fmt, &av_frame) {
                    // HW面はキャッシュせず、対象フレームのみ即時合成する。
                    if let crate::frame::DecodedFrame::Ram(ram_frame) = &decoded {
                        ram_cache.insert(decoded_index, ram_frame.clone());
                        new_gop_block.frame_indices.push(decoded_index);
                    }
                    if decoded_index == target && !target_dispatched {
                        if dispatch_frame(ctx, store, clip_key, decoded_index, &decoded) {
                            target_dispatched = true;
                        } else if ctx.gpu_device.is_none() || ctx.gpu_queue.is_none() {
                            eprintln!(
                                "[zexium-video-decoder][非対応] ngpuデバイス未取得、昇格スキップ"
                            );
                        }
                    }
                }
            } else if decoded_index == target && !target_dispatched {
                if let Some(ram_frame) = ram_cache.get(decoded_index) {
                    dispatch_frame(
                        ctx,
                        store,
                        clip_key,
                        decoded_index,
                        &crate::frame::DecodedFrame::Ram(ram_frame),
                    );
                }
                target_dispatched = true;
            }

            let latest_clamped = last_requested_frame
                .load(Ordering::Acquire)
                .clamp(0, max_index);
            if frames_since_dispatch > 0 && latest_clamped != target {
                let superseded_by = latest_clamped;
                eprintln!(
                    "[zexium-video-decoder][診断][decode_task中断] requested_target={requested_target} \
target={target} last_decoded_frame={last_decoded_frame} superseded_by={superseded_by} \
decoded_frame_count={}",
                    new_gop_block.frame_indices.len(),
                    last_decoded_frame = *last_decoded_frame,
                );
                if !new_gop_block.frame_indices.is_empty() {
                    gop_cache.put(new_gop_block);
                }
                return;
            }

            if (!should_fill_gop && *last_decoded_frame >= target) || *last_decoded_frame >= gop_end
            {
                break;
            }
        }

        if eof
            || (!should_fill_gop && *last_decoded_frame >= target)
            || *last_decoded_frame >= gop_end
            || ctx.hw_poisoned
        {
            break;
        }
    }

    let decoded_count = new_gop_block.frame_indices.len();

    if !new_gop_block.frame_indices.is_empty() {
        gop_cache.put(new_gop_block);
    }

    {
        let boundary_lo = (target - 2).max(0);
        let boundary_hi = (target + 2).min(ctx.index.len() - 1);
        let mut boundary_dump = String::new();
        for i in boundary_lo..=boundary_hi {
            boundary_dump.push_str(&format!(
                "[{i}:pts={},key={}] ",
                ctx.index.pts_at(i),
                ctx.index.is_key_at(i)
            ));
        }
        eprintln!(
            "[zexium-video-decoder][診断][decode_task終了] requested_target={requested_target} \
target={target} key_index={key_index} gop_end={gop_end} \
last_decoded_frame={last_decoded_frame} target_dispatched={target_dispatched} \
decoded_frame_count={decoded_count} boundary={boundary_dump}",
            last_decoded_frame = *last_decoded_frame,
        );
    }

    if !target_dispatched && let Some(frame) = ctx.last_good_frame.clone() {
        eprintln!(
            "[zexium-video-decoder][診断][近似フレーム配信] requested_target={requested_target} target={target}"
        );
        store.set_frame(clip_key, requested_target, frame);
    }
}
