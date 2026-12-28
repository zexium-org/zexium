//! GUI無し全操作テスト: MCP経由でプロジェクト作成→オブジェクト追加→
//! プロパティ編集→書き出しキューまで通す。

use serde_json::{Value, json};
use zexium_actions::catalog;
use zexium_mcp::McpServer;

fn call(server: &mut McpServer, name: &str, args: Value) -> Value {
    let response = server
        .handle(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": name, "arguments": args},
        }))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{name}: {response}");
    response["result"]["structuredContent"].clone()
}

#[test]
fn tools_list_covers_entire_catalog() {
    let mut server = McpServer::new();
    let response = server
        .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
        .unwrap();
    let tools = response["result"]["tools"].as_array().unwrap();
    // カタログ全件 + zexium_state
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
fn headless_project_to_export_queue() {
    let mut server = McpServer::new();
    let init = server
        .handle(&json!({
            "jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": {"protocolVersion": "2024-11-05"}
        }))
        .unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "zexium-mcp");

    // プロジェクト作成＋設定
    let s = call(&mut server, "zexium_command_new_project", json!({}));
    assert_eq!(s["projects"], 2);
    call(
        &mut server,
        "zexium_settings_set_project_settings",
        json!({"name": "Movie", "fps": 30, "width": 1920, "height": 1080,
               "audio_sample_rate": 48000, "audio_channels": 2}),
    );

    // オブジェクト追加
    let s = call(
        &mut server,
        "zexium_timeline_add_object",
        json!({"frame": 0, "layer": 0, "kind": 1}),
    );
    assert_eq!(s["objects"], 1);
    let object_id = s["selection"][0].as_u64().unwrap();

    // プロパティ編集
    call(
        &mut server,
        "zexium_property_set_text",
        json!({"id": object_id, "text": "Hello", "font_size": 48.0}),
    );
    call(
        &mut server,
        "zexium_property_set_transform_param",
        json!({"id": object_id, "key": "x", "value": 120.0}),
    );
    call(
        &mut server,
        "zexium_property_add_effect",
        json!({"id": object_id, "effect_id": "blur"}),
    );

    // クリップボード（未配線だったSessionAction）
    call(&mut server, "zexium_command_copy", json!({}));
    let s = call(&mut server, "zexium_command_paste", json!({}));
    assert_eq!(s["objects"], 2);
    assert_eq!(s["clipboard"], 1);
    let s = call(&mut server, "zexium_session_clear_clipboard", json!({}));
    assert_eq!(s["clipboard"], 0);

    // システム設定（未配線だったSettingsAction）
    call(
        &mut server,
        "zexium_settings_set_system_setting",
        json!({"key": "autosave_enabled", "value": {"Bool": true}}),
    );

    // 保存→書き出しキュー
    let s = call(&mut server, "zexium_command_save_project", json!({}));
    assert_eq!(s["dirty"], false);
    let s = call(
        &mut server,
        "zexium_session_enqueue_export",
        json!({"output_path": "/tmp/out.mp4", "codec": "H264", "backend": "Auto",
               "average_bitrate": 8000000, "max_bitrate": 12000000,
               "start_frame": 0, "end_frame": 90}),
    );
    assert_eq!(s["export_queue"], 1);

    // 状態確認: 編集内容が残っている
    let state = call(&mut server, "zexium_state", json!({}));
    let project = &state["projects"][state["active_project"].as_u64().unwrap() as usize];
    assert_eq!(project["name"], "Movie");
    let objects = project["scenes"][0]["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 2);
    assert_eq!(objects[0]["props"]["text"], "Hello");
    assert_eq!(objects[0]["props"]["transform.x"], 120.0);
    assert_eq!(objects[0]["effects"][0]["id"], "blur");
    assert_eq!(state["system_settings"]["autosave_enabled"], true);
    assert_eq!(state["export_queue"][0]["output_path"], "/tmp/out.mp4");

    // タブを閉じる（未配線だったCloseProjectTab）
    let s = call(
        &mut server,
        "zexium_session_close_project_tab",
        json!({"index": 0}),
    );
    assert_eq!(s["projects"], 1);
}
