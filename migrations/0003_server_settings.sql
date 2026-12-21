CREATE TABLE guild_settings (
    guild_id TEXT PRIMARY KEY,
    locale TEXT NOT NULL DEFAULT 'id',
    max_article_age_hours INTEGER,
    max_posts_per_cycle INTEGER,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE channel_subscriptions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    categories TEXT NOT NULL DEFAULT '[]',
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    UNIQUE (guild_id, channel_id)
);

CREATE INDEX idx_subscriptions_guild ON channel_subscriptions (guild_id, enabled);

CREATE TABLE article_deliveries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    article_id INTEGER NOT NULL REFERENCES published_articles (id) ON DELETE CASCADE,
    guild_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending'
        CHECK (state IN ('pending', 'sending', 'published', 'failed')),
    attempts INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    discord_message_id TEXT,
    sent_at TEXT,
    updated_at TEXT NOT NULL,
    UNIQUE (article_id, guild_id, channel_id)
);

CREATE INDEX idx_deliveries_state ON article_deliveries (state, updated_at);

CREATE TABLE collection_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    status TEXT NOT NULL DEFAULT 'running',
    trigger TEXT NOT NULL DEFAULT 'schedule',
    feeds_total INTEGER NOT NULL DEFAULT 0,
    feeds_ok INTEGER NOT NULL DEFAULT 0,
    feeds_failed INTEGER NOT NULL DEFAULT 0,
    articles_discovered INTEGER NOT NULL DEFAULT 0,
    articles_new INTEGER NOT NULL DEFAULT 0,
    articles_published INTEGER NOT NULL DEFAULT 0,
    error TEXT
);
