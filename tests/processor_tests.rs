use chrono::{TimeZone, Utc};
use pullconflict::news::model::{Article, RawArticle};
use pullconflict::news::processor::{is_fresh, rank, score};
use pullconflict::news::validator::{build_article, clean_text, normalize_url};
use std::collections::HashMap;

fn raw(title: &str, url: &str) -> RawArticle {
    RawArticle {
        guid: None,
        title: title.to_string(),
        url: url.to_string(),
        description: "<p>Deskripsi &amp; lainnya</p>".to_string(),
        source_name: "Sumber".to_string(),
        source_url: "https://contoh.test/feed".to_string(),
        category: "Programming".to_string(),
        published_at: Some(Utc.with_ymd_and_hms(2026, 12, 21, 11, 0, 0).unwrap()),
    }
}

fn article(url: &str, published_at: chrono::DateTime<Utc>) -> Article {
    build_article(
        RawArticle {
            published_at: Some(published_at),
            ..raw("Artikel", url)
        },
        Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap(),
    )
    .unwrap()
}

#[test]
fn normalizes_tracking_query_and_fragment() {
    assert_eq!(
        normalize_url("https://Example.com/a?utm_source=rss&ref=x&id=2#part").unwrap(),
        "https://example.com/a?ref=x&id=2"
    );
}

#[test]
fn cleans_html_and_decodes_common_entities() {
    assert_eq!(
        clean_text("<p>Hello&nbsp;<b>Rust</b> &amp; friends</p>"),
        "Hello Rust & friends"
    );
}

#[test]
fn rejects_missing_title_or_url() {
    assert!(build_article(raw("  ", "https://contoh.test/a"), Utc::now()).is_err());
    assert!(build_article(raw("Judul", "not-a-url"), Utc::now()).is_err());
}

#[test]
fn missing_date_uses_discovery_time_and_marks_estimated() {
    let now = Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap();
    let article = build_article(
        RawArticle {
            published_at: None,
            ..raw("Artikel", "https://contoh.test/a")
        },
        now,
    )
    .unwrap();

    assert_eq!(article.published_at, None);
    assert_eq!(article.discovered_at, now);
    assert!(article.published_at_estimated);
}

#[test]
fn rejects_publication_dates_far_in_future() {
    let now = Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap();
    let future = raw("Artikel", "https://contoh.test/a");
    let mut future = future;
    future.published_at = Some(now + chrono::Duration::hours(25));
    assert!(build_article(future, now).is_err());
}

#[test]
fn filters_articles_older_than_maximum_age() {
    let now = Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap();
    let recent = article(
        "https://contoh.test/recent",
        now - chrono::Duration::hours(5),
    );
    let old = article("https://contoh.test/old", now - chrono::Duration::hours(73));
    assert!(is_fresh(&recent, now, 72));
    assert!(!is_fresh(&old, now, 72));
}

#[test]
fn score_prefers_recent_article_and_priority() {
    let now = Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap();
    let fresh = article(
        "https://contoh.test/fresh",
        now - chrono::Duration::minutes(10),
    );
    let old = article("https://contoh.test/old", now - chrono::Duration::hours(20));
    assert!(score(&fresh, 0, now) > score(&old, 0, now));
    assert!(score(&old, 10, now) > score(&old, 0, now));
}

#[test]
fn rank_sorts_and_truncates() {
    let now = Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap();
    let old = article("https://contoh.test/old", now - chrono::Duration::hours(20));
    let fresh = article(
        "https://contoh.test/fresh",
        now - chrono::Duration::minutes(10),
    );
    let priorities = HashMap::new();
    let ranked = rank(vec![old, fresh], &priorities, now, 1);

    assert_eq!(ranked.len(), 1);
    assert_eq!(ranked[0].canonical_url, "https://contoh.test/fresh");
}
