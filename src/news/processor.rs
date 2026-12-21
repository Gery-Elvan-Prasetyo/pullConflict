use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};

use crate::constants::DEFAULT_MAX_ARTICLE_AGE_HOURS;
use crate::news::model::Article;

pub fn publish_time(article: &Article) -> DateTime<Utc> {
    article.published_at.unwrap_or(article.discovered_at)
}

pub fn is_fresh(article: &Article, now: DateTime<Utc>, max_age_hours: i64) -> bool {
    let age = now.signed_duration_since(publish_time(article));
    age.num_hours() <= max_age_hours && age >= -Duration::hours(24)
}

pub fn score(article: &Article, source_priority: i64, now: DateTime<Utc>) -> f64 {
    let age_hours = now
        .signed_duration_since(publish_time(article))
        .num_minutes()
        .max(0) as f64
        / 60.0;

    let recency = 100.0 - age_hours.min(72.0);
    let category_weight = match article.category.as_str() {
        "Open Source" => 10.0,
        "AI" | "Artificial Intelligence" => 8.0,
        "Cybersecurity" | "Security" => 8.0,
        "Programming" => 5.0,
        "Tech Community" => 3.0,
        _ => 0.0,
    };

    recency + (source_priority as f64 * 5.0) + category_weight
}

pub fn rank(
    mut articles: Vec<Article>,
    source_priorities: &HashMap<String, i64>,
    now: DateTime<Utc>,
    limit: usize,
) -> Vec<Article> {
    articles.retain(|article| is_fresh(article, now, DEFAULT_MAX_ARTICLE_AGE_HOURS));
    let mut scored: Vec<(Article, f64)> = articles
        .into_iter()
        .map(|article| {
            let priority = source_priorities
                .get(&article.source_name)
                .copied()
                .unwrap_or(0);
            let value = score(&article, priority, now);
            (article, value)
        })
        .collect();

    scored.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| right.0.discovered_at.cmp(&left.0.discovered_at))
    });

    scored
        .into_iter()
        .take(limit)
        .map(|(article, _)| article)
        .collect()
}
