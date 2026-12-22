use chrono::{DateTime, Datelike, Timelike, Utc};

use crate::constants::MAX_EMBED_DESCRIPTION;
use crate::i18n::{Locale, texts};
use crate::news::model::Article;

pub fn truncate_chars(input: &str, max: usize) -> String {
    if input.chars().count() <= max {
        return input.to_string();
    }
    let mut truncated: String = input.chars().take(max.saturating_sub(1)).collect();
    truncated.push('…');
    truncated
}

pub fn intro_for(article: &Article, locale: Locale) -> &'static str {
    let intros = &texts(locale).intros;
    let index = {
        let mut hash: u64 = 0;
        for byte in article.identity().bytes() {
            hash = hash.wrapping_mul(31).wrapping_add(byte as u64);
        }
        (hash % intros.len() as u64) as usize
    };
    intros[index]
}

pub fn embed_description(article: &Article, locale: Locale) -> String {
    let intro = intro_for(article, locale);
    let fallback = texts(locale).embed_fallback_description;
    let description = if article.description.trim().is_empty() {
        fallback
    } else {
        article.description.as_str()
    };
    let mut text = format!("{intro}\n\n{description}");
    text = truncate_chars(&text, MAX_EMBED_DESCRIPTION);
    text
}

pub fn format_id(timestamp: DateTime<Utc>, locale: Locale) -> String {
    let months = &texts(locale).months;
    format!(
        "{:02} {} {:04}, {:02}:{:02} UTC",
        timestamp.day(),
        months[(timestamp.month() - 1) as usize],
        timestamp.year(),
        timestamp.hour(),
        timestamp.minute()
    )
}
