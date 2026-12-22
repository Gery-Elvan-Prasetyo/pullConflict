use std::sync::{Arc, Mutex};

use chrono::{TimeZone, Utc};
use sqlx::SqlitePool;

use pullconflict::database::repositories::{
    delivery_by_id, ensure_delivery, guild_locale, insert_article, retryable_deliveries,
    set_guild_locale,
};
use pullconflict::database::{connect, migrate};
use pullconflict::error::{AppError, AppResult};
use pullconflict::i18n::{Locale, texts};
use pullconflict::news::model::Article;
use pullconflict::news::publisher::{
    DeliveryTarget, DiscordSender, build_embed, build_latest_embeds, embed_content, publish_pending,
};

fn article() -> Article {
    Article {
        guid: Some("guid-1".to_string()),
        canonical_url: "https://contoh.test/article".to_string(),
        title: "Judul asli Rust".to_string(),
        description: "Deskripsi artikel".to_string(),
        source_name: "Sumber".to_string(),
        source_url: "https://contoh.test/feed".to_string(),
        category: "Programming".to_string(),
        published_at: Some(Utc.with_ymd_and_hms(2026, 12, 21, 11, 0, 0).unwrap()),
        published_at_estimated: false,
        discovered_at: Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap(),
        content_hash: "hash".to_string(),
    }
}

async fn pool() -> SqlitePool {
    let pool = connect("sqlite::memory:").await.unwrap();
    migrate(&pool).await.unwrap();
    pool
}

fn embed_json_units(embed: &serenity::builder::CreateEmbed) -> usize {
    let value = serde_json::to_value(embed).unwrap();
    let mut total = 0;
    for key in ["title", "description"] {
        if let Some(text) = value.get(key).and_then(|value| value.as_str()) {
            total += text.encode_utf16().count();
        }
    }
    if let Some(text) = value
        .get("author")
        .and_then(|author| author.get("name"))
        .and_then(|value| value.as_str())
    {
        total += text.encode_utf16().count();
    }
    if let Some(fields) = value.get("fields").and_then(|value| value.as_array()) {
        for field in fields {
            for key in ["name", "value"] {
                if let Some(text) = field.get(key).and_then(|value| value.as_str()) {
                    total += text.encode_utf16().count();
                }
            }
        }
    }
    if let Some(text) = value
        .get("footer")
        .and_then(|footer| footer.get("text"))
        .and_then(|value| value.as_str())
    {
        total += text.encode_utf16().count();
    }
    total
}

#[test]
fn embed_stays_under_discord_total_character_limit() {
    let mut article = article();
    article.title = "t".repeat(1000);
    article.description = "d".repeat(10_000);
    article.category = "c".repeat(2000);
    article.source_name = "s".repeat(2000);

    for locale in [Locale::Id, Locale::En] {
        let embed = embed_content(&article, locale);
        let labels = texts(locale);
        let total = embed.title.chars().count()
            + embed.description.chars().count()
            + labels.embed_category.chars().count()
            + embed.category.chars().count().min(1024)
            + labels.embed_source.chars().count()
            + embed.source.chars().count().min(1024)
            + labels.embed_date.chars().count()
            + embed.date.chars().count().min(1024)
            + embed.footer.chars().count();

        assert!(total <= 6000, "{locale:?} embed totals {total} chars");
    }
}

#[test]
fn embed_has_title_and_url_and_footer() {
    let emb = embed_content(&article(), Locale::Id);
    assert_eq!(emb.title, "Judul asli Rust");
    assert_eq!(emb.url, "https://contoh.test/article");
    assert_eq!(emb.color, 0x5865F2);
    assert_eq!(
        emb.footer,
        "pullConflict • The developer world, pulled together."
    );
    assert!(emb.description.contains("Deskripsi"));
    assert_eq!(emb.category, "Programming");
    assert_eq!(emb.source, "Sumber");
    assert!(!emb.date.is_empty());

    let embed = build_embed(&article(), Locale::Id);
    let _ = embed;
}

#[test]
fn embed_uses_english_labels_and_date_when_locale_en() {
    let mut article = article();
    article.published_at = Some(Utc.with_ymd_and_hms(2026, 5, 21, 11, 0, 0).unwrap());
    let content = embed_content(&article, Locale::En);
    assert!(
        texts(Locale::En)
            .intros
            .iter()
            .any(|intro| content.description.contains(intro))
    );
    assert!(content.date.starts_with("21 May 2026"));

    let json = serde_json::to_string(&build_embed(&article, Locale::En)).unwrap();
    assert!(json.contains("\"name\":\"Category\""));
    assert!(json.contains("\"name\":\"Source\""));
    assert!(json.contains("\"name\":\"Date\""));

    let id_json = serde_json::to_string(&build_embed(&article, Locale::Id)).unwrap();
    assert!(id_json.contains("\"name\":\"Kategori\""));
    assert!(id_json.contains("\"name\":\"Sumber\""));
    assert!(id_json.contains("\"name\":\"Tanggal\""));
}

