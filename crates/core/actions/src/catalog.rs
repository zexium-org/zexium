//! 操作カタログ単一ソース。
//!
//! GUI・MCP・テストは全てここから操作一覧を得る。各カテゴリの
//! `ALL_*_ACTION_KINDS` を集約し、二重管理しない。

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    ALL_COMMANDS, ALL_PREVIEW_ACTION_KINDS, ALL_PROPERTY_ACTION_KINDS, ALL_SESSION_ACTION_KINDS,
    ALL_SETTINGS_ACTION_KINDS, ALL_TIMELINE_ACTION_KINDS, CommandId, PreviewAction, PropertyAction,
    SessionAction, SettingsAction, TimelineAction,
};

/// 操作カテゴリ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionCategory {
    Command,
    Timeline,
    Property,
    Preview,
    Settings,
    Session,
}

impl ActionCategory {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Timeline => "timeline",
            Self::Property => "property",
            Self::Preview => "preview",
            Self::Settings => "settings",
            Self::Session => "session",
        }
    }
}

/// 全カテゴリを束ねたAction。MCP/GUI共通の入口。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "category", content = "action", rename_all = "snake_case")]
pub enum AnyAction {
    Command(CommandId),
    Timeline(TimelineAction),
    Property(PropertyAction),
    Preview(PreviewAction),
    Settings(SettingsAction),
    Session(SessionAction),
}

impl AnyAction {
    #[must_use]
    pub const fn category(&self) -> ActionCategory {
        match self {
            Self::Command(_) => ActionCategory::Command,
            Self::Timeline(_) => ActionCategory::Timeline,
            Self::Property(_) => ActionCategory::Property,
            Self::Preview(_) => ActionCategory::Preview,
            Self::Settings(_) => ActionCategory::Settings,
            Self::Session(_) => ActionCategory::Session,
        }
    }

    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Command(a) => a.kind(),
            Self::Timeline(a) => a.kind(),
            Self::Property(a) => a.kind(),
            Self::Preview(a) => a.kind(),
            Self::Settings(a) => a.kind(),
            Self::Session(a) => a.kind(),
        }
    }

    /// カタログのツール名（例: `zexium_timeline_add_object`）。
    #[must_use]
    pub fn tool_name(&self) -> String {
        tool_name(self.category(), self.kind())
    }
}

/// カタログ1件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub category: ActionCategory,
    pub kind: &'static str,
    pub tool_name: String,
}

