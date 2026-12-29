fn main() -> std::io::Result<()> {
    zexium_session::load_plugins();
    if let Some(saved) = zexium_audio::plugin_settings::load_from_disk() {
        zexium_audio::plugin_registry::init_from_cache(
            saved.cached_catalog,
            &saved.disabled_plugin_ids,
        );
    }
    zexium_mcp::McpServer::new(zexium_session::Workspace::beside_executable()).serve_stdio()
}
