//! Zexium 最小シェル（段4: egui剥離後）。
//!
//! contixion TCAホスト上の最小構成。プレビュー面（状態要約の表示）と
//! 操作ボタンだけを持ち、全操作は `zexium_actions::AnyAction` を
//! contixion `Store` へ送る形に統一する。GUIの作り込みは段7。

use std::sync::Arc;

use contixion::core::{Effect, EffectRunner, Reducer, Store};
use contixion::editing::Editing;
use contixion::host::{MenuLayers, Ui};
use contixion::platform::WindowConfig;
use contixion::shell::{Chrome, Parts, Shell, run};
use contixion::text::FontSystem;
use contixion::tokens::{Scale, Theme};
use contixion::widget::{PointerEvent, ScrollHost, Widgets};
use contixion::widgets::view::{self, View};
use contixion::widgets::{ButtonState, Palette, ScrollAxes, ScrollViewState};
use zexium_actions::{Action, AnyAction, TimelineAction};
use zexium_mcp::HeadlessState;

/// Effectは使わない最小Runner。
struct Discard;

impl EffectRunner<AnyAction> for Discard {
    fn run(&self, _effect: Effect<AnyAction>, _send: Arc<dyn Fn(AnyAction) + Send + Sync>) {}
}

/// AnyActionをHeadlessStateへ適用するReducer。
/// 実ECS/描画への接続は段5以降でこの内側を差し替える。
struct ShellReducer;

impl Reducer for ShellReducer {
    type State = HeadlessState;
    type Action = AnyAction;

    fn reduce(&mut self, state: &mut Self::State, action: Self::Action) -> Effect<Self::Action> {
        state.apply(action);
        Effect::none()
    }
}

pub struct ShellApp {
    theme: Theme,
    scale: Scale,
    chrome: Chrome,
    ui: Ui<Slot>,
    editing: Editing,
    scroll: ScrollViewState,
    store: Store<ShellReducer>,
    play: ButtonState,
    step_back: ButtonState,
    step_fwd: ButtonState,
    add_object: ButtonState,
    undo: ButtonState,
    redo: ButtonState,
}

contixion::editor_fields!(ShellApp, editing, chrome, scale);

contixion::widget_slots!(ShellApp, ui, pub enum Slot {
    Play => play,
    StepBack => step_back,
    StepFwd => step_fwd,
    AddObject => add_object,
    Undo => undo,
    Redo => redo,
    Scroll => scroll,
}
scrolls [
    ScrollHost::page(Slot::Scroll),
]);

impl ShellApp {
    #[must_use]
    pub fn new(fonts: FontSystem) -> Self {
        Self {
            theme: Theme::Dark,
            scale: Scale::Desktop,
            chrome: Chrome::new(fonts),
            ui: Ui::new(MenuLayers::declared()),
            editing: Editing::new(),
            scroll: ScrollViewState::new(ScrollAxes::Vertical),
            store: Store::new(ShellReducer, HeadlessState::default(), Arc::new(Discard)),
            play: ButtonState::new("再生/停止"),
            step_back: ButtonState::new("◀ 1f"),
            step_fwd: ButtonState::new("1f ▶"),
            add_object: ButtonState::new("オブジェクト追加"),
            undo: ButtonState::new("Undo"),
            redo: ButtonState::new("Redo"),
        }
    }

    fn dispatch(&mut self, action: AnyAction) {
        self.store.send(action);
        self.store.drain();
    }

    fn text(&self, text: impl Into<String>, size: f32) -> View {
        View::text(
            text,
            size,
            400.0,
            view::content_color(self.theme, self.scale, false),
        )
    }

