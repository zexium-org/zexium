//! 動画のフレーム取得と、失敗時の切り替え。

use super::super::worker::DecodeWorker;
use super::{MediaCache, PathEntry, TextureLru, VideoInstance, global, open_video_excluding};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zexium_media_api::{DECODE_WATCHDOG_TIMEOUT, Device, Queue, Texture};

impl MediaCache {
    pub fn release_instance(&self, path: &Path, instance_key: u64) {
        let Some(entry) = self.entry_existing(path) else {
            return;
        };
        let removed = {
            let mut guard = entry.lock().unwrap();
            let PathEntry::Video(video) = &mut *guard else {
                return;
            };
            video.instances.remove(&instance_key)
        };
        drop(removed);
    }

    pub fn schedule_prefetch_failure_with_reason(path: PathBuf, reason: String) {
        eprintln!(
            "{}",
            t!("[media-cache] schedule prefetch failure path=%{arg0} reason=%{arg1}")
        );
        super::super::runtime::handle().spawn_blocking(move || {
            global().handle_prefetch_failure_with_reason(&path, reason);
        });
    }

    pub fn handle_prefetch_failure_with_reason(&self, path: &Path, reason: String) {
        let entry = {
            let map = self.entries.lock().unwrap();
            let Some(existing) = map.get(path) else {
                return;
            };
            existing.clone()
        };

        let (failed_plugins, old_workers) = {
            let mut guard = entry.lock().unwrap();
            let PathEntry::Video(video) = &mut *guard else {
                return;
            };

            let is_watchdog_timeout = reason.contains("watchdog timeout");

            eprintln!(
                "{}",
                t!(
                    "[media-cache] prefetch failure path=%{arg0} plugin=%{arg1} gen=%{arg2} -> gen+1 旧worker/pending無効化 watchdog由来=%{arg3} reason=%{arg4}",
                    arg0 = format!("{}", path.display()),
                    arg1 = video.plugin_id.to_string(),
                    arg2 = format!("{}", video.generation),
                    arg3 = format!("{}", is_watchdog_timeout),
                    arg4 = reason.to_string()
                )
            );

            if !is_watchdog_timeout {
                video.failed_plugins.insert(video.plugin_id.clone());
            }
            video.generation = video.generation.wrapping_add(1);

            let old_workers: Vec<DecodeWorker> = video
                .instances
                .values_mut()
                .filter_map(|inst| inst.worker.take())
                .collect();
            video.pending_decoder = None;
            for inst in video.instances.values_mut() {
                inst.pending_decoder = None;
                inst.texture_cache = TextureLru::new(super::super::worker::RING_CAPACITY);
                inst.last_index = None;
            }

            let failed_plugins = video.failed_plugins.clone();
            (failed_plugins, old_workers)
        };

        for worker in old_workers {
            worker.stop_and_join();
        }

        let result = open_video_excluding(path, &failed_plugins);

        let mut guard = entry.lock().unwrap();
        let PathEntry::Video(video) = &mut *guard else {
            return;
        };
        match result {
            Ok((decoder, plugin_id)) => {
                eprintln!(
                    "{}",
                    t!(
                        "[media-cache] fallback apply/open success path=%{arg0} plugin=%{arg1} gen=%{arg2} fps=%{arg3}"
                    )
                );
                video.width = decoder.width();
                video.height = decoder.height();
                video.fps = decoder.fps();
                video.total_frames = decoder.total_frames();
                video.plugin_id = plugin_id;
                video.pending_decoder = Some(decoder);
            }
            Err(err) => {
                eprintln!(
                    "{}",
                    t!(
                        "[media-cache] fallback apply/open failed path=%{arg0} reason=%{arg1}",
                        arg1 = err.to_string()
                    )
                );
                *guard = PathEntry::Failed(err);
            }
        }
        drop(guard);

        (self.redraw_handle())();
    }

