use pullconflict::database::connect;
use pullconflict::database::repositories::{
    create_run, ensure_delivery, finish_run, insert_article, list_recent, mark_delivery_failed,
    mark_delivery_sent, record_feed_result, retryable_deliveries, upsert_guild_settings,
    upsert_sources,
};
use pullconflict::news::model::{Article, RawArticle};
use sqlx::sqlite::SqlitePool;

fn now_at(hours_back: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now() - chrono::Duration::hours(hours_back)
}

fn article(url: &str) -> Article {
    pullconflict::news::validator::build_article(
        RawArticle {
            guid: Some("guid-1".to_string()),
            title: "Judul".to_string(),
            url: url.to_string(),
            description: "Deskripsi".to_string(),
            source_name: "Sumber".to_string(),
            source_url: "https://sumber.test/feed".to_string(),
            category: "Programming".to_string(),
            published_at: Some(now_at(1)),
        },
        now_at(0),
    )
    .unwrap()
}

async fn pool() -> SqlitePool {
    let pool = connect("sqlite::memory:").await.unwrap();
    pullconflict::database::migrate(&pool).await.unwrap();
    pool
}

#[tokio::test]
async fn migrations_apply_and_sources_track_health() {
    let pool = pool().await;
    upsert_sources(
        &pool,
        &[pullconflict::sources::FeedSource {
            name: "Sumber".to_string(),
            url: "https://sumber.test/feed".to_string(),
            category: "Programming".to_string(),
            priority: 1,
            enabled: true,
        }],
    )
    .await
    .unwrap();

    record_feed_result(&pool, "Sumber", "ok", None, 3)
        .await
        .unwrap();

    let summary = pullconflict::database::repositories::feed_summary(&pool)
        .await
        .unwrap();
    assert_eq!(summary.total, 1);
    assert_eq!(summary.ok, 1);
    assert_eq!(summary.failed, 0);
    assert_eq!(summary.discovered_count, 3);
}

#[tokio::test]
async fn duplicate_canonical_url_rejected() {
    let pool = pool().await;
    let first = insert_article(&pool, &article("https://contoh.test/a"))
        .await
        .unwrap();
    assert!(first.is_some());
    let second = insert_article(&pool, &article("https://contoh.test/a"))
        .await
        .unwrap();
    assert!(second.is_none());
}

#[tokio::test]
async fn duplicate_source_guid_rejected() {
    let pool = pool().await;
    let mut a = article("https://contoh.test/a");
    a.published_at = Some(now_at(2));
    insert_article(&pool, &a.clone()).await.unwrap();
    assert!(insert_article(&pool, &a).await.unwrap().is_none());
}

#[tokio::test]
async fn delivery_states_transition_and_retryable() {
    let pool = pool().await;
    let article_id = insert_article(&pool, &article("https://contoh.test/d"))
        .await
        .unwrap()
        .unwrap();

    let delivery_id = ensure_delivery(&pool, article_id, "guild-1", "channel-1")
        .await
        .unwrap();
    let row = pullconflict::database::repositories::delivery_by_id(&pool, delivery_id)
        .await
        .unwrap();
    assert_eq!(row.state, "pending");

    mark_delivery_failed(&pool, delivery_id, "network error")
        .await
        .unwrap();
    let row = pullconflict::database::repositories::delivery_by_id(&pool, delivery_id)
        .await
        .unwrap();
    assert_eq!(row.state, "failed");
    assert_eq!(row.attempts, 1);

    let retryable = retryable_deliveries(&pool, 10).await.unwrap();
    assert_eq!(retryable.len(), 1);
    assert_eq!(retryable[0].delivery_id, delivery_id);

    mark_delivery_sent(&pool, delivery_id, "msg-123")
        .await
        .unwrap();
    let row = pullconflict::database::repositories::delivery_by_id(&pool, delivery_id)
        .await
        .unwrap();
    assert_eq!(row.state, "published");
    assert_eq!(row.discord_message_id.as_deref(), Some("msg-123"));
    assert!(row.sent_at.is_some());
}

#[tokio::test]
async fn guild_settings_and_subscriptions_do_not_leak() {
    let pool = pool().await;
    upsert_guild_settings(&pool, "guild-a", None, None)
        .await
        .unwrap();
    upsert_guild_settings(&pool, "guild-b", None, None)
        .await
        .unwrap();

    pullconflict::database::repositories::add_subscription(
        &pool,
        "guild-a",
        "channel-a",
        &["Programming"],
    )
    .await
    .unwrap();
    pullconflict::database::repositories::add_subscription(
        &pool,
        "guild-b",
        "channel-b",
        &["Open Source"],
    )
    .await
    .unwrap();

    let targets_a =
        pullconflict::database::repositories::targets_for_category(&pool, "guild-a", "Programming")
            .await
            .unwrap();
    assert_eq!(targets_a.len(), 1);
    assert_eq!(targets_a[0], "channel-a");

    let targets_b =
        pullconflict::database::repositories::targets_for_category(&pool, "guild-b", "Programming")
            .await
            .unwrap();
    assert_eq!(targets_b.len(), 0);

    pullconflict::database::repositories::remove_subscription(&pool, "guild-a", "channel-a")
        .await
        .unwrap();
    let empty_a = pullconflict::database::repositories::subscriptions_for(&pool, "guild-a")
        .await
        .unwrap();
    assert_eq!(empty_a.len(), 0);
}

#[tokio::test]
async fn run_records_lifecycle() {
    let pool = pool().await;
    let run_id = create_run(&pool, "schedule").await.unwrap();
    finish_run(
        &pool,
        run_id,
        "done",
        Some(pullconflict::database::repositories::RunStats {
            feeds_total: 3,
            feeds_ok: 2,
            feeds_failed: 1,
            articles_discovered: 5,
            articles_new: 1,
            articles_published: 1,
        }),
    )
    .await
    .unwrap();

    insert_article(&pool, &article("https://contoh.test/run"))
        .await
        .unwrap();
    let list = list_recent(&pool, 10).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].canonical_url, "https://contoh.test/run");
}
