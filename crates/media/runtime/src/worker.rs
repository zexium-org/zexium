//! 動画1インスタンス分の復号ワーカー。
//!
//! 復号はブランド無しの別スレッドで先読み計画（[`plan`]）に沿って
//! 進め、復号済みフレームを有界の待ち行列へ送る。GPU 転送だけを
//! ブランド `'d` の内側（呼び出し側スレッド）で
//! [`DecodeWorker::advance`] が行い、テクスチャキャッシュへ入れる。
//! 表示経路は用意できた分だけ転送して即座に戻るため、復号が固まって
//! も UI は固まらない。
//!
//! watchdog: 復号1コマが [`DECODE_WATCHDOG_TIMEOUT`] を超えたら
//! hung と判定し、[`DecodeWorker::advance`] が `Err` を返す。呼び出し
//! 側はプラグインを切り替えて開き直す。固まったスレッドは回収でき
//! ないため切り離し、復号が戻れば停止信号を見て終了する（戻らなけ
//! ればプロセス終了まで残る）。連続失敗の上限超過も同様に `Err`。
//!
//! HW 面の再利用防止は [`VideoDecoder::wait_released`] が担う。転送
//! 側がフレームを破棄するまで次の復号は始まらないため、ゼロコピー
//! 経路では先読みは転送と直列になる。CPU 平面経路では待ち行列の
//! 分だけ先読みできる。

mod plan;

use plan::Want;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{self, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use zexium_media_api::{
    DECODE_WATCHDOG_TIMEOUT, DecodedFrame, Device, FrameUploader, Queue, Texture, UploadError,
    VideoDecoder, VideoParts,
};

const DECODE_FAIL_THRESHOLD: i64 = 30;
/// 復号済みで転送待ちのフレーム数。平面画素は 4K P010 で約25MB
/// あるため小さく保ち、復号側へ背圧をかける。
const DECODED_QUEUE_CAPACITY: usize = 4;
/// watchdog / 致命的失敗の確認間隔。フレーム到着は待ち行列で即座に
/// 起きるため、これは失敗通知の遅延上限にすぎない。
const WATCH_POLL: Duration = Duration::from_millis(10);

/// 転送済みのコマ。あふれたら、要求位置から遠いものを捨てる。
struct FrameCache<'d>(BTreeMap<i64, Texture<'d>>);

impl<'d> FrameCache<'d> {
    fn put(&mut self, index: i64, texture: Texture<'d>, target: i64) {
        self.0.insert(index, texture);
        while self.0.len() > zexium_media_api::VIDEO_TEXTURE_POOL_CAPACITY {
            let (Some((&first, _)), Some((&last, _))) =
                (self.0.first_key_value(), self.0.last_key_value())
            else {
                return;
            };
            let far = if target.abs_diff(first) > target.abs_diff(last) {
                first
            } else {
                last
            };
            self.0.remove(&far);
        }
    }

    /// `index` に最も近いコマ。
    fn nearest(&self, index: i64) -> Option<Texture<'d>> {
        let before = self.0.range(..=index).next_back();
        let after = self.0.range(index..).next();
        before
            .into_iter()
            .chain(after)
            .min_by_key(|(key, _)| index.abs_diff(**key))
            .map(|(_, texture)| texture.clone())
    }
}

/// 復号スレッドと転送側で共有する状態。ブランド資源は含まない。
struct Shared {
    want: Option<Want>,
    /// 転送済み（テクスチャキャッシュにある）コマ。
    cached: BTreeSet<i64>,
    /// 復号済みで転送待ち、または送信中のコマ。
    queued: BTreeSet<i64>,
    /// 復号中のコマと開始時刻。watchdog の対象はこれだけ。
    inflight: Option<(i64, Instant)>,
    /// デコーダが最後に出したコマ。
    position: Option<i64>,
    /// import 失敗で復号し直すコマ。計画より優先する。
    retry: Option<i64>,
    failures: i64,
    /// 失敗した後は、次の要求まで待つ。
    failed: bool,
    last_error: Option<String>,
    /// hung または連続失敗の上限超過。`advance` が `Err` にする。
    fatal: Option<String>,
    /// import 失敗後はゼロコピーを切る。
    zero_copy: bool,
    stop: bool,
}

