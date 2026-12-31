use shipyard::Component;

use zexium_effects::loader::Stage;
use zexium_foundation::types::{EffectInstance, EffectParam, Value};

pub use zexium_shared_abi::{ParamKind, ParamRowOwned};

#[must_use]
pub fn find_effect(id: &str) -> Option<std::sync::Arc<zexium_effects::EffectPlugin>> {
    zexium_effects::loader::by_id(id)
}

#[must_use]
pub fn param_schema(source: &zexium_effects::EffectPlugin) -> Vec<ParamRowOwned> {
    source.param_schema()
}

/// 上から順に掛けたとき、3D になった後に 2D のエフェクトが来ないか。
fn stages_fit(stages: impl IntoIterator<Item = Stage>) -> bool {
    let mut solid = false;
    stages.into_iter().all(|stage| {
        let fits = !(solid && matches!(stage, Stage::Flat | Stage::Raise));
        match stage {
            Stage::Solid | Stage::Raise => solid = true,
            Stage::Project => solid = false,
            Stage::Flat | Stage::Neutral => {}
        }
        fits
    })
}

/// 有効なエフェクトの次元がつながるか。未登録のエフェクトは次元を変えない。
pub(crate) fn well_typed(effects: &[EffectInstance]) -> bool {
    stages_fit(
        effects
            .iter()
            .filter(|effect| effect.enabled)
            .filter_map(|effect| find_effect(&effect.effect_id))
            .map(|source| source.stage()),
    )
}

#[derive(Clone, Debug, Default, Component)]
pub struct EffectStack(pub Vec<EffectInstance>);

impl EffectStack {
    pub fn push(&mut self, effect_id: impl Into<String>, clip_start: i32) {
        let effect_id = effect_id.into();
        let mut instance = EffectInstance::new(effect_id.clone());
        if let Some(source) = find_effect(&effect_id) {
            for p in param_schema(&source) {
                let value = match p.kind {
                    ParamKind::Bool | ParamKind::CheckSection => {
                        Value::Bool(p.default_float != 0.0)
                    }
                    ParamKind::Enum => Value::Enum(
                        p.default_float
                            .max(0.0)
                            .round()
                            .to_string()
                            .parse()
                            .unwrap_or(u32::MAX),
                    ),
                    ParamKind::Text => {
                        Value::Text(p.enum_options.first().cloned().unwrap_or_default())
                    }
                    ParamKind::FilePath | ParamKind::Folder => Value::FilePath(String::new()),
                    ParamKind::Track => Value::TrackRef(-1),
                    ParamKind::Float | ParamKind::Color => Value::Number(p.default_float),
                    ParamKind::Separator
                    | ParamKind::Group
                    | ParamKind::Button
                    | ParamKind::Data
                    | ParamKind::TrackGroup => continue,
                };
                instance.params.insert(p.key, EffectParam::new(value));
            }
        }
        for param in instance.params.values_mut() {
            param.seed_start(clip_start);
        }
        self.0.push(instance);
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.0.len() {
            self.0.remove(index);
        }
    }

    pub fn set_enabled(&mut self, index: usize, enabled: bool) {
        if let Some(e) = self.0.get_mut(index) {
            e.enabled = enabled;
        }
    }

    pub fn set_param_f32(&mut self, index: usize, key: &str, value: f32) {
        self.set_param_value(index, key, Value::Number(value));
    }

    pub fn set_param_bool(&mut self, index: usize, key: &str, value: bool) {
        self.set_param_value(index, key, Value::Bool(value));
    }

    pub fn set_param_text(&mut self, index: usize, key: &str, value: String) {
        self.set_param_value(index, key, Value::Text(value));
    }

    pub fn set_param_path(&mut self, index: usize, key: &str, value: String) {
        self.set_param_value(index, key, Value::FilePath(value));
    }

    pub fn set_param_enum(&mut self, index: usize, key: &str, value: u32) {
        self.set_param_value(index, key, Value::Enum(value));
    }

    pub fn set_param_track_ref(&mut self, index: usize, key: &str, value: i32) {
        self.set_param_value(index, key, Value::TrackRef(value));
    }

