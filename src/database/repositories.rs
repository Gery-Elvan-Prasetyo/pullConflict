use chrono::{DateTime, Utc};
use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};
use crate::i18n::Locale;
use crate::news::model::Article;
use crate::sources::FeedSource;

#[derive(Debug, Clone)]
pub struct DeliveryRow {
    pub delivery_id: i64,
    pub article_id: i64,
    pub guild_id: String,
    pub channel_id: String,
    pub state: String,
    pub attempts: i64,
    pub last_error: Option<String>,
    pub discord_message_id: Option<String>,
    pub sent_at: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct SourceSummary {
    pub total: i64,
    pub ok: i64,
    pub failed: i64,
    pub discovered_count: i64,
}

#[derive(Debug, Clone)]
pub struct SubscriptionRow {
    pub guild_id: String,
    pub channel_id: String,
    pub categories: Vec<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct StoredArticle {
    pub id: i64,
    pub guid: Option<String>,
    pub canonical_url: String,
    pub title: String,
    pub description: String,
    pub source_name: String,
    pub source_url: String,
    pub category: String,
    pub published_at: Option<String>,
    pub published_at_estimated: bool,
    pub discovered_at: String,
    pub content_hash: String,
}

impl StoredArticle {
    pub fn to_article(&self) -> Article {
        let published_at = self
            .published_at
            .as_deref()
            .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
            .map(|value| value.with_timezone(&Utc));
        let discovered_at = DateTime::parse_from_rfc3339(&self.discovered_at)
            .map(|value| value.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        Article {
            guid: self.guid.clone(),
            canonical_url: self.canonical_url.clone(),
            title: self.title.clone(),
            description: self.description.clone(),
            source_name: self.source_name.clone(),
            source_url: self.source_url.clone(),
            category: self.category.clone(),
            published_at,
            published_at_estimated: self.published_at_estimated,
            discovered_at,
            content_hash: self.content_hash.clone(),
        }
    }
}

pub async fn upsert_sources(pool: &SqlitePool, sources: &[FeedSource]) -> AppResult<()> {
    let mut transaction = pool.begin().await?;

    for source in sources {
        sqlx::query(
            "INSERT INTO news_sources (name, url, category, priority, enabled, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, datetime('now'), datetime('now'))
             ON CONFLICT(name) DO UPDATE SET
               url = excluded.url,
               category = excluded.category,
               priority = excluded.priority,
               enabled = excluded.enabled,
               updated_at = datetime('now')",
        )
        .bind(&source.name)
        .bind(&source.url)
        .bind(&source.category)
        .bind(source.priority)
        .bind(source.enabled)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;
    Ok(())
}

pub async fn record_feed_result(
    pool: &SqlitePool,
    source_name: &str,
    status: &str,
    error: Option<&str>,
    discovered_count: i64,
) -> AppResult<()> {
    let is_ok = status == "ok";
    let health = if is_ok { "ok" } else { "failed" };
    let consecutive_failures = if is_ok { 0 } else { 1 };

    sqlx::query(
        "UPDATE news_sources
         SET last_attempted_at = datetime('now'),
             last_success_at = CASE WHEN ? THEN datetime('now') ELSE last_success_at END,
             last_error = CASE WHEN ? THEN NULL ELSE ? END,
             discovered_count = discovered_count + ?,
             consecutive_failures = ?,
             health = ?,
             updated_at = datetime('now')
         WHERE name = ?",
    )
    .bind(is_ok)
    .bind(is_ok)
    .bind(error)
    .bind(discovered_count)
    .bind(consecutive_failures)
    .bind(health)
    .bind(source_name)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn insert_article(pool: &SqlitePool, article: &Article) -> AppResult<Option<i64>> {
    let result = sqlx::query(
        "INSERT INTO published_articles
         (guid, canonical_url, title, description, source_name, source_url, category,
          published_at, published_at_estimated, discovered_at, content_hash, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, datetime('now'), datetime('now'))",
    )
    .bind(&article.guid)
    .bind(&article.canonical_url)
    .bind(&article.title)
    .bind(&article.description)
    .bind(&article.source_name)
    .bind(&article.source_url)
    .bind(&article.category)
    .bind(article.published_at.map(|dt| dt.to_rfc3339()))
    .bind(article.published_at_estimated as i64)
    .bind(article.discovered_at.to_rfc3339())
    .bind(&article.content_hash)
    .execute(pool)
    .await;

    match result {
        Ok(result) => Ok(Some(result.last_insert_rowid())),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => Ok(None),
        Err(error) => Err(AppError::from(error)),
    }
}

fn stored_article_from_row(row: &sqlx::sqlite::SqliteRow) -> AppResult<StoredArticle> {
    Ok(StoredArticle {
        id: row.try_get::<i64, _>("id")?,
        guid: row.try_get::<Option<String>, _>("guid")?,
        canonical_url: row.try_get::<String, _>("canonical_url")?,
        title: row.try_get::<String, _>("title")?,
        description: row.try_get::<String, _>("description")?,
        source_name: row.try_get::<String, _>("source_name")?,
        source_url: row.try_get::<String, _>("source_url")?,
        category: row.try_get::<String, _>("category")?,
        published_at: row.try_get::<Option<String>, _>("published_at")?,
        published_at_estimated: row.try_get::<i64, _>("published_at_estimated")? == 1,
        discovered_at: row.try_get::<String, _>("discovered_at")?,
        content_hash: row.try_get::<String, _>("content_hash")?,
    })
}

pub async fn list_recent(pool: &SqlitePool, limit: i64) -> AppResult<Vec<StoredArticle>> {
    let rows = sqlx::query(
        "SELECT id, guid, canonical_url, title, description, source_name, source_url,
                category, published_at, published_at_estimated, discovered_at, content_hash
         FROM published_articles ORDER BY discovered_at DESC LIMIT ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    rows.iter().map(stored_article_from_row).collect()
}

pub async fn get_article(pool: &SqlitePool, article_id: i64) -> AppResult<Option<StoredArticle>> {
    let row = sqlx::query(
        "SELECT id, guid, canonical_url, title, description, source_name, source_url,
                category, published_at, published_at_estimated, discovered_at, content_hash
         FROM published_articles WHERE id = ?",
    )
    .bind(article_id)
    .fetch_optional(pool)
    .await?;

    match row {
        Some(row) => Ok(Some(stored_article_from_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn feed_summary(pool: &SqlitePool) -> AppResult<SourceSummary> {
    let row = sqlx::query(
        "SELECT
           COUNT(*) AS total,
           COALESCE(SUM(CASE WHEN health = 'ok' THEN 1 ELSE 0 END), 0) AS ok,
           COALESCE(SUM(CASE WHEN health = 'failed' THEN 1 ELSE 0 END), 0) AS failed,
           COALESCE(SUM(discovered_count), 0) AS discovered_count
         FROM news_sources",
    )
    .fetch_one(pool)
    .await?;

    Ok(SourceSummary {
        total: row.try_get::<i64, _>("total")?,
        ok: row.try_get::<i64, _>("ok")?,
        failed: row.try_get::<i64, _>("failed")?,
        discovered_count: row.try_get::<i64, _>("discovered_count")?,
    })
}

pub async fn create_run(pool: &SqlitePool, trigger: &str) -> AppResult<i64> {
    let row = sqlx::query(
        "INSERT INTO collection_runs (started_at, status, trigger)
         VALUES (datetime('now'), 'running', ?)
         RETURNING id",
    )
    .bind(trigger)
    .fetch_one(pool)
    .await?;

    Ok(row.try_get::<i64, _>("id")?)
}

pub struct RunStats {
    pub feeds_total: i64,
    pub feeds_ok: i64,
    pub feeds_failed: i64,
    pub articles_discovered: i64,
    pub articles_new: i64,
    pub articles_published: i64,
}

pub async fn finish_run(
    pool: &SqlitePool,
    run_id: i64,
    status: &str,
    stats: Option<RunStats>,
) -> AppResult<()> {
    let (
        feeds_total,
        feeds_ok,
        feeds_failed,
        articles_discovered,
        articles_new,
        articles_published,
    ) = stats.map_or((0, 0, 0, 0, 0, 0), |s| {
        (
            s.feeds_total,
            s.feeds_ok,
            s.feeds_failed,
            s.articles_discovered,
            s.articles_new,
            s.articles_published,
        )
    });

    sqlx::query(
        "UPDATE collection_runs
         SET finished_at = datetime('now'),
             status = ?,
             feeds_total = ?,
             feeds_ok = ?,
             feeds_failed = ?,
             articles_discovered = ?,
             articles_new = ?,
             articles_published = ?
         WHERE id = ?",
    )
    .bind(status)
    .bind(feeds_total)
    .bind(feeds_ok)
    .bind(feeds_failed)
    .bind(articles_discovered)
    .bind(articles_new)
    .bind(articles_published)
    .bind(run_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn ensure_delivery(
    pool: &SqlitePool,
    article_id: i64,
    guild_id: &str,
    channel_id: &str,
) -> AppResult<i64> {
    sqlx::query(
        "INSERT INTO article_deliveries (article_id, guild_id, channel_id, state, updated_at)
         VALUES (?, ?, ?, 'pending', datetime('now'))
         ON CONFLICT(article_id, guild_id, channel_id) DO NOTHING",
    )
    .bind(article_id)
    .bind(guild_id)
    .bind(channel_id)
    .execute(pool)
    .await?;

    let row = sqlx::query(
        "SELECT id FROM article_deliveries WHERE article_id = ? AND guild_id = ? AND channel_id = ?",
    )
    .bind(article_id)
    .bind(guild_id)
    .bind(channel_id)
    .fetch_one(pool)
    .await?;

    Ok(row.try_get::<i64, _>("id")?)
}

async fn delivery_from_row(row: &sqlx::sqlite::SqliteRow) -> AppResult<DeliveryRow> {
    Ok(DeliveryRow {
        delivery_id: row.try_get::<i64, _>("id")?,
        article_id: row.try_get::<i64, _>("article_id")?,
        guild_id: row.try_get::<String, _>("guild_id")?,
        channel_id: row.try_get::<String, _>("channel_id")?,
        state: row.try_get::<String, _>("state")?,
        attempts: row.try_get::<i64, _>("attempts")?,
        last_error: row.try_get::<Option<String>, _>("last_error")?,
        discord_message_id: row.try_get::<Option<String>, _>("discord_message_id")?,
        sent_at: row.try_get::<Option<String>, _>("sent_at")?,
        updated_at: row.try_get::<String, _>("updated_at")?,
    })
}

pub async fn delivery_by_id(pool: &SqlitePool, delivery_id: i64) -> AppResult<DeliveryRow> {
    let row = sqlx::query(
        "SELECT id, article_id, guild_id, channel_id, state, attempts, last_error,
                discord_message_id, sent_at, updated_at
         FROM article_deliveries WHERE id = ?",
    )
    .bind(delivery_id)
    .fetch_one(pool)
    .await?;

    delivery_from_row(&row).await
}

pub async fn mark_delivery_sent(
    pool: &SqlitePool,
    delivery_id: i64,
    message_id: &str,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE article_deliveries
         SET state = 'published',
             attempts = attempts + 1,
             discord_message_id = ?,
             sent_at = datetime('now'),
             updated_at = datetime('now')
         WHERE id = ? AND state <> 'published'",
    )
    .bind(message_id)
    .bind(delivery_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn mark_delivery_failed(
    pool: &SqlitePool,
    delivery_id: i64,
    error: &str,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE article_deliveries
         SET state = 'failed',
             attempts = attempts + 1,
             last_error = ?,
             updated_at = datetime('now')
         WHERE id = ? AND state <> 'published'",
    )
    .bind(error)
    .bind(delivery_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn retryable_deliveries(pool: &SqlitePool, limit: i64) -> AppResult<Vec<DeliveryRow>> {
    let rows = sqlx::query(
        "SELECT id, article_id, guild_id, channel_id, state, attempts, last_error,
                discord_message_id, sent_at, updated_at
         FROM article_deliveries
         WHERE state IN ('pending', 'failed') AND attempts < 3
         ORDER BY updated_at ASC
         LIMIT ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let mut deliveries = Vec::with_capacity(rows.len());
    for row in &rows {
        deliveries.push(delivery_from_row(row).await?);
    }
    Ok(deliveries)
}

pub async fn upsert_guild_settings(
    pool: &SqlitePool,
    guild_id: &str,
    max_article_age_hours: Option<i64>,
    max_posts_per_cycle: Option<i64>,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO guild_settings (guild_id, locale, created_at, updated_at)
         VALUES (?, 'id', datetime('now'), datetime('now'))
         ON CONFLICT(guild_id) DO UPDATE SET updated_at = datetime('now')",
    )
    .bind(guild_id)
    .execute(pool)
    .await?;

    if let Some(age) = max_article_age_hours {
        sqlx::query(
            "UPDATE guild_settings SET max_article_age_hours = ?, updated_at = datetime('now')
             WHERE guild_id = ?",
        )
        .bind(age)
        .bind(guild_id)
        .execute(pool)
        .await?;
    }
    if let Some(posts) = max_posts_per_cycle {
        sqlx::query(
            "UPDATE guild_settings SET max_posts_per_cycle = ?, updated_at = datetime('now')
             WHERE guild_id = ?",
        )
        .bind(posts)
        .bind(guild_id)
        .execute(pool)
        .await?;
    }

    Ok(())
}

pub async fn guild_locale(pool: &SqlitePool, guild_id: &str) -> AppResult<Locale> {
    let row = sqlx::query("SELECT locale FROM guild_settings WHERE guild_id = ?")
        .bind(guild_id)
        .fetch_optional(pool)
        .await?;
    let code: Option<String> = match row {
        Some(row) => row.try_get("locale").ok(),
        None => None,
    };
    Ok(code.as_deref().map(Locale::from_code).unwrap_or(Locale::Id))
}

pub async fn set_guild_locale(pool: &SqlitePool, guild_id: &str, locale: Locale) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO guild_settings (guild_id, locale, created_at, updated_at)
         VALUES (?, ?, datetime('now'), datetime('now'))
         ON CONFLICT(guild_id) DO UPDATE SET
           locale = excluded.locale,
           updated_at = datetime('now')",
    )
    .bind(guild_id)
    .bind(locale.code())
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn add_subscription(
    pool: &SqlitePool,
    guild_id: &str,
    channel_id: &str,
    categories: &[&str],
) -> AppResult<()> {
    let categories_json =
        serde_json::to_string(&categories.to_vec()).unwrap_or_else(|_| "[]".to_string());
    sqlx::query(
        "INSERT INTO channel_subscriptions (guild_id, channel_id, categories, created_at)
         VALUES (?, ?, ?, datetime('now'))
         ON CONFLICT(guild_id, channel_id) DO UPDATE SET
           categories = excluded.categories,
           enabled = 1",
    )
    .bind(guild_id)
    .bind(channel_id)
    .bind(categories_json)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn subscriptions_for(
    pool: &SqlitePool,
    guild_id: &str,
) -> AppResult<Vec<SubscriptionRow>> {
    let rows = sqlx::query(
        "SELECT guild_id, channel_id, categories, enabled FROM channel_subscriptions
         WHERE guild_id = ? AND enabled = 1",
    )
    .bind(guild_id)
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|row| {
            let categories_text: String = row.try_get::<String, _>("categories")?;
            let categories: Vec<String> =
                serde_json::from_str(&categories_text).unwrap_or_default();
            Ok(SubscriptionRow {
                guild_id: row.try_get::<String, _>("guild_id")?,
                channel_id: row.try_get::<String, _>("channel_id")?,
                categories,
                enabled: row.try_get::<i64, _>("enabled")? == 1,
            })
        })
        .collect()
}

pub async fn targets_for_category(
    pool: &SqlitePool,
    guild_id: &str,
    category: &str,
) -> AppResult<Vec<String>> {
    let rows = sqlx::query(
        "SELECT channel_id FROM channel_subscriptions
         WHERE guild_id = ? AND enabled = 1
           AND (
             json_array_length(categories) = 0
             OR EXISTS (
               SELECT 1 FROM json_each(channel_subscriptions.categories) WHERE value = ?
             )
           )",
    )
    .bind(guild_id)
    .bind(category)
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|row| Ok(row.try_get::<String, _>("channel_id")?))
        .collect()
}

pub async fn targets_for_category_all(
    pool: &SqlitePool,
    category: &str,
) -> AppResult<Vec<(String, String)>> {
    let rows = sqlx::query(
        "SELECT s.guild_id, s.channel_id FROM channel_subscriptions s
         WHERE s.enabled = 1
           AND NOT EXISTS (
             SELECT 1 FROM guild_settings g WHERE g.guild_id = s.guild_id AND g.enabled = 0
           )
           AND (
             json_array_length(s.categories) = 0 OR EXISTS (
               SELECT 1 FROM json_each(s.categories) WHERE value = ?
             )
           )",
    )
    .bind(category)
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|row| {
            Ok((
                row.try_get::<String, _>("guild_id")?,
                row.try_get::<String, _>("channel_id")?,
            ))
        })
        .collect()
}

pub async fn remove_subscription(
    pool: &SqlitePool,
    guild_id: &str,
    channel_id: &str,
) -> AppResult<()> {
    sqlx::query("DELETE FROM channel_subscriptions WHERE guild_id = ? AND channel_id = ?")
        .bind(guild_id)
        .bind(channel_id)
        .execute(pool)
        .await?;

    Ok(())
}
