fn main() -> std::io::Result<()> {
    zexium_mcp::McpServer::new().serve_stdio()
}
