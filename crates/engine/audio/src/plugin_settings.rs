use std::path::PathBuf;
use zexium_ecs::resources::AudioPluginSettingsResource;

fn settings_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| {
            p.parent()
                .map(|d| d.join("settings").join("audio-plugin-settings.npb"))
        })
        .unwrap_or_else(|| PathBuf::from("settings/audio-plugin-settings.npb"))
}

/// # Errors
///
/// 設定ファイルを書き込めない場合。
pub fn save_to_disk(s: &AudioPluginSettingsResource) -> std::io::Result<()> {
    let path = settings_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let encoded = zexium_foundation::schema::encode_schema(s);
    std::fs::write(path, encoded)
}

#[must_use]
pub fn load_from_disk() -> Option<AudioPluginSettingsResource> {
    let bytes = std::fs::read(settings_path()).ok()?;
    zexium_foundation::schema::decode_schema::<AudioPluginSettingsResource>(&bytes).ok()
}