#[test]
fn embed_date_uses_localized_month_names() {
    let ts = Utc.with_ymd_and_hms(2026, 12, 21, 11, 0, 0).unwrap();
    assert_eq!(
        pullconflict::utils::formatting::format_id(ts, Locale::Id),
        "21 Des 2026, 11:00 UTC"
    );
    assert_eq!(
        pullconflict::utils::formatting::format_id(ts, Locale::En),
        "21 Dec 2026, 11:00 UTC"
    );
}

#[test]
fn latest_embeds_are_separate_and_marked_per_entry() {
    let articles: Vec<Article> = (0..5)
        .map(|index| {
            let mut article = article();
            article.guid = Some(format!("guid-{index}"));
            article.canonical_url = format!("https://contoh.test/article-{index}");
            article.title = format!("Judul artikel {index}");
            article.description = format!("Deskripsi artikel {index}");
            article
        })
        .collect();

    let embeds = build_latest_embeds(&articles, 1, Locale::Id);
    assert_eq!(embeds.len(), 5);
    for (index, embed) in embeds.iter().enumerate() {
        let value = serde_json::to_value(embed).unwrap();
        let author = value
            .get("author")
            .and_then(|author| author.get("name"))
            .and_then(|value| value.as_str())
            .unwrap();
        assert_eq!(author, format!("Artikel {} dari 5 · Halaman 1", index + 1));
        assert_eq!(
            value.get("title").and_then(|value| value.as_str()).unwrap(),
            format!("Judul artikel {index}")
        );
        assert_eq!(
            value.get("url").and_then(|value| value.as_str()).unwrap(),
            format!("https://contoh.test/article-{index}")
        );
        let description = value
            .get("description")
            .and_then(|value| value.as_str())
            .unwrap();
        assert!(description.contains(&format!("Deskripsi artikel {index}")));
    }
    let total: usize = embeds.iter().map(embed_json_units).sum();
    assert!(total <= 6000, "message embeds total {total} units");
}

#[test]
fn latest_embeds_use_localized_markers_and_page() {
    let embeds = build_latest_embeds(&[article()], 2, Locale::En);
    assert_eq!(embeds.len(), 1);
    let value = serde_json::to_value(&embeds[0]).unwrap();
    assert_eq!(
        value
            .get("author")
            .and_then(|author| author.get("name"))
            .and_then(|value| value.as_str())
            .unwrap(),
        "Article 1 of 1 · Page 2"
    );
    let json = serde_json::to_string(&embeds[0]).unwrap();
    assert!(json.contains("\"name\":\"Category\""));
    assert!(json.contains("\"name\":\"Source\""));
    assert!(json.contains("\"name\":\"Date\""));
}

#[test]
fn latest_embeds_keep_five_entries_under_message_limit() {
    let articles: Vec<Article> = (0..5)
        .map(|index| {
            let mut article = article();
            article.guid = Some(format!("guid-long-{index}"));
            article.canonical_url = format!("https://contoh.test/long-{index}");
            article.title = format!("Judul panjang {index} {}", "t".repeat(200));
            article.description = "d".repeat(2048);
            article.category = "c".repeat(2000);
            article.source_name = "s".repeat(2000);
            article
        })
        .collect();

    for locale in [Locale::Id, Locale::En] {
        let embeds = build_latest_embeds(&articles, 1, locale);
        assert_eq!(embeds.len(), 5, "{locale:?} should keep 5 embeds");
        let total: usize = embeds.iter().map(embed_json_units).sum();
        assert!(total <= 6000, "{locale:?} message embeds total {total}");
        for embed in &embeds {
            let value = serde_json::to_value(embed).unwrap();
            let author = value
                .get("author")
                .and_then(|author| author.get("name"))
                .and_then(|value| value.as_str())
                .unwrap();
            assert!(author.starts_with("Artikel ") || author.starts_with("Article "));
            let description = value
                .get("description")
                .and_then(|value| value.as_str())
                .unwrap();
            assert!(
                !description.is_empty(),
                "{locale:?} description trimmed empty"
            );
            assert!(description.encode_utf16().count() <= 4096);
        }
    }
}

