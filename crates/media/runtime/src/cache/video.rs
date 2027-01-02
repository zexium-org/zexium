//! 動画のフレーム取得と、失敗時の切り替え。
//!
//! 復号はワーカーの別スレッドで先読みし、ここでは転送だけを行う
//! （[`super::super::worker`] 参照）。表示経路は用意できた分だけ
//! 転送して即座に戻り、目的のコマに届かなければ最も近いコマを返す。
//! フレーム到着時はワーカーが再描画を促す。

use super::super::worker::DecodeWorker;
use super::{MediaCache, PathEntry, VideoEntry, VideoInstance, global, open_video_excluding};
use std::path::Path;
use std::time::{Duration, Instant};
use zexium_media_api::{DECODE_WATCHDOG_TIMEOUT, Texture};

/// 表示経路で1回の呼び出しに許す転送時間。60Hz の1フレームの一部に
/// 収め、残りは再描画で続ける。復号は待たない。
const DISPLAY_TRANSFER_BUDGET: Duration = Duration::from_millis(6);

enum Lookup<'d> {
    Frame(Option<Texture<'d>>),
    /// 連続失敗でプラグインを切り替えた。もう一度引く。
    RetryAfterFallback,
}

impl<'d> MediaCache<'d> {
    pub fn release_instance(&self, path: &Path, instance_key: u64) {
        let Some(entry) = self.entry_existing(path) else {
            return;
        };
        let removed = {
            let mut guard = entry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let PathEntry::Video(video) = &mut *guard else {
                return;
            };
            let removed = video.instances.remove(&instance_key);
            drop(guard);
            removed
        };
        drop(removed);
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
    ) -> Result<Texture<'d>, String> {
        let deadline = Instant::now() + DECODE_WATCHDOG_TIMEOUT;
        loop {
            if let Some(texture) = self.lookup(path, instance_key, frame_index, true)? {
                return Ok(texture);
            }
            if Instant::now() >= deadline {
                return Err(format!("デコードが時間内に終わらない: frame={frame_index}"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// 表示用。復号中は用意できた中で最も近いフレームを返し、それもなければ `None`。
    ///
    /// # Errors
    /// デコードの失敗。
    pub fn frame_at(
        &self,
        path: &Path,
        instance_key: u64,
        frame_index: i64,
    ) -> Result<Option<Texture<'d>>, String> {
        self.lookup(path, instance_key, frame_index, false)
    }

    fn lookup(
        &self,
        path: &Path,
        instance_key: u64,
        frame_index: i64,
        exact: bool,
    ) -> Result<Option<Texture<'d>>, String> {
        // プラグイン切り替え後は1回だけ引き直す。
        for _ in 0..2 {
            match self.lookup_once(path, instance_key, frame_index, exact)? {
                Lookup::Frame(frame) => return Ok(frame),
                Lookup::RetryAfterFallback => {}
            }
        }
        Ok(None)
    }

    fn lookup_once(
        &self,
        path: &Path,
        instance_key: u64,
        frame_index: i64,
        exact: bool,
    ) -> Result<Lookup<'d>, String> {
        let entry = self.entry(path);
        let mut guard = entry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match &mut *guard {
            PathEntry::Video(video) => {
                self.lookup_video(path, video, instance_key, frame_index, exact)
            }
            PathEntry::Image(image) => {
                if image.texture.is_none() {
                    image.texture = Some(image.decoder.texture(&self.device, &self.queue)?);
                }
                Ok(Lookup::Frame(image.texture.clone()))
            }
            PathEntry::Audio => Err(t!(
                "音声ファイルに映像フレームは存在しません: %{arg0}",
                arg0 = format!("{}", path.display())
            )),
            PathEntry::Failed(err) => Err(err.clone()),
        }
    }

    fn lookup_video(
        &self,
        path: &Path,
        video: &mut VideoEntry<'d>,
        instance_key: u64,
        frame_index: i64,
        exact: bool,
    ) -> Result<Lookup<'d>, String> {
        let current_gen = video.generation;
        let failed_plugins = video.failed_plugins.clone();
        let plugin_id = video.plugin_id.clone();
        let release_seq = global().release_seq(path, instance_key);

        if video
            .instances
            .get(&instance_key)
            .is_some_and(|instance| instance.release_seq < release_seq)
        {
            video.instances.remove(&instance_key);
        }
        let spare = video.pending.take();
        let instance = video
            .instances
            .entry(instance_key)
            .or_insert_with(|| VideoInstance::new(release_seq));

        let worker_needs_refresh = instance
            .worker
            .as_ref()
            .is_none_or(|worker| worker.generation() != current_gen);
        if worker_needs_refresh {
            instance.worker = None;
            let parts = if let Some(parts) = spare.or_else(|| instance.pending.take()) {
                parts
            } else {
                let (parts, _) = open_video_excluding(path, &failed_plugins).map_err(|error| {
                    t!(
                        "追加インスタンス用デコーダを開けません: %{arg0} / plugin=%{arg1}",
                        arg0 = error,
                        arg1 = plugin_id.clone()
                    )
                })?;
                parts
            };
            instance.worker = Some(DecodeWorker::new(
                current_gen,
                parts,
                std::sync::Arc::new(|| global().notify_frame_ready()),
            ));
        } else if let Some(parts) = spare {
            video.pending = Some(parts);
        }

        let Some(worker) = instance.worker.as_mut() else {
            return Ok(Lookup::Frame(None));
        };
        worker.request(frame_index);
        let deadline = Instant::now()
            + if exact {
                DECODE_WATCHDOG_TIMEOUT
            } else {
                DISPLAY_TRANSFER_BUDGET
            };
        match worker.advance(
            &self.device,
            &self.queue,
            deadline,
            exact.then_some(frame_index),
        ) {
            Ok(_more) => {
                let frame = if exact {
                    worker.exact_frame(frame_index)
                } else {
                    worker.nearest_frame(frame_index)
                };
                if frame.is_some() {
                    // 先読みの続きは到着通知で再描画される。
                    return Ok(Lookup::Frame(frame));
                }
                if let Some(error) = worker.take_last_error() {
                    instance.last_worker_error = Some(error.clone());
                    return Err(format!("{error} / plugin={plugin_id}"));
                }
                Ok(Lookup::Frame(None))
            }
            Err(reason) => {
                Self::fallback(path, video, &reason);
                Ok(Lookup::RetryAfterFallback)
            }
        }
    }

