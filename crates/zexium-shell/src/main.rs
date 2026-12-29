//! Zexium エントリポイント（段4: egui剥離後）。
//! 初期化（プラグイン・デコーダ・拡張のロード）は従来通り、
//! 表示は contixion 最小シェル（`zexium_shell::run_shell`）。

#[cfg(not(feature = "runtime-init"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    zexium_shell::run_shell()
}

#[cfg(feature = "runtime-init")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 合成ルート配線: infra/rendererがeffects/objects/extensionsを直接参照しないよう
    // 基盤モジュールのレジストリへ登録する。
    zexium_foundation::accelerator::register_broadcast(zexium_effects::broadcast_setup_accelerator);
    zexium_foundation::accelerator::register_broadcast(zexium_objects::broadcast_setup_accelerator);
    zexium_foundation::script_bridge::register_script_bridge(std::sync::Arc::new(
        |name: &str, args| {
            zexium_extensions::global_extension_manager()
                .lock()
                .unwrap()
                .call_script_function(name, args)
        },
    ));
    zexium_infra::localization::initialize();
    let _sentry_guard = zexium_infra::crash_report::init(false);
    let _ = zexium_project::begin_runtime_session();
    let (init_done_tx, init_done_rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("zexium-init".into())
        .spawn(move || {
            zexium_objects::load_all(&zexium_objects::default_objects_dir());
            zexium_effects::load_all(
                &zexium_effects::default_effects_dir(),
                &zexium_effects::default_effects_lua_dir(),
            );
            zexium_media_runtime::loader::load_all(
                &zexium_media_runtime::loader::default_decoders_dir(),
            );
            zexium_easings::loader::load_all(&zexium_easings::loader::default_easings_dir());
            zexium_extensions::global_extension_manager()
                .lock()
                .unwrap()
                .load_dir(&zexium_extensions::default_extensions_dir());
            match zexium_audio::plugin_settings::load_from_disk() {
                Some(saved) => {
                    zexium_audio::plugin_registry::init_from_cache(
                        saved.cached_catalog,
                        &saved.disabled_plugin_ids,
                    );
                }
                None => {
                    let default_dir = zexium_audio::plugin_registry::default_plugins_dir();
                    let paths = vec![default_dir];
                    let entries = zexium_audio::plugin_registry::rescan(&paths, true);
                    let saved = zexium_ecs::resources::AudioPluginSettingsResource {
                        scan_paths: paths
                            .iter()
                            .map(|p| p.to_string_lossy().to_string())
                            .collect(),
                        disabled_plugin_ids: Vec::new(),
                        cached_catalog: entries,
                        auto_detect_system: true,
                    };
                    let _ = zexium_audio::plugin_settings::save_to_disk(&saved);
                }
            }
            let _ = init_done_tx.send(());
        })
        .expect("初期化スレッド起動失敗");
    // 初期化完了を待ってからシェルを開く（段7でスプラッシュ等へ置換）。
    let _ = init_done_rx.recv();
    zexium_shell::run_shell()?;
    zexium_project::finish_runtime_session();
    Ok(())
}