    /// プレビュー面。実フレーム描画は段5（ephekta接続）で差し替える。
    fn preview(&self, width: f32) -> View {
        let state = self.store.state();
        let project = state.projects.get(state.active_project);
        let scene = project.and_then(|p| p.scenes.iter().find(|s| s.id == p.active_scene));
        let (name, scene_name, objects, resolution) = match (project, scene) {
            (Some(p), Some(s)) => (
                p.name.clone(),
                s.name.clone(),
                s.objects.len(),
                format!("{}x{} / {}fps", s.width, s.height, s.fps),
            ),
            _ => ("-".to_owned(), "-".to_owned(), 0, "-".to_owned()),
        };
        let height = (width * 9.0 / 16.0).clamp(180.0, 540.0);
        View::column()
            .size(width, height)
            .fill([0.05, 0.05, 0.07, 1.0])
            .radius(8.0)
            .align_center()
            .justify_center()
            .gap(8.0)
            .with(self.text(format!("{name} / {scene_name}"), 20.0))
            .with(self.text(resolution, 14.0))
            .with(self.text(
                format!(
                    "frame {} {} / objects {} / selected {}",
                    state.playhead,
                    if state.playing { "▶" } else { "⏸" },
                    objects,
                    state.selection.len()
                ),
                14.0,
            ))
    }
}

impl Shell for ShellApp {
    const LABEL: &'static str = "Zexium";

    fn parts(&mut self, [lw, _lh]: [f32; 2]) -> Parts {
        let Palette { bg, bar_bg, .. } = self.theme.palette(self.scale);
        let width = (lw - 48.0).max(320.0);
        let header = View::row()
            .size(lw, 48.0)
            .fill(bar_bg)
            .align_center()
            .pad_x(16.0)
            .gap(12.0)
            .with(self.text("Zexium", 18.0))
            .with(self.play.view(self.theme, self.scale))
            .with(self.step_back.view(self.theme, self.scale))
            .with(self.step_fwd.view(self.theme, self.scale))
            .with(self.add_object.view(self.theme, self.scale))
            .with(self.undo.view(self.theme, self.scale))
            .with(self.redo.view(self.theme, self.scale));
        let content = View::column()
            .pad_all(24.0)
            .gap(16.0)
            .with(self.preview(width))
            .with(self.text(
                "最小シェル（段4）。操作は全てAction経由、GUI作り込みは段7。",
                13.0,
            ));
        Parts {
            theme: self.theme,
            bg,
            header,
            header_h: 48.0,
            content,
            footer: View::empty(),
            footer_h: 0.0,
            drag_label: None,
        }
    }

    fn animating(&self) -> bool {
        self.store.state().playing
    }

    fn apply(&mut self, event: PointerEvent<Slot>) {
        let action = match event {
            PointerEvent::Clicked(Slot::Play) => AnyAction::Command(Action::TogglePlay),
            PointerEvent::Clicked(Slot::StepBack) => AnyAction::Command(Action::StepFrameBack),
            PointerEvent::Clicked(Slot::StepFwd) => AnyAction::Command(Action::StepFrameFwd),
            PointerEvent::Clicked(Slot::AddObject) => {
                let state = self.store.state();
                AnyAction::Timeline(TimelineAction::AddObject {
                    frame: state.playhead,
                    layer: state.selected_layer,
                    kind: 0,
                })
            }
            PointerEvent::Clicked(Slot::Undo) => AnyAction::Command(Action::Undo),
            PointerEvent::Clicked(Slot::Redo) => AnyAction::Command(Action::Redo),
            _ => return,
        };
        self.dispatch(action);
    }
}

/// 最小シェルを起動する。
///
/// # Errors
/// フォント初期化またはウィンドウ実行に失敗した場合。
pub fn run_shell() -> Result<(), Box<dyn std::error::Error>> {
    let fonts = FontSystem::system()?;
    run(
        WindowConfig {
            title: "Zexium".to_owned(),
            size: [1280, 800],
        },
        move |_| ShellApp::new(fonts),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reducer_applies_actions_without_gui() {
        let mut state = HeadlessState::default();
        let mut reducer = ShellReducer;
        reducer.reduce(
            &mut state,
            AnyAction::Timeline(TimelineAction::AddObject {
                frame: 0,
                layer: 0,
                kind: 0,
            }),
        );
        reducer.reduce(&mut state, AnyAction::Command(Action::TogglePlay));
        assert!(state.playing);
        assert_eq!(state.summary()["objects"], 1);
    }
}
