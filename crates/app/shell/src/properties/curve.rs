//! 曲線の編集画面で、値の欄に出す項目。

use contixion::widgets::view::View;
use zexium_easing_standard::{
    ApplyMode, CurvePath, FAMILIES, Joint, Modifier, Param, Shape, Side, WAYS,
};
use zexium_infra::localization::tr;

use super::{NAME_W, ROW, Rows};
use crate::command::{Command, CurveCommand};
use crate::control::{Choice, CurveField, NumberSpec, Target};
use crate::curve::{CurveEditor, has_handle};

pub const JOINTS: [Joint; 3] = [Joint::Corner, Joint::Smooth, Joint::Symmetric];
pub const APPLY_MODES: [ApplyMode; 3] = [
    ApplyMode::Normal,
    ApplyMode::IgnoreMidPoint,
    ApplyMode::Interpolate,
];

/// 関数の名前の一覧。`CurveField::ShapeName` の番号に対応する。
pub fn function_names() -> impl Iterator<Item = String> {
    WAYS.iter().flat_map(|way| {
        FAMILIES
            .iter()
            .map(move |family| format!("ease{way}{family}"))
    })
}

/// 形の種類の番号。`Shape::choices` の順。
fn shape_index(shape: &Shape) -> usize {
    Shape::choices()
        .iter()
        .position(|choice| std::mem::discriminant(choice) == std::mem::discriminant(shape))
        .unwrap_or(0)
}

fn param_label(key: &str) -> &'static str {
    match key {
        "cor" => "反発",
        "period" => "周期",
        "amplitude" => "振幅",
        "frequency" => "振動数",
        "decay" => "減衰",
        "sampling" => "時間の分割数",
        "quantization" => "値の分割数",
        "phase" => "位相",
        "octaves" => "重ねる数",
        "sharpness" => "減衰の鋭さ",
        "seed" => "乱数の種",
        "duty" => "山の割合",
        _ => "値",
    }
}

const fn modifier_label(modifier: &Modifier) -> &'static str {
    match modifier {
        Modifier::Discretization { .. } => "階段化",
        Modifier::Noise { .. } => "ノイズ",
        Modifier::SineWave { .. } => "正弦波",
        Modifier::SquareWave { .. } => "矩形波",
    }
}

fn choice<S: AsRef<str>>(options: impl IntoIterator<Item = S>, selected: usize) -> Choice {
    Choice {
        options: options.into_iter().map(|o| tr(o.as_ref())).collect(),
        selected,
    }
}

impl Rows<'_, '_> {
    fn curve_choice(&mut self, label: &str, field: CurveField, choice: Choice) {
        self.labeled(tr(label), |p, size| {
            p.choice(Target::Curve(field), choice, size)
        });
    }

    fn curve_number(&mut self, field: CurveField, param: Param) {
        let spec = NumberSpec {
            value: f64::from(param.value),
            min: f64::from(param.range[0]),
            max: f64::from(param.range[1]),
            decimals: param.decimals,
        };
        self.labeled(tr(param_label(param.key)), |p, size| {
            p.number(Target::Curve(field), &spec, size)
        });
    }

    /// 横と縦の 2 欄。
    fn curve_point(&mut self, label: &str, value: [f32; 2], fields: [CurveField; 2]) {
        let spec = |v: f32| NumberSpec {
            value: f64::from(v),
            min: -3.0,
            max: 3.0,
            decimals: 3,
        };
        let label = tr(label);
        self.row(ROW, |p, w| {
            let half = [(w - NAME_W) / 2.0 - 2.0, ROW];
            let [x, y] = fields;
            let x = p.number(Target::Curve(x), &spec(value[0]), half);
            let y = p.number(Target::Curve(y), &spec(value[1]), half);
            View::row()
                .size(w, ROW)
                .gap(4.0)
                .with(p.caption(label, [NAME_W - 4.0, ROW]))
                .with(x)
                .with(y)
        });
    }

    fn curve_button(&mut self, label: &str, command: CurveCommand) {
        let label = tr(label);
        self.row(ROW, |p, w| {
            p.button(label, Command::Curve(command), [w, ROW], false)
        });
    }

