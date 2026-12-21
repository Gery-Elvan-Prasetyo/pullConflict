use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use crate::constants::{
    DEFAULT_DATABASE_URL, DEFAULT_FEEDS_PATH, DEFAULT_HTTP_TIMEOUT_SECONDS,
    DEFAULT_MAX_ARTICLE_AGE_HOURS, DEFAULT_MAX_CONCURRENT_FEEDS, DEFAULT_MAX_POSTS_PER_CYCLE,
    DEFAULT_POLL_INTERVAL_MS,
};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct Config {
    pub discord_token: String,
    pub database_url: String,
    pub poll_interval: Duration,
    pub max_posts_per_cycle: usize,
    pub max_article_age_hours: i64,
    pub http_timeout: Duration,
    pub max_concurrent_feeds: usize,
    pub feeds_path: PathBuf,
}

impl Config {
    pub fn from_env() -> AppResult<Self> {
        dotenvy::dotenv().ok();
        Self::from_map(std::env::vars())
    }

    pub fn from_map<I>(vars: I) -> AppResult<Self>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let vars: HashMap<String, String> = vars.into_iter().collect();
        let get = |key: &str| vars.get(key).map(|value| value.trim().to_string());

        let discord_token = get("DISCORD_TOKEN")
            .filter(|token| !token.is_empty())
            .ok_or_else(|| {
                AppError::Config(
                    "DISCORD_TOKEN wajib diisi. Salin .env.example menjadi .env lalu isi token bot."
                        .to_string(),
                )
            })?;

        let database_url = get("DATABASE_URL")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_DATABASE_URL.to_string());

        let poll_ms = parse_number::<u64>(&vars, "POLL_INTERVAL", DEFAULT_POLL_INTERVAL_MS)?;
        if poll_ms < 60_000 {
            return Err(AppError::Config(
                "POLL_INTERVAL minimal 60000 ms (1 menit).".to_string(),
            ));
        }

        let max_posts =
            parse_number::<usize>(&vars, "MAX_POSTS_PER_CYCLE", DEFAULT_MAX_POSTS_PER_CYCLE)?;
        if max_posts == 0 {
            return Err(AppError::Config(
                "MAX_POSTS_PER_CYCLE minimal 1.".to_string(),
            ));
        }

        let max_age = parse_number::<i64>(
            &vars,
            "MAX_ARTICLE_AGE_HOURS",
            DEFAULT_MAX_ARTICLE_AGE_HOURS,
        )?;
        if max_age <= 0 {
            return Err(AppError::Config(
                "MAX_ARTICLE_AGE_HOURS harus lebih besar dari 0.".to_string(),
            ));
        }

        let timeout =
            parse_number::<u64>(&vars, "HTTP_TIMEOUT_SECONDS", DEFAULT_HTTP_TIMEOUT_SECONDS)?;
        if timeout == 0 {
            return Err(AppError::Config(
                "HTTP_TIMEOUT_SECONDS minimal 1.".to_string(),
            ));
        }

        let concurrency =
            parse_number::<usize>(&vars, "MAX_CONCURRENT_FEEDS", DEFAULT_MAX_CONCURRENT_FEEDS)?;
        if concurrency == 0 {
            return Err(AppError::Config(
                "MAX_CONCURRENT_FEEDS minimal 1.".to_string(),
            ));
        }

        let feeds_path = get("FEEDS_PATH")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_FEEDS_PATH.to_string())
            .into();

        Ok(Self {
            discord_token,
            database_url,
            poll_interval: Duration::from_millis(poll_ms),
            max_posts_per_cycle: max_posts,
            max_article_age_hours: max_age,
            http_timeout: Duration::from_secs(timeout),
            max_concurrent_feeds: concurrency,
            feeds_path,
        })
    }
}

fn parse_number<T>(vars: &HashMap<String, String>, key: &str, default: T) -> AppResult<T>
where
    T: std::str::FromStr + Copy,
{
    match vars
        .get(key)
        .map(|value| value.trim())
        .filter(|v| !v.is_empty())
    {
        Some(raw) => raw
            .parse::<T>()
            .map_err(|_| AppError::Config(format!("{key} harus berupa angka, bukan '{raw}'."))),
        None => Ok(default),
    }
}