    /// `frame_index` そのもののフレームを待つ。書き出しと解析に使う。
    ///
    /// # Errors
    /// デコードの失敗、または `DECODE_WATCHDOG_TIMEOUT` 内に届かない場合。
    pub fn wait_frame_at(
        &self,
        path: &Path,
        instance_key: u64,
        frame_index: i64,
        device: &Device,
        queue: &Queue,
    ) -> Result<Texture, String> {
        let deadline = Instant::now() + DECODE_WATCHDOG_TIMEOUT;
        while Instant::now() < deadline {
            if let Some(texture) =
                self.lookup(path, instance_key, frame_index, device, queue, true)?
            {
                return Ok(texture);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Err(format!("デコードが時間内に終わらない: frame={frame_index}"))
    }

    /// 表示用。復号中は直前のフレームを返し、それもなければ `None`。
    ///
    /// # Errors
    /// デコードの失敗。
    pub fn frame_at(
        &self,
        path: &Path,
        instance_key: u64,
        frame_index: i64,
        device: &Device,
        queue: &Queue,
    ) -> Result<Option<Texture>, String> {
        self.lookup(path, instance_key, frame_index, device, queue, false)
    }

    fn lookup(
        &self,
        path: &Path,
        instance_key: u64,
        frame_index: i64,
        device: &Device,
        queue: &Queue,
        exact: bool,
    ) -> Result<Option<Texture>, String> {
        let entry = self.entry(path);
        let mut guard = entry.lock().unwrap();
        match &mut *guard {
            PathEntry::Video(video) => {
                let current_gen = video.generation;
                let failed_plugins = video.failed_plugins.clone();
                let spare_decoder = video.pending_decoder.take();
                let plugin_id = video.plugin_id.clone();

                let instance = video
                    .instances
                    .entry(instance_key)
                    .or_insert_with(VideoInstance::new);

                let worker_needs_refresh = match &instance.worker {
                    None => true,
                    Some(w) => w.generation() != current_gen,
                };
                if worker_needs_refresh {
                    if let Some(stale) = instance.worker.take() {
                        stale.stop_and_join();
                    }
                    let decoder = if let Some(d) =
                        spare_decoder.or_else(|| instance.pending_decoder.take())
                    {
                        d
                    } else {
                        let (d, _) = open_video_excluding(path, &failed_plugins).map_err(|e| {
                            t!(
                                "追加インスタンス用デコーダを開けません: %{arg0} / plugin=%{arg1}",
                                arg0 = e.to_string(),
                                arg1 = plugin_id.to_string()
                            )
                            .to_string()
                        })?;
                        d
                    };
                    let fail_path = path.to_path_buf();
                    let generation = current_gen;

                    let redraw = self.frame_ready_notifier();
                    let on_fail = Arc::new(move |reason: String| {
                        MediaCache::schedule_prefetch_failure_with_reason(
                            fail_path.clone(),
                            reason,
                        );
                    });

                    instance.worker = Some(DecodeWorker::spawn(
                        generation,
                        decoder,
                        device.clone(),
                        queue.clone(),
                        redraw,
                        on_fail,
                    ));
                    instance.last_index = None;
                } else if let Some(d) = spare_decoder {
                    video.pending_decoder = Some(d);
                }

                let worker = instance.worker.as_ref().unwrap();
                worker.request(frame_index);

                if let Some(frame) = instance.texture_cache.get(frame_index) {
                    return Ok(Some(frame));
                }

                if let Some(frame) = worker.poll_frame(frame_index) {
                    instance.texture_cache.put(frame_index, frame.clone());
                    instance.last_index = Some(frame_index);
                    return Ok(Some(frame));
                }

                if !exact && let Some(last) = instance.last_index {
                    if let Some(frame) = instance.texture_cache.get(last) {
                        return Ok(Some(frame));
                    }
                    if let Some(frame) = worker.poll_frame(last) {
                        instance.texture_cache.put(last, frame.clone());
                        return Ok(Some(frame));
                    }
                }

                if let Some(err) = worker.take_last_error() {
                    instance.last_worker_error = Some(err.clone());
                    return Err(format!("{err} / plugin={plugin_id}"));
                }

                Ok(None)
            }
            PathEntry::Image(image) => {
                if image.texture.is_none() {
                    image.texture = Some(image.decoder.texture(device, queue));
                }
                Ok(image.texture.clone())
            }
            PathEntry::Audio(_) => Err(t!(
                "音声ファイルに映像フレームは存在しません: %{arg0}",
                arg0 = format!("{}", path.display())
            )
            .to_string()),
            PathEntry::Failed(err) => Err(err.clone()),
        }
    }
}
