#!/usr/bin/env python3
"""
Ingest conversation export documents into Dify via dify-kb-mcp HTTP endpoint.
Run after dify-kb-mcp is started in --http mode.
"""
import json, pathlib, sys, urllib.request, urllib.error

MCP_URL    = "http://127.0.0.1:3457/mcp"
KB_NAME    = "openai-conversations"
EXPORT_DIR = pathlib.Path("/Users/gqadonis/Projects/prometheus/dify-kb-mcp/conversation-export")

SESSION_ID = None   # set after initialize

def mcp_post(payload: dict) -> tuple[dict, dict]:
    """Returns (parsed_result, response_headers_dict)."""
    headers = {
        "Content-Type": "application/json",
        "Accept": "application/json, text/event-stream",
    }
    if SESSION_ID:
        headers["Mcp-Session-Id"] = SESSION_ID

    data = json.dumps(payload).encode()
    req  = urllib.request.Request(MCP_URL, data=data, headers=headers, method="POST")
    with urllib.request.urlopen(req, timeout=60) as resp:
        raw      = resp.read().decode()
        resp_hdrs = dict(resp.headers)

    # Streamable HTTP: response may be SSE lines or plain JSON
    for line in raw.splitlines():
        line = line.strip()
        if line.startswith("data:"):
            line = line[5:].strip()
        if line.startswith("{"):
            return json.loads(line), resp_hdrs
    return {"raw": raw}, resp_hdrs

def initialize() -> None:
    global SESSION_ID
    result, hdrs = mcp_post({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": {"name": "ingest-script", "version": "1.0"}
        }
    })
    # Grab session ID from response headers (case-insensitive)
    for k, v in hdrs.items():
        if k.lower() == "mcp-session-id":
            SESSION_ID = v
            break
    print(f"  Protocol: {result.get('result', {}).get('protocolVersion', '?')}")
    print(f"  Session ID: {SESSION_ID or '(none — stateless mode)'}")

    # Send initialized notification
    mcp_post({
        "jsonrpc": "2.0", "method": "notifications/initialized", "params": {}
    })

def call_tool(name: str, arguments: dict, msg_id: int) -> dict:
    result, _ = mcp_post({
        "jsonrpc": "2.0", "id": msg_id, "method": "tools/call",
        "params": {"name": name, "arguments": arguments}
    })
    return result

def ingest_file(path: pathlib.Path, msg_id: int) -> dict:
    text     = path.read_text(encoding="utf-8")
    doc_name = path.name
    print(f"  [{msg_id-1}/7] {doc_name} ({len(text):,} chars)...")
    return call_tool("dify_add_document", {
        "kb_name": KB_NAME,
        "name":    doc_name,
        "text":    text,
        "metadata": {
            "source":  "claude-project-export",
            "session": "openclaw-vision-2026-03-26",
            "series":  "openclaw-vision-founding"
        }
    }, msg_id)

def main():
    files = sorted(EXPORT_DIR.glob("*.md"))
    if not files:
        print("No .md files found in export directory.")
        sys.exit(1)

    print(f"Ingesting {len(files)} documents → KB: '{KB_NAME}'")
    print("Initializing MCP session...")
    initialize()

    results = []
    for i, f in enumerate(files, start=2):
        try:
            result  = ingest_file(f, i)
            content = result.get("result", {}).get("content", [{}])
            text    = content[0].get("text", str(result)) if content else str(result)
            # Grab document ID from response text
            doc_id  = None
            for line in text.splitlines():
                if "Document ID" in line:
                    doc_id = line.split("`")[1] if "`" in line else line
            print(f"    ✓ doc_id={doc_id or '?'}")
            results.append({"file": f.name, "ok": True, "doc_id": doc_id})
        except urllib.error.HTTPError as e:
            body = e.read().decode()[:300]
            print(f"    ✗ HTTP {e.code}: {body}")
            results.append({"file": f.name, "ok": False, "error": f"HTTP {e.code}"})
        except Exception as e:
            print(f"    ✗ {e}")
            results.append({"file": f.name, "ok": False, "error": str(e)})

    ok = sum(1 for r in results if r["ok"])
    print(f"\n{'✓' if ok == len(results) else '!'} {ok}/{len(results)} documents ingested.")
    if ok < len(results):
        print("Failed:", [r["file"] for r in results if not r["ok"]])

if __name__ == "__main__":
    main()
