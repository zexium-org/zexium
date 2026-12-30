//! MCP境界のテスト。編集の意味論は`zexium-session`側で検証する。

use serde_json::{Value, json};
use tempfile::TempDir;
use zexium_actions::catalog;
use zexium_mcp::McpServer;
use zexium_session::Workspace;

fn server() -> (McpServer, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let workspace = Workspace::new(dir.path().to_path_buf());
    (McpServer::new(workspace), dir)
}

fn call(server: &mut McpServer, name: &str, args: Value) -> Value {
    server
        .handle(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": name, "arguments": args},
        }))
        .expect("response")["result"]
        .clone()
}

fn succeed(server: &mut McpServer, name: &str, args: Value) -> Value {
    let result = call(server, name, args);
    assert_eq!(result["isError"], false, "{name}: {result}");
    result["structuredContent"].clone()
}

#[test]
fn tools_list_covers_entire_catalog() {
    let (mut server, _dir) = server();
    let response = server
        .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
        .unwrap();
    let tools = response["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), catalog().len() + 1);
    for entry in catalog() {
        assert!(
            tools.iter().any(|t| t["name"] == entry.tool_name),
            "missing tool {}",
            entry.tool_name
        );
    }
}

#[test]
fn project_is_edited_saved_and_reopened_over_rpc() {
    let (mut server, _dir) = server();
    let init = server
        .handle(&json!({
            "jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": {"protocolVersion": "2024-11-05"}
        }))
        .unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "zexium-mcp");

    succeed(
        &mut server,
        "zexium_settings_set_project_settings",
        json!({"name": "Movie", "fps": 24, "width": 1280, "height": 720,
               "audio_sample_rate": 48000, "audio_channels": 2}),
    );
    let summary = succeed(&mut server, "zexium_command_new_scene", json!({}));
    assert_eq!(
        (&summary["scenes"], &summary["dirty"]),
        (&json!(2), &json!(true))
    );
    succeed(&mut server, "zexium_command_save_project", json!({}));

    let state = succeed(&mut server, "zexium_state", json!({}));
    let project = &state["projects"][0];
    assert_eq!(project["dirty"], false);
    assert_eq!(project["document"]["project_name"], "Movie");
    assert_eq!(project["document"]["scenes"][0]["fps"], 24);

    succeed(&mut server, "zexium_command_new_project", json!({}));
    succeed(
        &mut server,
        "zexium_session_close_project_tab",
        json!({"index": 0}),
    );
    let summary = succeed(
        &mut server,
        "zexium_session_open_project",
        json!({"dir": project["dir"]}),
    );
    assert_eq!(summary["project_name"], "Movie");
    assert_eq!(summary["scenes"], 2);
}

#[test]
fn failed_action_is_reported_as_tool_error() {
    let (mut server, _dir) = server();
    for (name, args) in [
        ("zexium_command_undo", json!({})),
        (
            "zexium_property_remove_effect",
            json!({"id": 9, "index": 0}),
        ),
        (
            "zexium_session_open_project",
            json!({"dir": "/nonexistent"}),
        ),
        ("zexium_timeline_add_object", json!({"frame": 0})),
    ] {
        let result = call(&mut server, name, args);
        assert_eq!(result["isError"], true, "{name}");
        assert!(!result["content"][0]["text"].as_str().unwrap().is_empty());
    }
}
