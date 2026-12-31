mod plan;

use plan::Want;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;
use zexium_media_api::{DECODE_WATCHDOG_TIMEOUT, Device, Queue, Texture, VideoSource};

static NEXT_WORKER_TOKEN: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static ACTIVE_WORKER_TOKEN: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

struct ActiveWorkerTokenGuard;

impl ActiveWorkerTokenGuard {
    fn enter(token: u64) -> Self {
        ACTIVE_WORKER_TOKEN.with(|c| c.set(Some(token)));
        Self
    }
}

impl Drop for ActiveWorkerTokenGuard {
    fn drop(&mut self) {
        ACTIVE_WORKER_TOKEN.with(|c| c.set(None));
    }
}

const DECODE_FAIL_THRESHOLD: i64 = 30;

const STOP_SENTINEL: i64 = i64::MIN + 1;
const NONE_SENTINEL: i64 = i64::MIN;

/// 復号済みのコマ。あふれたら、要求位置から遠いものを捨てる。
#[derive(Default)]
struct FrameCache(BTreeMap<i64, Texture>);

impl FrameCache {
    fn put(&mut self, index: i64, texture: Texture, target: i64) {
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
    fn nearest(&self, index: i64) -> Option<Texture> {
        let before = self.0.range(..=index).next_back();
        let after = self.0.range(index..).next();
        before
            .into_iter()
            .chain(after)
            .min_by_key(|(key, _)| index.abs_diff(**key))
            .map(|(_, texture)| texture.clone())
    }
}

struct DecodeThreadHandle {
    req_tx: Option<mpsc::Sender<i64>>,
    resp_rx: mpsc::Receiver<(i64, Result<Texture, String>)>,
    join: Option<thread::JoinHandle<()>>,
    hung: bool,
}

impl DecodeThreadHandle {
    fn spawn(mut decoder: Box<dyn VideoSource>, device: Device, queue: Queue) -> Self {
        let (req_tx, req_rx) = mpsc::channel::<i64>();
        let (resp_tx, resp_rx) = mpsc::channel();

        let join = thread::spawn(move || {
            while let Ok(index) = req_rx.recv() {
                let result = decoder.frame(index, &device, &queue);
                if resp_tx.send((index, result)).is_err() {
                    eprintln!(
                        "[decode-worker] frame={} decode完了もwatchdogは既に諦めていた(遅延完了) thread={:?}",
                        index,
                        thread::current().id()
                    );
                }
            }
            eprintln!(
                "[decode-worker] decode thread終了 thread={:?}",
                thread::current().id()
            );
        });

        Self {
            req_tx: Some(req_tx),
            resp_rx,
            join: Some(join),
            hung: false,
        }
    }

    fn frame_watched(&mut self, frame_index: i64) -> Result<Texture, String> {
        if self.hung {
            return Err(format!(
                "decoderは既にwatchdogタイムアウトでhung状態 (frame={frame_index})"
            ));
        }
        let Some(req_tx) = self.req_tx.as_ref() else {
            self.hung = true;
            return Err(format!("decode thread終了済み (frame={frame_index})"));
        };
        if req_tx.send(frame_index).is_err() {
            self.hung = true;
            return Err(format!("decode thread消失 (frame={frame_index})"));
        }
        match self.resp_rx.recv_timeout(DECODE_WATCHDOG_TIMEOUT) {
            Ok((got, result)) if got == frame_index => result,
            Ok(_) => {
                self.hung = true;
                Err(format!(
                    "decode thread応答不一致 expected={frame_index} (プロトコル破壊、以後使用不可)"
                ))
            }
            Err(RecvTimeoutError::Timeout) => {
                self.hung = true;
                Err(format!(
                    "decode watchdog timeout (frame={frame_index}, timeout={DECODE_WATCHDOG_TIMEOUT:?})"
                ))
            }
            Err(RecvTimeoutError::Disconnected) => {
                self.hung = true;
                Err(format!(
                    "decode watchdogスレッドとの接続が切断されました (frame={frame_index})"
                ))
            }
        }
    }
}

const HUNG_REAP_POLL_INTERVAL: Duration = Duration::from_millis(10);
const HUNG_REAP_DEADLINE: Duration = Duration::from_millis(100);

impl Drop for DecodeThreadHandle {
    /// hung=false: `req_rx側ループはreq_tx破棄で即座にreturnするため無条件joinで安全`。
    /// hung=true: OSスレッドはFFI呼び出し中で協調的に終了しない可能性がある。
    /// 無条件joinはDrop呼び出し元(tokioワーカー)を無期限にブロックしうるため、
    /// 有限時間ポーリングで完了を待ち、間に合わなければ回収を諦めJoinHandleを破棄する
    /// (OSスレッドはdetachされプロセス終了までリークするが、呼び出し元は停止しない)。
    fn drop(&mut self) {
        self.req_tx = None;
        let Some(join) = self.join.take() else {
            return;
        };
        if !self.hung {
            let _ = join.join();
            return;
        }
        let mut waited = Duration::ZERO;
        while !join.is_finished() && waited < HUNG_REAP_DEADLINE {
            thread::sleep(HUNG_REAP_POLL_INTERVAL);
            waited += HUNG_REAP_POLL_INTERVAL;
        }
        if join.is_finished() {
            let _ = join.join();
        } else {
            eprintln!(
                "[decode-worker] hungスレッド回収断念、リーク許容 thread={:?}",
                join.thread().id()
            );
        }
    }
}

pub struct DecodeWorker {
    generation: u64,
    total_frames: i64,
    requested: Arc<AtomicI64>,
    signal: Arc<(Mutex<bool>, Condvar)>,
    cache: Arc<Mutex<FrameCache>>,
    last_error: Arc<Mutex<Option<String>>>,

