pub mod categories;
pub mod help;
pub mod language;
pub mod latest;
pub mod news;
pub mod settings;
pub mod status;
pub mod subscribe;
pub mod unsubscribe;

use serenity::builder::{CreateCommand, CreateCommandOption};
use serenity::model::application::CommandOptionType;
use serenity::model::id::GuildId;
use sqlx::SqlitePool;

use crate::database::repositories::guild_locale;
use crate::i18n::{Locale, texts};

pub fn definitions() -> Vec<CreateCommand> {
    vec![
        CreateCommand::new("news")
            .description("Ambil dan kirim berita terbaru sekarang")
            .description_localized("id", "Ambil dan kirim berita terbaru sekarang")
            .description_localized("en-US", "Fetch and publish the latest news now"),
        CreateCommand::new("latest")
            .description("Tampilkan artikel terbaru")
            .description_localized("id", "Tampilkan artikel terbaru")
            .description_localized("en-US", "Show recent articles")
            .add_option(
                CreateCommandOption::new(CommandOptionType::Integer, "page", "Nomor halaman")
                    .description_localized("id", "Nomor halaman")
                    .description_localized("en-US", "Page number")
                    .required(false)
                    .min_int_value(1),
            ),
        CreateCommand::new("status")
            .description("Tampilkan status bot dan feed")
            .description_localized("id", "Tampilkan status bot dan feed")
            .description_localized("en-US", "Show bot and feed status"),
        CreateCommand::new("help")
            .description("Tampilkan bantuan pullConflict")
            .description_localized("id", "Tampilkan bantuan pullConflict")
            .description_localized("en-US", "Show pullConflict help"),
        CreateCommand::new("subscribe")
            .description("Aktifkan berita di channel ini")
            .description_localized("id", "Aktifkan berita di channel ini")
            .description_localized("en-US", "Enable news in this channel")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "category",
                    "Kategori berita, kosongkan untuk semua",
                )
                .description_localized("id", "Kategori berita, kosongkan untuk semua")
                .description_localized("en-US", "News category, leave empty for all")
                .required(false),
            ),
        CreateCommand::new("unsubscribe")
            .description("Matikan berita di channel ini")
            .description_localized("id", "Matikan berita di channel ini")
            .description_localized("en-US", "Disable news in this channel"),
        CreateCommand::new("categories")
            .description("Tampilkan kategori berita")
            .description_localized("id", "Tampilkan kategori berita")
            .description_localized("en-US", "Show news categories"),
        CreateCommand::new("settings")
            .description("Tampilkan dan ubah pengaturan server")
            .description_localized("id", "Tampilkan dan ubah pengaturan server")
            .description_localized("en-US", "View and change server settings")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "max_article_age_hours",
                    "Umur artikel maksimal dalam jam",
                )
                .description_localized("id", "Umur artikel maksimal dalam jam")
                .description_localized("en-US", "Maximum article age in hours")
                .required(false)
                .min_int_value(1),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "max_posts_per_cycle",
                    "Maksimal berita per siklus",
                )
                .description_localized("id", "Maksimal berita per siklus")
                .description_localized("en-US", "Maximum articles per cycle")
                .required(false)
                .min_int_value(1),
            ),
        CreateCommand::new("language")
            .description("Tampilkan atau ubah bahasa bot di server ini")
            .description_localized("id", "Tampilkan atau ubah bahasa bot di server ini")
            .description_localized("en-US", "View or change the bot language in this server")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "language",
                    "Bahasa baru untuk server ini",
                )
                .description_localized("id", "Bahasa baru untuk server ini")
                .description_localized("en-US", "New language for this server")
                .required(false)
                .add_string_choice("Bahasa Indonesia", "id")
                .add_string_choice("English", "en"),
            ),
    ]
}

pub async fn locale_for_guild(pool: &SqlitePool, guild_id: Option<GuildId>) -> Locale {
    match guild_id {
        Some(guild_id) => guild_locale(pool, &guild_id.to_string())
            .await
            .unwrap_or(Locale::Id),
        None => Locale::Id,
    }
}

pub fn help_text(locale: Locale) -> &'static str {
    texts(locale).help
}