    pub fn set_param_value(&mut self, index: usize, key: &str, value: Value) {
        if let Some(e) = self.0.get_mut(index) {
            let effect_id = e.effect_id.clone();
            match e.params.get_mut(key) {
                Some(p) => p.set_static(value),
                None => {
                    e.params.insert(key.to_owned(), EffectParam::new(value));
                }
            }
            let values: Vec<f32> =
                zexium_effects::loader::by_id(&effect_id).map_or_default(|source| {
                    source
                        .param_schema()
                        .iter()
                        .map(|schema| {
                            e.params
                                .get(&schema.key)
                                .and_then(|p| p.static_value.as_number())
                                .unwrap_or(schema.default_float)
                        })
                        .collect()
                });
            crate::history::notify_effect_params(&effect_id, &values, false);
        }
    }

    pub fn set_keyframe(
        &mut self,
        index: usize,
        key: &str,
        frame: i32,
        value: f32,
        engine_id: String,
        engine_payload: Vec<u8>,
    ) {
        if let Some(e) = self.0.get_mut(index) {
            e.params
                .entry(key.to_owned())
                .or_insert_with(|| EffectParam::new(Value::Number(value)))
                .set_keyframe(frame, value, engine_id, engine_payload);
        }
    }

    pub fn remove_keyframe(&mut self, index: usize, key: &str, frame: i32) {
        if let Some(e) = self.0.get_mut(index)
            && let Some(p) = e.params.get_mut(key)
        {
            p.remove_keyframe(frame);
        }
    }

    #[must_use]
    pub fn split_at(&mut self, split_frame: i32) -> Self {
        let second: Vec<EffectInstance> = self
            .0
            .iter_mut()
            .map(|e| {
                let mut second_params = std::collections::HashMap::new();
                for (key, param) in &mut e.params {
                    second_params.insert(key.clone(), param.split_at(split_frame));
                }
                EffectInstance {
                    effect_id: e.effect_id.clone(),
                    enabled: e.enabled,
                    params: second_params,
                }
            })
            .collect();
        Self(second)
    }
}

/// `params` をスキーマ順の値にする。
#[must_use]
pub fn param_values<S: std::hash::BuildHasher>(
    source: &zexium_effects::loader::EffectPlugin,
    params: &std::collections::HashMap<String, Value, S>,
) -> Vec<f32> {
    let params = crate::systems::numeric_params(params);
    source
        .param_schema()
        .iter()
        .map(|row| params.get(&row.key).copied().unwrap_or(row.default_float))
        .collect()
}

/// 音声エフェクト全体で素材を読み進める速さの倍率。
#[must_use]
pub fn playback_rate<S: std::hash::BuildHasher>(
    effects: &[(String, std::collections::HashMap<String, Value, S>)],
) -> f32 {
    effects
        .iter()
        .filter_map(|(id, params)| {
            let source = zexium_effects::loader::by_id(id)?;
            let table = source.audio()?;
            let values = param_values(&source, params);
            let count = u32::try_from(values.len()).unwrap_or(u32::MAX);
            // Safety: `values` は `count` 個の値を持ち、呼び出しの間有効。`table` は `source` が
            // 生きる間有効。
            Some(unsafe { (table.rate)(values.as_ptr(), count) })
        })
        .product()
}

pub fn compute_effect_params_at(
    stack: &EffectStack,
    frame: i32,
    world: &crate::EcsWorld,
) -> Vec<(String, std::collections::HashMap<String, Value>)> {
    let _ = world;
    stack
        .0
        .iter()
        .filter(|e| e.enabled)
        .map(|e| {
            let mut evaluated = std::collections::HashMap::new();
            for (k, p) in &e.params {
                evaluated.insert(k.clone(), p.evaluate(frame));
            }
            (e.effect_id.clone(), evaluated)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Stage, stages_fit};

    #[test]
    fn flat_effects_need_a_flat_input() {
        use Stage::{Flat, Neutral, Project, Raise, Solid};
        assert!(stages_fit([Flat, Raise, Solid, Project, Raise]));
        assert!(!stages_fit([Raise, Raise]));
        assert!(!stages_fit([Solid, Raise]));
        assert!(!stages_fit([Raise, Flat]));
        assert!(stages_fit([Flat, Neutral, Solid, Solid, Neutral]));
        assert!(stages_fit([Solid, Project, Flat]));
        assert!(stages_fit([Project, Flat]));
        assert!(!stages_fit([Solid, Flat]));
        assert!(!stages_fit([Solid, Neutral, Flat]));
    }
}