    /// 連続失敗したプラグインを除外して開き直す。全インスタンスの
    /// ワーカーと予備デコーダは無効化する。
    fn fallback(path: &Path, video: &mut VideoEntry<'d>, reason: &str) {
        eprintln!(
            "[media-cache] decode failure path={} plugin={} gen={} -> gen+1 旧worker/pending無効化 reason={reason}",
            path.display(),
            video.plugin_id,
            video.generation
        );
        video.failed_plugins.insert(video.plugin_id.clone());
        video.generation = video.generation.wrapping_add(1);
        video.pending = None;
        for instance in video.instances.values_mut() {
            instance.worker = None;
            instance.pending = None;
        }

        match open_video_excluding(path, &video.failed_plugins) {
            Ok((parts, plugin_id)) => {
                eprintln!(
                    "[media-cache] fallback open success path={} plugin={plugin_id} gen={}",
                    path.display(),
                    video.generation
                );
                global().note_video_meta(
                    path,
                    super::open::VideoMeta {
                        width: parts.decoder.width(),
                        height: parts.decoder.height(),
                        fps: parts.decoder.fps(),
                        total_frames: parts.decoder.total_frames(),
                    },
                );
                video.plugin_id = plugin_id;
                video.pending = Some(parts);
            }
            Err(error) => {
                eprintln!(
                    "[media-cache] fallback open failed path={} reason={error}",
                    path.display()
                );
                // 開き直せない場合は次回 lookup で再試行させるため、
                // 失敗プラグインの記録だけ残して予備デコーダ無しにする。
                // lookup 側の追加インスタンス用 open がエラーを返す。
            }
        }
        global().notify_frame_ready();
    }
}
