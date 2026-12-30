//! キー操作とコマンドの対応。既定の割当と、利用者の上書き。

use contixion::input::{Input, Key, Modifiers};
use zexium_actions::{CommandId, KeyBinding, ShortcutScope};
use zexium_session::Workspace;

#[derive(Clone, Copy)]
struct Binding {
    ctrl: bool,
    shift: bool,
    alt: bool,
    key: &'static str,
}

const fn bind(ctrl: bool, shift: bool, alt: bool, key: &'static str) -> Binding {
    Binding {
        ctrl,
        shift,
        alt,
        key,
    }
}

const DEFAULTS: &[(CommandId, ShortcutScope, Binding)] = &[
    (
        CommandId::NewProject,
        ShortcutScope::Global,
        bind(true, false, false, "n"),
    ),
    (
        CommandId::OpenProject,
        ShortcutScope::Global,
        bind(true, false, false, "o"),
    ),
    (
        CommandId::SaveProject,
        ShortcutScope::Global,
        bind(true, false, false, "s"),
    ),
    (
        CommandId::SaveProjectAs,
        ShortcutScope::Global,
        bind(true, true, false, "s"),
    ),
    (
        CommandId::ExportMedia,
        ShortcutScope::Global,
        bind(true, false, false, "e"),
    ),
    (
        CommandId::Quit,
        ShortcutScope::Global,
        bind(true, false, false, "q"),
    ),
    (
        CommandId::Undo,
        ShortcutScope::Global,
        bind(true, false, false, "z"),
    ),
    (
        CommandId::Redo,
        ShortcutScope::Global,
        bind(true, false, false, "y"),
    ),
    (
        CommandId::Redo,
        ShortcutScope::Global,
        bind(true, true, false, "z"),
    ),
    (
        CommandId::TogglePlay,
        ShortcutScope::Global,
        bind(false, false, false, "Space"),
    ),
    (
        CommandId::StepFrameFwd,
        ShortcutScope::Global,
        bind(false, false, false, "Right"),
    ),
    (
        CommandId::StepFrameBack,
        ShortcutScope::Global,
        bind(false, false, false, "Left"),
    ),
    (
        CommandId::SeekHome,
        ShortcutScope::Timeline,
        bind(false, false, false, "Home"),
    ),
    (
        CommandId::SeekEnd,
        ShortcutScope::Timeline,
        bind(false, false, false, "End"),
    ),
    (
        CommandId::CutRangeAndPack,
        ShortcutScope::Timeline,
        bind(false, true, false, "Delete"),
    ),
    (
        CommandId::ShowTimeline,
        ShortcutScope::Global,
        bind(false, false, false, "F2"),
    ),
    (
        CommandId::ShowProperties,
        ShortcutScope::Global,
        bind(false, false, false, "F3"),
    ),
    (
        CommandId::ShowPreview,
        ShortcutScope::Global,
        bind(false, false, false, "F4"),
    ),
    (
        CommandId::ShowSystemSettings,
        ShortcutScope::Global,
        bind(false, false, false, "F9"),
    ),
    (
        CommandId::ShowProjectSettings,
        ShortcutScope::Global,
        bind(false, false, false, "F10"),
    ),
    (
        CommandId::ShowSceneSettings,
        ShortcutScope::Global,
        bind(false, false, false, "F11"),
    ),
    (
        CommandId::ShowKeybindings,
        ShortcutScope::Global,
        bind(false, false, false, "F12"),
    ),
    (
        CommandId::NextProjectTab,
        ShortcutScope::Global,
        bind(true, false, false, "Tab"),
    ),
    (
        CommandId::PrevProjectTab,
        ShortcutScope::Global,
        bind(true, true, false, "Tab"),
    ),
    (
        CommandId::CloseProjectTab,
        ShortcutScope::Global,
        bind(true, false, false, "w"),
    ),
    (
        CommandId::NewScene,
        ShortcutScope::Global,
        bind(true, true, false, "n"),
    ),
    (
        CommandId::CloseScene,
        ShortcutScope::Global,
        bind(true, true, false, "w"),
    ),
    (
        CommandId::NextScene,
        ShortcutScope::Global,
        bind(true, false, false, "PageDown"),
    ),
    (
        CommandId::PrevScene,
        ShortcutScope::Global,
        bind(true, false, false, "PageUp"),
    ),
    (
        CommandId::DeleteSelected,
        ShortcutScope::Timeline,
        bind(false, false, false, "Delete"),
    ),
    (
        CommandId::SplitAtPlayhead,
        ShortcutScope::Timeline,
        bind(false, false, false, "s"),
    ),
    (
        CommandId::Duplicate,
        ShortcutScope::Timeline,
        bind(true, false, false, "d"),
    ),
    (
        CommandId::Cut,
        ShortcutScope::Timeline,
        bind(true, false, false, "x"),
    ),
    (
        CommandId::Copy,
        ShortcutScope::Timeline,
        bind(true, false, false, "c"),
    ),
    (
        CommandId::Paste,
        ShortcutScope::Timeline,
        bind(true, false, false, "v"),
    ),
    (
        CommandId::ToggleRipple,
        ShortcutScope::Timeline,
        bind(false, false, false, "r"),
    ),
    (
        CommandId::ZoomIn,
        ShortcutScope::Timeline,
        bind(true, false, false, "="),
    ),
    (
        CommandId::ZoomOut,
        ShortcutScope::Timeline,
        bind(true, false, false, "-"),
    ),
];

