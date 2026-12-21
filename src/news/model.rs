use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct RawArticle {
    pub guid: Option<String>,
    pub title: String,
    pub url: String,
    pub description: String,
    pub source_name: String,
    pub source_url: String,
    pub category: String,
    pub published_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Article {
    pub guid: Option<String>,
    pub canonical_url: String,
    pub title: String,
    pub description: String,
    pub source_name: String,
    pub source_url: String,
    pub category: String,
    pub published_at: Option<DateTime<Utc>>,
    pub published_at_estimated: bool,
    pub discovered_at: DateTime<Utc>,
    pub content_hash: String,
}

impl Article {
    pub fn identity(&self) -> String {
        self.guid
            .clone()
            .filter(|guid| !guid.trim().is_empty())
            .unwrap_or_else(|| self.canonical_url.clone())
    }
}
