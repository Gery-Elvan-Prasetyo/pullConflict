use pullconflict::bot::commands::language::language_message;
use pullconflict::bot::commands::{help_text, locale_for_guild};
use pullconflict::database::repositories::{guild_locale, set_guild_locale, upsert_guild_settings};
use pullconflict::database::{connect, migrate};
use pullconflict::i18n::{Locale, fill, texts};
use serenity::model::id::GuildId;
use sqlx::sqlite::SqlitePool;

async fn pool() -> SqlitePool {
    let pool = connect("sqlite::memory:").await.unwrap();
    migrate(&pool).await.unwrap();
    pool
}

#[test]
fn locale_from_code_recognizes_english_and_defaults_to_id() {
    assert_eq!(Locale::from_code("en"), Locale::En);
    assert_eq!(Locale::from_code("en-US"), Locale::En);
    assert_eq!(Locale::from_code("id"), Locale::Id);
    assert_eq!(Locale::from_code("fr"), Locale::Id);
    assert_eq!(Locale::from_code(""), Locale::Id);
}

#[test]
fn locale_codes_and_display_names() {
    assert_eq!(Locale::Id.code(), "id");
    assert_eq!(Locale::En.code(), "en");
    assert_eq!(Locale::Id.display_name(), "Indonesia");
    assert_eq!(Locale::En.display_name(), "English");
}

#[test]
fn texts_differ_between_indonesian_and_english() {
    assert_eq!(texts(Locale::Id).embed_category, "Kategori");
    assert_eq!(texts(Locale::En).embed_category, "Category");
    assert_eq!(texts(Locale::Id).embed_source, "Sumber");
    assert_eq!(texts(Locale::En).embed_source, "Source");
    assert_eq!(texts(Locale::Id).embed_date, "Tanggal");
    assert_eq!(texts(Locale::En).embed_date, "Date");
    assert_eq!(texts(Locale::Id).embed_found, "Ditemukan");
    assert_eq!(texts(Locale::En).embed_found, "Found");
    assert_eq!(
        texts(Locale::Id).admin_only,
        "Perintah ini hanya untuk administrator."
    );
    assert_ne!(texts(Locale::Id).help, texts(Locale::En).help);
    assert!(texts(Locale::Id).intros.iter().all(|s| !s.is_empty()));
    assert!(texts(Locale::En).intros.iter().all(|s| !s.is_empty()));
    assert_ne!(texts(Locale::Id).intros, texts(Locale::En).intros);
}

#[test]
fn month_names_are_localized() {
    assert_eq!(texts(Locale::Id).months[4], "Mei");
    assert_eq!(texts(Locale::En).months[4], "May");
    assert_eq!(texts(Locale::Id).months[7], "Agu");
    assert_eq!(texts(Locale::En).months[7], "Aug");
    assert_eq!(texts(Locale::Id).months[9], "Okt");
    assert_eq!(texts(Locale::En).months[9], "Oct");
    assert_eq!(texts(Locale::Id).months[11], "Des");
    assert_eq!(texts(Locale::En).months[11], "Dec");
}

#[test]
fn fill_replaces_placeholders_in_order() {
    assert_eq!(
        fill(texts(Locale::En).language_set, &["English".to_string()]),
        "Server language set to: English"
    );
    assert_eq!(
        fill(
            texts(Locale::Id).cycle_done,
            &["3".to_string(), "2".to_string()]
        ),
        "Collection selesai. 3 artikel baru, 2 berhasil dikirim."
    );
}

#[tokio::test]
async fn guild_locale_defaults_to_id_without_row() {
    let pool = pool().await;
    assert_eq!(guild_locale(&pool, "guild-baru").await.unwrap(), Locale::Id);
}

#[tokio::test]
async fn set_guild_locale_persists_and_updates() {
    let pool = pool().await;
    set_guild_locale(&pool, "g1", Locale::En).await.unwrap();
    assert_eq!(guild_locale(&pool, "g1").await.unwrap(), Locale::En);
    set_guild_locale(&pool, "g1", Locale::Id).await.unwrap();
    assert_eq!(guild_locale(&pool, "g1").await.unwrap(), Locale::Id);
}

#[tokio::test]
async fn upsert_guild_settings_keeps_locale() {
    let pool = pool().await;
    set_guild_locale(&pool, "g1", Locale::En).await.unwrap();
    upsert_guild_settings(&pool, "g1", Some(24), Some(7))
        .await
        .unwrap();
    assert_eq!(guild_locale(&pool, "g1").await.unwrap(), Locale::En);
}

#[tokio::test]
async fn guild_locale_unknown_value_falls_back_to_id() {
    let pool = pool().await;
    set_guild_locale(&pool, "g1", Locale::En).await.unwrap();
    sqlx::query("UPDATE guild_settings SET locale = 'xx' WHERE guild_id = ?")
        .bind("g1")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(guild_locale(&pool, "g1").await.unwrap(), Locale::Id);
}

#[tokio::test]
async fn locale_for_guild_handles_dm_and_missing_row() {
    let pool = pool().await;
    assert_eq!(locale_for_guild(&pool, None).await, Locale::Id);
    let gid = GuildId::new(1);
    assert_eq!(locale_for_guild(&pool, Some(gid)).await, Locale::Id);
    set_guild_locale(&pool, "1", Locale::En).await.unwrap();
    assert_eq!(locale_for_guild(&pool, Some(gid)).await, Locale::En);
}

#[test]
fn help_text_lists_language_command_in_both_languages() {
    assert!(help_text(Locale::Id).contains("/language"));
    assert!(help_text(Locale::En).contains("/language"));
    assert_ne!(help_text(Locale::Id), help_text(Locale::En));
}

#[test]
fn language_message_shows_and_sets_language() {
    assert_eq!(
        language_message(Locale::Id, Locale::Id, None),
        "Bahasa server saat ini: Indonesia"
    );
    assert_eq!(
        language_message(Locale::En, Locale::En, None),
        "Current server language: English"
    );
    assert_eq!(
        language_message(Locale::Id, Locale::Id, Some(Locale::En)),
        "Server language set to: English"
    );
    assert_eq!(
        language_message(Locale::En, Locale::En, Some(Locale::Id)),
        "Bahasa server diatur ke: Indonesia"
    );
}
