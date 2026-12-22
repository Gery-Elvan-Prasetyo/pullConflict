use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

use serenity::builder::{CreateEmbed, CreateEmbedAuthor, CreateEmbedFooter, CreateMessage};
use serenity::http::Http;
use sqlx::{Row, SqlitePool};

use crate::constants::{
    FOOTER, MAX_EMBED_FIELD, MAX_EMBED_TITLE, MAX_MESSAGE_EMBED_CHARS, PRIMARY_COLOR,
};
use crate::database::repositories::{
    ensure_delivery, get_article, guild_locale, mark_delivery_failed, mark_delivery_sent,
};
use crate::error::{AppError, AppResult};
use crate::i18n::{Locale, fill, texts};
use crate::news::model::Article;
use crate::utils::formatting::{embed_description, format_id, truncate_chars};

const LATEST_META_MAX: usize = 80;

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

pub fn embed_content(article: &Article, locale: Locale) -> EmbedContent {
    let text = texts(locale);
    let date = match (article.published_at_estimated, article.published_at) {
        (false, Some(published_at)) => format_id(published_at, locale),
        _ => format!(
            "{} {}",
            text.embed_found,
            format_id(article.discovered_at, locale)
        ),
    };

    EmbedContent {
        title: truncate_chars(&article.title, MAX_EMBED_TITLE),
        url: article.canonical_url.clone(),
        description: embed_description(article, locale),
        color: PRIMARY_COLOR,
        category: article.category.clone(),
        source: article.source_name.clone(),
        date,
        footer: FOOTER.to_string(),
    }
}

pub fn build_embed(article: &Article, locale: Locale) -> CreateEmbed {
    content_to_embed(&embed_content(article, locale), locale)
}

pub fn build_latest_embeds(articles: &[Article], page: i64, locale: Locale) -> Vec<CreateEmbed> {
    let labels = texts(locale);
    let total = articles.len();
    let mut markers: Vec<String> = (0..total)
        .map(|index| {
            fill(
                labels.latest_entry,
                &[(index + 1).to_string(), total.to_string(), page.to_string()],
            )
        })
        .collect();
    let mut contents: Vec<EmbedContent> = articles
        .iter()
        .map(|article| {
            let mut content = embed_content(article, locale);
            content.category = truncate_chars(&content.category, LATEST_META_MAX);
            content.source = truncate_chars(&content.source, LATEST_META_MAX);
            content
        })
        .collect();
    fit_latest_embeds(&mut markers, &mut contents, locale);
    markers
        .into_iter()
        .zip(contents)
        .map(|(marker, content)| {
            content_to_embed(&content, locale).author(CreateEmbedAuthor::new(marker))
        })
        .collect()
}

fn fit_latest_embeds(markers: &mut Vec<String>, contents: &mut Vec<EmbedContent>, locale: Locale) {
    let mut used = 0usize;
    let mut keep = 0usize;
    for (marker, content) in markers.iter().zip(contents.iter()) {
        let overhead = latest_overhead(marker, content, locale);
        if used + overhead > MAX_MESSAGE_EMBED_CHARS {
            break;
        }
        used += overhead;
        keep += 1;
    }
    markers.truncate(keep);
    contents.truncate(keep);
    if contents.is_empty() {
        return;
    }

    let mut remaining = MAX_MESSAGE_EMBED_CHARS - used;
    let mut remaining_count = contents.len();
    for content in contents.iter_mut() {
        let cap = remaining / remaining_count;
        if text_units(&content.description) > cap {
            content.description = truncate_units(&content.description, cap);
        }
        remaining = remaining.saturating_sub(text_units(&content.description));
        remaining_count -= 1;
    }
}

fn latest_overhead(marker: &str, content: &EmbedContent, locale: Locale) -> usize {
    let labels = texts(locale);
    text_units(marker)
        + text_units(&content.title)
        + text_units(labels.embed_category)
        + text_units(&content.category)
        + text_units(labels.embed_source)
        + text_units(&content.source)
        + text_units(labels.embed_date)
        + text_units(&content.date)
        + text_units(&content.footer)
}

fn text_units(text: &str) -> usize {
    text.encode_utf16().count()
}

fn truncate_units(text: &str, max: usize) -> String {
    if text_units(text) <= max {
        return text.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let budget = max - 1;
    let mut output = String::new();
    let mut used = 0;
    for character in text.chars() {
        let units = character.len_utf16();
        if used + units > budget {
            break;
        }
        output.push(character);
        used += units;
    }
    output.push('…');
    output
}

pub fn content_to_embed(content: &EmbedContent, locale: Locale) -> CreateEmbed {
    let text = texts(locale);
    CreateEmbed::default()
        .title(content.title.clone())
        .url(content.url.clone())
        .description(content.description.clone())
        .color(content.color)
        .field(
            text.embed_category,
            truncate_chars(&content.category, MAX_EMBED_FIELD),
            true,
        )
        .field(
            text.embed_source,
            truncate_chars(&content.source, MAX_EMBED_FIELD),
            true,
        )
        .field(
            text.embed_date,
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
    let article = stored.to_article();
    let mut embeds: HashMap<Locale, CreateEmbed> = HashMap::new();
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

        let locale = guild_locale(pool, &target.guild_id)
            .await
            .unwrap_or(Locale::Id);
        let embed = embeds
            .entry(locale)
            .or_insert_with(|| build_embed(&article, locale));
        match sender.send_embed(&target.channel_id, embed).await {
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
