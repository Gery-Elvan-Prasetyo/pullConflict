use std::sync::Arc;
use std::time::Instant;

use serenity::http::Http;
use sqlx::SqlitePool;
use tokio::sync::Mutex;

use crate::config::Config;
use crate::sources::FeedSource;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub config: Arc<Config>,
    pub feeds: Arc<Vec<FeedSource>>,
    pub http: Arc<Http>,
    pub started_at: Instant,
    pub collection_lock: Arc<Mutex<()>>,
}
