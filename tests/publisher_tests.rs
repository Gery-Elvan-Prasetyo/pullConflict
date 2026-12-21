use chrono::{TimeZone, Utc};
use sqlx::SqlitePool;

use pullconflict::database::repositories::{
    delivery_by_id, ensure_delivery, insert_article, retryable_deliveries,
};
use pullconflict::database::{connect, migrate};
use pullconflict::error::{AppError, AppResult};
use pullconflict::news::model::Article;
use pullconflict::news::publisher::{
    DeliveryTarget, DiscordSender, build_embed, embed_content, publish_pending,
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

#[test]
fn embed_stays_under_discord_total_character_limit() {
    let mut article = article();
    article.title = "t".repeat(1000);
    article.description = "d".repeat(10_000);
    article.category = "c".repeat(2000);
    article.source_name = "s".repeat(2000);

    let embed = embed_content(&article);
    let total = embed.title.chars().count()
        + embed.description.chars().count()
        + "Kategori".chars().count()
        + embed.category.chars().count().min(1024)
        + "Sumber".chars().count()
        + embed.source.chars().count().min(1024)
        + "Tanggal".chars().count()
        + embed.date.chars().count().min(1024)
        + embed.footer.chars().count();

    assert!(total <= 6000, "embed totals {total} chars");
}

#[test]
fn embed_has_title_and_url_and_footer() {
    let emb = embed_content(&article());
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

    let embed = build_embed(&article());
    let _ = embed;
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
