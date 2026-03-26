# dify-kb-mcp

Rust MCP server for reading and writing [Dify](https://dify.ai) knowledge bases.
Exposes 6 tools over **stdio** (Claude Desktop, Claude Code) or **Streamable HTTP**
(Claude Cowork, remote MCP clients, any HTTP-capable tool).

## Tools

| Tool | Type | Description |
|------|------|-------------|
| `dify_list_knowledge_bases` | Read | List all configured KBs with metadata |
| `dify_search` | Read | Semantic or keyword search across one or all KBs |
| `dify_list_documents` | Read | Browse documents in a KB with pagination |
| `dify_get_document_segments` | Read | Read full chunks of a specific document |
| `dify_add_document` | **Write** | Ingest new text into a KB (conversations, logs, drafts) |
| `dify_add_segment` | **Write** | Append a chunk to an existing document |

---

## Installation

```bash
git clone https://github.com/prometheus-ags/dify-kb-mcp
cd dify-kb-mcp
cargo build --release
# Binary at: ./target/release/dify-kb-mcp
```

---

## Configuration

Copy `config.toml.example` to `config.toml` and fill in your values:

```toml
[dify]
base_url = "https://dify-pro.prometheusags.ai"
api_key  = "dataset-xxxxxxxxxxxxxxxxxxxxxxxxxxxx"

[[knowledge_bases]]
name        = "vision-and-strategy"
dataset_id  = "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
description = "OpenClaw vision, brand OS, product strategy"

[[knowledge_bases]]
name        = "architecture-and-technical"
dataset_id  = "yyyyyyyy-yyyy-yyyy-yyyy-yyyyyyyyyyyy"
description = "Flint stack, UAR, digital twin architecture, research corpus"

[[knowledge_bases]]
name        = "content-pipeline"
dataset_id  = "zzzzzzzz-zzzz-zzzz-zzzz-zzzzzzzzzzzz"
description = "Published articles, drafts, audience feedback"

[[knowledge_bases]]
name        = "build-log"
dataset_id  = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"
description = "Decisions, experiment results, session exports"
```

The API key can also be set via environment variable (overrides config.toml):

```bash
export DIFY_API_KEY="dataset-xxxxxxxxxxxxxxxxxxxxxxxxxxxx"
export DIFY_BASE_URL="https://dify-pro.prometheusags.ai"
```

---

## Usage

### stdio mode (Claude Desktop / Claude Code)

```bash
./target/release/dify-kb-mcp
```

Add to Claude Desktop `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "dify-kb": {
      "command": "/path/to/dify-kb-mcp",
      "args": [],
      "env": {
        "DIFY_API_KEY": "dataset-xxxx",
        "DIFY_KB_MCP_CONFIG": "/path/to/config.toml"
      }
    }
  }
}
```

Add to Claude Code `~/.claude.json` under `mcpServers`:

```json
{
  "dify-kb": {
    "command": "/path/to/dify-kb-mcp",
    "args": [],
    "env": {
      "DIFY_API_KEY": "dataset-xxxx"
    }
  }
}
```

### HTTP mode (Claude Cowork / remote clients)

```bash
# Default: 127.0.0.1:3456
./target/release/dify-kb-mcp --http

# Custom host/port
./target/release/dify-kb-mcp --http --host 0.0.0.0 --port 8080

# Via env vars
DIFY_MCP_HOST=0.0.0.0 DIFY_MCP_PORT=8080 ./target/release/dify-kb-mcp --http
```

Endpoints:
- `POST /mcp` — Streamable HTTP MCP (initialize, tool calls, etc.)
- `GET  /mcp` — SSE stream for server-initiated messages (stateful mode)
- `DELETE /mcp` — Terminate session
- `GET  /health` — Health check (returns `ok`)

Configure Claude Cowork to point at `http://localhost:3456/mcp`.

---

## Ingesting a conversation export

```bash
# Export a Claude Project conversation as markdown, then ingest it:
curl -X POST http://localhost:3456/mcp \
  -H "Content-Type: application/json" \
  -d '{
    "jsonrpc": "2.0",
    "method": "tools/call",
    "params": {
      "name": "dify_add_document",
      "arguments": {
        "kb_name": "build-log",
        "name": "openclaw-vision-founding-2026-03.md",
        "text": "< paste markdown here >",
        "metadata": { "source": "claude-project", "date": "2026-03-26" }
      }
    },
    "id": 1
  }'
```

---

## Project

Part of the [Prometheus AGS](https://prometheusags.ai) infrastructure stack.
Maintained by [@travisjames](https://travisjames.ai).
