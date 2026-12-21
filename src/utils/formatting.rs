use chrono::{DateTime, Datelike, Timelike, Utc};

use crate::constants::MAX_EMBED_DESCRIPTION;
use crate::news::model::Article;

pub fn truncate_chars(input: &str, max: usize) -> String {
    if input.chars().count() <= max {
        return input.to_string();
    }
    let mut truncated: String = input.chars().take(max.saturating_sub(1)).collect();
    truncated.push('…');
    truncated
}

pub fn intro_for(article: &Article) -> &'static str {
    const INTROS: [&str; 4] = [
        "Update terbaru dari dunia developer.",
        "Kabar menarik buat kamu yang ngikutin perkembangan teknologi.",
        "Yang perlu kamu tahu hari ini.",
        "Ringkasan singkat buat developer.",
    ];
    let index = {
        let mut hash: u64 = 0;
        for byte in article.identity().bytes() {
            hash = hash.wrapping_mul(31).wrapping_add(byte as u64);
        }
        (hash % INTROS.len() as u64) as usize
    };
    INTROS[index]
}

pub fn embed_description(article: &Article) -> String {
    let intro = intro_for(article);
    let description = if article.description.trim().is_empty() {
        "Baca artikel lengkapnya di tautan di bawah."
    } else {
        &article.description
    };
    let mut text = format!("{intro}\n\n{description}");
    text = truncate_chars(&text, MAX_EMBED_DESCRIPTION);
    text
}

pub fn format_id(timestamp: DateTime<Utc>) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    format!(
        "{:02} {} {:04}, {:02}:{:02} UTC",
        timestamp.day(),
        MONTHS[(timestamp.month() - 1) as usize],
        timestamp.year(),
        timestamp.hour(),
        timestamp.minute()
    )
}
