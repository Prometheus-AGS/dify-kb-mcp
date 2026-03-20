//! dify-kb-mcp — MCP server for querying Dify knowledge bases.
//!
//! Reads config.toml (or $DIFY_KB_MCP_CONFIG) and exposes 4 tools over stdio:
//!   • dify_list_knowledge_bases
//!   • dify_search
//!   • dify_list_documents
//!   • dify_get_document_segments

mod config;
mod dify;
mod server;

use anyhow::Result;
use rmcp::{ServiceExt, transport::stdio};

#[tokio::main]
async fn main() -> Result<()> {
    // Log to stderr only — stdout is reserved for the MCP wire protocol.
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

    let service = server::DifyKbServer::new(config);

    let server = service.serve(stdio()).await.map_err(|e| {
        eprintln!("[dify-kb-mcp] ERROR starting server: {e}");
        e
    })?;

    eprintln!("[dify-kb-mcp] ready.");
    server.waiting().await?;

    Ok(())
}
