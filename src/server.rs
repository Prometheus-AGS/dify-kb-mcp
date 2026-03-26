//! MCP ServerHandler implementation — exposes 6 tools over stdio or HTTP+SSE.

use std::sync::Arc;

use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    model::*,
    service::RequestContext,
};
use serde_json::{Map, Value, json};

use crate::{config::Config, dify::DifyClient};
use futures::future::join_all;

// ─── Server struct ────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct DifyKbServer {
    config: Arc<Config>,
    client: Arc<DifyClient>,
}

impl DifyKbServer {
    pub fn new(config: Config) -> Self {
        let client = DifyClient::new(
            config.dify.base_url.clone(),
            config.dify.api_key.clone(),
        );
        Self {
            config: Arc::new(config),
            client: Arc::new(client),
        }
    }
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

/// Build a JSON Schema object map from a serde_json::Value.
fn schema(v: Value) -> Arc<Map<String, Value>> {
    Arc::new(v.as_object().expect("schema must be an object").clone())
}

/// Extract a string argument from the tool call arguments map.
fn arg_str<'a>(args: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str())
}

fn arg_u32(args: &Map<String, Value>, key: &str, default: u32) -> u32 {
    args.get(key)
        .and_then(|v| v.as_u64())
        .map(|n| n as u32)
        .unwrap_or(default)
}

fn arg_f64(args: &Map<String, Value>, key: &str) -> Option<f64> {
    args.get(key).and_then(|v| v.as_f64())
}

/// Wrap text as a successful tool result.
fn ok_text(text: impl Into<String>) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::success(vec![Content::text(text)]))
}

/// Wrap an error message as an is_error tool result (not a protocol error —
/// lets the LLM read and act on the message).
fn err_text(text: impl Into<String>) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::error(vec![Content::text(text)]))
}

/// Format a Unix timestamp as a human-readable date.
fn fmt_ts(ts: Option<i64>) -> String {
    ts.map(|t| {
        chrono::DateTime::from_timestamp(t, 0)
            .map(|dt| dt.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| t.to_string())
    })
    .unwrap_or_else(|| "—".to_string())
}

// ─── Tool definitions ─────────────────────────────────────────────────────────

fn make_tool(
    name: &'static str,
    description: &'static str,
    schema_val: Value,
    title: &str,
) -> Tool {
    Tool::new(name, description, schema(schema_val)).with_annotations(
        ToolAnnotations::from_raw(
            Some(title.to_string()),
            Some(true),  // read_only_hint
            Some(false), // destructive_hint
            Some(true),  // idempotent_hint
            Some(true),  // open_world_hint
        ),
    )
}

