//! 音声エフェクトの状態の生成、実行、破棄。

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::sync::Arc;

use zexium_ecs::types::Value;
use zexium_effect_api::audio::{AudioBlock, AudioVTable};
use zexium_effects::loader::{self, EffectSource};

/// クリップとエフェクトの組が持つ状態。
struct Instance {
    state: *mut c_void,
    table: &'static AudioVTable,
    /// `table` のコードを持つライブラリを、状態より長く保つ。
    source: Arc<EffectSource>,
}

impl Drop for Instance {
    fn drop(&mut self) {
        // Safety: `state` は `table.create` が返し、この `Instance` だけが持つ。
        unsafe { (self.table.destroy)(self.state) }
    }
}

/// (クリップ, エフェクトの位置, エフェクト ID) ごとの状態。
#[derive(Default)]
pub(crate) struct AudioEffects {
    instances: HashMap<(usize, usize, String), Instance>,
}

/// 1 ブロックの位置。サンプル単位。
#[derive(Clone, Copy)]
pub(crate) struct Span {
    pub(crate) sample_rate: u32,
    pub(crate) position: u64,
    pub(crate) length: u64,
}

impl AudioEffects {
    /// 再生位置が飛んだクリップの状態を捨てる。
    pub(crate) fn reset(&mut self, clip: usize) {
        self.instances.retain(|key, _| key.0 != clip);
    }

    pub(crate) fn retain(&mut self, clips: &HashSet<usize>) {
        self.instances.retain(|key, _| clips.contains(&key.0));
    }

    /// エフェクト全体で素材を読み進める速さの倍率。
    pub(crate) fn rate(effects: &[(String, HashMap<String, Value>)]) -> f32 {
        effects
            .iter()
            .filter_map(|(id, params)| {
                let source = loader::by_id(id)?;
                let table = source.audio()?;
                let values = values(&source, params);
                let count = u32::try_from(values.len()).unwrap_or(u32::MAX);
                // Safety: `values` は `count` 個の値を持つ。
                Some(unsafe { (table.rate)(values.as_ptr(), count) })
            })
            .product()
    }

    /// `left` `right`（同じ長さ）へ、エフェクトを順に適用する。
    pub(crate) fn apply(
        &mut self,
        clip: usize,
        effects: &[(String, HashMap<String, Value>)],
        span: Span,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let len = u32::try_from(left.len().min(right.len())).unwrap_or(u32::MAX);
        for (index, (id, params)) in effects.iter().enumerate() {
            let Some(instance) = self.instance((clip, index, id.clone()), span.sample_rate) else {
                continue;
            };
            let values = values(&instance.source, params);
            let block = AudioBlock {
                left: left.as_mut_ptr(),
                right: right.as_mut_ptr(),
                len,
                sample_rate: span.sample_rate,
                position: span.position,
                length: span.length,
                params: values.as_ptr(),
                param_count: u32::try_from(values.len()).unwrap_or(u32::MAX),
            };
            // Safety: `left` `right` は別々の可変スライスで `len` 個以上あり、`values` と `block` は
            // 呼び出しの間有効。`state` は同じ表の `create` が返した。
            let status = unsafe { (instance.table.process)(instance.state, &raw const block) };
            if status != 0 {
                eprintln!("[Zexium] effect audio failed: id={id}, code={status}");
            }
        }
    }

    fn instance(&mut self, key: (usize, usize, String), sample_rate: u32) -> Option<&Instance> {
        match self.instances.entry(key) {
            Entry::Occupied(found) => Some(found.into_mut()),
            Entry::Vacant(slot) => {
                let source = loader::by_id(&slot.key().2)?;
                let table = source.audio()?;
                // Safety: `create` は引数の検証を要しない。
                let state = unsafe { (table.create)(sample_rate) };
                Some(slot.insert(Instance {
                    state,
                    table,
                    source,
                }))
            }
        }
    }
}

