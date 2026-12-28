use zexium_foundation::document::ObjectDoc;

use super::state::{SharedAppState, close_session, set_clipboard};

/// SessionActionの実配線。GUI/MCP共通入口（段4）。
/// ClipboardはObjectDocのschemaバイト列をhex化してdocs_jsonへ格納する。
pub fn reduce_session_action(
    state: &SharedAppState,
    action: zexium_actions::SessionAction,
) -> Result<(), String> {
    use zexium_actions::SessionAction;
    match action {
        SessionAction::SwitchProjectTab { index } => {
            let mut s = state.lock().unwrap();
            if index >= s.sessions.len() {
                return Err(format!("存在しないセッションです: {index}"));
            }
            s.active = index;
            Ok(())
        }
        SessionAction::SwitchProjectTabRelative { delta } => {
            let mut s = state.lock().unwrap();
            let len = s.sessions.len() as i32;
            if len > 1 {
                s.active = (s.active as i32 + delta).rem_euclid(len) as usize;
            }
            Ok(())
        }
        SessionAction::CloseProjectTab { index } => close_session(state, index),
        SessionAction::SetClipboard { docs_json } => {
            let mut docs = Vec::with_capacity(docs_json.len());
            for hex in &docs_json {
                let bytes = decode_hex(hex)?;
                docs.push(zexium_foundation::schema::decode_schema::<ObjectDoc>(
                    &bytes,
                )?);
            }
            set_clipboard(state, docs);
            Ok(())
        }
        SessionAction::ClearClipboard => {
            set_clipboard(state, Vec::new());
            Ok(())
        }
        SessionAction::EnqueueExport { .. } | SessionAction::CancelExport => {
            Err("書き出しはexport_dialog経由で配線済みです".to_owned())
        }
    }
}

/// ObjectDoc群をSessionAction::SetClipboard形式へ変換する。
#[must_use]
pub fn clipboard_action(docs: &[ObjectDoc]) -> zexium_actions::SessionAction {
    zexium_actions::SessionAction::SetClipboard {
        docs_json: docs
            .iter()
            .map(|doc| encode_hex(&zexium_foundation::schema::encode_schema(doc)))
            .collect(),
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn decode_hex(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err("clipboard hex長が不正です".to_owned());
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}