pub(crate) const fn label(id: CommandId) -> &'static str {
    match id {
        CommandId::Unspecified => "未定義",
        CommandId::NewProject => "新規プロジェクト",
        CommandId::OpenProject => "プロジェクトを開く",
        CommandId::SaveProject => "プロジェクトを保存",
        CommandId::SaveProjectAs => "名前を付けて保存",
        CommandId::ExportMedia => "書き出し",
        CommandId::Quit => "終了",
        CommandId::Undo => "元に戻す",
        CommandId::Redo => "やり直し",
        CommandId::TogglePlay => "再生/停止",
        CommandId::StepFrameFwd => "1フレーム進む",
        CommandId::StepFrameBack => "1フレーム戻る",
        CommandId::SeekHome => "先頭へ",
        CommandId::SeekEnd => "末尾へ",
        CommandId::ShowTimeline => "タイムライン表示",
        CommandId::ShowProperties => "設定ダイアログ表示",
        CommandId::ShowPreview => "プレビュー表示",
        CommandId::ShowSystemSettings => "システム設定表示",
        CommandId::ShowProjectSettings => "プロジェクト設定表示",
        CommandId::ShowSceneSettings => "シーン設定表示",
        CommandId::ShowKeybindings => "ショートカット設定表示",
        CommandId::NextProjectTab => "次のプロジェクトタブ",
        CommandId::PrevProjectTab => "前のプロジェクトタブ",
        CommandId::CloseProjectTab => "プロジェクトタブを閉じる",
        CommandId::NewScene => "新規シーン",
        CommandId::CloseScene => "シーンを閉じる",
        CommandId::NextScene => "次のシーンタブ",
        CommandId::PrevScene => "前のシーンタブ",
        CommandId::DeleteSelected => "選択オブジェクト削除",
        CommandId::SplitAtPlayhead => "再生位置で分割",
        CommandId::Duplicate => "複製",
        CommandId::Cut => "切り取り",
        CommandId::Copy => "コピー",
        CommandId::Paste => "貼り付け",
        CommandId::ToggleRipple => "リップル編集切替",
        CommandId::ZoomIn => "拡大",
        CommandId::ZoomOut => "縮小",
        CommandId::CutRange => "選択範囲を切り取り",
        CommandId::CutRangeAndPack => "選択範囲を切り取りして詰める",
    }
}

/// 入力が表すキー。文字入力は修飾なしの 1 文字だけを受ける。
pub(crate) fn pressed(input: &Input) -> Option<KeyBinding> {
    let (key, modifiers) = match input {
        Input::Key { key, modifiers } => (key_name(*key), *modifiers),
        Input::Text(text) if text == " " => ("Space".to_owned(), Modifiers::default()),
        Input::Text(text) => {
            let mut chars = text.chars();
            let first = chars.next().filter(|_| chars.next().is_none())?;
            (first.to_lowercase().to_string(), Modifiers::default())
        }
        _ => return None,
    };
    Some(KeyBinding {
        ctrl: modifiers.command(),
        shift: modifiers.shift,
        alt: modifiers.alt,
        key,
    })
}

fn key_name(key: Key) -> String {
    match key {
        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        Key::ArrowUp => "Up",
        Key::ArrowDown => "Down",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
        Key::Home => "Home",
        Key::End => "End",
        Key::Backspace => "Backspace",
        Key::Delete => "Delete",
        Key::Enter => "Enter",
        Key::Escape => "Escape",
        Key::Tab => "Tab",
        Key::F(n) => return format!("F{n}"),
        // `+` は Shift を伴う `=` と同じキー。
        Key::Character('+') => "=",
        Key::Character(c) => return c.to_string(),
    }
    .to_owned()
}

