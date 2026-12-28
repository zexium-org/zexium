use super::sections::{clip_bounds, float_row};
use crate::ui::ui_ext::row_style;
use egui_taffy::{TuiBuilderLogic, tui};
use elegance::{
    BadgeTone, Checkbox, ContextMenu, MenuItem, SegmentedButton, Select, SortableItem, SortableList,
};
use std::collections::HashMap;
use std::sync::Mutex;
use zexium_actions::{EffectValue, PropertyAction};
use zexium_ecs::EcsWorld;
use zexium_ecs::TimelineData;
use zexium_ecs::effects::{find_effect, param_schema};
use zexium_ecs::types::Value;
use zexium_infra::localization::effect_param_label;
use zexium_shared_abi::ParamKind;

static GROUP_OPEN_STATE: Mutex<Option<HashMap<(usize, i32, String), bool>>> = Mutex::new(None);

fn is_group_open(object_id: usize, effect_index: i32, label: &str, initial_open: bool) -> bool {
    let mut guard = GROUP_OPEN_STATE.lock().unwrap();
    let map = guard.get_or_insert_with(HashMap::new);
    *map.entry((object_id, effect_index, label.to_owned()))
        .or_insert(initial_open)
}

fn toggle_group_open(object_id: usize, effect_index: i32, label: &str) {
    let mut guard = GROUP_OPEN_STATE.lock().unwrap();
    let map = guard.get_or_insert_with(HashMap::new);
    let entry = map
        .entry((object_id, effect_index, label.to_owned()))
        .or_insert(true);
    *entry = !*entry;
}

pub fn effects_sidebar(
    ui: &mut egui::Ui,
    world: &EcsWorld,
    actions: &mut Vec<PropertyAction>,
    id: usize,
) {
    let effects = world.get_effects(id);
    let plugins = world.get_plugin_chain(id).unwrap_or_default();
    if effects.is_empty() && plugins.is_empty() {
        ui.weak(t!("エフェクトはありません"));
        return;
    }
    let card = elegance::Theme::current(ui.ctx()).palette.card;
    if !effects.is_empty() {
        let mut sortable_items: Vec<SortableItem> = effects
            .iter()
            .enumerate()
            .map(|(index, inst)| {
                SortableItem::new(index.to_string(), inst.effect_id.clone()).status(
                    if inst.enabled {
                        t!("有効")
                    } else {
                        t!("無効")
                    },
                    if inst.enabled {
                        BadgeTone::Ok
                    } else {
                        BadgeTone::Neutral
                    },
                )
            })
            .collect();
        let original_order: Vec<usize> = (0..effects.len()).collect();
        let list_resp =
            SortableList::new(("effect_sidebar_sortable", id), &mut sortable_items).show(ui);

        let new_order: Vec<usize> = sortable_items
            .iter()
            .map(|item| item.id.parse::<usize>().unwrap())
            .collect();
        if new_order != original_order {
            let mut current = original_order.clone();
            for target_pos in 0..new_order.len() {
                let want = new_order[target_pos];
                let cur_pos = current.iter().position(|&x| x == want).unwrap();
                if cur_pos != target_pos {
                    actions.push(PropertyAction::ReorderEffect {
                        id,
                        from: cur_pos,
                        to: target_pos,
                    });
                    let moved = current.remove(cur_pos);
                    current.insert(target_pos, moved);
                }
            }
        }

        ContextMenu::new(("effect_sidebar_menu", id)).show(&list_resp, |ui| {
            let effects = world.get_effects(id);
            for (index, inst) in effects.iter().enumerate() {
                let toggle_label = if inst.enabled {
                    format!("{}: {}", inst.effect_id, t!("無効化"))
                } else {
                    format!("{}: {}", inst.effect_id, t!("有効化"))
                };
                if ui.add(MenuItem::new(toggle_label)).clicked() {
                    actions.push(PropertyAction::SetEffectEnabled {
                        id,
                        index,
                        enabled: !inst.enabled,
                    });
                }
                if ui
                    .add(MenuItem::new(format!("{}: {}", inst.effect_id, t!("削除"))).danger())
                    .clicked()
                {
                    actions.push(PropertyAction::RemoveEffect { id, index });
                }
            }
        });
    }

    if !plugins.is_empty() {
        ui.add_space(4.0);
        ui.colored_label(
            egui::Color32::from_rgb(0x8a, 0xab, 0xff),
            t!("音声エフェクト"),
        );
        let last = plugins.len() - 1;
        for (index, inst) in plugins.into_iter().enumerate() {
            ui.push_id(("plugin_sidebar_row", id, index), |ui| {
                egui::Frame::default()
                    .fill(card)
                    .corner_radius(3.0)
                    .inner_margin(4.0)
                    .show(ui, |ui| {
                        let row_width = ui.available_width();
                        tui(ui, ui.id().with(("plugin_sidebar_row_tui", id, index)))
                            .style(crate::ui::ui_ext::row_style_full(4.0, row_width))
                            .show(|tui| {
                                tui.ui(|ui| {
                                    let mut active = !inst.bypass;
                                    if ui.add(Checkbox::new(&mut active, "")).changed() {
                                        actions.push(PropertyAction::SetAudioPluginBypass {
                                            id,
                                            index,
                                            bypass: !active,
                                        });
                                    }
                                });
                                tui.style(crate::ui::ui_ext::grow_style()).ui(|ui| {
                                    let name = inst
                                        .path
                                        .file_stem()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or(&inst.plugin_id);
                                    ui.add(egui::Label::new(name).truncate());
                                });
                                tui.ui(|ui| {
                                    ui.add_enabled_ui(index > 0, |ui| {
                                        if ui.small_button("↑").clicked() {
                                            actions.push(PropertyAction::ReorderAudioPlugin {
                                                id,
                                                from: index,
                                                to: index - 1,
                                            });
                                        }
                                    });
                                });
                                tui.ui(|ui| {
                                    ui.add_enabled_ui(index < last, |ui| {
                                        if ui.small_button("↓").clicked() {
                                            actions.push(PropertyAction::ReorderAudioPlugin {
                                                id,
                                                from: index,
                                                to: index + 1,
                                            });
                                        }
                                    });
                                });
                                tui.ui(|ui| {
                                    if ui.small_button("✕").clicked() {
                                        actions
                                            .push(PropertyAction::RemoveAudioPlugin { id, index });
                                    }
                                });
                            });
                    });
            });
        }
    }
}

