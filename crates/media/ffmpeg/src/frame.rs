use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use neo_media_cache::NeoMediaCache;
use neo_media_core::PixelFormat;
use zexium_media_api::MediaFrame;

/// GPU化済みフレーム。`pooled_id` がある場合のみDropで
/// プールへ返却する（平面／ephekta合成テクスチャは所有のみ）。
pub struct GpuFrame {
    pub frame: MediaFrame,
    pub width: u32,
    pub height: u32,
    pub color_meta: zexium_media_api::ColorMeta,
    cache: Option<Arc<NeoMediaCache>>,
    format: PixelFormat,
    pooled_id: Option<u64>,
}

impl GpuFrame {
    pub fn new(
        frame: MediaFrame,
        width: u32,
        height: u32,
        color_meta: zexium_media_api::ColorMeta,
        cache: Option<Arc<NeoMediaCache>>,
        format: PixelFormat,
        pooled_id: Option<u64>,
    ) -> Self {
        Self {
            frame,
            width,
            height,
            color_meta,
            cache,
            format,
            pooled_id,
        }
    }
}

impl Drop for GpuFrame {
    fn drop(&mut self) {
        if let (Some(cache), Some(id)) = (&self.cache, self.pooled_id) {
            cache.release_free_as(self.format, self.width, self.height, id);
        }
    }
}

/// HWデコード面の外部ハンドル。`keepalive` はAVFrame参照等で、
/// ephekta import完了まで面を生かす。
pub struct HwSurface {
    pub handle: zexium_media_api::ExternalHandle,
    pub format: zexium_ephekta::VideoFormat,
    pub width: u32,
    pub height: u32,
    pub color_meta: zexium_media_api::ColorMeta,
    pub keepalive: Box<dyn Send>,
}

/// デコード結果。HW面はキャッシュせず即時合成する。
pub enum DecodedFrame {
    Ram(RamFrame),
    Hw(HwSurface),
}

#[derive(Clone)]
pub struct VideoFrame(pub Arc<GpuFrame>);

impl VideoFrame {
    pub fn width(&self) -> u32 {
        self.0.width
    }

    pub fn height(&self) -> u32 {
        self.0.height
    }
}

#[derive(Clone)]
pub struct PlaneBuffer {
    /// デコーダ出力プレーンのCPUヒープコピー（SWデコード／
    /// HW転送フォールバック用）。
    pub bytes: Arc<[u8]>,
    pub stride: u32,
}