fn same(a: &KeyBinding, b: &KeyBinding) -> bool {
    a.ctrl == b.ctrl && a.shift == b.shift && a.alt == b.alt && a.key.eq_ignore_ascii_case(&b.key)
}

/// `command` の現在の割当。利用者の上書きがあればそれだけを使う。
pub(crate) fn bindings(workspace: &Workspace, command: CommandId) -> Vec<KeyBinding> {
    let custom = workspace
        .keymap()
        .overrides
        .iter()
        .find(|entry| entry.command == command as i32)
        .and_then(|entry| entry.binding.as_ref());
    if let Some(custom) = custom {
        return vec![KeyBinding {
            ctrl: custom.ctrl,
            shift: custom.shift,
            alt: custom.alt,
            key: custom.key.clone(),
        }];
    }
    DEFAULTS
        .iter()
        .filter(|(id, ..)| *id == command)
        .map(|(_, _, binding)| KeyBinding {
            ctrl: binding.ctrl,
            shift: binding.shift,
            alt: binding.alt,
            key: binding.key.to_owned(),
        })
        .collect()
}

pub(crate) fn scope(command: CommandId) -> ShortcutScope {
    DEFAULTS
        .iter()
        .find(|(id, ..)| *id == command)
        .map_or(ShortcutScope::Global, |(_, scope, _)| *scope)
}

/// `key` に割り当てたコマンド。
pub(crate) fn find(workspace: &Workspace, key: &KeyBinding) -> Option<CommandId> {
    zexium_actions::ALL_COMMANDS
        .iter()
        .copied()
        .find(|&id| bindings(workspace, id).iter().any(|bound| same(bound, key)))
}

pub(crate) fn describe(binding: &KeyBinding) -> String {
    let key = match binding.key.as_str() {
        key if key.chars().count() == 1 => key.to_uppercase(),
        key => key.to_owned(),
    };
    [
        (binding.ctrl, "Ctrl+"),
        (binding.alt, "Alt+"),
        (binding.shift, "Shift+"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, name)| name)
    .chain([key.as_str()])
    .collect()
}

/// メニューに表示する `command` の割当。
pub(crate) fn hint(workspace: &Workspace, command: CommandId) -> Option<String> {
    bindings(workspace, command).first().map(describe)
}

#[cfg(test)]
mod tests {
    use super::{find, pressed};
    use contixion::input::{Input, Key, Modifiers};
    use zexium_actions::{AnyAction, CommandId, KeyBinding, SettingsAction, ShortcutScope};
    use zexium_session::Workspace;

    fn key(ctrl: bool, shift: bool, key: &str) -> KeyBinding {
        KeyBinding {
            ctrl,
            shift,
            alt: false,
            key: key.to_owned(),
        }
    }

    #[test]
    fn inputs_map_to_default_commands() {
        let dir = tempfile::tempdir().unwrap();
        let workspace = Workspace::new(dir.path().to_path_buf());
        let resolve = |input| find(&workspace, &pressed(&input).unwrap());
        assert_eq!(
            resolve(Input::Text(" ".into())),
            Some(CommandId::TogglePlay)
        );
        assert_eq!(
            resolve(Input::Text("s".into())),
            Some(CommandId::SplitAtPlayhead)
        );
        let modifiers = Modifiers {
            ctrl: !cfg!(target_os = "macos"),
            logo: cfg!(target_os = "macos"),
            shift: true,
            ..Modifiers::default()
        };
        assert_eq!(
            resolve(Input::Key {
                key: Key::Character('z'),
                modifiers
            }),
            Some(CommandId::Redo)
        );
        assert_eq!(pressed(&Input::Text("ab".into())), None);
    }

    #[test]
    fn override_replaces_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::new(dir.path().to_path_buf());
        workspace
            .apply(AnyAction::Settings(SettingsAction::SetKeybinding {
                command: CommandId::Undo,
                scope: ShortcutScope::Global,
                binding: key(true, false, "u"),
            }))
            .unwrap();
        assert_eq!(
            find(&workspace, &key(true, false, "U")),
            Some(CommandId::Undo)
        );
        assert_eq!(find(&workspace, &key(true, false, "z")), None);
    }
}