impl Shared {
    const fn new() -> Self {
        Self {
            want: None,
            cached: BTreeSet::new(),
            queued: BTreeSet::new(),
            inflight: None,
            position: None,
            retry: None,
            failures: 0,
            failed: false,
            last_error: None,
            fatal: None,
            zero_copy: true,
            stop: false,
        }
    }

    fn has(&self, index: i64) -> bool {
        self.cached.contains(&index) || self.queued.contains(&index)
    }

    /// まだ作るべきコマが残っているか。
    fn more_work(&self, total_frames: i64) -> bool {
        if self.fatal.is_some() {
            return false;
        }
        self.retry.is_some()
            || self.inflight.is_some()
            || !self.queued.is_empty()
            || self
                .want
                .is_some_and(|want| want.goal(total_frames, |index| self.has(index)).is_some())
    }
}

enum Msg {
    Frame(i64, DecodedFrame),
    /// 失敗・致命的失敗の通知。状態は [`Shared`] を読む。
    Wake,
}

type SharedState = Arc<(Mutex<Shared>, Condvar)>;

fn lock(shared: &SharedState) -> std::sync::MutexGuard<'_, Shared> {
    shared
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// 復号スレッド本体。計画に沿って復号し、待ち行列へ送る。
fn decode_loop(
    mut decoder: Box<dyn VideoDecoder>,
    total_frames: i64,
    keyframes: &[i64],
    shared: &SharedState,
    tx: &mpsc::SyncSender<Msg>,
    on_ready: &Arc<dyn Fn() + Send + Sync>,
) {
    loop {
        // 次に復号するコマを決める。無ければ要求を待つ。
        let index = {
            let mut state = lock(shared);
            loop {
                if state.stop {
                    return;
                }
                if !state.failed && state.fatal.is_none() {
                    if let Some(retry) = state.retry.take() {
                        break retry;
                    }
                    if let Some(want) = state.want
                        && let Some(goal) = want.goal(total_frames, |index| state.has(index))
                    {
                        let key = keyframes
                            .partition_point(|&k| k <= goal.index)
                            .checked_sub(1)
                            .and_then(|i| keyframes.get(i).copied())
                            .unwrap_or(0);
                        break goal.step(state.position, key);
                    }
                }
                state = shared
                    .1
                    .wait(state)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };

        // 前フレームの面解放待ちは復号時間に数えない。
        decoder.wait_released();
        let zero_copy = {
            let mut state = lock(shared);
            if state.stop {
                return;
            }
            state.inflight = Some((index, Instant::now()));
            state.zero_copy
        };
        let result = decoder.decode(index, zero_copy);
        match result {
            Ok(frame) => {
                {
                    let mut state = lock(shared);
                    state.inflight = None;
                    state.position = Some(index);
                    state.failures = 0;
                    state.last_error = None;
                    state.queued.insert(index);
                }
                // 待ち行列が満杯なら背圧で止まる。受信側が破棄され
                // れば送信は失敗し、フレーム破棄で面も解放される。
                if tx.send(Msg::Frame(index, frame)).is_err() {
                    return;
                }
                (**on_ready)();
            }
            Err(error) => {
                let msg = format!("decode(frame={index}) failed: {error}");
                eprintln!("[decode-worker] {msg}");
                {
                    let mut state = lock(shared);
                    state.inflight = None;
                    state.position = None;
                    state.failed = true;
                    state.failures += 1;
                    state.last_error = Some(msg.clone());
                    if state.failures > DECODE_FAIL_THRESHOLD {
                        state.fatal = Some(msg);
                    }
                }
                let _ = tx.try_send(Msg::Wake);
                (**on_ready)();
            }
        }
    }
}

/// 動画1インスタンス分のワーカー。転送側とテクスチャキャッシュは
/// ブランド `'d` の内側（[`super::cache::MediaCache`]）でのみ保持し、
/// 復号側は別スレッドが所有する。
pub struct DecodeWorker<'d> {
    generation: u64,
    total_frames: i64,
    uploader: Box<dyn FrameUploader<'d> + 'd>,
    cache: FrameCache<'d>,
    shared: SharedState,
    rx: Option<mpsc::Receiver<Msg>>,
    /// 切り離して保持するだけ。終了待ちはしない（hung 時に呼び出し
    /// 側を止めないため）。
    _thread: thread::JoinHandle<()>,
}