fn tools() -> Vec<Tool> {
    vec![
        // ── 1. List knowledge bases ──────────────────────────────────────────
        make_tool(
            "dify_list_knowledge_bases",
            "List all configured Dify knowledge bases with metadata (document \
             count, word count, description). Call this first to discover what \
             knowledge bases are available before searching or listing documents.",
            json!({
                "type": "object",
                "properties": {
                    "response_format": {
                        "type": "string",
                        "enum": ["markdown", "json"],
                        "default": "markdown",
                        "description": "'markdown' for readable output, 'json' for structured data"
                    }
                },
                "required": []
            }),
            "List Knowledge Bases",
        ),

        // ── 2. Search ────────────────────────────────────────────────────────
        make_tool(
            "dify_search",
            "Search one or all configured Dify knowledge bases using semantic \
             (meaning-based) or keyword search. Returns ranked results with \
             relevance scores and source document names. Omit kb_name to search \
             across all knowledge bases simultaneously.",
            json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search query (e.g. 'Flutter state management patterns', \
                                        'Kubernetes AKS deployment errors')",
                        "minLength": 1
                    },
                    "kb_name": {
                        "type": "string",
                        "description": "Name of a specific knowledge base to search. \
                                        Omit to search all configured knowledge bases."
                    },
                    "top_k": {
                        "type": "integer",
                        "description": "Number of results to return per knowledge base (default: 5, max: 20)",
                        "minimum": 1,
                        "maximum": 20,
                        "default": 5
                    },
                    "search_method": {
                        "type": "string",
                        "enum": ["semantic_search", "keyword_search", "full_text_search"],
                        "default": "semantic_search",
                        "description": "'semantic_search' for natural language queries (best default), \
                                        'keyword_search' for exact term matching, \
                                        'full_text_search' for broad text matching"
                    },
                    "score_threshold": {
                        "type": "number",
                        "description": "Minimum relevance score 0.0-1.0. Omit to return all results.",
                        "minimum": 0.0,
                        "maximum": 1.0
                    },
                    "response_format": {
                        "type": "string",
                        "enum": ["markdown", "json"],
                        "default": "markdown",
                        "description": "Output format for results"
                    }
                },
                "required": ["query"]
            }),
            "Search Knowledge Bases",
        ),

        // ── 3. List documents ────────────────────────────────────────────────
        make_tool(
            "dify_list_documents",
            "List and browse documents stored in a specific Dify knowledge base, \
             with optional keyword filtering by document name and pagination. \
             Returns document IDs needed for dify_get_document_segments.",
            json!({
                "type": "object",
                "properties": {
                    "kb_name": {
                        "type": "string",
                        "description": "Name of the knowledge base (from dify_list_knowledge_bases)"
                    },
                    "keyword": {
                        "type": "string",
                        "description": "Optional keyword to filter documents by name"
                    },
                    "page": {
                        "type": "integer",
                        "description": "Page number for pagination (default: 1)",
                        "minimum": 1,
                        "default": 1
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Documents per page (default: 20, max: 100)",
                        "minimum": 1,
                        "maximum": 100,
                        "default": 20
                    }
                },
                "required": ["kb_name"]
            }),
            "List Documents",
        ),

        // ── 4. Get document segments ─────────────────────────────────────────
        make_tool(
            "dify_get_document_segments",
            "Retrieve the text chunks (segments) of a specific document in a \
             Dify knowledge base. Use this after finding a document via \
             dify_list_documents or from a dify_search result to read its \
             full content.",
            json!({
                "type": "object",
                "properties": {
                    "kb_name": {
                        "type": "string",
                        "description": "Name of the knowledge base containing the document"
                    },
                    "document_id": {
                        "type": "string",
                        "description": "Document UUID (from dify_list_documents or search results)"
                    },
                    "keyword": {
                        "type": "string",
                        "description": "Optional keyword to filter segments by content"
                    },
                    "page": {
                        "type": "integer",
                        "description": "Page number for pagination (default: 1)",
                        "minimum": 1,
                        "default": 1
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Segments per page (default: 20, max: 100)",
                        "minimum": 1,
                        "maximum": 100,
                        "default": 20
                    }
                },
                "required": ["kb_name", "document_id"]
            }),
            "Get Document Segments",
        ),

        // ── 5. Add document ──────────────────────────────────────────────────
        Tool::new(
            "dify_add_document",
            "Create a new text document in a Dify knowledge base. Use this to \
             ingest conversation exports, build logs, content drafts, or any \
             text artifact into the knowledge base for future retrieval. \
             Returns the new document ID.",
            schema(json!({
                "type": "object",
                "properties": {
                    "kb_name": {
                        "type": "string",
                        "description": "Name of the target knowledge base"
                    },
                    "name": {
                        "type": "string",
                        "description": "Document title (e.g. 'openclaw-vision-2026-03.md')"
                    },
                    "text": {
                        "type": "string",
                        "description": "Full text content to index. Markdown supported."
                    },
                    "metadata": {
                        "type": "object",
                        "description": "Optional key-value metadata tags (e.g. source, date, domain)"
                    }
                },
                "required": ["kb_name", "name", "text"]
            })),
        ).with_annotations(ToolAnnotations::from_raw(
            Some("Add Document".to_string()),
            Some(false), // not read-only
            Some(false), // not destructive
            Some(false), // not idempotent
            Some(false),
        )),

        // ── 6. Add segment ───────────────────────────────────────────────────
        Tool::new(
            "dify_add_segment",
            "Append a new text segment (chunk) to an existing document in a \
             Dify knowledge base. Use this to incrementally grow a document — \
             e.g. adding new log entries, conversation turns, or annotations \
             without re-uploading the whole document.",
            schema(json!({
                "type": "object",
                "properties": {
                    "kb_name": {
                        "type": "string",
                        "description": "Name of the knowledge base"
                    },
                    "document_id": {
                        "type": "string",
                        "description": "Target document UUID"
                    },
                    "content": {
                        "type": "string",
                        "description": "Text content of the new segment"
                    },
                    "keywords": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional keyword tags to improve retrieval"
                    }
                },
                "required": ["kb_name", "document_id", "content"]
            })),
        ).with_annotations(ToolAnnotations::from_raw(
            Some("Add Segment".to_string()),
            Some(false),
            Some(false),
            Some(false),
            Some(false),
        )),
    ]
}

