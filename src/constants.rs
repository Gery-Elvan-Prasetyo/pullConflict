pub const BRAND_NAME: &str = "pullConflict";
pub const TAGLINE: &str = "The developer world, pulled together.";
pub const PRIMARY_COLOR: u32 = 0x5865F2;
pub const SECONDARY_COLOR: u32 = 0x171923;
pub const FOOTER: &str = "pullConflict • The developer world, pulled together.";
pub const USER_AGENT: &str = concat!("pullConflict/", env!("CARGO_PKG_VERSION"));

pub const DEFAULT_POLL_INTERVAL_MS: u64 = 3_600_000;
pub const DEFAULT_MAX_POSTS_PER_CYCLE: usize = 5;
pub const DEFAULT_MAX_ARTICLE_AGE_HOURS: i64 = 72;
pub const DEFAULT_HTTP_TIMEOUT_SECONDS: u64 = 15;
pub const DEFAULT_MAX_CONCURRENT_FEEDS: usize = 5;
pub const DEFAULT_DATABASE_URL: &str = "sqlite://data/pullconflict.db";
pub const DEFAULT_FEEDS_PATH: &str = "config/feeds.toml";

pub const MAX_EMBED_TITLE: usize = 256;
pub const MAX_EMBED_DESCRIPTION: usize = 2048;
pub const MAX_EMBED_FIELD: usize = 1024;
// Discord's hard limit is 6000 characters across all embeds in one message.
// Keep a small margin for API counting differences.
pub const MAX_MESSAGE_EMBED_CHARS: usize = 5900;
pub const MAX_RETRY_ATTEMPTS: u32 = 3;
pub const MAX_FUTURE_SKEW_HOURS: i64 = 24;
pub const MAX_RETRY_DELIVERIES_PER_CYCLE: usize = 10;
