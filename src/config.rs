//! Configuration loading from config.toml with env-var overrides.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::PathBuf;

/// Top-level configuration.
#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub dify: DifyConfig,
    pub knowledge_bases: Vec<KnowledgeBaseConfig>,
}

/// Connection settings for the Dify instance.
#[derive(Debug, Deserialize, Clone)]
pub struct DifyConfig {
    /// Base URL of your Dify instance (e.g. https://dify-pro.example.com)
    pub base_url: String,
    /// Dataset API key (starts with "dataset-")
    pub api_key: String,
}

/// A single knowledge base entry.
#[derive(Debug, Deserialize, Clone)]
pub struct KnowledgeBaseConfig {
    /// Short name used to reference this KB in tool calls.
    pub name: String,
    /// The Dify dataset UUID for this knowledge base.
    pub dataset_id: String,
    /// Human-readable description shown in dify_list_knowledge_bases.
    pub description: Option<String>,
}

impl Config {
    /// Load configuration from the first config.toml found, then apply env overrides.
    pub fn load() -> Result<Self> {
        let candidates: Vec<PathBuf> = vec![
            // 1. Explicit env var path
            std::env::var("DIFY_KB_MCP_CONFIG")
                .ok()
                .map(PathBuf::from)
                .unwrap_or_default(),
            // 2. Next to the binary
            PathBuf::from("config.toml"),
            // 3. XDG config dir
            dirs_next::config_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("dify-kb-mcp/config.toml"),
        ];

        let config_str = candidates
            .iter()
            .filter(|p| !p.as_os_str().is_empty() && p.exists())
            .find_map(|p| std::fs::read_to_string(p).ok())
            .with_context(|| {
                format!(
                    "No config.toml found. Looked in: {}",
                    candidates
                        .iter()
                        .filter(|p| !p.as_os_str().is_empty())
                        .map(|p| p.display().to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?;

        let mut config: Config =
            toml::from_str(&config_str).context("Failed to parse config.toml")?;

        // Env overrides — useful for secrets in CI / Docker
        if let Ok(key) = std::env::var("DIFY_API_KEY") {
            config.dify.api_key = key;
        }
        if let Ok(url) = std::env::var("DIFY_BASE_URL") {
            config.dify.base_url = url;
        }

        Ok(config)
    }

    /// Look up a knowledge base by name (case-insensitive).
    pub fn find_kb(&self, name: &str) -> Option<&KnowledgeBaseConfig> {
        self.knowledge_bases
            .iter()
            .find(|kb| kb.name.eq_ignore_ascii_case(name))
    }
}