#[test]
fn latest_embeds_account_for_emoji_utf16_units() {
    let articles: Vec<Article> = (0..5)
        .map(|index| {
            let mut article = article();
            article.guid = Some(format!("guid-emoji-{index}"));
            article.canonical_url = format!("https://contoh.test/emoji-{index}");
            article.description = "🚀".repeat(1024);
            article
        })
        .collect();

    for locale in [Locale::Id, Locale::En] {
        let embeds = build_latest_embeds(&articles, 1, locale);
        assert_eq!(embeds.len(), 5);
        let total: usize = embeds.iter().map(embed_json_units).sum();
        assert!(total <= 6000, "{locale:?} message embeds total {total}");
        for embed in &embeds {
            let value = serde_json::to_value(embed).unwrap();
            let description = value
                .get("description")
                .and_then(|value| value.as_str())
                .unwrap();
            assert!(
                description.encode_utf16().count() <= 4096,
                "{locale:?} description too long"
            );
        }
    }
}

#[test]
fn empty_description_falls_back_in_selected_language() {
    let mut article = article();
    article.description = String::new();
    let id = embed_content(&article, Locale::Id).description;
    let en = embed_content(&article, Locale::En).description;
    assert!(id.contains(texts(Locale::Id).embed_fallback_description));
    assert!(en.contains(texts(Locale::En).embed_fallback_description));
}

#[derive(Clone, Default)]
struct FakeSender {
    fail: bool,
}

impl DiscordSender for FakeSender {
    async fn send_embed(
        &self,
        _channel_id: &str,
        _embed: &serenity::builder::CreateEmbed,
    ) -> AppResult<u64> {
        if self.fail {
            return Err(AppError::Data("Discord sementara gagal".to_string()));
        }
        Ok(42)
    }
}

#[derive(Clone, Default)]
struct RecordingSender {
    sent: Arc<Mutex<Vec<(String, String)>>>,
}

impl DiscordSender for RecordingSender {
    async fn send_embed(
        &self,
        channel_id: &str,
        embed: &serenity::builder::CreateEmbed,
    ) -> AppResult<u64> {
        let json = serde_json::to_string(embed).unwrap();
        self.sent
            .lock()
            .unwrap()
            .push((channel_id.to_string(), json));
        Ok(99)
    }
}

#[tokio::test]
async fn successful_send_marks_published_with_message_id() {
    let pool = pool().await;
    let article_id = insert_article(&pool, &article()).await.unwrap().unwrap();
    let sender = FakeSender::default();

    let targets = vec![DeliveryTarget {
        guild_id: "guild".to_string(),
        channel_id: "channel".to_string(),
    }];
    let count = publish_pending(&sender, &pool, article_id, &targets)
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert!(retryable_deliveries(&pool, 10).await.unwrap().is_empty());

    let delivery_id = ensure_delivery(&pool, article_id, "guild", "channel")
        .await
        .unwrap();
    let delivery = delivery_by_id(&pool, delivery_id).await.unwrap();
    assert_eq!(delivery.state, "published");
    assert_eq!(delivery.discord_message_id.as_deref(), Some("42"));

    let second = publish_pending(&sender, &pool, article_id, &targets)
        .await
        .unwrap();
    assert_eq!(second, 0);
}

#[tokio::test]
async fn failed_send_stays_retryable() {
    let pool = pool().await;
    let article_id = insert_article(&pool, &article()).await.unwrap().unwrap();
    let sender = FakeSender { fail: true };

    let targets = vec![DeliveryTarget {
        guild_id: "guild".to_string(),
        channel_id: "channel".to_string(),
    }];
    let err = publish_pending(&sender, &pool, article_id, &targets)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("sementara gagal"));

    let deliveries = retryable_deliveries(&pool, 10).await.unwrap();
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].state, "failed");
}

#[tokio::test]
async fn publish_pending_uses_each_guild_locale() {
    let pool = pool().await;
    set_guild_locale(&pool, "guild-en", Locale::En)
        .await
        .unwrap();
    let article_id = insert_article(&pool, &article()).await.unwrap().unwrap();
    let sender = RecordingSender::default();
    let targets = vec![
        DeliveryTarget {
            guild_id: "guild-en".to_string(),
            channel_id: "ch-en".to_string(),
        },
        DeliveryTarget {
            guild_id: "guild-id".to_string(),
            channel_id: "ch-id".to_string(),
        },
    ];

    let count = publish_pending(&sender, &pool, article_id, &targets)
        .await
        .unwrap();
    assert_eq!(count, 2);

    let sent = sender.sent.lock().unwrap().clone();
    let en = sent
        .iter()
        .find(|(channel, _)| channel == "ch-en")
        .unwrap()
        .1
        .clone();
    let id = sent
        .iter()
        .find(|(channel, _)| channel == "ch-id")
        .unwrap()
        .1
        .clone();
    assert!(en.contains("\"name\":\"Category\""), "english embed: {en}");
    assert!(
        id.contains("\"name\":\"Kategori\""),
        "indonesian embed: {id}"
    );
    assert_eq!(guild_locale(&pool, "guild-id").await.unwrap(), Locale::Id);
}
