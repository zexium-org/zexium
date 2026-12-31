//! エフェクトとプラグインの行。

use super::{CODE_H, Param, ROW, Rows, param};
use crate::command::{Command, Pick};
use crate::control::{Choice, NumberSpec};
use crate::dialog::DialogKind;
use contixion::icons::IconName;
use contixion::widgets::view::View;
use zexium_actions::TrackRef;
use zexium_foundation::num;
use zexium_foundation::types::{EffectInstance, Value};
use zexium_infra::localization::{effect_name, effect_param_label, tr};
use zexium_shared_abi::{COLOR_SUFFIXES, ParamKind, ParamRowOwned};

impl Rows<'_, '_> {
    /// 重ねた要素 (エフェクト・音声プラグイン) の見出し。開いていれば `true`。
    fn stacked(&mut self, name: String, enabled: bool, to: Param, menu: Command) -> bool {
        let section = format!("{menu:?}");
        let open = !self.closed.contains(&section);
        self.row(ROW, |p, w| {
            let style = p.style;
            let color = if enabled { style.text() } else { style.sub() };
            View::row()
                .size(w, ROW)
                .fill(style.raised())
                .radius(3.0)
                .align_center()
                .with(p.toggle(param(to), enabled, [ROW, ROW]))
                .with(
                    View::clip()
                        .size(ROW.mul_add(-2.0, w), ROW)
                        .with(p.disclosure(section, name, open, color)),
                )
                .with(p.icon(IconName::More, menu, [ROW, ROW], false))
        });
        open
    }

    pub(super) fn effects(&mut self, id: usize) {
        if !self.header("effects", tr("エフェクト")) {
            return;
        }
        let effects = self.world.effect_stack_of(id);
        for (index, effect) in effects.iter().enumerate() {
            let plugin = zexium_effects::loader::by_id(&effect.effect_id);
            let name = plugin.as_ref().map_or_else(
                || effect.effect_id.clone(),
                |p| effect_name(p.name.as_str()),
            );
            let menu = Command::StackMenu {
                id,
                index,
                count: effects.len(),
                plugin: false,
            };
            let open = self.stacked(
                name,
                effect.enabled,
                Param::EffectEnabled { id, index },
                menu,
            );
            if let (true, Some(plugin)) = (open, plugin) {
                self.effect_params(id, index, effect, &plugin.param_schema());
            }
        }
        self.row(ROW, |p, w| {
            let add = Command::Dialog(DialogKind::AddEffect(id));
            p.button(tr("エフェクトを追加"), add, [w, ROW], false)
        });
    }

    fn effect_params(
        &mut self,
        id: usize,
        index: usize,
        effect: &EffectInstance,
        schema: &[ParamRowOwned],
    ) {
        let mut open = true;
        for row in schema {
            let label = effect_param_label(&row.label);
            if row.kind == ParamKind::Group {
                open = self.header(&format!("{id}/{index}/{}", row.label), label);
                continue;
            }
            if !open {
                continue;
            }
            let value = effect.params.get(&row.key).map(|param| &param.static_value);
            let to = |path| {
                param(Param::Effect {
                    id,
                    index,
                    key: row.key.clone(),
                    path,
                })
            };
            let text = match value {
                Some(Value::Text(text) | Value::FilePath(text)) => text.clone(),
                _ => String::new(),
            };
            match row.kind {
                // 色は R の行で 4 チャンネルをまとめて表示する。
                ParamKind::Color => {
                    if row.key.ends_with(COLOR_SUFFIXES[0]) {
                        let red = TrackRef::Effect {
                            id,
                            index,
                            key: row.key.clone(),
                        };
                        self.color(red, label);
                    }
                }
                ParamKind::Float => {
                    let track = TrackRef::Effect {
                        id,
                        index,
                        key: row.key.clone(),
                    };
                    self.animated(&track, &label, row.min, row.max);
                }
                ParamKind::Bool | ParamKind::CheckSection => {
                    let on = match value {
                        Some(Value::Bool(on)) => *on,
                        _ => row.default_float != 0.0,
                    };
                    self.labeled(label, |p, size| p.toggle(to(false), on, size));
                }
                ParamKind::Enum => {
                    let choice = Choice {
                        options: row
                            .enum_options
                            .iter()
                            .map(|name| effect_param_label(name))
                            .collect(),
                        selected: match value {
                            Some(Value::Enum(index)) => *index as usize,
                            _ => num::floor(row.default_float),
                        },
                    };
                    self.labeled(label, |p, size| p.choice(to(false), choice, size));
                }
                ParamKind::Text => {
                    let code = Param::Effect {
                        id,
                        index,
                        key: row.key.clone(),
                        path: false,
                    };
                    self.caption(label);
                    self.row(CODE_H, |p, w| p.multiline(code, text, [w, CODE_H]));
                }
                ParamKind::FilePath | ParamKind::Folder => {
                    self.labeled(label, |p, [w, h]| {
                        let pick = Command::Pick(Pick::Path {
                            target: to(true),
                            folder: row.kind == ParamKind::Folder,
                        });
                        View::row()
                            .size(w, h)
                            .with(p.text(to(true), text, [w - h, h]))
                            .with(p.icon(IconName::FolderOpen, pick, [h, h], false))
                    });
                }
                ParamKind::Button if row.key == "analyze" => {
                    let analyze = Command::Track { id, index };
                    self.row(ROW, |p, w| p.button(label, analyze, [w, ROW], false));
                }
                _ => {}
            }
        }
    }

    pub(super) fn plugins(&mut self, id: usize) {
        if !self.header("plugins", tr("音声プラグイン")) {
            return;
        }
        let chain = self.world.get_plugin_chain(id).unwrap_or_default();
        for (index, plugin) in chain.iter().enumerate() {
            let name = zexium_audio::plugin_registry::find_by_id_or_path(&plugin.plugin_id)
                .map_or_else(|| plugin.plugin_id.clone(), |entry| entry.name);
            let menu = Command::StackMenu {
                id,
                index,
                count: chain.len(),
                plugin: true,
            };
            if !self.stacked(
                name,
                !plugin.bypass,
                Param::PluginBypass { id, index },
                menu,
            ) {
                continue;
            }
            for info in &plugin.param_info {
                let target = param(Param::Plugin {
                    id,
                    index,
                    param: info.id,
                });
                let spec = NumberSpec {
                    value: plugin.params.get(&info.id).copied().unwrap_or(info.default),
                    min: info.min,
                    max: info.max,
                    decimals: 3,
                };
                self.labeled(info.name.clone(), |p, size| p.number(target, &spec, size));
            }
        }
        self.row(ROW, |p, w| {
            let add = Command::Dialog(DialogKind::AddPlugin(id));
            p.button(tr("音声プラグインを追加"), add, [w, ROW], false)
        });
    }
}

pub(super) fn spec(value: f32, min: f32, max: f32, whole: bool) -> NumberSpec {
    let span = max - min;
    NumberSpec {
        value: value.into(),
        min: min.into(),
        max: max.into(),
        decimals: if whole {
            0
        } else if span <= 10.0 {
            3
        } else {
            1
        },
    }
}
