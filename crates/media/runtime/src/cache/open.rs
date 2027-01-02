//! プラグインでメディアを開く。
//!
//! 動画は復号側（ブランド無し）と転送側（ブランド `'d`）の組で開き、
//! デバイスは要らない。画像はブランド `'d` のデバイスを要るため、
//! メタ取得だけの場合は [`probe_image`] が使い捨てブランドの中で
//! 開き、ブランド無しのメタだけを持ち出す。

use super::super::loader;
use std::collections::HashSet;
use std::path::Path;
use zexium_media_api::{AudioBuffer, Device, ImageSource, Runtime, VideoParts};

fn ext_of(path: &Path) -> Result<String, String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| t!("拡張子なし: %{arg0}", arg0 = format!("{}", path.display())))
}

pub(super) fn open_video_excluding<'d>(
    path: &Path,
    excluded_plugins: &HashSet<String>,
) -> Result<(VideoParts<'d>, String), String> {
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
        ));
    }

    let mut failures: Vec<String> = Vec::new();
    for plugin in candidates {
        if excluded_plugins.contains(&plugin.id) {
            eprintln!(
                "{}",
                t!(
                    "[media-cache] open_video候補除外（過去に連続失敗）: %{arg0} (plugin=%{arg1})",
                    arg0 = format!("{}", path.display()),
                    arg1 = plugin.id.clone()
                )
            );
            continue;
        }
        let Some(open_fn) = plugin.vtable.open_video else {
            continue;
        };
        match open_fn(path, std::marker::PhantomData) {
            Ok(decoder) => {
                eprintln!(
                    "{}",
                    t!(
                        "[media-cache] open_video成功: %{arg0} (plugin=%{arg1})",
                        arg0 = format!("{}", path.display()),
                        arg1 = plugin.id.clone()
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
                        arg1 = plugin.id.clone(),
                        arg2 = err
                    )
                );
                failures.push(format!("{}: {err}", plugin.id));
            }
        }
    }
    Err(t!(
        "全デコーダで開けませんでした: %{arg0} [%{arg1}]",
        arg0 = format!("{}", path.display()),
        arg1 = failures.join(" / ")
    ))
}

pub(super) fn open_video<'d>(path: &Path) -> Result<(VideoParts<'d>, String), String> {
    open_video_excluding(path, &HashSet::new())
}

pub(super) fn open_image<'d>(
    path: &Path,
    device: &Device<'d>,
) -> Result<Box<dyn ImageSource<'d> + 'd>, String> {
    let ext = ext_of(path)?;
    let plugin = loader::find_by_extension(&ext).ok_or_else(|| {
        t!(
            "画像デコーダ未登録: %{arg0}",
            arg0 = format!("{}", path.display())
        )
    })?;
    let open_fn = plugin.vtable.open_image.ok_or_else(|| {
        t!(
            "プラグイン%{arg0}はopen_image未実装",
            arg0 = plugin.id.clone()
        )
    })?;
    open_fn(path, device)
}

/// ブランド無しの動画メタ。共有キャッシュに置ける。
#[derive(Clone, Copy)]
pub(super) struct VideoMeta {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) fps: f64,
    pub(super) total_frames: i64,
}

/// 開いてメタだけを持ち出す。復号側はブランド無しのため、
/// デバイスも使い捨てブランドも要らない。
pub(super) fn probe_video(path: &Path) -> Result<VideoMeta, String> {
    let (parts, _plugin_id): (VideoParts<'static>, String) = open_video(path)?;
    Ok(VideoMeta {
        width: parts.decoder.width(),
        height: parts.decoder.height(),
        fps: parts.decoder.fps(),
        total_frames: parts.decoder.total_frames(),
    })
}

/// 使い捨てブランドの中で開き、寸法だけを持ち出す。
pub(super) fn probe_image(path: &Path, runtime: &Runtime) -> Result<(u32, u32), String> {
    Device::with(runtime.clone(), |device, _queue| {
        open_image(path, &device).map(|decoder| (decoder.width(), decoder.height()))
    })
    .map_err(|error| format!("{error}"))?
}

pub(super) fn decode_audio(path: &Path) -> Result<AudioBuffer, String> {
    let ext = ext_of(path)?;
    let plugin = loader::find_by_extension(&ext).ok_or_else(|| {
        t!(
            "音声デコーダ未登録: %{arg0}",
            arg0 = format!("{}", path.display())
        )
    })?;
    let decode_fn = plugin.vtable.decode_audio.ok_or_else(|| {
        t!(
            "プラグイン%{arg0}はdecode_audio未実装",
            arg0 = plugin.id.clone()
        )
    })?;
    decode_fn(path)
}
