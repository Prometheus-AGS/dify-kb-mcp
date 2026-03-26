//! dify-kb-mcp — MCP server for querying Dify knowledge bases.
//!
//! Transport modes:
//!   stdio (default) — for Claude Desktop, Claude Code, local MCP clients
//!   http            — for Claude Cowork, remote tools, HTTP-based MCP clients
//!
//! Usage:
//!   dify-kb-mcp                          # stdio mode (default)
//!   dify-kb-mcp --http                   # Streamable HTTP on 127.0.0.1:3456
//!   dify-kb-mcp --http --port 8080       # custom port
//!   DIFY_API_KEY=xxx dify-kb-mcp --http  # env-var key override

mod config;
mod dify;
mod server;

use anyhow::Result;
use clap::Parser;
use rmcp::ServiceExt;
use std::sync::Arc;

#[derive(Parser, Debug)]
#[command(name = "dify-kb-mcp", version, about = "MCP server for Dify knowledge bases")]
struct Cli {
    /// Run as Streamable HTTP server instead of stdio
    #[arg(long)]
    http: bool,

    /// Port for HTTP mode (default: 3456)
    #[arg(long, default_value = "3456", env = "DIFY_MCP_PORT")]
    port: u16,

    /// Bind address for HTTP mode (default: 127.0.0.1)
    #[arg(long, default_value = "127.0.0.1", env = "DIFY_MCP_HOST")]
    host: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    eprintln!("[dify-kb-mcp] starting…");

    let config = config::Config::load().map_err(|e| {
        eprintln!("[dify-kb-mcp] ERROR loading config: {e}");
        e
    })?;

    eprintln!(
        "[dify-kb-mcp] loaded {} knowledge base(s): {}",
        config.knowledge_bases.len(),
        config
            .knowledge_bases
            .iter()
            .map(|kb| kb.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );

    if cli.http {
        run_http(config, &cli.host, cli.port).await
    } else {
        run_stdio(config).await
    }
}

async fn run_stdio(config: config::Config) -> Result<()> {
    use rmcp::transport::stdio;

    eprintln!("[dify-kb-mcp] transport: stdio");

    let service = server::DifyKbServer::new(config);
    let server = service.serve(stdio()).await.map_err(|e| {
        eprintln!("[dify-kb-mcp] ERROR starting stdio server: {e}");
        e
    })?;

    eprintln!("[dify-kb-mcp] ready (stdio).");
    server.waiting().await?;
    Ok(())
}

async fn run_http(config: config::Config, host: &str, port: u16) -> Result<()> {
    use axum::{Router, routing::get};
    use rmcp::transport::streamable_http_server::{
        StreamableHttpServerConfig,
        session::local::LocalSessionManager,
        tower::StreamableHttpService,
    };
    use tower_http::cors::{Any, CorsLayer};

    let addr = format!("{host}:{port}");
    eprintln!("[dify-kb-mcp] transport: Streamable HTTP on http://{addr}");

    let config = Arc::new(config);
    let session_manager = Arc::new(LocalSessionManager::default());
    let mcp_config = StreamableHttpServerConfig::default();

    // StreamableHttpService is a Tower service — route_service mounts it on axum
    let mcp_service = StreamableHttpService::new(
        {
            let config = Arc::clone(&config);
            move || Ok(server::DifyKbServer::new((*config).clone()))
        },
        Arc::clone(&session_manager),
        mcp_config,
    );

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        // Mount on /mcp — handles GET (SSE), POST, DELETE
        .route_service("/mcp", mcp_service)
        .layer(cors);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    eprintln!("[dify-kb-mcp] ready. Endpoints:");
    eprintln!("  /mcp  GET/POST/DELETE  — Streamable HTTP MCP (2025-03-26)");
    eprintln!("  /health               — health check");

    axum::serve(listener, app).await?;
    Ok(())
}