    /// 選択中のアンカー。
    fn anchors(&mut self, editor: &CurveEditor, path: &CurvePath) {
        let selected: Vec<usize> = editor
            .selected
            .iter()
            .copied()
            .filter(|&i| i < path.nodes().len())
            .collect();
        let Some(&first) = selected.first() else {
            return;
        };
        let Some(node) = path.nodes().get(first) else {
            return;
        };
        let single = selected.len() == 1;
        if self.header("curve-anchor", tr("アンカー")) {
            if single && first > 0 && first + 1 < path.nodes().len() {
                self.curve_point("位置", node.at, [CurveField::At(0), CurveField::At(1)]);
            }
            if has_handle(path, first, Side::Arrive) && has_handle(path, first, Side::Leave) {
                let at = JOINTS.iter().position(|&j| j == node.joint).unwrap_or(0);
                self.curve_choice(
                    "接線",
                    CurveField::Joint,
                    choice(["角", "滑らか", "対称"], at),
                );
            }
            for (side, label) in [
                (Side::Arrive, "前のハンドル"),
                (Side::Leave, "次のハンドル"),
            ] {
                if single && has_handle(path, first, side) {
                    let fields = [CurveField::Handle(side, 0), CurveField::Handle(side, 1)];
                    self.curve_point(label, node.handle(side), fields);
                }
            }
            if selected
                .iter()
                .any(|&i| i > 0 && i + 1 < path.nodes().len())
            {
                self.curve_button("アンカーを削除", CurveCommand::Delete);
            }
        }
        if first + 1 < path.nodes().len() && self.header("curve-segment", tr("次のアンカーまで"))
        {
            let shapes = ["ベジェ", "直線", "保持", "バウンス", "弾性", "関数"];
            self.curve_choice(
                "形",
                CurveField::Shape,
                choice(shapes, shape_index(&node.shape)),
            );
            if let Shape::Standard { name } = &node.shape {
                let at = function_names().position(|n| n == *name).unwrap_or(0);
                self.curve_choice("関数", CurveField::ShapeName, choice(function_names(), at));
            }
            for param in node.shape.params() {
                self.curve_number(CurveField::ShapeParam(param.key), param);
            }
        }
    }

    /// 曲線の編集画面の項目。`presets` は名前と曲線の JSON。
    pub(super) fn curve(&mut self, editor: &CurveEditor, presets: &[(String, String)]) {
        let (Some(payload), Some(path)) = (editor.payload(self.world), editor.path(self.world))
        else {
            return;
        };
        if editor.selected.is_empty() {
            self.caption(tr("アンカーを選ぶか、曲線をダブルクリックして追加します"));
        }
        self.anchors(editor, &path);
        if self.header("curve-whole", tr("曲線全体")) {
            let mode = APPLY_MODES
                .iter()
                .position(|&m| m == payload.apply_mode)
                .unwrap_or(0);
            self.curve_choice(
                "中間点",
                CurveField::ApplyMode,
                choice(["通常", "中間点を無視", "中間点を補間"], mode),
            );
            let kinds = Modifier::choices();
            let options = std::iter::once("追加…").chain(kinds.iter().map(|m| modifier_label(m)));
            self.curve_choice("加工", CurveField::AddModifier, choice(options, 0));
        }
        for (index, modifier) in payload.modifiers.iter().enumerate() {
            let key = format!("curve-modifier-{index}");
            if !self.header(&key, tr(modifier_label(modifier))) {
                continue;
            }
            let enabled = modifier.is_enabled();
            self.labeled(tr("有効"), |p, size| {
                p.toggle(
                    Target::Curve(CurveField::ModifierEnabled(index)),
                    enabled,
                    size,
                )
            });
            for param in modifier.params() {
                self.curve_number(CurveField::ModifierParam(index, param.key), param);
            }
            self.curve_button("加工を削除", CurveCommand::RemoveModifier(index));
        }
        if self.header("curve-preset", tr("プリセット")) {
            let current = serde_json::to_string(&path).unwrap_or_default();
            let at = presets.iter().position(|(_, curve)| *curve == current);
            let options = std::iter::once(tr("指定なし"))
                .chain(presets.iter().map(|(name, _)| name.clone()))
                .collect();
            let preset = Choice {
                options,
                selected: at.map_or(0, |i| i + 1),
            };
            self.curve_choice("適用", CurveField::Preset, preset);
            let name = editor.name.clone();
            self.labeled(tr("名前"), |p, size| {
                p.text(Target::Curve(CurveField::PresetName), name, size)
            });
            self.curve_button("プリセットを保存", CurveCommand::SavePreset);
            if let Some((name, _)) = at.and_then(|i| presets.get(i)) {
                let name = name.clone();
                self.curve_button("プリセットを削除", CurveCommand::DeletePreset(name));
            }
        }
    }
}
