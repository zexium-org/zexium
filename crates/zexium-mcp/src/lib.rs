//! Zexium MCPサーバー（stdio JSON-RPC）。
//!
//! 操作カタログ（`zexium_actions::catalog`）単一ソースから全Actionを
//! MCPツールとして公開し、GUI無し状態へ適用する。

mod reducers;
mod reducers2;
mod reducers3;
mod state;

pub use state::{HeadlessState, ObjectState, ProjectState, SceneState};

use serde_json::{Value, json};
use zexium_actions::{catalog, input_schema, parse_tool_call};

/// MCPサーバー本体。1行JSON-RPCを受けて応答JSONを返す。
pub struct McpServer {
    state: HeadlessState,
}

impl Default for McpServer {
    fn default() -> Self {
        Self::new()
    }
}

impl McpServer {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: HeadlessState::new(),
        }
    }

    #[must_use]
    pub fn state(&self) -> &HeadlessState {
        &self.state
    }

    /// tools/list応答のツール一覧。カタログ全件＋状態取得。
    #[must_use]
    pub fn tools() -> Vec<Value> {
        let mut tools: Vec<Value> = catalog()
            .iter()
            .map(|entry| {
                json!({
                    "name": entry.tool_name,
                    "description": format!("{}Action::{}", entry.category.as_str(), entry.kind),
                    "inputSchema": input_schema(entry),
                })
            })
            .collect();
        tools.push(json!({
            "name": "zexium_state",
            "description": "現在のGUI無し状態を返す",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
        }));
        tools
    }

    /// ツール呼び出し。結果は状態要約JSON文字列。
    pub fn call_tool(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        if name == "zexium_state" {
            return Ok(serde_json::to_value(&self.state).unwrap_or(Value::Null));
        }
        let action = parse_tool_call(name, args)?;
        Ok(self.state.apply(action))
    }

    /// JSON-RPCリクエスト1件を処理する。通知はNone。
    pub fn handle(&mut self, request: &Value) -> Option<Value> {
        let id = request.get("id").cloned();
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let params = request.get("params").cloned().unwrap_or(Value::Null);
        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": params
                    .get("protocolVersion")
                    .cloned()
                    .unwrap_or_else(|| json!("2024-11-05")),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "zexium-mcp", "version": env!("CARGO_PKG_VERSION")},
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": Self::tools()})),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(Value::Null);
                match self.call_tool(name, &args) {
                    Ok(value) => Ok(json!({
                        "content": [{"type": "text", "text": value.to_string()}],
                        "structuredContent": value,
                        "isError": false,
                    })),
                    Err(message) => Ok(json!({
                        "content": [{"type": "text", "text": message}],
                        "isError": true,
                    })),
                }
            }
            _ if method.starts_with("notifications/") => return None,
            _ => Err(format!("未知のメソッドです: {method}")),
        };
        let id = id?;
        Some(match result {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err(message) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32601, "message": message},
            }),
        })
    }

    /// stdioで1行ずつJSON-RPCを処理する。
    pub fn serve_stdio(&mut self) -> std::io::Result<()> {
        use std::io::{BufRead, Write};
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout().lock();
        for line in stdin.lock().lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let response = match serde_json::from_str::<Value>(&line) {
                Ok(request) => self.handle(&request),
                Err(e) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": {"code": -32700, "message": e.to_string()},
                })),
            };
            if let Some(response) = response {
                writeln!(stdout, "{response}")?;
                stdout.flush()?;
            }
        }
        Ok(())
    }
}
