use chrono::{DateTime, Utc};
use feed_rs::model::Text;
use feed_rs::parser as feed_parser;
use url::Url;

use crate::error::{AppError, AppResult};
use crate::news::model::RawArticle;
use crate::sources::FeedSource;

pub fn parse_feed(bytes: &[u8], source: &FeedSource) -> AppResult<Vec<RawArticle>> {
    let feed = feed_parser::parse(bytes).map_err(|error| {
        AppError::Feed(format!(
            "Feed {} tidak dapat diuraikan: {error}",
            source.name
        ))
    })?;

    let mut articles = Vec::new();
    for entry in feed.entries {
        let title = text_to_string(&entry.title).unwrap_or_default();
        let title = title.trim().to_string();
        if title.is_empty() {
            tracing::warn!("Sumber {} melewatkan entry tanpa judul", source.name);
            continue;
        }

        let url = first_href(&entry.links)
            .or_else(|| Some(entry.id.clone()))
            .unwrap_or_default();
        let url = url.trim().to_string();
        if url.is_empty() || Url::parse(&url).is_err() {
            tracing::warn!(
                "Sumber {} melewatkan entry tanpa URL yang valid",
                source.name
            );
            continue;
        }

        let description = text_to_string(&entry.summary)
            .or_else(|| entry.content.and_then(|content| content.body))
            .unwrap_or_default();

        let published_at = entry.published.or(entry.updated).and_then(zoned_to_utc);

        articles.push(RawArticle {
            guid: Some(entry.id),
            title,
            url,
            description,
            source_name: source.name.clone(),
            source_url: source.url.clone(),
            category: source.category.clone(),
            published_at,
        });
    }

    Ok(articles)
}

fn zoned_to_utc(timestamp: jiff::ZonedDateTime) -> Option<DateTime<Utc>> {
    let seconds = timestamp.timestamp().as_second();
    let nanos = timestamp.timestamp().subsec_nanosecond().max(0) as u32;
    DateTime::from_timestamp(seconds, nanos)
}

fn text_to_string(text: &Option<Text>) -> Option<String> {
    text.as_ref().map(|value| value.content.clone())
}

fn first_href(links: &[feed_rs::model::Link]) -> Option<String> {
    links.iter().find_map(|link| {
        let href = link.href.trim();
        if href.is_empty() {
            None
        } else {
            Some(href.to_string())
        }
    })
}