#[derive(Clone)]
pub enum RamFrame {
    P0xx {
        y: PlaneBuffer,
        uv: PlaneBuffer,
        width: u32,
        height: u32,
        bit_depth: u32,
        color_matrix: u32,
        color_range: u32,
    },
    Yuv420p {
        y: PlaneBuffer,
        u: PlaneBuffer,
        v: PlaneBuffer,
        width: u32,
        height: u32,
        color_matrix: u32,
        color_range: u32,
    },
    Rgba8 {
        plane: PlaneBuffer,
        width: u32,
        height: u32,
        channel_order: ChannelOrder,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelOrder {
    Rgba,
    Bgra,
}

impl RamFrame {
    pub fn width(&self) -> u32 {
        match self {
            RamFrame::P0xx { width, .. }
            | RamFrame::Yuv420p { width, .. }
            | RamFrame::Rgba8 { width, .. } => *width,
        }
    }

    pub fn height(&self) -> u32 {
        match self {
            RamFrame::P0xx { height, .. }
            | RamFrame::Yuv420p { height, .. }
            | RamFrame::Rgba8 { height, .. } => *height,
        }
    }

    pub fn pixel_format(&self) -> PixelFormat {
        match self {
            RamFrame::P0xx { bit_depth: 8, .. } => PixelFormat::Nv12,
            RamFrame::P0xx { bit_depth: 10, .. } => PixelFormat::P010,
            RamFrame::P0xx { bit_depth: 12, .. } => PixelFormat::P012,
            RamFrame::P0xx { .. } => PixelFormat::P016,
            RamFrame::Yuv420p { .. } => PixelFormat::Yuv420p,
            RamFrame::Rgba8 { .. } => PixelFormat::Rgba8,
        }
    }

    pub fn color_meta(&self) -> zexium_media_api::ColorMeta {
        match self {
            RamFrame::P0xx {
                color_matrix,
                color_range,
                ..
            }
            | RamFrame::Yuv420p {
                color_matrix,
                color_range,
                ..
            } => zexium_media_api::ColorMeta {
                color_matrix: *color_matrix,
                color_range: *color_range,
            },
            RamFrame::Rgba8 { .. } => zexium_media_api::ColorMeta::default(),
        }
    }
}

pub struct VideoFrameStore {
    frames: Mutex<HashMap<String, (i64, VideoFrame)>>,
    listeners: Mutex<Vec<FrameUpdateListener>>,
    updated: std::sync::Condvar,
}

impl VideoFrameStore {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            frames: Mutex::new(HashMap::new()),
            listeners: Mutex::new(Vec::new()),
            updated: std::sync::Condvar::new(),
        })
    }

    pub fn on_frame_updated(&self, listener: impl Fn(&str) + Send + Sync + 'static) {
        self.listeners
            .lock()
            .expect("listeners mutex poisoned")
            .push(Box::new(listener));
    }

    pub fn set_frame(&self, key: &str, frame_index: i64, frame: VideoFrame) {
        {
            self.frames
                .lock()
                .expect("frames mutex poisoned")
                .insert(key.to_owned(), (frame_index, frame));
        }
        self.updated.notify_all();
        for listener in self
            .listeners
            .lock()
            .expect("listeners mutex poisoned")
            .iter()
        {
            listener(key);
        }
    }

    pub fn wait_for_frame(
        &self,
        key: &str,
        expected_index: i64,
        timeout: std::time::Duration,
    ) -> Option<VideoFrame> {
        let deadline = std::time::Instant::now() + timeout;
        let mut guard = self.frames.lock().expect("frames mutex poisoned");
        loop {
            if let Some((index, frame)) = guard.get(key)
                && *index == expected_index
            {
                return Some(frame.clone());
            }
            let now = std::time::Instant::now();
            if now >= deadline {
                return None;
            }
            let (next_guard, result) = self
                .updated
                .wait_timeout(guard, deadline - now)
                .expect("frames mutex poisoned");
            guard = next_guard;
            if result.timed_out() {
                if let Some((index, frame)) = guard.get(key)
                    && *index == expected_index
                {
                    return Some(frame.clone());
                }
                return None;
            }
        }
    }

    pub fn frame(&self, key: &str, expected_index: i64) -> Option<VideoFrame> {
        self.frames
            .lock()
            .expect("frames mutex poisoned")
            .get(key)
            .and_then(|(index, frame)| {
                if *index == expected_index {
                    Some(frame.clone())
                } else {
                    None
                }
            })
    }

    pub fn has_frame(&self, key: &str, expected_index: i64) -> bool {
        self.frames
            .lock()
            .expect("frames mutex poisoned")
            .get(key)
            .is_some_and(|(index, _)| *index == expected_index)
    }

    pub fn any_frame(&self, key: &str) -> Option<VideoFrame> {
        self.frames
            .lock()
            .expect("frames mutex poisoned")
            .get(key)
            .map(|(_, frame)| frame.clone())
    }

    pub fn invalidate_frame(&self, key: &str) {
        self.frames
            .lock()
            .expect("frames mutex poisoned")
            .remove(key);
    }

    pub fn invalidate_scene(&self, scene_id: i32) {
        let prefix = format!("{scene_id}_");
        self.frames
            .lock()
            .expect("frames mutex poisoned")
            .retain(|k, _| !k.starts_with(&prefix));
    }

    pub fn clear(&self) {
        self.frames.lock().expect("frames mutex poisoned").clear();
    }
}
