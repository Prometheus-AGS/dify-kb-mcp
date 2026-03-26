//! Async Dify Knowledge Base API client.

#![allow(dead_code)] // fields kept for future use / serialization completeness

use anyhow::{Context, Result};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

// ─── Client ─────────────────────────────────────────────────────────────────

pub struct DifyClient {
    client: Client,
    base_url: String,
    api_key: String,
}

impl Clone for DifyClient {
    fn clone(&self) -> Self {
        Self {
            client: self.client.clone(),
            base_url: self.base_url.clone(),
            api_key: self.api_key.clone(),
        }
    }
}

impl DifyClient {
    pub fn new(base_url: impl Into<String>, api_key: impl Into<String>) -> Self {
        Self {
            client: Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .expect("failed to build reqwest client"),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key: api_key.into(),
        }
    }

    fn auth_header(&self) -> String {
        format!("Bearer {}", self.api_key)
    }

    async fn check_response(&self, resp: reqwest::Response) -> Result<reqwest::Response> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let body = resp.text().await.unwrap_or_default();
        match status {
            StatusCode::UNAUTHORIZED => anyhow::bail!(
                "Dify API authentication failed (401). Check your api_key in config.toml."
            ),
            StatusCode::NOT_FOUND => anyhow::bail!(
                "Dify resource not found (404). Check your dataset_id values. Body: {body}"
            ),
            StatusCode::TOO_MANY_REQUESTS => anyhow::bail!(
                "Dify rate limit exceeded (429). Slow down requests."
            ),
            _ => anyhow::bail!("Dify API error {status}: {body}"),
        }
    }
}

