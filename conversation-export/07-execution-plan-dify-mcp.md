# Prometheus Platform Vision — Part 7: Execution Plan, dify-kb-mcp & Knowledge Infrastructure
## Session: 2026-03-26 | Source: Claude Project — travisjames.ai

---

## The Critical Path

The silo problem (Claude Projects, Claude Cowork, Claude Code all disconnected) is
the critical path. Everything else has dependencies on solving it.

**The Dify Rust MCP server (dify-kb-mcp) is the keystone.**
- Claude Code context continuity depends on it
- Claude Cowork knowledge access depends on it
- Publishing pipeline depends on it
- Twin knowledge base depends on it
- The compounding loop depends on it

**Status as of 2026-03-26:** COMPLETE. Binary installed at `/usr/local/bin/dify-kb-mcp`.

---

## dify-kb-mcp: What Was Built

**6 MCP tools:**

| Tool | Type | Purpose |
|---|---|---|
| `dify_list_knowledge_bases` | Read | Discover available KBs |
| `dify_search` | Read | Semantic/keyword search across one or all KBs (parallel) |
| `dify_list_documents` | Read | Browse documents with pagination |
| `dify_get_document_segments` | Read | Read full document chunks |
| `dify_add_document` | **Write** | Ingest new text (conversation exports, logs, drafts) |
| `dify_add_segment` | **Write** | Append chunk to existing document |

**Two transport modes:**
- `stdio` — Claude Desktop, Claude Code (default, active now)
- `--http` — Streamable HTTP MCP (2025-03-26 spec), for Claude Cowork + Docker

**Config location:** `/Users/gqadonis/Projects/openai-export/kb_mcp_server/config.toml`

---

## Knowledge Base Architecture

```
dify-pro.prometheusags.ai

KBs to create in Dify:
  openai-conversations     EXISTING — ChatGPT research corpus
  vision-and-strategy      NEW — Prometheus platform vision, brand OS, mission
  architecture-and-technical NEW — Flint stack, UAR, digital twin arch
  content-pipeline         NEW — Articles, drafts, audience feedback
  build-log                NEW — Decisions, session exports, sprint logs
```

**To activate new KBs:**
1. Create each dataset in Dify at https://dify-pro.prometheusags.ai
2. Copy the UUID from Dify
3. Replace the placeholder in `/Users/gqadonis/Projects/openai-export/kb_mcp_server/config.toml`
4. Restart Claude Desktop to pick up the new config

---

## Bridging the Claude Project Silo

Claude Projects are isolated — rich context but no external access.
The bridge workflow:

```
After each significant Claude Project session:
  1. Export conversation transcript
  2. Use dify_add_document to ingest into build-log KB
     (name: "session-YYYY-MM-DD-topic.md")
  3. KB is updated — now searchable from Claude Code + Claude Cowork

Long term (when ATAgent PDS client built):
  Every session → signed action record → syncs to PDS automatically
  → queryable by any tool via MCP
```

**This conversation's export:** 7 thematic documents covering:
1. Flint Platform Architecture (pgforge, Flint Gate, Kratos)
2. Flint Realtime (6 channel types including WebRTC + AI Voice)
3. Prometheus Decentralized Execution Layer (LiveKit, CRDT, gossip, swarm routing)
4. ATAgent Protocol, DIDs, VCs, Kaia (commerce + social graph)
5. Digital Twins & Human Wisdom Scaling (fidelity, escalation, compounding)
6. Mission Alignment (travisjames.ai, KnowMe, Prometheus AGS)
7. This execution plan document

---

## Claude Code Integration Pattern

```bash
# In every Claude Code session, start with:
# "Search vision-and-strategy KB for context on what we're building"
# Then Claude Code knows:
#   - Architectural decisions already made
#   - Brand voice to use in generated content
#   - DID hierarchy design, PMPO loop, UAR architecture
#   - All decisions from this conversation

# Every code artifact produced can be logged back:
dify_add_segment(
  kb_name: "build-log",
  document_id: "<sprint-doc-id>",
  content: "Implemented X: [decision + code]",
  keywords: ["rust", "axum", "uar"]
)
```

---

## Claude Cowork Integration Pattern

Once KBs are created and HTTP mode is running:

```
Publishing pipeline:
  "Draft a LinkedIn post about [topic] using content-pipeline KB
   for voice consistency, then open LinkedIn and publish it"

Research ingestion:
  "Browse this paper, extract insights relevant to the Prometheus ATAgent protocol,
   add to architecture-and-technical KB with metadata"

Build coordination:
  "Check build-log KB for sprint status,
   open relevant GitHub repos, report blockers"
```

**HTTP mode startup for Cowork:**
```bash
DIFY_KB_MCP_CONFIG=/Users/gqadonis/Projects/openai-export/kb_mcp_server/config.toml \
  dify-kb-mcp --http --port 3456
```

---

## Docker Deployment (When Ready)

```bash
cd /Users/gqadonis/Projects/prometheus/dify-kb-mcp
mkdir -p config
cp /Users/gqadonis/Projects/openai-export/kb_mcp_server/config.toml config/

# Build + start
docker compose up -d

# Health check
curl http://localhost:3456/health
```

Exposes port 3456. Mount `./config:/app/config:ro` — credentials never baked into image.

---

## Phased Execution Timeline

**Week 1-2: Knowledge Foundation (NOW)**
- [x] dify-kb-mcp complete, installed, signed
- [x] config.toml updated with KB taxonomy
- [x] Dockerfile + docker-compose.yaml created
- [x] This conversation exported as 7 thematic documents
- [ ] Create 4 new KBs in Dify, update config.toml with real UUIDs
- [ ] Ingest conversation export into vision-and-strategy + build-log KBs
- [ ] Migrate ChatGPT corpus into architecture-and-technical KB

**Week 3-4: Communication Infrastructure**
- [ ] Content pipeline automation (Claude Code + dify-kb-mcp)
- [ ] Posts 1-2 written and published
- [ ] Dify MCP server open-sourced on GitHub
- [ ] travisjames.ai blog live

**Week 5-6: Hybrid App + Market Presence**
- [ ] gen_ui_core Sprint 1 (DID + Dify client + local Surreal Memory)
- [ ] Posts 3-4 published
- [ ] know-me.tools landing page live with waitlist
- [ ] LinkedIn article (Post 2 adapted)

**Week 7-8: First Enterprise Motion**
- [ ] gen_ui_core Sprint 2 (ATAgent PDS + CRDT + UAR lite)
- [ ] Post 5 — KnowMe founding story
- [ ] First Prometheus AGS enterprise conversation
- [ ] KnowMe waitlist target: 100+ signups

**Week 9-12: Experience and Data**
- [ ] KnowMe alpha: 10 users building first twins
- [ ] Kaia prototype: fidelity measurement on own twin
- [ ] prom-lanes first release
- [ ] First Prometheus AGS paid engagement

---

## The Compounding Loop

```
Every piece of content → back into KB
Every code decision   → back into KB
Every user conversation → back into KB
Every escalation from your twin → annotation → KB improvement
The system gets smarter as you use it.
That is the proof of concept running in public.
```
