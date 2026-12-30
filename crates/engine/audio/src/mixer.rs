use crate::effects::{AudioEffects, Span};
use rodio::Source;
use rodio::stream::{DeviceSinkBuilder, MixerDeviceSink};
use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::get_active_audio_system;
use zexium_foundation::num::{narrow, nearest};
use zexium_media_api::AudioBuffer;
use zexium_media_runtime as media;
use zexium_plugin_host::{PluginHost, default_binary_path};

mod plugin_chain;

const RING_CAPACITY_SECONDS: usize = 2;

const TARGET_BUFFER_SECONDS: f64 = 0.12;

const CONTINUITY_GAP_SECONDS: f64 = 0.25;

const DEFAULT_PLUGIN_BLOCK_SIZE: usize = 4096;

pub struct AudioMixer {
    output: Option<MixerDeviceSink>,
    ring: Arc<Mutex<VecDeque<f32>>>,
    sample_rate: u32,
    channels: u16,
    decode_cache: HashMap<PathBuf, Arc<AudioBuffer>>,
    clip_phase: HashMap<usize, f64>,
    /// クリップごとの、次のブロックの先頭サンプル位置。
    clip_position: HashMap<usize, u64>,
    audio_effects: AudioEffects,
    clip_last_tick: HashMap<usize, Instant>,
    plugin_instances: HashMap<u64, CachedPlugin>,
    plugin_host: PluginHost,
}

unsafe impl Send for AudioMixer {}

struct CachedPlugin {
    path: PathBuf,
    plugin_id: String,
    instance_id: Option<u32>,
}

impl AudioMixer {
    /// # Errors
    ///
    /// 出力デバイスを開けないか、サンプルレートが 0 の場合。
    pub fn new(sample_rate: u32) -> Result<Self, String> {
        let channels: u16 = 2;
        let ring = Arc::new(Mutex::new(VecDeque::with_capacity(
            count(sample_rate)
                .saturating_mul(usize::from(channels))
                .saturating_mul(RING_CAPACITY_SECONDS),
        )));
        let output = build_output(sample_rate, channels, ring.clone())?;
        let plugin_host = PluginHost::new(
            default_binary_path(),
            f64::from(sample_rate),
            DEFAULT_PLUGIN_BLOCK_SIZE,
        );

        Ok(Self {
            output: Some(output),
            ring,
            sample_rate,
            channels,
            decode_cache: HashMap::new(),
            clip_phase: HashMap::new(),
            clip_position: HashMap::new(),
            audio_effects: AudioEffects::default(),
            clip_last_tick: HashMap::new(),
            plugin_instances: HashMap::new(),
            plugin_host,
        })
    }

