//! Zexium の画面。
//!
//! 状態は `zexium_session::Workspace` だけが持ち、編集は全て `AnyAction` で行う。
//! 部品と入力の処理は contixion が持ち、この crate は画面の構成と、入力から操作への変換を持つ。

mod app;
mod color;
mod command;
mod control;
mod curve;
mod dialog;
mod dock;
mod export;
#[cfg(test)]
mod fixture;
mod logo;
mod menus;
mod preview;
mod properties;
mod shortcuts;
mod style;
mod surface;
mod timeline;
mod tracking;
mod widgets;

use contixion::platform::WindowConfig;
use contixion::shell::run;
use contixion::text::FontSystem;
use zexium_extensions::Extensions;
use zexium_session::Workspace;

/// 画面を開き、終了まで実行する。
///
/// # Errors
/// フォント初期化またはウィンドウ実行に失敗した場合。
pub fn run_shell() -> Result<(), Box<dyn std::error::Error>> {
    let fonts = FontSystem::system()?;
    let workspace = Workspace::beside_executable();
    let layout = app::load_layout(workspace.data_dir());
    let main = layout.shell(0).map(|shell| (shell.size, shell.position));
    let (size, position) = main.unwrap_or(([1440, 900], None));
    run(
        WindowConfig {
            title: "Zexium".to_owned(),
            size,
            position,
        },
        move |_gpu, launch| {
            launch.run(move |waker| {
                let extensions = Extensions::load(&plugins_dir());
                app::ShellApp::new(fonts, workspace, layout, extensions, waker)
            })
        },
    )?;
    Ok(())
}

/// 実行ファイルと同じ場所の拡張フォルダ。
fn plugins_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("plugins")))
        .unwrap_or_else(|| "plugins".into())
}
