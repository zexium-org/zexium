mod dispatch;
pub mod easing_editor;
mod effect_list;
mod row;
mod sections;
mod segment;
mod track;

use crate::app::state::{self as app_state, SharedAppState};
use crate::ui::effect_add_dialog::EffectAddDialog;
use crate::ui::effect_catalog::EffectCatalogState;
use crate::ui::preview::PreviewPanel;
use std::cell::RefCell;
use std::rc::Rc;

pub struct PropertiesPanel {
    pub open: bool,
    pub effect_add: EffectAddDialog,
    selected: Option<usize>,
}

impl PropertiesPanel {
    pub fn new() -> Self {
        Self {
            open: true,
            effect_add: EffectAddDialog::new(),
            selected: None,
        }
    }

    pub fn show_effect_add(&mut self, ui: &mut egui::Ui, state: &SharedAppState) {
        let holder = app_state::active_world(state);
        let mut world = holder.lock().unwrap();
        let is_audio = self.selected.is_some_and(|id| world.is_audio_object(id));

        let catalog = if is_audio {
            EffectCatalogState::build_audio()
        } else {
            EffectCatalogState::build_video()
        };

        if let Some(selected_id) = self.effect_add.show(ui, &catalog)
            && let Some(id) = self.selected
        {
            dispatch::dispatch_property(
                state,
                &mut world,
                zexium_actions::PropertyAction::AddAudioPlugin { id, selected_id },
            );
        }
    }

    pub fn show(
        &mut self,
        _ctx: &egui::Context,
        ui: &mut egui::Ui,
        state: &SharedAppState,
        preview_panel: &Rc<RefCell<PreviewPanel>>,
    ) {
        if std::mem::take(&mut preview_panel.borrow_mut().open_properties) {
            self.open = true;
        }
        if !self.open {
            return;
        }
        let holder = app_state::active_world(state);
        let mut world = holder.lock().unwrap();
        let objects = world.get_timeline_objects();
        if let Some(sel) = objects.iter().find(|o| world.is_selected(o.id as usize)) {
            self.selected = Some(sel.id as usize);
        } else if self.selected.is_none()
            || !self.selected.is_some_and(|id| world.object_exists(id))
        {
            self.selected = objects.first().map(|o| o.id as usize);
        }
        let Some(id) = self.selected else {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.heading(t!("プロパティ"));
                ui.label(t!("オブジェクトを選択してください"));
            });
            return;
        };

        let palette = elegance::Theme::current(ui.ctx()).palette;
        let mut actions: Vec<zexium_actions::PropertyAction> = Vec::new();

        egui::Panel::left("properties_effect_sidebar")
            .resizable(true)
            .default_size(180.0)
            .size_range(140.0..=320.0)
            .frame(egui::Frame::default().fill(palette.bg).inner_margin(6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(palette.focus, t!("エフェクト"));
                    if ui.small_button(t!("＋追加")).clicked() {
                        self.effect_add.open();
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("properties_effect_sidebar_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        effect_list::effects_sidebar(ui, &world, &mut actions, id);
                    });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("properties_main_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.heading(t!("プロパティ"));
                    ui.small(format!("Object {id} / frame {}", world.current_frame()));
                    ui.separator();

                    sections::transform_section(ui, &world, &mut actions, id);
                    sections::clip_target_section(ui, &world, &mut actions, id);
                    sections::text_section(ui, &world, &mut actions, id);
                    sections::shape_section(ui, &world, &mut actions, id);
                    sections::audio_section(ui, &world, &mut actions, id);
                    sections::group_control_section(ui, &world, &mut actions, id);
                    sections::compositing_section(ui, &world, &mut actions, id);
                    sections::mask_section(ui, &world, &mut actions, id);
                    sections::time_remap_section(ui, &world, &mut actions, id);

                    ui.separator();
                    ui.colored_label(palette.focus, t!("エフェクト詳細"));
                    effect_list::effects_section(ui, &world, &mut actions, id, &objects);
                });
        });
        for action in actions {
            dispatch::dispatch_property(state, &mut world, action);
        }
    }
}
