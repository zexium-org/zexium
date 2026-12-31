//! MCP境界のテスト。編集の意味論は`zexium-session`側で検証する。

#[cfg(test)]
mod tests {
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

    fn call(server: &mut McpServer, name: &str, args: &Value) -> Value {
        (*server
            .handle(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {"name": name, "arguments": args},
            }))
            .expect("response")
            .get("result")
            .unwrap())
        .clone()
    }

    fn succeed(server: &mut McpServer, name: &str, args: &Value) -> Value {
        let result = call(server, name, args);
        assert_eq!((*result.get("isError").unwrap()), false, "{name}: {result}");
        result.get("structuredContent").unwrap().clone()
    }

    #[test]
    fn tools_list_covers_entire_catalog() {
        let (mut server, _dir) = server();
        let response = server
            .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
            .unwrap();
        let tools = response.get("result").unwrap()["tools"].as_array().unwrap();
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
        assert_eq!(
            (*init.get("result").unwrap()["serverInfo"]
                .get("name")
                .unwrap()),
            "zexium-mcp"
        );

        succeed(
            &mut server,
            "zexium_settings_set_project_settings",
            &json!({"name": "Movie", "fps": 24, "width": 1280, "height": 720,
               "audio_sample_rate": 48000, "audio_channels": 2}),
        );
        let summary = succeed(&mut server, "zexium_command_new_scene", &json!({}));
        assert_eq!(
            (
                summary.get("scenes").unwrap(),
                summary.get("dirty").unwrap()
            ),
            (&json!(2), &json!(true))
        );
        succeed(&mut server, "zexium_command_save_project", &json!({}));

        let state = succeed(&mut server, "zexium_state", &json!({}));
        let project = &state.get("projects").unwrap()[0];
        assert_eq!(project["dirty"], false);
        assert_eq!((*project["document"].get("project_name").unwrap()), "Movie");
        assert_eq!(
            (*project["document"].get("scenes").unwrap()[0]
                .get("fps")
                .unwrap()),
            24
        );

        succeed(&mut server, "zexium_command_new_project", &json!({}));
        succeed(
            &mut server,
            "zexium_session_close_project_tab",
            &json!({"index": 0}),
        );
        let summary = succeed(
            &mut server,
            "zexium_session_open_project",
            &json!({"dir": project["dir"]}),
        );
        assert_eq!((*summary.get("project_name").unwrap()), "Movie");
        assert_eq!((*summary.get("scenes").unwrap()), 2);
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
            let result = call(&mut server, name, &args);
            assert_eq!((*result.get("isError").unwrap()), true, "{name}");
            assert_ne!(
                result.get("content").unwrap()[0]
                    .get("text")
                    .unwrap()
                    .as_str()
                    .unwrap(),
                ""
            );
        }
    }
}
