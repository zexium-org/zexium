use std::path::{Path, PathBuf};

use prost::Message;
use zexium_actions::{CommandId, SettingsAction, ShortcutScope, SystemSettingValue};
use zexium_ecs::SceneSettings;
use zexium_ecs::resources::SystemSettingsResource;
use zexium_foundation::schema::{decode_schema, encode_schema};
use zexium_schema::{KeymapResource, Override, OwnedBinding};

use crate::Workspace;
use crate::command::enter_scene;
use crate::project::set_scene_format;

const MAX_AUDIO_CHANNELS: u32 = 8;

fn system_settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings").join("system-settings.npb")
}

fn keymap_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings").join("keymap.npb")
}

/// 設定を読む。未作成は既定値、破損は報告して既定値とする。
fn load<T>(path: &Path, decode: impl FnOnce(&[u8]) -> Result<T, String>) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    decode(&bytes)
        .inspect_err(|e| eprintln!("[Zexium] 設定読込失敗 {}: {e}", path.display()))
        .ok()
}

fn store(path: &Path, bytes: &[u8]) -> Result<(), String> {
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(path, bytes))
        .map_err(|e| format!("設定保存失敗 {}: {e}", path.display()))
}

pub(crate) fn load_system_settings(data_dir: &Path) -> SystemSettingsResource {
    let settings = load(&system_settings_path(data_dir), decode_schema).unwrap_or_default();
    apply_to_runtime(&settings);
    settings
}

pub(crate) fn load_keymap(data_dir: &Path) -> KeymapResource {
    load(&keymap_path(data_dir), |bytes| {
        KeymapResource::decode(bytes).map_err(|e| e.to_string())
    })
    .unwrap_or_default()
}

fn apply_to_runtime(settings: &SystemSettingsResource) {
    zexium_media_runtime::runtime::set_worker_threads(settings.worker_threads);
    zexium_media_ffmpeg::set_decode_thread_cap(settings.worker_threads);
    zexium_media_ffmpeg::set_hw_decode_extra_frames(settings.hw_decode_extra_frames);
    zexium_media_ffmpeg::set_hw_device_type_priority(settings.hw_device_type_priority.clone());
}

impl Workspace {
    pub(crate) fn change_settings(&mut self, action: SettingsAction) -> Result<(), String> {
        match action {
            SettingsAction::SetProjectSettings {
                name,
                fps,
                width,
                height,
                audio_sample_rate,
                audio_channels,
            } => self.active_mut().edit(|world| {
                world.set_project_name(name);
                set_scene_format(world, width, height, fps);
                world.set_audio_format(
                    audio_sample_rate.max(1),
                    audio_channels.clamp(1, MAX_AUDIO_CHANNELS),
                );
                Ok(())
            }),
            SettingsAction::SetSceneSettings {
                scene_id,
                name,
                width,
                height,
                fps,
                grid_mode,
                grid_bpm,
                grid_offset,
                grid_interval,
                grid_subdivision,
                enable_snap,
                magnetic_snap_range,
            } => {
                let settings = SceneSettings {
                    name,
                    width: width.max(1),
                    height: height.max(1),
                    fps: fps.max(1),
                    grid_mode,
                    grid_bpm,
                    grid_offset,
                    grid_interval,
                    grid_subdivision,
                    enable_snap,
                    magnetic_snap_range,
                };
                self.active_mut().edit(|world| {
                    if let Some(id) = scene_id {
                        return world
                            .update_scene_settings(id, &settings)
                            .then_some(())
                            .ok_or_else(|| format!("存在しないシーンです: {id}"));
                    }
                    let id = world.add_scene(settings.name.clone());
                    world.update_scene_settings(id, &settings);
                    enter_scene(world, id)
                })
            }
            SettingsAction::SetSystemSetting { key, value } => self.set_system_setting(&key, value),
            SettingsAction::SetKeybinding {
                command,
                scope,
                binding,
            } => {
                if scope == ShortcutScope::Unspecified {
                    return Err("スコープが未指定です".to_owned());
                }
                let mut keymap = without_override(&self.keymap, command);
                keymap.overrides.push(Override {
                    command: command as i32,
                    scope: scope as i32,
                    binding: Some(OwnedBinding {
                        ctrl: binding.ctrl,
                        shift: binding.shift,
                        alt: binding.alt,
                        key: binding.key,
                    }),
                });
                self.replace_keymap(keymap)
            }
            SettingsAction::ResetKeybinding { command } => {
                self.replace_keymap(without_override(&self.keymap, command))
            }
            SettingsAction::ResetAllKeybindings => self.replace_keymap(KeymapResource::default()),
            SettingsAction::SaveEffectPreset { id, index, name } => {
                let stack = self.projects[self.active].world().effect_stack_of(id);
                let effect = stack
                    .get(index)
                    .ok_or_else(|| format!("オブジェクト{id}にエフェクトがありません: {index}"))?;
                let values = effect
                    .params
                    .iter()
                    .map(|(key, param)| (key.clone(), param.static_value.clone()))
                    .collect();
                self.presets.save_effect(&effect.effect_id, &name, values)
            }
            SettingsAction::DeleteEffectPreset { effect_id, name } => {
                self.presets.delete_effect(&effect_id, &name)
            }
            SettingsAction::SaveCurvePreset { name, curve } => {
                self.presets.save_curve(&name, curve)
            }
            SettingsAction::DeleteCurvePreset { name } => self.presets.delete_curve(&name),
            SettingsAction::SaveExportPreset { name, settings } => {
                self.presets.save_export(&name, settings)
            }
            SettingsAction::DeleteExportPreset { name } => self.presets.delete_export(&name),
        }
    }

