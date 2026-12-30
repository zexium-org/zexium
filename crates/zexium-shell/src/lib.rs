//! Zexium の画面。
//!
//! 状態は `zexium_session::Workspace` だけが持ち、編集は全て `AnyAction` で行う。
//! 部品と入力の処理は contixion が持ち、この crate は画面の構成と、入力から操作への変換を持つ。

mod app;
mod color;
mod command;
mod control;
mod dialog;
mod export;
#[cfg(test)]
mod fixture;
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
use zexium_session::Workspace;

/// 画面を開き、終了まで実行する。
///
/// # Errors
/// フォント初期化またはウィンドウ実行に失敗した場合。
pub fn run_shell() -> Result<(), Box<dyn std::error::Error>> {
    let fonts = FontSystem::system()?;
    run(
        WindowConfig {
            title: "Zexium".to_owned(),
            size: [1440, 900],
        },
        move |waker| app::ShellApp::new(fonts, Workspace::beside_executable(), waker),
    )?;
    Ok(())
}