    task: Option<tokio::task::JoinHandle<()>>,
    worker_token: u64,
}

impl DecodeWorker {
    pub fn spawn(
        generation: u64,
        decoder: Box<dyn VideoSource>,
        device: Device,
        queue: Queue,
        on_ready: Arc<dyn Fn() + Send + Sync>,
        on_fail: Arc<dyn Fn(String) + Send + Sync>,
    ) -> Self {
        let requested = Arc::new(AtomicI64::new(NONE_SENTINEL));
        let signal = Arc::new((Mutex::new(false), Condvar::new()));
        let cache = Arc::new(Mutex::new(FrameCache::default()));
        let last_error = Arc::new(Mutex::new(None));
        let worker_token = NEXT_WORKER_TOKEN.fetch_add(1, Ordering::Relaxed);
        let total_frames = decoder.total_frames();

        let requested_t = requested.clone();
        let signal_t = signal.clone();
        let cache_t = cache.clone();
        let last_error_t = last_error.clone();

        let run = move || {
            let _token_guard = ActiveWorkerTokenGuard::enter(worker_token);

            let keyframes = decoder.keyframes();
            let mut decode_thread = DecodeThreadHandle::spawn(decoder, device, queue);
            let mut want: Option<Want> = None;
            let mut position = None;
            let mut failures: i64 = 0;
            // 失敗した後は、次の要求まで待つ。
            let mut failed = false;

            loop {
                let target = requested_t.load(Ordering::Acquire);
                if target == STOP_SENTINEL {
                    return;
                }
                if target != NONE_SENTINEL {
                    want = Some(want.map_or_else(|| Want::new(target), |w| w.moved_to(target)));
                }
                let goal = want.filter(|_| !failed).and_then(|want| {
                    let cache = cache_t
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    want.goal(total_frames, |index| cache.0.contains_key(&index))
                        .map(|goal| (want, goal))
                });
                let Some((want, goal)) = goal else {
                    let (lock, cvar) = &*signal_t;
                    let idle = lock
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    *cvar
                        .wait_while(idle, |pending| !*pending)
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = false;
                    failed = false;
                    continue;
                };

                // 1 コマごとに要求を読み直し、行き先の変更にすぐ従う。
                let key = keyframes
                    .partition_point(|&k| k <= goal.index)
                    .checked_sub(1)
                    .and_then(|i| keyframes.get(i).copied())
                    .unwrap_or(0);
                let index = goal.step(position, key);
                match decode_thread.frame_watched(index) {
                    Ok(texture) => {
                        position = Some(index);
                        failures = 0;
                        cache_t
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .put(index, texture, want.target);
                        *last_error_t
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                        on_ready();
                    }
                    Err(e) => {
                        position = None;
                        failed = true;
                        failures += 1;
                        let msg = format!("decode(frame={index}) failed: {e}");
                        eprintln!("[decode-worker] {msg}");
                        *last_error_t
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(msg.clone());
                        if decode_thread.hung || failures > DECODE_FAIL_THRESHOLD {
                            on_fail(msg);
                            return;
                        }
                    }
                }
            }
        };
        let task = super::runtime::handle().map(|handle| handle.spawn_blocking(run));

        Self {
            generation,
            total_frames,
            requested,
            signal,
            cache,
            last_error,
            task,
            worker_token,
        }
    }

    fn clamp(&self, frame_index: i64) -> i64 {
        frame_index.clamp(0, (self.total_frames - 1).max(0))
    }

    pub fn request(&self, frame_index: i64) {
        self.requested
            .store(self.clamp(frame_index), Ordering::Release);
        let (lock, cvar) = &*self.signal;
        *lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        cvar.notify_one();
    }

    /// `frame_index` そのもののコマ。
    #[must_use]
    pub fn exact_frame(&self, frame_index: i64) -> Option<Texture> {
        let index = self.clamp(frame_index);
        self.cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0
            .get(&index)
            .cloned()
    }

    /// 用意できた中で `frame_index` に最も近いコマ。
    #[must_use]
    pub fn nearest_frame(&self, frame_index: i64) -> Option<Texture> {
        self.cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .nearest(self.clamp(frame_index))
    }

    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    #[must_use]
    pub fn take_last_error(&self) -> Option<String> {
        self.last_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    pub fn stop_and_join(mut self) {
        self.requested.store(STOP_SENTINEL, Ordering::Release);
        let (lock, cvar) = &*self.signal;
        *lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        cvar.notify_one();

        if let Some(task) = self.task.take() {
            let is_self = ACTIVE_WORKER_TOKEN.with(std::cell::Cell::get) == Some(self.worker_token);
            if is_self {
                eprintln!(
                    "[decode-worker] stop_and_join自スレッドから呼び出し、同期待機不可のためabortへ縮退"
                );
                task.abort();
                return;
            }
            if let Some(handle) = super::runtime::handle() {
                handle.block_on(async move {
                    let _ = task.await;
                });
            }
        }
    }
}

impl Drop for DecodeWorker {
    fn drop(&mut self) {
        self.requested.store(STOP_SENTINEL, Ordering::Release);
        let (lock, cvar) = &*self.signal;
        *lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        cvar.notify_one();

        if let Some(task) = self.task.take() {
            let is_self = ACTIVE_WORKER_TOKEN.with(std::cell::Cell::get) == Some(self.worker_token);

            if is_self {
                task.abort();
                return;
            }

            if let Some(handle) = super::runtime::handle() {
                handle.spawn(async move {
                    let _ = task.await;
                });
            }
        }
    }
}
