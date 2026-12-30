//! 拡張の呼び出しと、拡張が追加する画面要素。

use std::path::PathBuf;

use contixion::icons::IconName;
use contixion::widgets::view::View;
use zexium_actions::{AnyAction, SessionAction, TimelineAction};
use zexium_infra::localization::tr;
use zexium_sdk::extension::{
    MenuBarSection, MenuLocation, OverlayShape, Pos2, Rect as Bounds, TimelineOverlayContext,
};

use super::{Event, Model, ShellApp};
use crate::command::{Command, Entry, Pick};
use crate::control::Painter;
use crate::style::{Rect, Style};
use crate::timeline::Timeline;

const PANEL_W: f32 = 200.0;
const ROW_H: f32 = 28.0;
/// BPM の格子を使うシーンの `grid_mode`。
const GRID_BPM: i32 = 1;

/// 拡張への要求。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Call {
    Run(String),
    /// ファイルを引き受ける拡張へ渡し、残りはメディアとして `layer` から下へ置く。
    Drop {
        paths: Vec<PathBuf>,
        frame: i32,
        layer: i32,
    },
    TogglePanel(String),
}

impl Model {
    pub(super) fn call(&mut self, call: Call) {
        let workspace = &mut self.workspace;
        let extensions = self.extensions.get_mut();
        match call {
            Call::Run(id) => self.error = extensions.run(workspace, &id).err(),
            Call::Drop {
                paths,
                frame,
                layer,
            } => {
                let mut error = workspace
                    .apply(AnyAction::Session(SessionAction::BeginEditGroup))
                    .err();
                for (layer, path) in (layer..).zip(paths) {
                    if !extensions.drop_file(workspace, &path, layer, frame) {
                        let add = TimelineAction::AddMedia {
                            frame,
                            layer,
                            path: path.to_string_lossy().into_owned(),
                            duration: None,
                        };
                        error = workspace.apply(AnyAction::Timeline(add)).err().or(error);
                    }
                }
                self.error = workspace
                    .apply(AnyAction::Session(SessionAction::EndEditGroup))
                    .err()
                    .or(error);
            }
            Call::TogglePanel(id) => extensions.toggle_panel(&id),
        }
    }
}

fn run(id: &str) -> Command {
    Command::Extension(Call::Run(id.to_owned()))
}

/// `location` に拡張が追加した項目。
pub(crate) fn entries(model: &Model, location: &MenuLocation) -> Vec<Entry> {
    model
        .extensions
        .borrow()
        .menus(location)
        .map(|item| Entry::new(item.label.clone(), run(&item.command_id)))
        .collect()
}

/// メニューバーへ拡張の項目を足す。`menus` は区分と同じ順の既定のメニュー。
pub(crate) fn extend_bar(model: &Model, menus: &mut Vec<(String, Vec<Entry>)>, at: (i32, i32)) {
    let (frame, layer) = at;
    let extensions = model.extensions.borrow();
    let importers: Vec<Entry> = extensions
        .importers()
        .map(|importer| {
            let pick = Pick::Import {
                extensions: importer.file_extensions.clone(),
                frame,
                layer,
            };
            Entry::new(importer.name.clone(), Command::Pick(pick))
        })
        .collect();
    let mut file = Vec::new();
    if !importers.is_empty() {
        file.push(Entry::sub(tr("読み込み"), importers));
    }
    file.extend(entries(model, &MenuLocation::Import));
    file.extend(entries(model, &MenuLocation::Export));
    file.extend(entries(model, &MenuLocation::MenuBar(MenuBarSection::File)));
    let mut plugins: Vec<Entry> = extensions
        .panel_toggles()
        .map(|(id, title, open)| {
            let toggle = Command::Extension(Call::TogglePanel(id.to_owned()));
            Entry::new(title, toggle).checked(open)
        })
        .collect();
    plugins.extend(entries(
        model,
        &MenuLocation::MenuBar(MenuBarSection::Plugins),
    ));

    let mut append = |index: usize, added: Vec<Entry>| {
        if let Some((_, list)) = menus.get_mut(index)
            && !added.is_empty()
        {
            list.push(Entry::Line);
            list.extend(added);
        }
    };
    append(0, file);
    append(
        1,
        entries(model, &MenuLocation::MenuBar(MenuBarSection::Edit)),
    );
    append(
        3,
        entries(model, &MenuLocation::MenuBar(MenuBarSection::View)),
    );
    let mut extra = vec![
        (
            tr("ツール"),
            entries(model, &MenuLocation::MenuBar(MenuBarSection::Tools)),
        ),
        (tr("プラグイン"), plugins),
    ];
    extra.extend(extensions.custom_menus().into_iter().map(|name| {
        let section = MenuBarSection::Custom(name.to_owned());
        (
            name.to_owned(),
            entries(model, &MenuLocation::MenuBar(section)),
        )
    }));
    let help = menus.len().saturating_sub(1);
    menus.splice(
        help..help,
        extra.into_iter().filter(|(_, list)| !list.is_empty()),
    );
}