/// `params` をスキーマ順の値にする。
fn values(source: &EffectSource, params: &HashMap<String, Value>) -> Vec<f32> {
    let params = zexium_ecs::systems::numeric_params(params);
    source
        .param_schema()
        .iter()
        .map(|row| params.get(&row.key).copied().unwrap_or(row.default_float))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{AudioEffects, Span, Value};
    use std::collections::HashMap;
    use std::path::Path;
    use zexium_effects::loader;

    const RATE: u32 = 48_000;
    const BLOCK: u16 = 997;
    const BLOCKS: u16 = 24;

    fn input(n: u16) -> f32 {
        (f32::from(n) * 0.057).sin() * 0.5
    }

    /// `id` を `params` で 0.5 秒処理した左チャンネル。ビルド前は `None`。
    fn run(effects: &mut AudioEffects, id: &str, params: &[(&str, f32)]) -> Option<Vec<f32>> {
        loader::by_id(id)?;
        let params = params
            .iter()
            .map(|&(key, value)| (key.to_owned(), Value::Number(value)))
            .collect::<HashMap<_, _>>();
        let chain = [(id.to_owned(), params)];
        let mut out = Vec::new();
        for block in 0..BLOCKS {
            let start = block.saturating_mul(BLOCK);
            let mut left: Vec<f32> = (start..start.saturating_add(BLOCK)).map(input).collect();
            let mut right = left.clone();
            let span = Span {
                sample_rate: RATE,
                position: u64::from(start),
                length: u64::from(BLOCKS.saturating_mul(BLOCK)),
            };
            effects.apply(0, &chain, span, &mut left, &mut right);
            assert!(left.iter().chain(&right).all(|v| v.is_finite()), "{id}");
            out.extend(left);
        }
        effects.reset(0);
        Some(out)
    }

    #[test]
    fn every_audio_plugin_runs_and_known_ones_change_the_signal() {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !built.join("effects").is_dir() {
            return;
        }
        loader::load_all(&built.join("effects"), &built.join("scripts"));
        let mut effects = AudioEffects::default();
        let ids: Vec<String> = loader::registry()
            .iter()
            .filter(|source| source.audio().is_some())
            .map(|source| source.id().to_owned())
            .collect();
        for id in &ids {
            let out = run(&mut effects, id, &[]).unwrap_or_default();
            assert!(out.iter().any(|v| v.abs() > 1e-4), "{id} is silent");
        }
        let dry: Vec<f32> = (0..BLOCKS.saturating_mul(BLOCK)).map(input).collect();
        let energy = |v: &[f32]| v.iter().skip(4096).map(|x| x * x).sum::<f32>();
        if let Some(out) = run(&mut effects, "audio_volume", &[("volume", 50.0)]) {
            assert!(
                out.iter()
                    .zip(&dry)
                    .all(|(a, b)| (a - b * 0.5).abs() < 1e-6)
            );
        }
        // 長さと状態がブロックをまたいで保たれる。
        if let Some(out) = run(
            &mut effects,
            "audio_delay",
            &[("delay", 50.0), ("feedback", 100.0)],
        ) {
            let at = |v: &[f32], n: usize| v.get(n).copied().unwrap_or(f32::NAN);
            assert!((at(&out, 5000) - (at(&dry, 5000) + at(&dry, 2600))).abs() < 1e-3);
        }
        if let Some(out) = run(&mut effects, "audio_low_pass", &[("frequency", 100.0)]) {
            assert!(energy(&out) < energy(&dry) * 0.2);
        }
        // 440 Hz 付近の正弦を 2 倍の高さにすると、零交差が増える。
        if let Some(out) = run(&mut effects, "audio_pitch", &[("percent", 200.0)]) {
            let crossings = |v: &[f32]| {
                v.windows(2)
                    .skip(4096)
                    .filter(|w| matches!(w, [a, b] if *a < 0.0 && *b >= 0.0))
                    .count()
            };
            assert!(crossings(&out) * 2 > crossings(&dry) * 3);
        }
    }

    #[test]
    fn playback_rate_effects_multiply() {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug");
        if !built.join("effects").is_dir() {
            return;
        }
        loader::load_all(&built.join("effects"), &built.join("scripts"));
        let rate = |id: &str, value| {
            (
                id.to_owned(),
                HashMap::from([("rate".to_owned(), Value::Number(value))]),
            )
        };
        let chain = [
            rate("audio_playback_rate", -200.0),
            rate("audio_time_stretch", 50.0),
        ];
        assert!((AudioEffects::rate(&chain) + 1.0).abs() < 1e-6);
    }
}
