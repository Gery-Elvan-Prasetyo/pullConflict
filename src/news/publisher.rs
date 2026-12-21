use std::future::Future;
use std::sync::Arc;

use serenity::builder::{CreateEmbed, CreateEmbedFooter, CreateMessage};
use serenity::http::Http;
use sqlx::{Row, SqlitePool};

use crate::constants::{FOOTER, MAX_EMBED_FIELD, MAX_EMBED_TITLE, PRIMARY_COLOR};
use crate::database::repositories::{
    ensure_delivery, get_article, mark_delivery_failed, mark_delivery_sent,
};
use crate::error::{AppError, AppResult};
use crate::news::model::Article;
use crate::utils::formatting::{embed_description, format_id, truncate_chars};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryTarget {
    pub guild_id: String,
    pub channel_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedContent {
    pub title: String,
    pub url: String,
    pub description: String,
    pub color: u32,
    pub category: String,
    pub source: String,
    pub date: String,
    pub footer: String,
}

pub trait DiscordSender: Send + Sync {
    fn send_embed(
        &self,
        channel_id: &str,
        embed: &CreateEmbed,
    ) -> impl Future<Output = AppResult<u64>> + Send;
}

pub struct SerenitySender {
    pub http: Arc<Http>,
}

impl DiscordSender for SerenitySender {
    async fn send_embed(&self, channel_id: &str, embed: &CreateEmbed) -> AppResult<u64> {
        let id: u64 = channel_id
            .trim()
            .parse()
            .map_err(|_| AppError::Data(format!("ID channel Discord tidak valid: {channel_id}")))?;
        let channel_id = serenity::model::id::ChannelId::new(id);
        let message = channel_id
            .send_message(
                self.http.as_ref(),
                CreateMessage::new().embed(embed.clone()),
            )
            .await?;
        Ok(message.id.get())
    }
}

pub fn embed_content(article: &Article) -> EmbedContent {
    let date = if article.published_at_estimated {
        format!("Ditemukan {}", format_id(article.discovered_at))
    } else {
        article
            .published_at
            .map(format_id)
            .unwrap_or_else(|| format!("Ditemukan {}", format_id(article.discovered_at)))
    };

    EmbedContent {
        title: truncate_chars(&article.title, MAX_EMBED_TITLE),
        url: article.canonical_url.clone(),
        description: embed_description(article),
        color: PRIMARY_COLOR,
        category: article.category.clone(),
        source: article.source_name.clone(),
        date,
        footer: FOOTER.to_string(),
    }
}

pub fn build_embed(article: &Article) -> CreateEmbed {
    content_to_embed(&embed_content(article))
}

pub fn content_to_embed(content: &EmbedContent) -> CreateEmbed {
    CreateEmbed::default()
        .title(content.title.clone())
        .url(content.url.clone())
        .description(content.description.clone())
        .color(content.color)
        .field(
            "Kategori",
            truncate_chars(&content.category, MAX_EMBED_FIELD),
            true,
        )
        .field(
            "Sumber",
            truncate_chars(&content.source, MAX_EMBED_FIELD),
            true,
        )
        .field(
            "Tanggal",
            truncate_chars(&content.date, MAX_EMBED_FIELD),
            true,
        )
        .footer(CreateEmbedFooter::new(&content.footer))
}

pub async fn publish_pending<S: DiscordSender>(
    sender: &S,
    pool: &SqlitePool,
    article_id: i64,
    targets: &[DeliveryTarget],
) -> AppResult<usize> {
    let stored = get_article(pool, article_id)
        .await?
        .ok_or_else(|| AppError::Data(format!("Artikel ID {article_id} tidak ditemukan.")))?;
    let embed = build_embed(&stored.to_article());
    let mut sent = 0;

    for target in targets {
        let delivery_id =
            ensure_delivery(pool, article_id, &target.guild_id, &target.channel_id).await?;
        let row = sqlx::query("SELECT state FROM article_deliveries WHERE id = ?")
            .bind(delivery_id)
            .fetch_one(pool)
            .await?;
        let state: String = row.try_get("state")?;
        if state == "published" {
            continue;
        }

        match sender.send_embed(&target.channel_id, &embed).await {
            Ok(message_id) => {
                mark_delivery_sent(pool, delivery_id, &message_id.to_string()).await?;
                sent += 1;
            }
            Err(error) => {
                mark_delivery_failed(pool, delivery_id, &error.to_string()).await?;
                return Err(error);
            }
        }
    }

    Ok(sent)
}