fn snake_case(name: &str) -> String {
    let mut out = String::new();
    for (i, ch) in name.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

#[must_use]
pub fn tool_name(category: ActionCategory, kind: &str) -> String {
    format!("zexium_{}_{}", category.as_str(), snake_case(kind))
}

/// 全操作カタログ。各カテゴリのALL一覧から生成する単一ソース。
#[must_use]
pub fn catalog() -> Vec<CatalogEntry> {
    let mut entries = Vec::new();
    let mut push = |category: ActionCategory, kinds: &[&'static str]| {
        for kind in kinds {
            entries.push(CatalogEntry {
                category,
                kind,
                tool_name: tool_name(category, kind),
            });
        }
    };
    let command_kinds: Vec<&'static str> = ALL_COMMANDS.iter().map(|a| a.kind()).collect();
    push(ActionCategory::Command, &command_kinds);
    push(ActionCategory::Timeline, ALL_TIMELINE_ACTION_KINDS);
    push(ActionCategory::Property, ALL_PROPERTY_ACTION_KINDS);
    push(ActionCategory::Preview, ALL_PREVIEW_ACTION_KINDS);
    push(ActionCategory::Settings, ALL_SETTINGS_ACTION_KINDS);
    push(ActionCategory::Session, ALL_SESSION_ACTION_KINDS);
    entries
}

/// ツール引数のJSON Schema。引数はAction variantのフィールドそのもの。
#[must_use]
pub fn input_schema(entry: &CatalogEntry) -> Value {
    if entry.category == ActionCategory::Command {
        json!({"type": "object", "properties": {}, "additionalProperties": false})
    } else {
        json!({
            "type": "object",
            "description": format!(
                "{}Action::{} のフィールドをそのまま渡す",
                entry.category.as_str(),
                entry.kind
            ),
            "additionalProperties": true
        })
    }
}

fn variant_value(kind: &str, args: &Value) -> Value {
    if args.is_null() || args.as_object().is_some_and(serde_json::Map::is_empty) {
        json!(kind)
    } else {
        json!({ kind: args })
    }
}

/// `ツール名と引数JSONからAnyActionを復元する`。
///
/// # Errors
///
/// ツール名が未定義、または引数が不正な場合。
pub fn parse_tool_call(tool: &str, args: &Value) -> Result<AnyAction, String> {
    let entry = catalog()
        .into_iter()
        .find(|e| e.tool_name == tool)
        .ok_or_else(|| format!("未知のツールです: {tool}"))?;
    parse_action(entry.category, entry.kind, args)
}

/// カテゴリ・種別・引数JSONからAnyActionを復元する。
///
/// # Errors
///
/// 操作名が未定義、または引数が不正な場合。
pub fn parse_action(
    category: ActionCategory,
    kind: &str,
    args: &Value,
) -> Result<AnyAction, String> {
    let value = variant_value(kind, args);
    let err = |e: serde_json::Error| format!("引数が不正です ({kind}): {e}");
    Ok(match category {
        ActionCategory::Command => AnyAction::Command(serde_json::from_value(value).map_err(err)?),
        ActionCategory::Timeline => {
            AnyAction::Timeline(serde_json::from_value(value).map_err(err)?)
        }
        ActionCategory::Property => {
            AnyAction::Property(serde_json::from_value(value).map_err(err)?)
        }
        ActionCategory::Preview => AnyAction::Preview(serde_json::from_value(value).map_err(err)?),
        ActionCategory::Settings => {
            AnyAction::Settings(serde_json::from_value(value).map_err(err)?)
        }
        ActionCategory::Session => AnyAction::Session(serde_json::from_value(value).map_err(err)?),
    })
}

#[cfg(test)]
mod tests {
    use super::{ActionCategory, AnyAction, catalog, parse_tool_call};
    use crate::{CommandId, SessionAction, TimelineAction};
    use serde_json::json;
    use std::collections::HashSet;

    #[test]
    fn catalog_is_single_source_and_unique() {
        let entries = catalog();
        let names: HashSet<&str> = entries.iter().map(|e| e.tool_name.as_str()).collect();
        assert_eq!(names.len(), entries.len());
        assert_eq!(
            entries.len(),
            38 + crate::ALL_TIMELINE_ACTION_KINDS.len()
                + crate::ALL_PROPERTY_ACTION_KINDS.len()
                + crate::ALL_PREVIEW_ACTION_KINDS.len()
                + crate::ALL_SETTINGS_ACTION_KINDS.len()
                + crate::ALL_SESSION_ACTION_KINDS.len()
        );
    }

    #[test]
    fn parse_tool_call_roundtrip() {
        let action = parse_tool_call("zexium_command_new_project", &json!({})).unwrap();
        assert_eq!(action, AnyAction::Command(CommandId::NewProject));
        let action = parse_tool_call(
            "zexium_timeline_add_object",
            &json!({"frame": 0, "layer": 0, "kind": 1}),
        )
        .unwrap();
        assert_eq!(
            action,
            AnyAction::Timeline(TimelineAction::AddObject {
                frame: 0,
                layer: 0,
                kind: 1,
                duration: None,
            })
        );
        let action = parse_tool_call("zexium_session_clear_clipboard", &json!(null)).unwrap();
        assert_eq!(action, AnyAction::Session(SessionAction::ClearClipboard));
        assert_eq!(action.category(), ActionCategory::Session);
        assert!(parse_tool_call("zexium_nope", &json!({})).is_err());
    }
}
