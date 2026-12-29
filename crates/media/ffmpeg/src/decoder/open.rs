//! デコーダ open／シーク。FFmpeg 本体は C++23 側 `DecoderCore` が所有し、
//! ここは共有（reader スレッドとの排他）と Rust 側状態の保持のみ。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use cxx::UniquePtr;

use crate::bridge::ffi::{self, DecoderCore};
use crate::frame::VideoFrame;
use crate::index::FrameIndex;

use super::hw_device::open_config_snapshot;
use super::packet_queue::{PacketQueue, SeekLock};
use super::shared_ngpu_queue;

/// reader スレッドと worker が共有する C++ デコーダ。
/// 操作ごとにロックし、av_read_frame とシーク／デコードを排他する
/// （従来の seek_lock と同じ粒度）。
pub(crate) type SharedDecoderCore = Arc<Mutex<UniquePtr<DecoderCore>>>;

pub(crate) struct OpenContext {
    pub(crate) core: SharedDecoderCore,
    pub(crate) stream_index: i32,
    pub(crate) fps: f64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) index: FrameIndex,
    pub(crate) has_hw_device: bool,
    pub(crate) hw_pix_fmt: Option<i32>,
    pub(crate) gpu_device: Option<ngpu::api::Device>,
    pub(crate) gpu_queue: Option<ngpu::api::Queue>,
    pub(crate) last_good_frame: Option<VideoFrame>,
    pub(crate) packet_queue: Arc<PacketQueue>,
    pub(crate) seek_lock: Arc<SeekLock>,
    pub(crate) reader_stop: Arc<AtomicBool>,
    pub(crate) reader_join: Option<JoinHandle<()>>,
    pub(crate) hw_device_type: i32,
    pub(crate) source_path: PathBuf,
    pub(crate) hw_poisoned: bool,
}

impl Drop for OpenContext {
    fn drop(&mut self) {
        self.reader_stop.store(true, Ordering::Release);
        self.packet_queue.flush();
        if let Some(join) = self.reader_join.take() {
            let _ = join.join();
        }
        // DecoderCore の解放は Arc の最後の参照が落ちた時点（C++ デストラクタ）。
        // hw_poisoned 時は C++ 側で dec/hw を意図的にリークする。
    }
}

pub(crate) fn open_input(
    path: &Path,
    gpu_device: &Option<ngpu::api::Device>,
) -> Result<OpenContext, String> {
    let config = open_config_snapshot(path);
    let mut core = ffi::open_decoder(&path.to_string_lossy(), &config);
    let error = ffi::decoder_error(&core);
    if !error.is_empty() {
        return Err(error);
    }
    let stream_index = ffi::decoder_stream_index(&core);
    let fps = ffi::decoder_fps(&core);
    let width = ffi::decoder_width(&core);
    let height = ffi::decoder_height(&core);
    let has_hw_device = ffi::decoder_has_hw_device(&core);
    let hw_pix_fmt = has_hw_device.then(|| ffi::decoder_hw_pix_fmt(&core));
    let hw_device_type = ffi::decoder_hw_device_type(&core);
    let index = FrameIndex::from_index_data(ffi::decoder_take_index(core.pin_mut()));

    Ok(OpenContext {
        core: Arc::new(Mutex::new(core)),
        stream_index,
        fps,
        width,
        height,
        index,
        has_hw_device,
        hw_pix_fmt,
        gpu_device: gpu_device.clone(),
        gpu_queue: shared_ngpu_queue(),
        last_good_frame: None,
        packet_queue: Arc::new(PacketQueue::new()),
        seek_lock: Arc::new(SeekLock::new()),
        reader_stop: Arc::new(AtomicBool::new(false)),
        reader_join: None,
        hw_poisoned: false,
        hw_device_type,
        source_path: path.to_path_buf(),
    })
}

pub(crate) fn seek_to_keyframe(ctx: &mut OpenContext, keyframe_index: i64) {
    let _seek_guard = ctx.seek_lock.0.lock().expect("seek lock poisoned");
    ctx.packet_queue.flush();
    let seek_pts = ctx.index.pts_at(keyframe_index);
    let mut core = ctx.core.lock().expect("decoder core mutex poisoned");
    ffi::decoder_seek_to_keyframe(core.pin_mut(), seek_pts);
}