// ─── Tool handlers ────────────────────────────────────────────────────────────

impl DifyKbServer {
    async fn handle_list_knowledge_bases(
        &self,
        args: &Map<String, Value>,
    ) -> Result<CallToolResult, McpError> {
        let fmt = arg_str(args, "response_format").unwrap_or("markdown");
        let kbs = &self.config.knowledge_bases;

        if kbs.is_empty() {
            return err_text(
                "No knowledge bases configured. Add [[knowledge_bases]] entries to config.toml.",
            );
        }

        // Attempt to enrich with live counts from Dify API (best-effort).
        let live = self.client.list_datasets(1, 100).await.ok();

        if fmt == "json" {
            let items: Vec<Value> = kbs
                .iter()
                .map(|kb| {
                    let live_info = live.as_ref().and_then(|r| {
                        r.data.iter().find(|d| d.id == kb.dataset_id)
                    });
                    json!({
                        "name": kb.name,
                        "dataset_id": kb.dataset_id,
                        "description": kb.description,
                        "document_count": live_info.and_then(|d| d.document_count),
                        "word_count":     live_info.and_then(|d| d.word_count),
                        "updated_at":     live_info.map(|d| fmt_ts(d.updated_at)),
                    })
                })
                .collect();
            return ok_text(serde_json::to_string_pretty(&items).unwrap());
        }

        // Markdown
        let mut lines = vec![
            "# Configured Dify Knowledge Bases".to_string(),
            String::new(),
            format!("**Total:** {} knowledge base(s)", kbs.len()),
            String::new(),
        ];

        for kb in kbs {
            let live_info = live.as_ref().and_then(|r| {
                r.data.iter().find(|d| d.id == kb.dataset_id)
            });

            lines.push(format!("## {}", kb.name));
            lines.push(format!("- **Dataset ID:** `{}`", kb.dataset_id));
            if let Some(desc) = &kb.description {
                lines.push(format!("- **Description:** {desc}"));
            }
            if let Some(li) = live_info {
                if let Some(n) = li.document_count {
                    lines.push(format!("- **Documents:** {n}"));
                }
                if let Some(w) = li.word_count {
                    lines.push(format!("- **Words:** {}", fmt_words(w)));
                }
                lines.push(format!("- **Last updated:** {}", fmt_ts(li.updated_at)));
            }
            lines.push(String::new());
        }

        ok_text(lines.join("\n"))
    }

