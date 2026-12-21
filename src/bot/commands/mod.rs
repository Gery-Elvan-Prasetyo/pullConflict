pub mod categories;
pub mod help;
pub mod latest;
pub mod news;
pub mod settings;
pub mod status;
pub mod subscribe;
pub mod unsubscribe;

use serenity::builder::{CreateCommand, CreateCommandOption};
use serenity::model::application::CommandOptionType;

pub fn definitions() -> Vec<CreateCommand> {
    vec![
        CreateCommand::new("news").description("Ambil dan kirim berita terbaru sekarang"),
        CreateCommand::new("latest")
            .description("Tampilkan artikel terbaru")
            .add_option(
                CreateCommandOption::new(CommandOptionType::Integer, "page", "Nomor halaman")
                    .required(false)
                    .min_int_value(1),
            ),
        CreateCommand::new("status").description("Tampilkan status bot dan feed"),
        CreateCommand::new("help").description("Tampilkan bantuan pullConflict"),
        CreateCommand::new("subscribe")
            .description("Aktifkan berita di channel ini")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "category",
                    "Kategori berita, kosongkan untuk semua",
                )
                .required(false),
            ),
        CreateCommand::new("unsubscribe").description("Matikan berita di channel ini"),
        CreateCommand::new("categories").description("Tampilkan kategori berita"),
        CreateCommand::new("settings")
            .description("Tampilkan dan ubah pengaturan server")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "max_article_age_hours",
                    "Umur artikel maksimal dalam jam",
                )
                .required(false)
                .min_int_value(1),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "max_posts_per_cycle",
                    "Maksimal berita per siklus",
                )
                .required(false)
                .min_int_value(1),
            ),
    ]
}

pub fn help_text() -> &'static str {
    "**pullConflict**\n\n/news, ambil dan kirim berita terbaru.\n/latest, lihat artikel terakhir.\n/status, cek kesehatan bot dan feed.\n/subscribe, aktifkan berita di channel ini.\n/unsubscribe, matikan berita di channel ini.\n/categories, lihat kategori.\n/settings, lihat atau ubah pengaturan server."
}