impl<'d> DecodeWorker<'d> {
    pub fn new(
        generation: u64,
        parts: VideoParts<'d>,
        on_ready: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let VideoParts { decoder, uploader } = parts;
        let total_frames = decoder.total_frames();
        let keyframes = decoder.keyframes();
        let shared: SharedState = Arc::new((Mutex::new(Shared::new()), Condvar::new()));
        let (tx, rx) = mpsc::sync_channel(DECODED_QUEUE_CAPACITY);
        let thread_shared = shared.clone();
        let thread = thread::spawn(move || {
            decode_loop(
                decoder,
                total_frames,
                &keyframes,
                &thread_shared,
                &tx,
                &on_ready,
            );
        });
        Self {
            generation,
            total_frames,
            uploader,
            cache: FrameCache(BTreeMap::new()),
            shared,
            rx: Some(rx),
            _thread: thread,
        }
    }

    fn clamp(&self, frame_index: i64) -> i64 {
        frame_index.clamp(0, (self.total_frames - 1).max(0))
    }

    pub fn request(&self, frame_index: i64) {
        let target = self.clamp(frame_index);
        {
            let mut state = lock(&self.shared);
            state.want = Some(
                state
                    .want
                    .map_or_else(|| Want::new(target), |w| w.moved_to(target)),
            );
            state.failed = false;
        }
        self.shared.1.notify_one();
    }

