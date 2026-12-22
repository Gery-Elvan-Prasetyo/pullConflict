#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    Id,
    En,
}

impl Locale {
    pub fn from_code(value: &str) -> Locale {
        match value.trim().to_ascii_lowercase().as_str() {
            "en" | "en-us" => Locale::En,
            _ => Locale::Id,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Locale::Id => "id",
            Locale::En => "en",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Locale::Id => "Indonesia",
            Locale::En => "English",
        }
    }
}

pub struct Texts {
    pub admin_only: &'static str,
    pub guild_only: &'static str,
    pub help: &'static str,
    pub cycle_done: &'static str,
    pub cycle_running: &'static str,
    pub cycle_failed: &'static str,
    pub latest_page: &'static str,
    pub latest_entry: &'static str,
    pub latest_empty: &'static str,
    pub articles_read_failed: &'static str,
    pub status_title: &'static str,
    pub discord_connected: &'static str,
    pub feeds_configured: &'static str,
    pub feeds_healthy: &'static str,
    pub feeds_failed: &'static str,
    pub articles_discovered: &'static str,
    pub process_uptime: &'static str,
    pub status_failed: &'static str,
    pub subscribed: &'static str,
    pub all_categories: &'static str,
    pub save_failed: &'static str,
    pub unsubscribed: &'static str,
    pub update_failed: &'static str,
    pub no_categories: &'static str,
    pub category_list: &'static str,
    pub categories_failed: &'static str,
    pub settings_title: &'static str,
    pub settings_max_age: &'static str,
    pub settings_max_posts: &'static str,
    pub settings_auto_send: &'static str,
    pub settings_language: &'static str,
    pub settings_hint: &'static str,
    pub hours_unit: &'static str,
    pub settings_failed: &'static str,
    pub language_current: &'static str,
    pub language_set: &'static str,
    pub language_failed: &'static str,
    pub embed_category: &'static str,
    pub embed_source: &'static str,
    pub embed_date: &'static str,
    pub embed_found: &'static str,
    pub embed_fallback_description: &'static str,
    pub intros: [&'static str; 4],
    pub months: [&'static str; 12],
}

static ID: Texts = Texts {
    admin_only: "Perintah ini hanya untuk administrator.",
    guild_only: "Perintah ini hanya bisa dipakai di server Discord.",
    help: "**pullConflict**\n\n/news, ambil dan kirim berita terbaru.\n/latest, lihat artikel terakhir.\n/status, cek kesehatan bot dan feed.\n/subscribe, aktifkan berita di channel ini.\n/unsubscribe, matikan berita di channel ini.\n/categories, lihat kategori.\n/settings, lihat atau ubah pengaturan server.\n/language, ubah bahasa bot di server ini.",
    cycle_done: "Collection selesai. {} artikel baru, {} berhasil dikirim.",
    cycle_running: "Collection lain sedang berjalan. Coba lagi beberapa saat.",
    cycle_failed: "Collection gagal",
    latest_page: "Artikel terbaru, halaman {}.",
    latest_entry: "Artikel {} dari {} · Halaman {}",
    latest_empty: "Belum ada artikel untuk ditampilkan.",
    articles_read_failed: "Artikel gagal dibaca",
    status_title: "**Status pullConflict**",
    discord_connected: "Koneksi Discord: aktif",
    feeds_configured: "Feed dikonfigurasi",
    feeds_healthy: "Feed sehat",
    feeds_failed: "Feed gagal",
    articles_discovered: "Artikel ditemukan",
    process_uptime: "Uptime proses",
    status_failed: "Status database gagal dibaca",
    subscribed: "Berita aktif di channel ini. Kategori: {}",
    all_categories: "semua",
    save_failed: "Gagal menyimpan pengaturan",
    unsubscribed: "Berita dimatikan di channel ini.",
    update_failed: "Gagal memperbarui pengaturan",
    no_categories: "Belum ada kategori yang dikonfigurasi.",
    category_list: "Kategori berita:\n{}",
    categories_failed: "Gagal membaca kategori",
    settings_title: "**Pengaturan server**",
    settings_max_age: "Umur artikel maksimal",
    settings_max_posts: "Maksimal berita per siklus",
    settings_auto_send: "Kirim otomatis: aktif",
    settings_language: "Bahasa",
    settings_hint: "Atur: /settings max_article_age_hours:<angka> max_posts_per_cycle:<angka>",
    hours_unit: "jam",
    settings_failed: "Pengaturan gagal disimpan",
    language_current: "Bahasa server saat ini: {}",
    language_set: "Bahasa server diatur ke: {}",
    language_failed: "Gagal menyimpan bahasa",
    embed_category: "Kategori",
    embed_source: "Sumber",
    embed_date: "Tanggal",
    embed_found: "Ditemukan",
    embed_fallback_description: "Baca artikel lengkapnya di tautan di bawah.",
    intros: [
        "Update terbaru dari dunia developer.",
        "Kabar menarik buat kamu yang ngikutin perkembangan teknologi.",
        "Yang perlu kamu tahu hari ini.",
        "Ringkasan singkat buat developer.",
    ],
    months: [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ],
};

static EN: Texts = Texts {
    admin_only: "This command is for administrators only.",
    guild_only: "This command can only be used in a Discord server.",
    help: "**pullConflict**\n\n/news, fetch and publish the latest news now.\n/latest, show recent articles.\n/status, check bot and feed health.\n/subscribe, enable news in this channel.\n/unsubscribe, disable news in this channel.\n/categories, show news categories.\n/settings, view or change server settings.\n/language, change the bot language in this server.",
    cycle_done: "Collection finished. {} new articles, {} delivered.",
    cycle_running: "Another collection is already running. Try again shortly.",
    cycle_failed: "Collection failed",
    latest_page: "Latest articles, page {}.",
    latest_entry: "Article {} of {} · Page {}",
    latest_empty: "No articles to show yet.",
    articles_read_failed: "Failed to read articles",
    status_title: "**Status pullConflict**",
    discord_connected: "Discord connection: active",
    feeds_configured: "Configured feeds",
    feeds_healthy: "Healthy feeds",
    feeds_failed: "Failed feeds",
    articles_discovered: "Articles discovered",
    process_uptime: "Process uptime",
    status_failed: "Failed to read database status",
    subscribed: "News enabled in this channel. Categories: {}",
    all_categories: "all",
    save_failed: "Failed to save settings",
    unsubscribed: "News disabled in this channel.",
    update_failed: "Failed to update settings",
    no_categories: "No categories configured yet.",
    category_list: "News categories:\n{}",
    categories_failed: "Failed to read categories",
    settings_title: "**Server settings**",
    settings_max_age: "Maximum article age",
    settings_max_posts: "Maximum articles per cycle",
    settings_auto_send: "Auto-send: active",
    settings_language: "Language",
    settings_hint: "Set: /settings max_article_age_hours:<number> max_posts_per_cycle:<number>",
    hours_unit: "hours",
    settings_failed: "Failed to save settings",
    language_current: "Current server language: {}",
    language_set: "Server language set to: {}",
    language_failed: "Failed to save language",
    embed_category: "Category",
    embed_source: "Source",
    embed_date: "Date",
    embed_found: "Found",
    embed_fallback_description: "Read the full article at the link below.",
    intros: [
        "Fresh updates from the developer world.",
        "Interesting reads for anyone following technology.",
        "What you should know today.",
        "A quick summary for developers.",
    ],
    months: [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],
};

pub fn texts(locale: Locale) -> &'static Texts {
    match locale {
        Locale::Id => &ID,
        Locale::En => &EN,
    }
}

pub fn fill(template: &str, values: &[String]) -> String {
    let mut output = String::new();
    let mut rest = template;
    for value in values {
        if let Some((before, after)) = rest.split_once("{}") {
            output.push_str(before);
            output.push_str(value);
            rest = after;
        } else {
            break;
        }
    }
    output.push_str(rest);
    output
}
