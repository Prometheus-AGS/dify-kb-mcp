# dify-kb-mcp

An MCP (Model Context Protocol) server that exposes one or more **Dify knowledge bases** as tools any MCP-compatible AI client can call — Claude Desktop, Cursor, VS Code Copilot, and others.

## Tools

| Tool | Description |
|---|---|
| `dify_list_knowledge_bases` | List all configured KBs with live metadata (document count, word count). Call this first. |
| `dify_search` | Semantic or keyword search across one or all KBs. Returns ranked results with scores. |
| `dify_list_documents` | Paginate and filter documents inside a KB. |
| `dify_get_document_segments` | Read the raw text chunks of a specific document. |

## Quick start

### 1. Configure

```bash
cp config.toml.example config.toml
```

Edit `config.toml` — set your Dify instance URL, Dataset API key, and at least one `[[knowledge_bases]]` entry with the dataset UUID from Dify's Knowledge Base settings.

The API key and base URL can also be supplied via environment variables (useful for Docker/CI):

```
DIFY_API_KEY=dataset-xxxx
DIFY_BASE_URL=https://dify-pro.example.com
```

### 2. Run

```bash
./dify-kb-mcp          # reads ./config.toml by default
# or
DIFY_KB_MCP_CONFIG=/path/to/custom.toml ./dify-kb-mcp
```

The server communicates over **stdio** and produces no output on stdout (stdout is reserved for the MCP wire protocol). Startup and error messages go to stderr.

## Adding to Claude Desktop

Add the following to `~/Library/Application Support/Claude/claude_desktop_config.json` (macOS):

```json
{
  "mcpServers": {
    "dify-kb": {
      "command": "/path/to/kb_mcp_server/dify-kb-mcp",
      "env": {
        "DIFY_KB_MCP_CONFIG": "/path/to/kb_mcp_server/config.toml"
      }
    }
  }
}
```

Restart Claude Desktop. The four `dify_*` tools will appear in the tool list.

## Build from source

Requires Rust 1.75+ and Cargo.

```bash
cargo build --release
# binary: target/release/dify-kb-mcp
```

## Configuration reference

```toml
[dify]
base_url = "https://dify-pro.example.com"   # no trailing slash
api_key  = "dataset-..."                    # Dify Dataset API key

[[knowledge_bases]]
name        = "My KB"                            # used as kb_name in tool calls
dataset_id  = "xxxxxxxx-xxxx-xxxx-xxxx-..."      # Dify dataset UUID
description = "Optional human-readable summary"  # shown by dify_list_knowledge_bases

# Repeat [[knowledge_bases]] for each additional dataset.
```

Config file search order:
1. Path in `DIFY_KB_MCP_CONFIG` env var
2. `./config.toml` (next to the binary)
3. `$XDG_CONFIG_HOME/dify-kb-mcp/config.toml` (or `~/.config/dify-kb-mcp/config.toml` on Linux/macOS)