    /// 用意できたフレームを転送してキャッシュへ入れる。復号は待た
    /// ない。`exact` があれば、そのコマが用意できるまで `deadline`
    /// の範囲で到着を待つ（書き出し経路）。無ければ到着済みの分
    /// だけ転送して即座に戻る（表示経路）。
    ///
    /// まだ作るべきコマが残れば `Ok(true)`。
    ///
    /// # Errors
    ///
    /// watchdog 超過（hung）、連続失敗の上限超過、復号スレッドの
    /// 消失。呼び出し側はプラグインを切り替えて開き直す。
    pub fn advance(
        &mut self,
        device: &Device<'d>,
        queue: &Queue<'d>,
        deadline: Instant,
        exact: Option<i64>,
    ) -> Result<bool, String> {
        let exact = exact.map(|index| self.clamp(index));
        loop {
            self.check_fatal()?;
            if exact.is_some_and(|index| self.cache.0.contains_key(&index)) {
                return Ok(self.more_work());
            }
            let Some(rx) = &self.rx else {
                return Ok(false);
            };
            let msg = if exact.is_some() {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Ok(self.more_work());
                }
                match rx.recv_timeout(remaining.min(WATCH_POLL)) {
                    Ok(msg) => msg,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => {
                        return Err("復号スレッドが終了した".to_owned());
                    }
                }
            } else {
                match rx.try_recv() {
                    Ok(msg) => msg,
                    Err(TryRecvError::Empty) => return Ok(self.more_work()),
                    Err(TryRecvError::Disconnected) => {
                        return Err("復号スレッドが終了した".to_owned());
                    }
                }
            };
            match msg {
                Msg::Wake => {
                    // 失敗状態は check_fatal / take_last_error で拾う。
                    // exact 待ちでも期限まで粘らず、呼び出し側へ返す。
                    return Ok(self.more_work());
                }
                Msg::Frame(index, frame) => {
                    self.upload(index, &frame, device, queue);
                    // 転送完了後に破棄し、面を解放して次の復号を促す。
                    drop(frame);
                    // 表示経路では期限を過ぎたら残りを次回に回す。
                    // ただし最低1コマは転送する。
                    if exact.is_none() && Instant::now() >= deadline {
                        return Ok(self.more_work());
                    }
                }
            }
        }
    }

    fn upload(&mut self, index: i64, frame: &DecodedFrame, device: &Device<'d>, queue: &Queue<'d>) {
        let target = lock(&self.shared).want.map_or(index, |want| want.target);
        match self.uploader.upload(frame, device, queue) {
            Ok(texture) => {
                self.cache.put(index, texture, target);
                let mut state = lock(&self.shared);
                state.queued.remove(&index);
                state.cached = self.cache.0.keys().copied().collect();
                drop(state);
                self.shared.1.notify_one();
            }
            Err(UploadError::ImportFailed(error)) => {
                // ゼロコピーを切り、同じコマを平面画素で復号し直す。
                eprintln!(
                    "[decode-worker] import失敗 frame={index}、ゼロコピーを切って復号し直す: {error}"
                );
                let mut state = lock(&self.shared);
                state.queued.remove(&index);
                state.zero_copy = false;
                state.retry = Some(index);
                state.failed = false;
                drop(state);
                self.shared.1.notify_one();
            }
            Err(UploadError::Failed(error)) => {
                let msg = format!("upload(frame={index}) failed: {error}");
                eprintln!("[decode-worker] {msg}");
                let mut state = lock(&self.shared);
                state.queued.remove(&index);
                // デコーダ位置はこのコマにある。次回要求で直接読み直す。
                state.position = Some(index);
                state.failed = true;
                state.failures += 1;
                state.last_error = Some(msg.clone());
                if state.failures > DECODE_FAIL_THRESHOLD {
                    state.fatal = Some(msg);
                }
            }
        }
    }

    fn check_fatal(&self) -> Result<(), String> {
        let mut state = lock(&self.shared);
        if state.fatal.is_none()
            && let Some((index, since)) = state.inflight
            && since.elapsed() > DECODE_WATCHDOG_TIMEOUT
        {
            let msg = format!(
                "decode watchdog timeout (frame={index}, timeout={DECODE_WATCHDOG_TIMEOUT:?})"
            );
            eprintln!("[decode-worker] {msg}");
            state.fatal = Some(msg);
        }
        state.fatal.clone().map_or(Ok(()), Err)
    }

    fn more_work(&self) -> bool {
        lock(&self.shared).more_work(self.total_frames)
    }

    /// `frame_index` そのもののコマ。
    #[must_use]
    pub fn exact_frame(&self, frame_index: i64) -> Option<Texture<'d>> {
        self.cache.0.get(&self.clamp(frame_index)).cloned()
    }

    /// 用意できた中で `frame_index` に最も近いコマ。
    #[must_use]
    pub fn nearest_frame(&self, frame_index: i64) -> Option<Texture<'d>> {
        self.cache.nearest(self.clamp(frame_index))
    }

    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    #[must_use]
    pub fn take_last_error(&self) -> Option<String> {
        lock(&self.shared).last_error.take()
    }
}