    fn set_system_setting(&mut self, key: &str, value: SystemSettingValue) -> Result<(), String> {
        let mut settings = self.settings.clone();
        assign(&mut settings, key, value)?;
        store(
            &system_settings_path(&self.data_dir),
            &encode_schema(&settings),
        )?;
        apply_to_runtime(&settings);
        for project in &mut self.projects {
            project.world.set_system_settings(settings.clone());
        }
        self.settings = settings;
        Ok(())
    }

    fn replace_keymap(&mut self, keymap: KeymapResource) -> Result<(), String> {
        store(&keymap_path(&self.data_dir), &keymap.encode_to_vec())?;
        self.keymap = keymap;
        Ok(())
    }
}

fn without_override(keymap: &KeymapResource, command: CommandId) -> KeymapResource {
    KeymapResource {
        overrides: keymap
            .overrides
            .iter()
            .filter(|o| o.command != command as i32)
            .cloned()
            .collect(),
    }
}

fn assign(
    s: &mut SystemSettingsResource,
    key: &str,
    value: SystemSettingValue,
) -> Result<(), String> {
    use SystemSettingValue::{Bool, Int, Text, TextList};
    match (key, value) {
        ("autosave_enabled", Bool(v)) => s.autosave_enabled = v,
        ("autosave_interval_sec", Int(v)) => s.autosave_interval_sec = v,
        ("theme_dark", Bool(v)) => s.theme_dark = v,
        ("theme_id", Text(v)) => s.theme_id = v,
        ("easing_engine_id", Text(v)) => s.easing_engine_id = v,
        ("ui_scale_percent", Int(v)) => s.ui_scale_percent = v,
        ("worker_threads", Int(v)) => s.worker_threads = v,
        ("audio_max_block_size", Int(v)) => s.audio_max_block_size = v,
        ("decode_backend", Int(v)) => s.decode_backend = v,
        ("default_snap", Bool(v)) => s.default_snap = v,
        ("magnetic_snap_range", Int(v)) => s.magnetic_snap_range = v,
        ("check_update_on_startup", Bool(v)) => s.network.check_update_on_startup = v,
        ("crash_reporting_enabled", Bool(v)) => s.network.crash_reporting_enabled = v,
        ("max_group_chain_depth", Int(v)) => s.max_group_chain_depth = v,
        ("hw_decode_extra_frames", Int(v)) => s.hw_decode_extra_frames = v,
        ("hw_device_type_priority", TextList(v)) => s.hw_device_type_priority = v,
        (key, value) => return Err(format!("設定項目または型が不正です: {key} = {value:?}")),
    }
    Ok(())
}
