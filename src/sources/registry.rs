use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct FeedSource {
    pub name: String,
    pub url: String,
    pub category: String,
    pub priority: i64,
    pub enabled: bool,
}

pub fn load(feeds_path: &std::path::Path) -> AppResult<Vec<FeedSource>> {
    let content = std::fs::read_to_string(feeds_path)
        .map_err(|error| AppError::Config(format!("Gagal membaca {feeds_path:?}: {error}")))?;
    let file: FeedsFile = toml::from_str(&content)
        .map_err(|error| AppError::Config(format!("Feeds TOML tidak valid: {error}")))?;
    let feeds = file.feeds;

    let mut names = std::collections::HashSet::new();
    let mut urls = std::collections::HashSet::new();

    let mut sources = Vec::new();
    for feed in feeds {
        let name = feed
            .name
            .ok_or_else(|| AppError::Config("Feed wajib memiliki nama.".to_string()))?;
        if !names.insert(name.clone()) {
            return Err(AppError::Config(format!("Nama feed duplikat: {name}")));
        }
        let url = feed
            .url
            .ok_or_else(|| AppError::Config(format!("Feed {name} wajib memiliki URL.")))?;
        let parsed = url::Url::parse(&url)
            .map_err(|error| AppError::Config(format!("URL feed {name} tidak valid: {error}")))?;
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err(AppError::Config(format!(
                "URL feed {name} harus menggunakan http atau https."
            )));
        }
        if !urls.insert(parsed.to_string()) {
            return Err(AppError::Config(format!("URL feed duplikat: {url}")));
        }

        sources.push(FeedSource {
            name,
            url: parsed.to_string(),
            category: feed.category.unwrap_or_else(|| "Umum".to_string()),
            priority: feed.priority.unwrap_or(0),
            enabled: feed.enabled.unwrap_or(true),
        });
    }

    Ok(sources)
}

pub fn enabled(sources: Vec<FeedSource>) -> Vec<FeedSource> {
    sources
        .into_iter()
        .filter(|source| source.enabled)
        .collect()
}

#[derive(serde::Deserialize)]
struct FeedsFile {
    feeds: Vec<TomlFeed>,
}

#[derive(serde::Deserialize)]
struct TomlFeed {
    name: Option<String>,
    url: Option<String>,
    category: Option<String>,
    priority: Option<i64>,
    enabled: Option<bool>,
}

impl FeedSource {
    pub fn health_display(&self) -> &'static str {
        if !self.enabled {
            "dinonaktifkan"
        } else {
            "aktif"
        }
    }
}