// ─── Response types ──────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct Dataset {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub document_count: Option<i64>,
    pub word_count: Option<i64>,
    pub app_count: Option<i64>,
    pub updated_at: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct PagedResponse<T> {
    pub data: Vec<T>,
    pub has_more: bool,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

#[derive(Debug, Deserialize)]
pub struct Document {
    pub id: String,
    pub name: String,
    pub word_count: Option<i64>,
    pub hit_count: Option<i64>,
    pub indexing_status: Option<String>,
    pub display_status: Option<String>,
    pub created_at: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct Segment {
    pub id: String,
    pub content: String,
    pub position: Option<i64>,
    pub word_count: Option<i64>,
    pub hit_count: Option<i64>,
    pub keywords: Option<Vec<String>>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchSegment {
    pub id: String,
    pub content: String,
    pub word_count: Option<i64>,
    pub keywords: Option<Vec<String>>,
    pub document: Option<SearchDocument>,
}

#[derive(Debug, Deserialize)]
pub struct SearchDocument {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct SearchRecord {
    pub segment: SearchSegment,
    pub score: f64,
}

#[derive(Debug, Deserialize)]
pub struct SearchResponse {
    pub query: Option<Value>,
    pub records: Vec<SearchRecord>,
}

// ─── Write response types ────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreatedDocument {
    pub document: DocumentInfo,
    pub batch: String,
}

#[derive(Debug, Deserialize)]
pub struct DocumentInfo {
    pub id: String,
    pub name: String,
    pub indexing_status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatedSegments {
    pub data: Vec<SegmentInfo>,
    pub doc_form: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SegmentInfo {
    pub id: String,
    pub content: String,
    pub status: Option<String>,
}

// ─── Request types ───────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
struct RetrievalModel {
    search_method: String,
    reranking_enable: bool,
    top_k: u32,
    score_threshold_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    score_threshold: Option<f64>,
}

#[derive(Debug, Serialize)]
struct SearchRequest<'a> {
    query: &'a str,
    retrieval_model: RetrievalModel,
}

// ─── API methods ─────────────────────────────────────────────────────────────

impl DifyClient {
    /// List datasets (knowledge bases) on this Dify instance.
    pub async fn list_datasets(
        &self,
        page: u32,
        limit: u32,
    ) -> Result<PagedResponse<Dataset>> {
        let url = format!("{}/v1/datasets", self.base_url);
        let resp = self
            .client
            .get(&url)
            .header("Authorization", self.auth_header())
            .query(&[("page", page), ("limit", limit)])
            .send()
            .await
            .context("network error calling /datasets")?;
        let resp = self.check_response(resp).await?;
        resp.json().await.context("failed to parse /datasets response")
    }

    /// List documents in a dataset with optional keyword filter and pagination.
    pub async fn list_documents(
        &self,
        dataset_id: &str,
        keyword: Option<&str>,
        page: u32,
        limit: u32,
    ) -> Result<PagedResponse<Document>> {
        let url = format!("{}/v1/datasets/{}/documents", self.base_url, dataset_id);
        let mut query: Vec<(&str, String)> = vec![
            ("page", page.to_string()),
            ("limit", limit.to_string()),
        ];
        if let Some(kw) = keyword {
            query.push(("keyword", kw.to_string()));
        }
        let resp = self
            .client
            .get(&url)
            .header("Authorization", self.auth_header())
            .query(&query)
            .send()
            .await
            .context("network error calling /documents")?;
        let resp = self.check_response(resp).await?;
        resp.json()
            .await
            .context("failed to parse /documents response")
    }

    /// Get text segments of a specific document with optional keyword filter.
    pub async fn get_document_segments(
        &self,
        dataset_id: &str,
        document_id: &str,
        keyword: Option<&str>,
        page: u32,
        limit: u32,
    ) -> Result<PagedResponse<Segment>> {
        let url = format!(
            "{}/v1/datasets/{}/documents/{}/segments",
            self.base_url, dataset_id, document_id
        );
        let mut query: Vec<(&str, String)> = vec![
            ("page", page.to_string()),
            ("limit", limit.to_string()),
            ("status", "completed".to_string()),
        ];
        if let Some(kw) = keyword {
            query.push(("keyword", kw.to_string()));
        }
        let resp = self
            .client
            .get(&url)
            .header("Authorization", self.auth_header())
            .query(&query)
            .send()
            .await
            .context("network error calling /segments")?;
        let resp = self.check_response(resp).await?;
        resp.json()
            .await
            .context("failed to parse /segments response")
    }

    /// Perform a semantic or keyword search against a dataset.
    pub async fn search(
        &self,
        dataset_id: &str,
        query: &str,
        top_k: u32,
        search_method: &str,
        score_threshold: Option<f64>,
    ) -> Result<SearchResponse> {
        let url = format!("{}/v1/datasets/{}/retrieve", self.base_url, dataset_id);
        let body = SearchRequest {
            query,
            retrieval_model: RetrievalModel {
                search_method: search_method.to_string(),
                reranking_enable: false,
                top_k,
                score_threshold_enabled: score_threshold.is_some(),
                score_threshold,
            },
        };
        let resp = self
            .client
            .post(&url)
            .header("Authorization", self.auth_header())
            .json(&body)
            .send()
            .await
            .context("network error calling /retrieve")?;
        let resp = self.check_response(resp).await?;
        resp.json()
            .await
            .context("failed to parse /retrieve response")
    }

    /// Create a new document in a dataset from raw text.
    pub async fn create_document_by_text(
        &self,
        dataset_id: &str,
        name: &str,
        text: &str,
        metadata: Option<serde_json::Value>,
    ) -> Result<CreatedDocument> {
        let url = format!(
            "{}/v1/datasets/{}/document/create_by_text",
            self.base_url, dataset_id
        );
        let mut body = serde_json::json!({
            "name": name,
            "text": text,
            "indexing_technique": "high_quality",
            "process_rule": { "mode": "automatic" }
        });
        if let Some(meta) = metadata {
            body["doc_metadata"] = meta;
        }
        let resp = self
            .client
            .post(&url)
            .header("Authorization", self.auth_header())
            .json(&body)
            .send()
            .await
            .context("network error calling /document/create_by_text")?;
        let resp = self.check_response(resp).await?;
        resp.json()
            .await
            .context("failed to parse create_document response")
    }

    /// Append one or more segments to an existing document.
    pub async fn add_segments(
        &self,
        dataset_id: &str,
        document_id: &str,
        segments: Vec<NewSegment>,
    ) -> Result<CreatedSegments> {
        let url = format!(
            "{}/v1/datasets/{}/documents/{}/segments",
            self.base_url, dataset_id, document_id
        );
        let body = serde_json::json!({ "segments": segments });
        let resp = self
            .client
            .post(&url)
            .header("Authorization", self.auth_header())
            .json(&body)
            .send()
            .await
            .context("network error calling /segments POST")?;
        let resp = self.check_response(resp).await?;
        resp.json()
            .await
            .context("failed to parse add_segments response")
    }
}

// ─── Write request helpers ───────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct NewSegment {
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<String>>,
}
