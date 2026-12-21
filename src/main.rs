use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;

use pullconflict::app::AppState;
use pullconflict::bot::client::start;
use pullconflict::config::Config;
use pullconflict::database::{connect, migrate};
use pullconflict::error::AppResult;
use pullconflict::sources::registry::{enabled, load};
use serenity::http::Http;

#[tokio::main]
async fn main() -> AppResult<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env()?;
    let pool = connect(&config.database_url).await?;
    migrate(&pool).await?;
    let feeds = load(&config.feeds_path)?;
    let feeds = enabled(feeds);
    tracing::info!(
        "Sumber feed tersedia: {} ({} aktif)",
        feeds.len(),
        feeds.iter().filter(|feed| feed.enabled).count()
    );

    let http = Arc::new(Http::new(&config.discord_token));
    let state = AppState {
        pool,
        config: Arc::new(config),
        feeds: Arc::new(feeds),
        http,
        started_at: Instant::now(),
        collection_lock: Arc::new(Mutex::new(())),
    };

    start(state).await
}