pub fn effects_section(
    ui: &mut egui::Ui,
    world: &EcsWorld,
    actions: &mut Vec<PropertyAction>,
    id: usize,
    objects: &[TimelineData],
) {
    let effects = world.get_effects(id);
    let plugins = world.get_plugin_chain(id).unwrap_or_default();
    if effects.is_empty() && plugins.is_empty() {
        ui.label(t!("エフェクトはありません"));
        return;
    }
    let (clip_start, clip_end) = clip_bounds(world, id);
    let current_frame = world.current_frame();

    if !plugins.is_empty() {
        ui.colored_label(
            egui::Color32::from_rgb(0x8a, 0xab, 0xff),
            t!("音声エフェクト"),
        );
        let last = plugins.len() - 1;
        for (index, inst) in plugins.into_iter().enumerate() {
            ui.push_id(("audio_plugin_row", id, index), |ui| {
                tui(ui, ui.id().with(("audio_plugin_row_tui", id, index)))
                    .style(row_style(6.0))
                    .show(|tui| {
                        tui.ui(|ui| {
                            let mut active = !inst.bypass;
                            if ui.add(Checkbox::new(&mut active, "")).changed() {
                                actions.push(PropertyAction::SetAudioPluginBypass {
                                    id,
                                    index,
                                    bypass: !active,
                                });
                            }
                        });
                        tui.ui(|ui| {
                            let name = inst
                                .path
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or(&inst.plugin_id);
                            ui.strong(name);
                        });
                        tui.ui(|ui| {
                            ui.colored_label(
                                egui::Color32::from_rgb(0x88, 0x88, 0x90),
                                format!("({:?})", inst.format),
                            );
                        });
                        tui.ui(|ui| {
                            ui.add_enabled_ui(index > 0, |ui| {
                                if ui.small_button("↑").clicked() {
                                    actions.push(PropertyAction::ReorderAudioPlugin {
                                        id,
                                        from: index,
                                        to: index - 1,
                                    });
                                }
                            });
                        });
                        tui.ui(|ui| {
                            ui.add_enabled_ui(index < last, |ui| {
                                if ui.small_button("↓").clicked() {
                                    actions.push(PropertyAction::ReorderAudioPlugin {
                                        id,
                                        from: index,
                                        to: index + 1,
                                    });
                                }
                            });
                        });
                        tui.ui(|ui| {
                            if ui.small_button("✕").clicked() {
                                actions.push(PropertyAction::RemoveAudioPlugin { id, index });
                            }
                        });
                    });

                ui.indent(("plugin_info", index), |ui| {
                    if inst.param_info.is_empty() {
                        ui.small(t!("(パラメータ情報がありません)"));
                    } else {
                        let button_w = super::row::button_column_width(
                            ui,
                            inst.param_info.iter().map(|info| info.name.clone()),
                        );
                        for info in &inst.param_info {
                            let val = inst.params.get(&info.id).copied().unwrap_or(info.default);
                            let segment = super::segment::Segment {
                                start_frame: clip_start,
                                end_frame: clip_end,
                                start_value: val as f32,
                                end_value: val as f32,
                            };
                            let outcome = super::row::property_row(
                                ui,
                                (id, "audio_plugin", index, info.id),
                                &info.name,
                                segment,
                                info.min as f32,
                                info.max as f32,
                                button_w,
                                false,
                            );
                            if let Some(v) = outcome.start_value {
                                actions.push(PropertyAction::SetAudioPluginParam {
                                    id,
                                    index,
                                    param_id: info.id,
                                    value: v as f64,
                                });
                            }
                            if let Some(v) = outcome.end_value {
                                actions.push(PropertyAction::SetAudioPluginParam {
                                    id,
                                    index,
                                    param_id: info.id,
                                    value: v as f64,
                                });
                            }
                        }
                    }
                });
                ui.separator();
            });
        }
    }

    if !effects.is_empty() {
        let last = effects.len() - 1;
        for (index, inst) in effects.into_iter().enumerate() {
            ui.push_id(("effect_row", id, index), |ui| {
                tui(ui, ui.id().with(("effect_row_tui", id, index)))
                    .style(row_style(6.0))
                    .show(|tui| {
                        tui.ui(|ui| {
                            let mut enabled = inst.enabled;
                            if ui.add(Checkbox::new(&mut enabled, "")).changed() {
                                actions.push(PropertyAction::SetEffectEnabled {
                                    id,
                                    index,
                                    enabled,
                                });
                            }
                        });
                        tui.ui(|ui| {
                            ui.label(&inst.effect_id);
                        });
                        tui.ui(|ui| {
                            ui.add_enabled_ui(index > 0, |ui| {
                                if ui.small_button("↑").clicked() {
                                    actions.push(PropertyAction::ReorderEffect {
                                        id,
                                        from: index,
                                        to: index - 1,
                                    });
                                }
                            });
                        });
                        tui.ui(|ui| {
                            ui.add_enabled_ui(index < last, |ui| {
                                if ui.small_button("↓").clicked() {
                                    actions.push(PropertyAction::ReorderEffect {
                                        id,
                                        from: index,
                                        to: index + 1,
                                    });
                                }
                            });
                        });
                        tui.ui(|ui| {
                            if ui.small_button("✕").clicked() {
                                actions.push(PropertyAction::RemoveEffect { id, index });
                            }
                        });
                    });

                let Some(source) = find_effect(&inst.effect_id) else {
                    ui.small(t!("(エフェクト定義が見つかりません)"));
                    return;
                };
                let schema = param_schema(&source);
                let button_w = super::row::button_column_width(
                    ui,
                    schema
                        .iter()
                        .filter(|s| matches!(s.kind, ParamKind::Float | ParamKind::Color))
                        .map(|s| effect_param_label(&s.label)),
                );
                let mut collapsed = false;

                for s in &schema {
                    if s.kind == ParamKind::Group {
                        let initial_open = s.default_float != 0.0;
                        let mut open = is_group_open(id, index as i32, &s.label, initial_open);
                        if ui
                            .add(SegmentedButton::new(
                                &mut open,
                                format!("▸ {}", effect_param_label(&s.label)),
                            ))
                            .changed()
                        {
                            toggle_group_open(id, index as i32, &s.label);
                        }
                        collapsed = !is_group_open(id, index as i32, &s.label, initial_open);
                        continue;
                    }
                    if collapsed {
                        continue;
                    }
                    if s.kind == ParamKind::Separator {
                        ui.separator();
                        continue;
                    }

                    let current = inst.params.get(&s.key).map(|p| &p.static_value);

                    match s.kind {
                        ParamKind::Float | ParamKind::Color => {
                            let base = match current {
                                Some(Value::Number(v)) => *v,
                                _ => s.default_float,
                            };
                            let min = if s.kind == ParamKind::Color {
                                0.0
                            } else {
                                s.min
                            };
                            let max = if s.kind == ParamKind::Color {
                                1.0
                            } else {
                                s.max
                            };
                            let track = world.get_effect_keyframes(id, index, &s.key);
                            float_row(
                                ui,
                                actions,
                                super::sections::FloatRowCtx {
                                    id_source: (id, index, &s.key),
                                    target: super::easing_editor::TrackTarget::Effect {
                                        object_id: id,
                                        effect_index: index,
                                        key: s.key.clone(),
                                    },
                                    label: &s.label,
                                    min,
                                    max,
                                    clip_start,
                                    clip_end,
                                    current_frame,
                                    base_value: base,
                                    track: &track,
                                    button_w,
                                },
                            );
                        }
                        _ => {
                            if let Some(v) = param_widget(ui, id, index, s, current, objects) {
                                actions.push(PropertyAction::SetEffectParam {
                                    id,
                                    index,
                                    key: s.key.clone(),
                                    value: effect_value(v),
                                });
                            }
                        }
                    }
                }
            });
            ui.separator();
        }
    }
}