    #[must_use]
    pub fn silent() -> Self {
        Self {
            output: None,
            ring: Arc::new(Mutex::new(VecDeque::new())),
            sample_rate: 48_000,
            channels: 2,
            decode_cache: HashMap::new(),
            clip_phase: HashMap::new(),
            clip_position: HashMap::new(),
            audio_effects: AudioEffects::default(),
            clip_last_tick: HashMap::new(),
            plugin_instances: HashMap::new(),
            plugin_host: PluginHost::new(
                default_binary_path(),
                48_000.0,
                DEFAULT_PLUGIN_BLOCK_SIZE,
            ),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        if sample_rate == self.sample_rate {
            return;
        }
        self.sample_rate = sample_rate;
        self.plugin_host.set_sample_rate(f64::from(sample_rate));
        for (_, cached) in self.plugin_instances.drain() {
            if let Some(id) = cached.instance_id {
                let _ = self.plugin_host.remove_plugin(id);
            }
        }
        self.ring
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        match build_output(sample_rate, self.channels, self.ring.clone()) {
            Ok(output) => self.output = Some(output),
            Err(err) => {
                eprintln!(
                    "{}",
                    t!(
                        "[Zexium] audio_mixer: 出力再構築失敗: %{arg0}",
                        arg0 = err.clone()
                    )
                );
                self.output = None;
            }
        }
    }

    pub fn reset(&mut self) {
        self.clip_phase.clear();
        self.clip_position.clear();
        self.audio_effects = AudioEffects::default();
        self.clip_last_tick.clear();
        self.ring
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    pub fn play(&self) {}

    pub fn process_frame(&mut self, world: &EcsWorld, current_frame: i32, speed: f64) {
        if speed <= 0.0 {
            return;
        }
        if self.output.is_none() {
            return;
        }
        let now = Instant::now();

        let channels = usize::from(self.channels);
        let target_len =
            whole(TARGET_BUFFER_SECONDS * f64::from(self.sample_rate)).saturating_mul(channels);
        let current_len = self
            .ring
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len();
        let needed_len = target_len.saturating_sub(current_len);
        let samples_per_tick = needed_len.checked_div(channels).unwrap_or(0);
        if samples_per_tick == 0 {
            return;
        }
        let mut master = vec![0.0f32; samples_per_tick.saturating_mul(channels)];

        let active_uids: HashSet<u64> = get_active_audio_system(world, current_frame)
            .iter()
            .flat_map(|entity| entity.plugin_chain.iter().map(|p| p.instance_uid))
            .filter(|uid| *uid != 0)
            .collect();
        self.evict_inactive_plugins(&active_uids);
        let active_clips: HashSet<usize> = get_active_audio_system(world, current_frame)
            .iter()
            .map(|entity| entity.id)
            .collect();
        self.audio_effects.retain(&active_clips);

        for entity in get_active_audio_system(world, current_frame) {
            if entity.audio.mute {
                continue;
            }
            self.mix_entity(&entity, now, speed, &mut master, samples_per_tick);
        }

        let mut ring = self.ring.lock().unwrap_or_else(PoisonError::into_inner);
        let cap = ring.capacity();
        for sample in master {
            if ring.len() >= cap {
                ring.pop_front();
            }
            ring.push_back(sample);
        }
    }

    /// 素材の PCM。一度読んだものは保持する。
    fn decoded(&mut self, path: &Path) -> Option<Arc<AudioBuffer>> {
        if let Some(buffer) = self.decode_cache.get(path) {
            return Some(buffer.clone());
        }
        let buffer = media::loader::decode_audio(path)
            .inspect_err(|err| {
                eprintln!(
                    "{}",
                    t!(
                        "[Zexium] audio_mixer: デコード失敗 %{arg0}: %{arg1}",
                        arg0 = format!("{}", path.display()),
                        arg1 = err.clone()
                    )
                );
            })
            .ok()?;
        let buffer = Arc::new(buffer);
        self.decode_cache.insert(path.to_path_buf(), buffer.clone());
        Some(buffer)
    }

    fn mix_entity(
        &mut self,
        entity: &ActiveAudioEntity,
        now: Instant,
        speed: f64,
        master: &mut [f32],
        samples_per_tick: usize,
    ) {
        let Some(source) = &entity.media_source else {
            return;
        };
        let Some(buffer) = self.decoded(&source.path) else {
            return;
        };

        let continuous = self.clip_last_tick.get(&entity.id).is_some_and(|last| {
            now.saturating_duration_since(*last).as_secs_f64() < CONTINUITY_GAP_SECONDS
        });
        // 再生速度のエフェクトは、素材を読み進める速さを変える。負は素材を逆にたどる。
        let rate = f64::from(AudioEffects::rate(&entity.effects));
        let mut phase = if continuous {
            *self.clip_phase.get(&entity.id).unwrap_or(&0.0)
        } else {
            let trim = entity.source_frame.saturating_sub(entity.clip_frame);
            let elapsed = if rate < 0.0 {
                entity.clip_frames.saturating_sub(entity.clip_frame)
            } else {
                entity.clip_frame
            };
            let frames = |n| f64::from(u32::try_from(n).unwrap_or(0));
            (frames(trim) + frames(elapsed) * rate.abs()) * f64::from(buffer.sample_rate)
                / entity.fps
        };

        let step = rate * speed * f64::from(buffer.sample_rate) / f64::from(self.sample_rate);
        let volume = entity.audio.volume;
        let pan = entity.audio.pan.clamp(-1.0, 1.0);
        let gain_l = volume * (1.0 - pan.max(0.0));
        let gain_r = volume * (1.0 + pan.min(0.0));

        let mut chan_l = vec![0.0f32; samples_per_tick];
        let mut chan_r = vec![0.0f32; samples_per_tick];
        read_source(
            &buffer,
            &mut phase,
            step,
            [gain_l, gain_r],
            (&mut chan_l, &mut chan_r),
        );

        self.apply_plugin_chain(entity.id, &entity.plugin_chain, &mut chan_l, &mut chan_r);
        let samples = |frames: i64| {
            let frames = u32::try_from(frames.max(0)).unwrap_or(u32::MAX);
            let time = Duration::try_from_secs_f64(f64::from(frames) / entity.fps);
            let nanos = time.unwrap_or_default().as_nanos();
            let samples = nanos.saturating_mul(u128::from(self.sample_rate)) / 1_000_000_000;
            u64::try_from(samples).unwrap_or(u64::MAX)
        };
        let position = match self.clip_position.get(&entity.id) {
            Some(&next) if continuous => next,
            _ => {
                self.audio_effects.reset(entity.id);
                samples(entity.clip_frame)
            }
        };
        self.clip_position.insert(
            entity.id,
            position.saturating_add(u64::try_from(samples_per_tick).unwrap_or(0)),
        );
        let span = Span {
            sample_rate: self.sample_rate,
            position,
            length: samples(entity.clip_frames),
        };
        self.audio_effects
            .apply(entity.id, &entity.effects, span, &mut chan_l, &mut chan_r);

        for (([left, right], l), r) in master
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(&chan_l)
            .zip(&chan_r)
        {
            *left += l;
            *right += r;
        }

        self.clip_phase.insert(entity.id, phase);
        self.clip_last_tick.insert(entity.id, now);
    }
}

fn count(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// 小数部を切り捨てた非負の整数。
fn whole(value: f64) -> usize {
    usize::try_from(nearest(value.max(0.0).floor())).unwrap_or(usize::MAX)
}

/// `phase` のサンプル位置から `step` ずつ読み、左右の音量を掛けて書く。素材の外は無音のまま。
fn read_source(
    buffer: &AudioBuffer,
    phase: &mut f64,
    step: f64,
    [gain_l, gain_r]: [f32; 2],
    (chan_l, chan_r): (&mut [f32], &mut [f32]),
) {
    let channels = usize::from(buffer.channels.max(1));
    for (out_l, out_r) in chan_l.iter_mut().zip(chan_r.iter_mut()) {
        let idx = whole(*phase);
        if *phase < 0.0 || idx.saturating_add(1) >= buffer.frame_count() {
            break;
        }
        let frac = narrow(phase.fract());
        let sample_l = lerp_sample(&buffer.samples, idx, channels, 0, frac);
        let sample_r = if channels > 1 {
            lerp_sample(&buffer.samples, idx, channels, 1, frac)
        } else {
            sample_l
        };
        *out_l = sample_l * gain_l;
        *out_r = sample_r * gain_r;
        *phase += step;
    }
}

fn lerp_sample(samples: &[f32], frame_idx: usize, channels: usize, ch: usize, frac: f32) -> f32 {
    let at = |frame: usize| frame.saturating_mul(channels).saturating_add(ch);
    let a = samples.get(at(frame_idx)).copied().unwrap_or(0.0);
    let b = samples
        .get(at(frame_idx.saturating_add(1)))
        .copied()
        .unwrap_or(a);
    a + (b - a) * frac
}

fn build_output(
    sample_rate: u32,
    channels: u16,
    ring: Arc<Mutex<VecDeque<f32>>>,
) -> Result<MixerDeviceSink, String> {
    let sample_rate = NonZero::new(sample_rate).ok_or("sample_rate must be nonzero")?;
    let channels = NonZero::new(channels).ok_or("channels must be nonzero")?;
    let device = DeviceSinkBuilder::from_default_device()
        .map_err(|e| e.to_string())?
        .with_channels(channels)
        .with_sample_rate(sample_rate)
        .open_stream()
        .map_err(|e| e.to_string())?;
    device.mixer().add(RingSource {
        ring,
        sample_rate,
        channels,
    });
    Ok(device)
}

struct RingSource {
    ring: Arc<Mutex<VecDeque<f32>>>,
    sample_rate: NonZero<u32>,
    channels: NonZero<u16>,
}

impl Iterator for RingSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        Some(
            self.ring
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front()
                .unwrap_or(0.0),
        )
    }
}

impl Source for RingSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> NonZero<u16> {
        self.channels
    }

    fn sample_rate(&self) -> NonZero<u32> {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

pub use zexium_foundation::ActiveAudioEntity;
