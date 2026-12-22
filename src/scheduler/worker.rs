use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use futures::StreamExt;
use sqlx::{Row, SqlitePool};
use tokio::task::JoinHandle;

use crate::app::AppState;
use crate::database::repositories::{
    RunStats, create_run, finish_run, get_article, guild_locale, insert_article, list_recent,
    record_feed_result, retryable_deliveries, targets_for_category_all,
};
use crate::error::{AppError, AppResult};
use crate::i18n::Locale;
use crate::news::collector::FeedClient;
use crate::news::model::{Article, RawArticle};
use crate::news::parser::parse_feed;
use crate::news::processor::{is_fresh, rank};
use crate::news::publisher::{DiscordSender, SerenitySender, publish_pending};
use crate::news::validator::build_article;
use crate::sources::FeedSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Schedule,
    Manual,
}

impl Trigger {
    fn as_str(self) -> &'static str {
        match self {
            Trigger::Schedule => "schedule",
            Trigger::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CycleReport {
    pub feeds_total: usize,
    pub feeds_ok: usize,
    pub feeds_failed: usize,
    pub discovered: usize,
    pub inserted: usize,
    pub published: usize,
}

pub async fn run_cycle(state: &AppState, trigger: Trigger) -> AppResult<CycleReport> {
    let _guard = state
        .collection_lock
        .try_lock()
        .map_err(|_| AppError::Data("Siklus lain masih berjalan.".to_string()))?;

    let run_id = create_run(&state.pool, trigger.as_str()).await?;
    let result = run_cycle_inner(state).await;

    match &result {
        Ok(report) => {
            finish_run(
                &state.pool,
                run_id,
                "done",
                Some(RunStats {
                    feeds_total: report.feeds_total as i64,
                    feeds_ok: report.feeds_ok as i64,
                    feeds_failed: report.feeds_failed as i64,
                    articles_discovered: report.discovered as i64,
                    articles_new: report.inserted as i64,
                    articles_published: report.published as i64,
                }),
            )
            .await?;
        }
        Err(error) => {
            tracing::error!("Siklus gagal: {error}");
            if let Err(finish_error) = finish_run(&state.pool, run_id, "failed", None).await {
                tracing::warn!("Gagal menandai siklus gagal: {finish_error}");
            }
        }
    }

    result
}

async fn run_cycle_inner(state: &AppState) -> AppResult<CycleReport> {
    let now = Utc::now();
    let client = Arc::new(FeedClient::new(state.config.http_timeout)?);
    let sources: Vec<FeedSource> = state.feeds.as_ref().clone();

    let mut report = CycleReport {
        feeds_total: sources.len(),
        ..CycleReport::default()
    };

    let results: Vec<(FeedSource, AppResult<Vec<RawArticle>>)> = futures::stream::iter(sources)
        .map(|source| {
            let client = Arc::clone(&client);
            async move {
                let result = match client.fetch(&source.url).await {
                    Ok(bytes) => parse_feed(&bytes, &source),
                    Err(error) => Err(error),
                };
                (source, result)
            }
        })
        .buffer_unordered(state.config.max_concurrent_feeds.max(1))
        .collect()
        .await;

    let mut candidates: Vec<(i64, Article)> = Vec::new();
    let mut priorities: HashMap<String, i64> = HashMap::new();
    for feed in state.feeds.iter() {
        priorities.insert(feed.name.clone(), feed.priority);
    }

    for (source, result) in results {
        match result {
            Ok(raw_articles) => {
                report.feeds_ok += 1;
                report.discovered += raw_articles.len();
                let count = raw_articles.len() as i64;
                if let Err(error) =
                    record_feed_result(&state.pool, &source.name, "ok", None, count).await
                {
                    tracing::warn!("Gagal mencatat hasil feed {}: {error}", source.name);
                }

                for raw in raw_articles {
                    let article = match build_article(raw, now) {
                        Ok(article) => article,
                        Err(error) => {
                            tracing::warn!("Artikel dari {} dilewati: {error}", source.name);
                            continue;
                        }
                    };
                    if !is_fresh(&article, now, state.config.max_article_age_hours) {
                        continue;
                    }
                    match insert_article(&state.pool, &article).await {
                        Ok(Some(id)) => {
                            report.inserted += 1;
                            candidates.push((id, article));
                        }
                        Ok(None) => {}
                        Err(error) => {
                            tracing::warn!(
                                "Gagal menyimpan artikel '{}': {error}",
                                article.canonical_url
                            );
                        }
                    }
                }
            }
            Err(error) => {
                report.feeds_failed += 1;
                if let Err(record_error) = record_feed_result(
                    &state.pool,
                    &source.name,
                    "failed",
                    Some(&error.to_string()),
                    0,
                )
                .await
                {
                    tracing::warn!(
                        "Gagal mencatat kegagalan feed {}: {record_error}",
                        source.name
                    );
                }
                tracing::warn!("Feed {} gagal: {}", source.name, error.detailed());
            }
        }
    }

    let ranked_ids: Vec<(i64, Article)> = {
        let by_url: HashMap<String, i64> = candidates
            .iter()
            .map(|(id, article)| (article.canonical_url.clone(), *id))
            .collect();
        let articles: Vec<Article> = candidates.into_iter().map(|(_, article)| article).collect();
        let ranked = rank(articles, &priorities, now, state.config.max_posts_per_cycle);
        ranked
            .into_iter()
            .filter_map(|article| by_url.get(&article.canonical_url).map(|id| (*id, article)))
            .collect()
    };

    let sender = SerenitySender {
        http: Arc::clone(&state.http),
    };

    // Include recent stored articles so subscriptions added after a collection still receive them.
    let mut publish_list = ranked_ids;
    if let Ok(recent) = list_recent(&state.pool, state.config.max_posts_per_cycle as i64).await {
        for stored in recent {
            if publish_list.len() >= state.config.max_posts_per_cycle {
                break;
            }
            if publish_list.iter().any(|(id, _)| *id == stored.id) {
                continue;
            }
            publish_list.push((stored.id, stored.to_article()));
        }
    }

    for (article_id, article) in &publish_list {
        let category = article_category(&state.pool, *article_id).await?;
        let targets = targets_for_category_all(&state.pool, &category).await?;
        let mut delivery_targets = Vec::new();
        for (guild_id, channel_id) in targets {
            if !guild_allows_article(
                &state.pool,
                &guild_id,
                article,
                now,
                state.config.max_article_age_hours,
            )
            .await
            {
                continue;
            }
            delivery_targets.push(crate::news::publisher::DeliveryTarget {
                guild_id,
                channel_id,
            });
        }
        if delivery_targets.is_empty() {
            continue;
        }
        match publish_pending(&sender, &state.pool, *article_id, &delivery_targets).await {
            Ok(sent) => report.published += sent,
            Err(error) => {
                tracing::warn!(
                    "Pengiriman artikel ID {article_id} gagal, akan dicoba ulang: {error}"
                );
            }
        }
    }

    if let Ok(retries) = retryable_deliveries(&state.pool, 10).await {
        for row in retries {
            let article = match get_article(&state.pool, row.article_id).await {
                Ok(Some(stored)) => stored.to_article(),
                Ok(None) => continue,
                Err(error) => {
                    tracing::warn!("Gagal membaca artikel untuk retry: {error}");
                    continue;
                }
            };
            let target = crate::news::publisher::DeliveryTarget {
                guild_id: row.guild_id.clone(),
                channel_id: row.channel_id.clone(),
            };
            let locale = guild_locale(&state.pool, &row.guild_id)
                .await
                .unwrap_or(Locale::Id);
            let embed = crate::news::publisher::build_embed(&article, locale);
            match sender.send_embed(&target.channel_id, &embed).await {
                Ok(message_id) => {
                    crate::database::repositories::mark_delivery_sent(
                        &state.pool,
                        row.delivery_id,
                        &message_id.to_string(),
                    )
                    .await?;
                    report.published += 1;
                }
                Err(error) => {
                    crate::database::repositories::mark_delivery_failed(
                        &state.pool,
                        row.delivery_id,
                        &error.to_string(),
                    )
                    .await?;
                }
            }
        }
    }

    Ok(report)
}

async fn article_category(pool: &SqlitePool, article_id: i64) -> AppResult<String> {
    let row = sqlx::query("SELECT category FROM published_articles WHERE id = ?")
        .bind(article_id)
        .fetch_optional(pool)
        .await?;
    let row = row.ok_or_else(|| AppError::Data(format!("Artikel ID {article_id} hilang.")))?;
    use sqlx::Row;
    Ok(row.try_get::<String, _>("category")?)
}

async fn guild_allows_article(
    pool: &SqlitePool,
    guild_id: &str,
    article: &Article,
    now: chrono::DateTime<chrono::Utc>,
    default_max_age_hours: i64,
) -> bool {
    let row = sqlx::query("SELECT max_article_age_hours FROM guild_settings WHERE guild_id = ?")
        .bind(guild_id)
        .fetch_optional(pool)
        .await;
    let max_age = match row {
        Ok(Some(row)) => row
            .try_get::<Option<i64>, _>("max_article_age_hours")
            .ok()
            .flatten()
            .unwrap_or(default_max_age_hours),
        Ok(None) | Err(_) => default_max_age_hours,
    };
    let published = article.published_at.unwrap_or(article.discovered_at);
    now.signed_duration_since(published).num_hours() <= max_age
}

pub fn spawn(state: Arc<AppState>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(state.config.poll_interval);
        loop {
            if let Err(error) = run_cycle(&state, Trigger::Schedule).await {
                tracing::warn!("Siklus terjadwal dilewati: {error}");
            }
            interval.tick().await;
        }
    })
}