/// プレビューの画像への重ね描き。
pub(super) fn preview_overlay(style: Style, model: &Model, area: Rect) -> View {
    let shapes = model
        .extensions
        .borrow_mut()
        .preview_shapes(&model.workspace, bounds(area));
    overlay(style, &shapes, area)
}

/// タイムラインの目盛の領域への重ね描き。
pub(super) fn timeline_overlay(style: Style, model: &Model, timeline: &Timeline) -> View {
    let project = model.workspace.active();
    let world = project.world();
    let scale = world.zoom();
    let area @ [x, _, w, _] = timeline.grid();
    let selection = project.selection();
    let frame_to_x = |frame| timeline.x_of(scale, frame);
    let layer_to_y = |layer| timeline.y_of(layer);
    let scene = world.get_scene(world.active_scene()).unwrap_or_default();
    let mut context = TimelineOverlayContext {
        timeline_rect: bounds(area),
        visible_frame_range: (timeline.frame_at(scale, x), timeline.frame_at(scale, x + w)),
        current_frame: world.current_frame(),
        fps: scene.fps,
        bpm: (scene.grid_mode == GRID_BPM).then_some(scene.grid_bpm),
        selected_object_ids: &selection,
        frame_to_x: &frame_to_x,
        layer_to_y: &layer_to_y,
        shapes: Vec::new(),
    };
    model.extensions.borrow_mut().draw_timeline(&mut context);
    overlay(style, &context.shapes, area)
}

fn rgba(color: [u8; 4]) -> [f32; 4] {
    color.map(|c| f32::from(c) / 255.0)
}

fn bounds([x, y, w, h]: Rect) -> Bounds {
    Bounds {
        min: Pos2 { x, y },
        max: Pos2 { x: x + w, y: y + h },
    }
}

/// `area` に切り取った重ね描き。図形の座標は画面座標。
fn overlay(style: Style, shapes: &[OverlayShape], [x, y, w, h]: Rect) -> View {
    let local = |p: Pos2| [p.x - x, p.y - y];
    let views = shapes.iter().map(|shape| match shape {
        OverlayShape::Line { from, to, color } => {
            View::line(local(*from), local(*to), 1.5, rgba(*color))
        }
        OverlayShape::Rect {
            rect,
            color,
            filled,
        } => {
            let [left, top] = local(rect.min);
            let view = View::boxed()
                .size(rect.width(), rect.height())
                .at(left, top);
            if *filled {
                view.fill(rgba(*color))
            } else {
                view.border(1.0, rgba(*color))
            }
        }
        OverlayShape::Text { pos, text, color } => {
            let [left, top] = local(*pos);
            style.label(text.clone(), 12.0, rgba(*color)).at(left, top)
        }
    });
    View::clip().size(w, h).with_all(views).at(x, y)
}

impl ShellApp {
    /// 表示中の拡張パネル。
    pub(super) fn panels(painter: &mut Painter, model: &Model) -> View {
        let style = painter.style;
        let extensions = model.extensions.borrow();
        let panels = extensions.open_panels().into_iter().map(|panel| {
            let close = Command::Extension(Call::TogglePanel(panel.id.to_owned()));
            let header = View::row()
                .width(PANEL_W)
                .align_center()
                .gap(4.0)
                .with(
                    style
                        .label(panel.title, 12.0, style.sub())
                        .width(PANEL_W - ROW_H - 4.0),
                )
                .with(painter.icon(IconName::Close, close, [ROW_H, ROW_H], false));
            let buttons: Vec<View> = panel
                .buttons
                .iter()
                .map(|(id, name)| painter.button(*name, run(id), [PANEL_W, ROW_H], false))
                .collect();
            View::column()
                .fill(style.raised())
                .radius(6.0)
                .pad_all(8.0)
                .gap(6.0)
                .with(header)
                .with_all(buttons)
        });
        let panels: Vec<View> = panels.collect();
        View::column().gap(8.0).with_all(panels)
    }

    pub(super) fn extension_entries(&self, location: &MenuLocation) -> Vec<Entry> {
        entries(self.store.state(), location)
    }

    pub(super) fn drop_files(&mut self, paths: &[PathBuf], frame: i32, layer: i32) {
        self.send(Event::Extension(Call::Drop {
            paths: paths.to_vec(),
            frame,
            layer,
        }));
    }
}