    async fn handle_search(
        &self,
        args: &Map<String, Value>,
    ) -> Result<CallToolResult, McpError> {
        let query = match arg_str(args, "query") {
            Some(q) if !q.trim().is_empty() => q,
            _ => return err_text("Error: 'query' parameter is required and cannot be empty."),
        };
        let top_k = arg_u32(args, "top_k", 5).min(20).max(1);
        let method = arg_str(args, "search_method").unwrap_or("semantic_search");
        let score_threshold = arg_f64(args, "score_threshold");
        let fmt = arg_str(args, "response_format").unwrap_or("markdown");
        let kb_filter = arg_str(args, "kb_name");

        // Select which KBs to search
        let targets: Vec<_> = match kb_filter {
            Some(name) => {
                match self.config.find_kb(name) {
                    Some(kb) => vec![kb.clone()],
                    None => {
                        return err_text(format!(
                            "Error: knowledge base '{name}' not found in config. \
                             Available: {}",
                            self.config
                                .knowledge_bases
                                .iter()
                                .map(|k| k.name.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                }
            }
            None => self.config.knowledge_bases.clone(),
        };

        if targets.is_empty() {
            return err_text("No knowledge bases configured.");
        }

        // Search each KB in parallel
        let search_futures: Vec<_> = targets
            .iter()
            .map(|kb| {
                let client = Arc::clone(&self.client);
                let dataset_id = kb.dataset_id.clone();
                let kb_name = kb.name.clone();
                let query = query.to_string();
                let method = method.to_string();
                async move {
                    let result = client
                        .search(&dataset_id, &query, top_k, &method, score_threshold)
                        .await;
                    (kb_name, result)
                }
            })
            .collect();

        let raw_results = join_all(search_futures).await;

        let mut all_results: Vec<(String, Vec<crate::dify::SearchRecord>)> = Vec::new();
        let mut errors: Vec<String> = Vec::new();

        for (kb_name, result) in raw_results {
            match result {
                Ok(resp) => all_results.push((kb_name, resp.records)),
                Err(e) => errors.push(format!("'{kb_name}': {e}")),
            }
        }

        let total_hits: usize = all_results.iter().map(|(_, r)| r.len()).sum();

        if fmt == "json" {
            let output = json!({
                "query": query,
                "total_results": total_hits,
                "knowledge_bases_searched": targets.len(),
                "results": all_results.iter().map(|(kb_name, records)| {
                    json!({
                        "kb_name": kb_name,
                        "count": records.len(),
                        "records": records.iter().map(|r| {
                            json!({
                                "score": r.score,
                                "document_id":   r.segment.document.as_ref().map(|d| &d.id),
                                "document_name": r.segment.document.as_ref().map(|d| &d.name),
                                "segment_id":    &r.segment.id,
                                "word_count":    r.segment.word_count,
                                "content":       &r.segment.content,
                                "keywords":      &r.segment.keywords,
                            })
                        }).collect::<Vec<_>>(),
                    })
                }).collect::<Vec<_>>(),
                "errors": errors,
            });
            return ok_text(serde_json::to_string_pretty(&output).unwrap());
        }

        // Markdown output
        let mut lines = vec![
            format!("# Search Results: \"{}\"", query),
            String::new(),
            format!(
                "**{total_hits}** result(s) across **{}** knowledge base(s)",
                targets.len()
            ),
            String::new(),
        ];

        if total_hits == 0 {
            lines.push("No results found. Try a different query or search method.".to_string());
        }

        for (kb_name, records) in &all_results {
            if records.is_empty() {
                continue;
            }
            lines.push(format!("## Knowledge Base: {kb_name}"));
            lines.push(String::new());

            for (i, rec) in records.iter().enumerate() {
                let doc_name = rec
                    .segment
                    .document
                    .as_ref()
                    .map(|d| d.name.as_str())
                    .unwrap_or("Unknown document");
                let doc_id = rec
                    .segment
                    .document
                    .as_ref()
                    .map(|d| d.id.as_str())
                    .unwrap_or("—");

                lines.push(format!("### Result {} — score {:.4}", i + 1, rec.score));
                lines.push(format!("- **Document:** {doc_name}"));
                lines.push(format!("- **Document ID:** `{doc_id}`"));
                lines.push(format!("- **Segment ID:** `{}`", rec.segment.id));
                if let Some(wc) = rec.segment.word_count {
                    lines.push(format!("- **Words:** {wc}"));
                }
                if let Some(kws) = &rec.segment.keywords {
                    if !kws.is_empty() {
                        lines.push(format!("- **Keywords:** {}", kws.join(", ")));
                    }
                }
                lines.push(String::new());
                lines.push(rec.segment.content.clone());
                lines.push(String::new());
                lines.push("---".to_string());
                lines.push(String::new());
            }
        }

        if !errors.is_empty() {
            lines.push("## Errors".to_string());
            for e in &errors {
                lines.push(format!("- {e}"));
            }
        }

        ok_text(lines.join("\n"))
    }

    async fn handle_list_documents(
        &self,
        args: &Map<String, Value>,
    ) -> Result<CallToolResult, McpError> {
        let kb_name = match arg_str(args, "kb_name") {
            Some(n) => n,
            None => return err_text("Error: 'kb_name' is required."),
        };
        let kb = match self.config.find_kb(kb_name) {
            Some(kb) => kb.clone(),
            None => {
                return err_text(format!(
                    "Error: knowledge base '{kb_name}' not found. Available: {}",
                    self.config
                        .knowledge_bases
                        .iter()
                        .map(|k| k.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        };

        let keyword = arg_str(args, "keyword");
        let page  = arg_u32(args, "page",  1);
        let limit = arg_u32(args, "limit", 20).min(100);

        let result = match self
            .client
            .list_documents(&kb.dataset_id, keyword, page, limit)
            .await
        {
            Ok(r) => r,
            Err(e) => return err_text(format!("Error listing documents: {e}")),
        };

        let mut lines = vec![
            format!("# Documents in \"{}\"", kb.name),
            String::new(),
            format!(
                "**Page {page}** — showing {} of {} total document(s){}",
                result.data.len(),
                result.total,
                if result.has_more { " (more pages available)" } else { "" }
            ),
            String::new(),
        ];

        if result.data.is_empty() {
            lines.push("No documents found.".to_string());
        }

        for doc in &result.data {
            lines.push(format!("## {}", doc.name));
            lines.push(format!("- **Document ID:** `{}`", doc.id));
            if let Some(s) = &doc.display_status {
                lines.push(format!("- **Status:** {s}"));
            }
            if let Some(w) = doc.word_count {
                lines.push(format!("- **Words:** {}", fmt_words(w)));
            }
            if let Some(h) = doc.hit_count {
                lines.push(format!("- **Search hits:** {h}"));
            }
            lines.push(format!("- **Created:** {}", fmt_ts(doc.created_at)));
            lines.push(String::new());
        }

        if result.has_more {
            lines.push(format!(
                "_Use `page: {}` to fetch the next page._",
                page + 1
            ));
        }

        ok_text(lines.join("\n"))
    }

    async fn handle_get_document_segments(
        &self,
        args: &Map<String, Value>,
    ) -> Result<CallToolResult, McpError> {
        let kb_name = match arg_str(args, "kb_name") {
            Some(n) => n,
            None => return err_text("Error: 'kb_name' is required."),
        };
        let document_id = match arg_str(args, "document_id") {
            Some(id) => id,
            None => return err_text("Error: 'document_id' is required."),
        };
        let kb = match self.config.find_kb(kb_name) {
            Some(kb) => kb.clone(),
            None => {
                return err_text(format!(
                    "Error: knowledge base '{kb_name}' not found. Available: {}",
                    self.config
                        .knowledge_bases
                        .iter()
                        .map(|k| k.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        };

        let keyword = arg_str(args, "keyword");
        let page  = arg_u32(args, "page",  1);
        let limit = arg_u32(args, "limit", 20).min(100);

        let result = match self
            .client
            .get_document_segments(&kb.dataset_id, document_id, keyword, page, limit)
            .await
        {
            Ok(r) => r,
            Err(e) => return err_text(format!("Error retrieving segments: {e}")),
        };

        let mut lines = vec![
            format!("# Document Segments"),
            String::new(),
            format!("**KB:** {}  |  **Document ID:** `{document_id}`", kb.name),
            String::new(),
            format!(
                "**Page {page}** — showing {} of {} segment(s){}",
                result.data.len(),
                result.total,
                if result.has_more { " (more pages available)" } else { "" }
            ),
            String::new(),
        ];

        if result.data.is_empty() {
            lines.push("No segments found for this document.".to_string());
        }

        for seg in &result.data {
            let pos = seg.position.map(|p| p.to_string()).unwrap_or_else(|| "?".to_string());
            lines.push(format!("## Segment {} (position {})", seg.id, pos));
            if let Some(w) = seg.word_count {
                lines.push(format!("- **Words:** {w}"));
            }
            if let Some(kws) = &seg.keywords {
                if !kws.is_empty() {
                    lines.push(format!("- **Keywords:** {}", kws.join(", ")));
                }
            }
            lines.push(String::new());
            lines.push(seg.content.clone());
            lines.push(String::new());
            lines.push("---".to_string());
            lines.push(String::new());
        }

        if result.has_more {
            lines.push(format!(
                "_Use `page: {}` to fetch the next page._",
                page + 1
            ));
        }

        ok_text(lines.join("\n"))
    }

    async fn handle_add_document(
        &self,
        args: &Map<String, Value>,
    ) -> Result<CallToolResult, McpError> {
        let kb_name = match arg_str(args, "kb_name") {
            Some(n) => n,
            None => return err_text("Error: 'kb_name' is required."),
        };
        let name = match arg_str(args, "name") {
            Some(n) if !n.trim().is_empty() => n,
            _ => return err_text("Error: 'name' is required and cannot be empty."),
        };
        let text = match arg_str(args, "text") {
            Some(t) if !t.trim().is_empty() => t,
            _ => return err_text("Error: 'text' is required and cannot be empty."),
        };
        let metadata = args.get("metadata").cloned();
        let kb = match self.config.find_kb(kb_name) {
            Some(kb) => kb.clone(),
            None => {
                return err_text(format!(
                    "Error: knowledge base '{kb_name}' not found. Available: {}",
                    self.config
                        .knowledge_bases
                        .iter()
                        .map(|k| k.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        };

        match self.client.create_document_by_text(&kb.dataset_id, name, text, metadata).await {
            Ok(doc) => ok_text(format!(
                "# Document Created\n\n\
                 - **Name:** {}\n\
                 - **Document ID:** `{}`\n\
                 - **KB:** {kb_name}\n\
                 - **Batch:** `{}`\n\
                 - **Status:** {}\n\n\
                 Use `dify_add_segment` with this document ID to append further content.",
                doc.document.name,
                doc.document.id,
                doc.batch,
                doc.document.indexing_status.unwrap_or_else(|| "queued".to_string()),
            )),
            Err(e) => err_text(format!("Error creating document: {e}")),
        }
    }

    async fn handle_add_segment(
        &self,
        args: &Map<String, Value>,
    ) -> Result<CallToolResult, McpError> {
        let kb_name = match arg_str(args, "kb_name") {
            Some(n) => n,
            None => return err_text("Error: 'kb_name' is required."),
        };
        let document_id = match arg_str(args, "document_id") {
            Some(id) => id,
            None => return err_text("Error: 'document_id' is required."),
        };
        let content = match arg_str(args, "content") {
            Some(c) if !c.trim().is_empty() => c,
            _ => return err_text("Error: 'content' is required and cannot be empty."),
        };
        let keywords: Option<Vec<String>> = args
            .get("keywords")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            });

        let kb = match self.config.find_kb(kb_name) {
            Some(kb) => kb.clone(),
            None => {
                return err_text(format!(
                    "Error: knowledge base '{kb_name}' not found. Available: {}",
                    self.config
                        .knowledge_bases
                        .iter()
                        .map(|k| k.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        };

        let segment = crate::dify::NewSegment { content: content.to_string(), keywords };

        match self.client.add_segments(&kb.dataset_id, document_id, vec![segment]).await {
            Ok(result) => {
                let seg = result.data.first();
                ok_text(format!(
                    "# Segment Added\n\n\
                     - **Segment ID:** `{}`\n\
                     - **Document ID:** `{document_id}`\n\
                     - **KB:** {kb_name}\n\
                     - **Status:** {}",
                    seg.map(|s| s.id.as_str()).unwrap_or("unknown"),
                    seg.and_then(|s| s.status.as_deref()).unwrap_or("queued"),
                ))
            }
            Err(e) => err_text(format!("Error adding segment: {e}")),
        }
    }
}

// ─── Formatting helpers ───────────────────────────────────────────────────────

fn fmt_words(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

// ─── ServerHandler impl ───────────────────────────────────────────────────────

impl ServerHandler for DifyKbServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "dify-kb-mcp",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(
                "MCP server for querying and writing Dify knowledge bases. \
                 READ: Start with dify_list_knowledge_bases to discover available KBs, \
                 then dify_search to find content, dify_list_documents to browse, \
                 and dify_get_document_segments to read full document chunks. \
                 WRITE: Use dify_add_document to ingest new text (conversations, logs, \
                 articles) and dify_add_segment to append to existing documents.",
            )
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let args = request.arguments.unwrap_or_default();

        match request.name.as_ref() {
            "dify_list_knowledge_bases"   => self.handle_list_knowledge_bases(&args).await,
            "dify_search"                 => self.handle_search(&args).await,
            "dify_list_documents"         => self.handle_list_documents(&args).await,
            "dify_get_document_segments"  => self.handle_get_document_segments(&args).await,
            "dify_add_document"           => self.handle_add_document(&args).await,
            "dify_add_segment"            => self.handle_add_segment(&args).await,
            other => err_text(format!(
                "Error: unknown tool '{other}'. Available: \
                 dify_list_knowledge_bases, dify_search, \
                 dify_list_documents, dify_get_document_segments, \
                 dify_add_document, dify_add_segment"
            )),
        }
    }
}
