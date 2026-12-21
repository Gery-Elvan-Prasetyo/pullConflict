CREATE TABLE published_articles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    guid TEXT,
    canonical_url TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    source_name TEXT NOT NULL,
    source_url TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL,
    published_at TEXT,
    published_at_estimated INTEGER NOT NULL DEFAULT 0,
    discovered_at TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_articles_source_guid
    ON published_articles (source_name, guid)
    WHERE guid IS NOT NULL;

CREATE INDEX idx_articles_discovered ON published_articles (discovered_at DESC);
CREATE INDEX idx_articles_source ON published_articles (source_name);