fn param_widget(
    ui: &mut egui::Ui,
    object_id: usize,
    effect_index: usize,
    s: &zexium_shared_abi::ParamRowOwned,
    current: Option<&Value>,
    objects: &[TimelineData],
) -> Option<Value> {
    tui(
        ui,
        ui.id()
            .with(("param_widget_row", object_id, effect_index, &s.key)),
    )
    .style(row_style(6.0))
    .show(|tui| {
        tui.ui(|ui| {
            ui.label(effect_param_label(&s.label));
        });
        tui.ui(|ui| match s.kind {
            ParamKind::Bool | ParamKind::CheckSection => {
                let mut b = match current {
                    Some(Value::Bool(b)) => *b,
                    _ => s.default_float != 0.0,
                };
                ui.add(Checkbox::new(&mut b, ""))
                    .changed()
                    .then_some(Value::Bool(b))
            }
            ParamKind::Enum => {
                let mut index = match current {
                    Some(Value::Enum(i)) => *i,
                    _ => s.default_float as u32,
                };
                let resp = ui.add(
                    Select::new(("effect_enum", object_id, effect_index, &s.key), &mut index)
                        .options(
                            s.enum_options
                                .iter()
                                .enumerate()
                                .map(|(i, opt)| (i as u32, effect_param_label(opt))),
                        ),
                );
                resp.changed().then_some(Value::Enum(index))
            }
            ParamKind::Text => {
                let mut t = match current {
                    Some(Value::Text(t)) => t.clone(),
                    _ => String::new(),
                };
                ui.add(elegance::TextInput::new(&mut t))
                    .changed()
                    .then_some(Value::Text(t))
            }
            ParamKind::FilePath | ParamKind::Folder => {
                let mut t = match current {
                    Some(Value::FilePath(t)) => t.clone(),
                    _ => String::new(),
                };
                let mut changed = false;
                if ui.add(elegance::TextInput::new(&mut t)).changed() {
                    changed = true;
                }
                if ui.add(elegance::Button::new(t!("参照…"))).clicked() {
                    let dialog = rfd::FileDialog::new();
                    let picked = if s.kind == ParamKind::Folder {
                        dialog.pick_folder()
                    } else {
                        dialog.pick_file()
                    };
                    if let Some(path) = picked {
                        t = path.to_string_lossy().into_owned();
                        changed = true;
                    }
                }
                changed.then_some(Value::FilePath(t))
            }
            ParamKind::Track => {
                let mut track_ref = match current {
                    Some(Value::TrackRef(i)) => *i,
                    _ => -1,
                };
                let mut options: Vec<(i32, String)> = vec![(-1, t!("未選択").to_string())];
                for o in objects {
                    if o.id as usize == object_id {
                        continue;
                    }
                    options.push((o.id, format!("Object {}", o.id)));
                }
                let resp = ui.add(
                    Select::new(
                        ("effect_track", object_id, effect_index, &s.key),
                        &mut track_ref,
                    )
                    .options(options),
                );
                resp.changed().then_some(Value::TrackRef(track_ref))
            }
            ParamKind::Group
            | ParamKind::Separator
            | ParamKind::Float
            | ParamKind::Color
            | ParamKind::Button
            | ParamKind::Data
            | ParamKind::TrackGroup => None,
        })
    })
}

fn effect_value(value: Value) -> EffectValue {
    match value {
        Value::Number(v) => EffectValue::Number(v),
        Value::Bool(b) => EffectValue::Bool(b),
        Value::Text(t) => EffectValue::Text(t),
        Value::FilePath(p) => EffectValue::FilePath(p),
        Value::Enum(e) => EffectValue::Enum(e),
        Value::TrackRef(t) => EffectValue::TrackRef(t),
    }
}
