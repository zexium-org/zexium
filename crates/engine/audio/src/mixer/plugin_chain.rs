//! 外部プラグインの適用。

use super::{AudioMixer, CachedPlugin};
use std::collections::HashSet;
use std::path::Path;
use zexium_foundation::audio_plugins::PluginInstanceRef;
use zexium_plugin_host::{HostError, PluginFormat, PluginParamInfo};

impl AudioMixer {
    pub fn probe_plugin_param_info(
        &mut self,
        format: PluginFormat,
        path: &Path,
        plugin_id: &str,
    ) -> Vec<PluginParamInfo> {
        let spec = plugin_spec_for(path, plugin_id);
        let Some(spec) = spec else {
            return Vec::new();
        };
        match self.plugin_host.add_plugin(format, &spec) {
            Ok(id) => {
                let list = self.plugin_host.full_param_info_list(id);
                let _ = self.plugin_host.remove_plugin(id);
                list
            }
            Err(err) => {
                eprintln!(
                    "{}",
                    t!(
                        "[Zexium] audio_mixer: プラグイン情報取得失敗 spec=%{arg0}: %{arg1}",
                        arg0 = spec,
                        arg1 = format!("{}", err)
                    )
                );
                Vec::new()
            }
        }
    }

    fn handle_plugin_failure(&self, spec: &str, err: &HostError) {
        handle_plugin_failure_impl(spec, err);
    }

    pub(super) fn evict_inactive_plugins(&mut self, active_uids: &HashSet<u64>) {
        let stale_keys: Vec<u64> = self
            .plugin_instances
            .keys()
            .filter(|key| !active_uids.contains(key))
            .copied()
            .collect();
        for key in stale_keys {
            if let Some(cached) = self.plugin_instances.remove(&key) {
                if let Some(id) = cached.instance_id {
                    let _ = self.plugin_host.remove_plugin(id);
                }
            }
        }
    }

    pub(super) fn apply_plugin_chain(
        &mut self,
        entity_id: usize,
        chain: &[PluginInstanceRef],
        chan_l: &mut [f32],
        chan_r: &mut [f32],
    ) {
        let frames = chan_l.len();
        for instance_ref in chain {
            if instance_ref.bypass {
                continue;
            }
            let key = if instance_ref.instance_uid == 0 {
                entity_id as u64
            } else {
                instance_ref.instance_uid
            };
            let stale = self.plugin_instances.get(&key).is_none_or(|c| {
                c.path != instance_ref.path
                    || c.plugin_id != instance_ref.plugin_id
                    || c.instance_id.is_none()
            });
            if stale {
                if let Some(old_plugin) = self.plugin_instances.remove(&key) {
                    if let Some(id) = old_plugin.instance_id {
                        let _ = self.plugin_host.remove_plugin(id);
                    }
                }
                let instance_id = match plugin_spec_for(&instance_ref.path, &instance_ref.plugin_id)
                {
                    Some(spec) => match self.plugin_host.add_plugin(instance_ref.format, &spec) {
                        Ok(id) => Some(id),
                        Err(err) => {
                            if !matches!(err, zexium_plugin_host::HostError::Blocked(_)) {
                                self.handle_plugin_failure(&spec, &err);
                            }
                            eprintln!(
                                "{}",
                                t!(
                                    "[Zexium] audio_mixer: プラグイン生成失敗 spec=%{arg0}: %{arg1}",
                                    arg0 = spec,
                                    arg1 = format!("{}", err)
                                )
                            );
                            None
                        }
                    },
                    None => None,
                };
                self.plugin_instances.insert(
                    key,
                    CachedPlugin {
                        path: instance_ref.path.clone(),
                        plugin_id: instance_ref.plugin_id.clone(),
                        instance_id,
                    },
                );
            }

            let Some(cached) = self.plugin_instances.get(&key) else {
                continue;
            };
            let Some(instance_id) = cached.instance_id else {
                continue;
            };

            for (&param_id, &value) in &instance_ref.params {
                self.plugin_host
                    .set_parameter_value(instance_id, param_id, value as f32);
            }

            let mut out_l = vec![0.0f32; frames];
            let mut out_r = vec![0.0f32; frames];
            match self.plugin_host.process_stereo(
                instance_id,
                chan_l,
                chan_r,
                &mut out_l,
                &mut out_r,
                frames,
            ) {
                Ok(()) => {
                    chan_l.copy_from_slice(&out_l);
                    chan_r.copy_from_slice(&out_r);
                }
                Err(err) => {
                    if let Some(cached) = self.plugin_instances.get_mut(&key) {
                        cached.instance_id = None;
                    }
                    let spec = plugin_spec_for(&instance_ref.path, &instance_ref.plugin_id)
                        .unwrap_or_default();
                    self.handle_plugin_failure(&spec, &err);
                }
            }
        }
    }
}

fn handle_plugin_failure_impl(spec: &str, err: &HostError) {
    if spec.is_empty() {
        return;
    }
    let count = zexium_plugin_host::record_crash(spec);
    if count >= zexium_plugin_host::CRASH_THRESHOLD {
        zexium_plugin_host::block_plugin(spec, &format!("{}", err));
        eprintln!(
            "{}",
            t!(
                "[Zexium] audio_mixer: 連続失敗によりブロックリスト登録 spec=%{arg0} count=%{arg1}",
                arg0 = spec.to_string(),
                arg1 = count.to_string()
            )
        );
    }
}

fn plugin_spec_for(path: &Path, plugin_id: &str) -> Option<String> {
    if !plugin_id.is_empty() {
        Some(plugin_id.to_string())
    } else if !path.as_os_str().is_empty() {
        Some(path.to_string_lossy().into_owned())
    } else {
        None
    }
}