impl Drop for DecodeWorker<'_> {
    fn drop(&mut self) {
        {
            let mut state = lock(&self.shared);
            state.stop = true;
        }
        self.shared.1.notify_one();
        // 受信側を捨てると、送信待ちの復号スレッドは失敗して終了し、
        // 待ち行列のフレーム破棄で面解放待ちも解ける。復号自体が
        // 固まっている場合は切り離したまま残るが、ここでは待たない。
        self.rx = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use zexium_media_api::{DecodedPayload, UploadError, VideoFormat};

    /// 転送を偽装できない（テクスチャ生成に GPU が要る）ため、復号
    /// スレッドと watchdog の挙動だけを、転送失敗で観測する。
    struct FakeDecoder {
        hang: bool,
        decoded: Arc<AtomicUsize>,
    }

    impl VideoDecoder for FakeDecoder {
        fn width(&self) -> u32 {
            2
        }
        fn height(&self) -> u32 {
            2
        }
        fn fps(&self) -> f64 {
            30.0
        }
        fn total_frames(&self) -> i64 {
            100
        }
        fn keyframes(&self) -> Vec<i64> {
            vec![0]
        }
        fn decode(&mut self, _index: i64, _allow_zero_copy: bool) -> Result<DecodedFrame, String> {
            self.decoded.fetch_add(1, Ordering::SeqCst);
            if self.hang {
                std::thread::sleep(Duration::from_secs(60));
            }
            Ok(DecodedFrame::new(DecodedPayload::Planar {
                format: VideoFormat::Nv12,
                width: 2,
                height: 2,
                color_matrix: 1,
                full_range: false,
                pixels: vec![0; 6],
            }))
        }
    }

    struct FailUploader;

    impl<'d> FrameUploader<'d> for FailUploader {
        fn upload(
            &mut self,
            _frame: &DecodedFrame,
            _device: &Device<'d>,
            _queue: &Queue<'d>,
        ) -> Result<Texture<'d>, UploadError> {
            Err(UploadError::Failed("fake".to_owned()))
        }
    }

    fn parts(hang: bool, decoded: Arc<AtomicUsize>) -> VideoParts<'static> {
        VideoParts {
            decoder: Box::new(FakeDecoder { hang, decoded }),
            uploader: Box::new(FailUploader),
        }
    }

    #[test]
    fn decode_runs_ahead_without_advance() {
        let decoded = Arc::new(AtomicUsize::new(0));
        let worker = DecodeWorker::new(0, parts(false, decoded.clone()), Arc::new(|| {}));
        worker.request(10);
        // advance（転送）を呼ばなくても、待ち行列の分まで先読みする。
        let deadline = Instant::now() + Duration::from_secs(5);
        while decoded.load(Ordering::SeqCst) < DECODED_QUEUE_CAPACITY {
            assert!(Instant::now() < deadline, "先読みが進まない");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(worker.more_work());
    }

    #[test]
    fn hung_decoder_is_reported_by_watchdog_without_blocking() {
        let decoded = Arc::new(AtomicUsize::new(0));
        let worker = DecodeWorker::new(0, parts(true, decoded), Arc::new(|| {}));
        worker.request(0);
        // 復号開始を待つ。
        let deadline = Instant::now() + Duration::from_secs(5);
        while lock(&worker.shared).inflight.is_none() {
            assert!(Instant::now() < deadline, "復号が始まらない");
            std::thread::sleep(Duration::from_millis(1));
        }
        // watchdog 期限を過ぎた状態を作り、advance が即座に Err を
        // 返すこと（固まった復号を待たないこと）を確認する。
        lock(&worker.shared).inflight = Some((
            0,
            Instant::now()
                .checked_sub(DECODE_WATCHDOG_TIMEOUT + Duration::from_millis(1))
                .expect("watchdog期限より前の時刻"),
        ));
        let started = Instant::now();
        // Device / Queue は転送にしか使わないため、ここでは到達前に
        // Err になる経路だけを見る。実物が無いので advance は呼べず、
        // check_fatal で代替する。
        assert!(worker.check_fatal().is_err());
        assert!(started.elapsed() < Duration::from_secs(1));
        // Drop が hung スレッドを待たないこと。
        let started = Instant::now();
        drop(worker);
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
