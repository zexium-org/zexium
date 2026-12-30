//! プラグインでメディアを開く。

use super::super::loader;
use std::collections::HashSet;
use std::path::Path;
use zexium_media_api::{AudioBuffer, ImageSource, VideoSource};

fn ext_of(path: &Path) -> Result<String, String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| t!("拡張子なし: %{arg0}", arg0 = format!("{}", path.display())).to_string())
}

pub(super) fn open_video_excluding(
    path: &Path,
    excluded_plugins: &HashSet<String>,
) -> Result<(Box<dyn VideoSource>, String), String> {
    eprintln!(
        "{}",
        t!(
            "[media-cache] open_video開始: %{arg0}",
            arg0 = format!("{}", path.display())
        )
    );
    let ext = ext_of(path)?;
    let candidates = loader::find_all_by_extension(&ext);
    if candidates.is_empty() {
        return Err(t!(
            "動画デコーダ未登録: %{arg0}",
            arg0 = format!("{}", path.display())
        )
        .to_string());
    }

    let mut failures: Vec<String> = Vec::new();
    for plugin in candidates {
        if excluded_plugins.contains(&plugin.id) {
            eprintln!(
                "{}",
                t!(
                    "[media-cache] open_video候補除外（過去に連続失敗）: %{arg0} (plugin=%{arg1})",
                    arg0 = format!("{}", path.display()),
                    arg1 = plugin.id.to_string()
                )
            );
            continue;
        }
        let Some(open_fn) = plugin.vtable.open_video else {
            continue;
        };
        match open_fn(path) {
            Ok(decoder) => {
                eprintln!(
                    "{}",
                    t!(
                        "[media-cache] open_video成功: %{arg0} (plugin=%{arg1})",
                        arg0 = format!("{}", path.display()),
                        arg1 = plugin.id.to_string()
                    )
                );
                return Ok((decoder, plugin.id.clone()));
            }
            Err(err) => {
                eprintln!(
                    "{}",
                    t!(
                        "[media-cache] open_videoフォールバック: %{arg0} (plugin=%{arg1}) 理由=%{arg2}",
                        arg0 = format!("{}", path.display()),
                        arg1 = plugin.id.to_string(),
                        arg2 = err.to_string()
                    )
                );
                failures.push(format!("{}: {err}", plugin.id));
            }
        }
    }
    Err(t!(
        "全デコーダで開けませんでした: %{arg0} [%{arg1}]",
        arg0 = format!("{}", path.display()),
        arg1 = failures.join(" / ").to_string()
    )
    .to_string())
}

pub(super) fn open_video(path: &Path) -> Result<(Box<dyn VideoSource>, String), String> {
    open_video_excluding(path, &HashSet::new())
}

pub(super) fn open_image(path: &Path) -> Result<Box<dyn ImageSource>, String> {
    let ext = ext_of(path)?;
    let plugin = loader::find_by_extension(&ext).ok_or_else(|| {
        t!(
            "画像デコーダ未登録: %{arg0}",
            arg0 = format!("{}", path.display())
        )
        .to_string()
    })?;
    let open_fn = plugin.vtable.open_image.ok_or_else(|| {
        t!(
            "プラグイン%{arg0}はopen_image未実装",
            arg0 = plugin.id.to_string()
        )
        .to_string()
    })?;
    open_fn(path)
}

pub(super) fn decode_audio(path: &Path) -> Result<AudioBuffer, String> {
    let ext = ext_of(path)?;
    let plugin = loader::find_by_extension(&ext).ok_or_else(|| {
        t!(
            "音声デコーダ未登録: %{arg0}",
            arg0 = format!("{}", path.display())
        )
        .to_string()
    })?;
    let decode_fn = plugin.vtable.decode_audio.ok_or_else(|| {
        t!(
            "プラグイン%{arg0}はdecode_audio未実装",
            arg0 = plugin.id.to_string()
        )
        .to_string()
    })?;
    decode_fn(path)
}
