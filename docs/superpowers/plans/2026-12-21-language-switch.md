# Language Switch Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Per-guild `/language` command switching bot responses and embeds between Indonesian (`id`) and English (`en`).

**Architecture:** A new `src/i18n.rs` holds `Locale` and static `Texts` per language. `guild_settings.locale` (already in migration 0003) stores the choice; repository helpers read/write it. Every command resolves its guild locale to pick texts, and the publisher builds embeds per target guild locale.

**Tech Stack:** Rust edition 2024, Serenity 0.12, SQLx 0.9 (SQLite), Tokio.

**Spec:** `docs/superpowers/specs/2026-12-21-language-switch-design.md`

## Global Constraints

- Rust only (edition 2024); no new dependencies.
- User-facing Discord text in Indonesian (`id`, default) or English (`en`); code/docs/README English.
- Default/unknown/missing locale falls back to `id`.
- Tests must not need a Discord token.
- `cargo fmt --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release` must pass.

## Review Focus

- Guild with no `guild_settings` row or an unknown `locale` string must default to `id` without error.
- Interaction outside a guild (DM, no `guild_id`) must use `id`.
- One publish cycle targeting guilds with different locales must send each target an embed in that target guild's locale.
- `/settings` updates must not overwrite a previously chosen `locale`.
- English embeds must keep correct labels, intro, month names, and stay within Discord's 6000-character total limit.

---

### Task 1: i18n module (`Locale` + `Texts`)

**Files:**
- Create: `src/i18n.rs`
- Modify: `src/lib.rs` (add `pub mod i18n;`)
- Test: `tests/i18n_tests.rs`

**Interfaces:**
- `pub enum Locale { Id, En }` with derives `Debug, Clone, Copy, PartialEq, Eq, Hash`
  - `pub fn from_code(value: &str) -> Locale` — `"en"` or `"en-US"` → `En`; everything else → `Id`
  - `pub fn code(self) -> &'static str` — `"id"` / `"en"`
  - `pub fn display_name(self) -> &'static str` — `"Indonesia"` / `"English"`
- `pub struct Texts` with fields (all `&'static str` unless noted):
  `admin_only`, `guild_only`, `help`, `cycle_done`, `cycle_running`, `cycle_failed`, `latest_page`, `latest_empty`, `articles_read_failed`, `status_title`, `discord_connected`, `feeds_configured`, `feeds_healthy`, `feeds_failed`, `articles_discovered`, `process_uptime`, `status_failed`, `subscribed`, `all_categories`, `save_failed`, `unsubscribed`, `update_failed`, `no_categories`, `category_list`, `categories_failed`, `settings_title`, `settings_max_age`, `settings_max_posts`, `settings_auto_send`, `settings_language`, `settings_hint`, `hours_unit`, `settings_failed`, `language_current`, `language_set`, `language_failed`, `embed_category`, `embed_source`, `embed_date`, `embed_found`, `embed_fallback_description`, `intros: [&'static str; 4]`, `months: [&'static str; 12]`.
- `pub fn texts(locale: Locale) -> &'static Texts`

- [ ] **Step 1: Write failing tests in `tests/i18n_tests.rs`**

```rust
use pullconflict::i18n::{Locale, texts};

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
    assert_eq!(texts(Locale::Id).admin_only, "Perintah ini hanya untuk administrator.");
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test i18n_tests`
Expected: FAIL (module `pullconflict::i18n` does not exist)

- [ ] **Step 3: Implement `src/i18n.rs` and add `pub mod i18n;` in `src/lib.rs`**

Indonesian strings keep current wording (existing tests depend on default `id`). Exact values:

```rust
// Indonesian
admin_only: "Perintah ini hanya untuk administrator."
guild_only: "Perintah ini hanya bisa dipakai di server Discord."
help: "**pullConflict**\n\n/news, ambil dan kirim berita terbaru.\n/latest, lihat artikel terakhir.\n/status, cek kesehatan bot dan feed.\n/subscribe, aktifkan berita di channel ini.\n/unsubscribe, matikan berita di channel ini.\n/categories, lihat kategori.\n/settings, lihat atau ubah pengaturan server.\n/language, ubah bahasa bot di server ini."
cycle_done: "Collection selesai. {} artikel baru, {} berhasil dikirim."
cycle_running: "Collection lain sedang berjalan. Coba lagi beberapa saat."
cycle_failed: "Collection gagal"
latest_page: "Artikel terbaru, halaman {}."
latest_empty: "Belum ada artikel untuk ditampilkan."
articles_read_failed: "Artikel gagal dibaca"
status_title: "**Status pullConflict**"
discord_connected: "Koneksi Discord: aktif"
feeds_configured: "Feed dikonfigurasi"
feeds_healthy: "Feed sehat"
feeds_failed: "Feed gagal"
articles_discovered: "Artikel ditemukan"
process_uptime: "Uptime proses"
status_failed: "Status database gagal dibaca"
subscribed: "Berita aktif di channel ini. Kategori: {}"
all_categories: "semua"
save_failed: "Gagal menyimpan pengaturan"
unsubscribed: "Berita dimatikan di channel ini."
update_failed: "Gagal memperbarui pengaturan"
no_categories: "Belum ada kategori yang dikonfigurasi."
category_list: "Kategori berita:\n{}"
categories_failed: "Gagal membaca kategori"
settings_title: "**Pengaturan server**"
settings_max_age: "Umur artikel maksimal"
settings_max_posts: "Maksimal berita per siklus"
settings_auto_send: "Kirim otomatis: aktif"
settings_language: "Bahasa"
settings_hint: "Atur: /settings max_article_age_hours:<angka> max_posts_per_cycle:<angka>"
hours_unit: "jam"
settings_failed: "Pengaturan gagal disimpan"
language_current: "Bahasa server saat ini: {}"
language_set: "Bahasa server diatur ke: {}"
language_failed: "Gagal menyimpan bahasa"
embed_category: "Kategori"
embed_source: "Sumber"
embed_date: "Tanggal"
embed_found: "Ditemukan"
embed_fallback_description: "Baca artikel lengkapnya di tautan di bawah."
intros: [
    "Update terbaru dari dunia developer.",
    "Kabar menarik buat kamu yang ngikutin perkembangan teknologi.",
    "Yang perlu kamu tahu hari ini.",
    "Ringkasan singkat buat developer.",
]
months: ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"]
```

English values:

```rust
admin_only: "This command is for administrators only."
guild_only: "This command can only be used in a Discord server."
help: "**pullConflict**\n\n/news, fetch and publish the latest news now.\n/latest, show recent articles.\n/status, check bot and feed health.\n/subscribe, enable news in this channel.\n/unsubscribe, disable news in this channel.\n/categories, show news categories.\n/settings, view or change server settings.\n/language, change the bot language in this server."
cycle_done: "Collection finished. {} new articles, {} delivered."
cycle_running: "Another collection is already running. Try again shortly."
cycle_failed: "Collection failed"
latest_page: "Latest articles, page {}."
latest_empty: "No articles to show yet."
articles_read_failed: "Failed to read articles"
status_title: "**Status pullConflict**"
discord_connected: "Discord connection: active"
feeds_configured: "Configured feeds"
feeds_healthy: "Healthy feeds"
feeds_failed: "Failed feeds"
articles_discovered: "Articles discovered"
process_uptime: "Process uptime"
status_failed: "Failed to read database status"
subscribed: "News enabled in this channel. Categories: {}"
all_categories: "all"
save_failed: "Failed to save settings"
unsubscribed: "News disabled in this channel."
update_failed: "Failed to update settings"
no_categories: "No categories configured yet."
category_list: "News categories:\n{}"
categories_failed: "Failed to read categories"
settings_title: "**Server settings**"
settings_max_age: "Maximum article age"
settings_max_posts: "Maximum articles per cycle"
settings_auto_send: "Auto-send: active"
settings_language: "Language"
settings_hint: "Set: /settings max_article_age_hours:<number> max_posts_per_cycle:<number>"
hours_unit: "hours"
settings_failed: "Failed to save settings"
language_current: "Current server language: {}"
language_set: "Server language set to: {}"
language_failed: "Failed to save language"
embed_category: "Category"
embed_source: "Source"
embed_date: "Date"
embed_found: "Found"
embed_fallback_description: "Read the full article at the link below."
intros: [
    "Fresh updates from the developer world.",
    "Interesting reads for anyone following technology.",
    "What you should know today.",
    "A quick summary for developers.",
]
months: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test i18n_tests`
Expected: 4 tests pass

- [ ] **Step 5: Commit**

```bash
git add src/i18n.rs src/lib.rs tests/i18n_tests.rs docs/superpowers/specs/2026-12-21-language-switch-design.md docs/superpowers/plans/2026-12-21-language-switch.md
git commit -m "feat: add i18n locale and texts module"
```

---

### Task 2: Repository guild locale helpers

**Files:**
- Modify: `src/database/repositories.rs` (add `use crate::i18n::Locale;`, add functions near `upsert_guild_settings` around line 429)
- Test: `tests/i18n_tests.rs` (append)

**Interfaces:**
- Consumes: `Locale` from Task 1.
- Produces:
  - `pub async fn guild_locale(pool: &SqlitePool, guild_id: &str) -> AppResult<Locale>`
  - `pub async fn set_guild_locale(pool: &SqlitePool, guild_id: &str, locale: Locale) -> AppResult<()>`

- [ ] **Step 1: Append failing tests to `tests/i18n_tests.rs`**

```rust
use pullconflict::database::repositories::{guild_locale, set_guild_locale, upsert_guild_settings};
use pullconflict::database::{connect, migrate};
use sqlx::sqlite::SqlitePool;

async fn pool() -> SqlitePool {
    let pool = connect("sqlite::memory:").await.unwrap();
    migrate(&pool).await.unwrap();
    pool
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
    upsert_guild_settings(&pool, "g1", Some(24), Some(7)).await.unwrap();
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test i18n_tests`
Expected: compile error — `guild_locale` / `set_guild_locale` not found

- [ ] **Step 3: Implement in `src/database/repositories.rs`**

`guild_locale` selects `locale` from `guild_settings WHERE guild_id = ?`; missing row or NULL or unknown code → `Locale::from_code` (which defaults `Id`). `set_guild_locale` upserts:

```sql
INSERT INTO guild_settings (guild_id, locale, created_at, updated_at)
VALUES (?, ?, datetime('now'), datetime('now'))
ON CONFLICT(guild_id) DO UPDATE SET
  locale = excluded.locale,
  updated_at = datetime('now')
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test i18n_tests`
Expected: 8 tests pass

- [ ] **Step 5: Commit**

```bash
git add src/database/repositories.rs tests/i18n_tests.rs
git commit -m "feat: add guild locale repository helpers"
```

---

### Task 3: Locale-aware formatting, embeds, and per-guild publishing

**Files:**
- Modify: `src/utils/formatting.rs`
- Modify: `src/news/publisher.rs`
- Modify: `src/scheduler/worker.rs` (retry path around line 254)
- Test: `tests/publisher_tests.rs`

**Interfaces:**
- Consumes: `Locale`, `texts` (Task 1); `guild_locale` (Task 2).
- Produces:
  - `src/utils/formatting.rs`
    - `pub fn intro_for(article: &Article, locale: Locale) -> &'static str`
    - `pub fn embed_description(article: &Article, locale: Locale) -> String`
    - `pub fn format_id(timestamp: DateTime<Utc>, locale: Locale) -> String`
  - `src/news/publisher.rs`
    - `pub fn embed_content(article: &Article, locale: Locale) -> EmbedContent`
    - `pub fn content_to_embed(content: &EmbedContent, locale: Locale) -> CreateEmbed`
    - `pub fn build_embed(article: &Article, locale: Locale) -> CreateEmbed`
    - `publish_pending` unchanged signature; resolves locale per target guild via `guild_locale(...).await.unwrap_or(Locale::Id)` and caches embeds per `Locale` in a `HashMap<Locale, CreateEmbed>`.

- [ ] **Step 1: Update existing tests + add new failing tests in `tests/publisher_tests.rs`**

Update existing calls to pass `Locale::Id`:
- `embed_content(&article, Locale::Id)`
- `embed_content(&article(), Locale::Id)`
- `build_embed(&article(), Locale::Id)`
- limit test: use `Locale::Id` labels (`"Kategori"`, `"Sumber"`, `"Tanggal"`) and add the same check for `Locale::En` labels (`"Category"`, `"Source"`, `"Date"`).

Add tests:

```rust
use pullconflict::database::repositories::{guild_locale, set_guild_locale};
use pullconflict::i18n::{Locale, texts};
use std::sync::{Arc, Mutex};

#[test]
fn embed_uses_english_labels_and_date_when_locale_en() {
    let mut article = article();
    article.published_at = Some(Utc.with_ymd_and_hms(2026, 5, 21, 11, 0, 0).unwrap());
    let content = embed_content(&article, Locale::En);
    assert!(content.description.contains(texts(Locale::En).intros[0])
        || texts(Locale::En).intros.iter().any(|i| content.description.contains(i)));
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
    assert_eq!(pullconflict::utils::formatting::format_id(ts, Locale::Id), "21 Des 2026, 11:00 UTC");
    assert_eq!(pullconflict::utils::formatting::format_id(ts, Locale::En), "21 Dec 2026, 11:00 UTC");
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
        self.sent.lock().unwrap().push((channel_id.to_string(), json));
        Ok(99)
    }
}

#[tokio::test]
async fn publish_pending_uses_each_guild_locale() {
    let pool = pool().await;
    set_guild_locale(&pool, "guild-en", Locale::En).await.unwrap();
    let article_id = insert_article(&pool, &article()).await.unwrap().unwrap();
    let sender = RecordingSender::default();
    let targets = vec![
        DeliveryTarget { guild_id: "guild-en".to_string(), channel_id: "ch-en".to_string() },
        DeliveryTarget { guild_id: "guild-id".to_string(), channel_id: "ch-id".to_string() },
    ];

    let count = publish_pending(&sender, &pool, article_id, &targets).await.unwrap();
    assert_eq!(count, 2);

    let sent = sender.sent.lock().unwrap().clone();
    let en = sent.iter().find(|(channel, _)| channel == "ch-en").unwrap().1.clone();
    let id = sent.iter().find(|(channel, _)| channel == "ch-id").unwrap().1.clone();
    assert!(en.contains("\"name\":\"Category\""), "english embed: {en}");
    assert!(id.contains("\"name\":\"Kategori\""), "indonesian embed: {id}");
    assert_eq!(guild_locale(&pool, "guild-id").await.unwrap(), Locale::Id);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test publisher_tests`
Expected: compile errors for new `Locale` arguments / missing imports

- [ ] **Step 3: Implement formatting changes in `src/utils/formatting.rs`**

- `intro_for` picks from `texts(locale).intros` using the same hash.
- `embed_description` uses `texts(locale).embed_fallback_description` when description empty.
- `format_id` uses `texts(locale).months[(timestamp.month() - 1) as usize]`.

- [ ] **Step 4: Implement publisher & scheduler changes**

- `embed_content(article, locale)`: date uses `format_id(..., locale)`; estimated or missing `published_at` uses `format!("{} {}", texts(locale).embed_found, format_id(article.discovered_at, locale))`.
- `content_to_embed(content, locale)`: field names from `texts(locale).embed_category`, `embed_source`, `embed_date`.
- `build_embed(article, locale)` = `content_to_embed(&embed_content(article, locale), locale)`.
- `publish_pending`: for each target compute `let locale = guild_locale(pool, &target.guild_id).await.unwrap_or(Locale::Id);` then `let embed = embeds.entry(locale).or_insert_with(|| build_embed(&article, locale));` and pass `embed` to `send_embed`.
- `scheduler/worker.rs` retry loop: `let locale = crate::database::repositories::guild_locale(&state.pool, &row.guild_id).await.unwrap_or(crate::i18n::Locale::Id); let embed = build_embed(&article, locale);`.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test --test publisher_tests`
Expected: all tests pass

- [ ] **Step 6: Commit**

```bash
git add src/utils/formatting.rs src/news/publisher.rs src/scheduler/worker.rs tests/publisher_tests.rs
git commit -m "feat: localize embeds per target guild locale"
```

---

### Task 4: Commands use texts per guild locale

**Files:**
- Modify: `src/bot/commands/mod.rs`
- Modify: `src/bot/commands/help.rs`, `latest.rs`, `status.rs`, `news.rs`, `subscribe.rs`, `unsubscribe.rs`, `categories.rs`, `settings.rs`
- Modify: `src/bot/events.rs`
- Test: `tests/i18n_tests.rs` (append)

**Interfaces:**
- Consumes: `Locale`, `texts`, `guild_locale`.
- Produces (in `src/bot/commands/mod.rs`):
  - `pub async fn locale_for_guild(pool: &sqlx::SqlitePool, guild_id: Option<serenity::model::id::GuildId>) -> Locale` — `None` → `Id`; `Some(g)` → `guild_locale(pool, &g.to_string()).await.unwrap_or(Locale::Id)`
  - `pub fn help_text(locale: crate::i18n::Locale) -> &'static str` → `crate::i18n::texts(locale).help`
  - `help::execute` signature becomes `(ctx: &Context, command: &CommandInteraction, pool: &sqlx::SqlitePool)`

- [ ] **Step 1: Append failing tests to `tests/i18n_tests.rs`**

```rust
use pullconflict::bot::commands::{help_text, locale_for_guild};
use serenity::model::id::GuildId;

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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test i18n_tests`
Expected: compile error — `locale_for_guild` / `help_text` signature mismatch

- [ ] **Step 3: Implement command locale resolution and translated texts**

Use `let locale = locale_for_guild(&state.pool, command.guild_id).await;` (or `pool` for pool-only commands) in each command, then replace hardcoded strings with `texts(locale)`:

- `help.rs`: content `help_text(locale)`; takes `pool` parameter; `events.rs` route passes `&self.state.pool`.
- `latest.rs`: locale; `build_embed(&row.to_article(), locale)`; content `format!(texts(locale).latest_page, page)`; empty `texts(locale).latest_empty.to_string()`; error `format!("{}: {error}", texts(locale).articles_read_failed)`.
- `status.rs`: locale; build with labels (`status_title`, `discord_connected`, `feeds_configured`, `feeds_healthy`, `feeds_failed`, `articles_discovered`, `process_uptime`); error `format!("{}: {error}", texts(locale).status_failed)`.
- `news.rs`: locale; admin-only `texts(locale).admin_only`; success `format!(texts(locale).cycle_done, report.inserted, report.published)`; running `texts(locale).cycle_running`; other error `format!("{}: {error}", texts(locale).cycle_failed)`.
- `subscribe.rs`: locale; admin_only; guild_only; success `format!(texts(locale).subscribed, categories_display)` where empty list → `texts(locale).all_categories`; error `format!("{}: {error}", texts(locale).save_failed)`.
- `unsubscribe.rs`: locale; admin_only; guild_only; success `texts(locale).unsubscribed`; error `format!("{}: {error}", texts(locale).update_failed)`.
- `categories.rs`: locale; no categories `texts(locale).no_categories`; list `format!(texts(locale).category_list, joined)`; errors `format!("{}: {error}", texts(locale).categories_failed)`.
- `settings.rs`: locale; admin_only; guild_only; display:
  ```rust
  format!(
      "{}\n{}: {} {}\n{}: {}\n{}\n{}: {}\n\n{}",
      texts(locale).settings_title,
      texts(locale).settings_max_age, max_age_display, texts(locale).hours_unit,
      texts(locale).settings_max_posts, max_posts_display,
      texts(locale).settings_auto_send,
      texts(locale).settings_language, locale.display_name(),
      texts(locale).settings_hint
  )
  ```
  failure `format!("{}: {error}", texts(locale).settings_failed)`.
- `src/bot/commands/mod.rs`: `definitions()` add localized descriptions on every command and option (`description_localized("id", ...)`, `description_localized("en-US", ...)`); base description stays Indonesian.
  English description values:
  - news: "Fetch and publish the latest news now"
  - latest: "Show recent articles"
  - latest page option: "Page number"
  - status: "Show bot and feed status"
  - help: "Show pullConflict help"
  - subscribe: "Enable news in this channel"
  - subscribe category option: "News category, leave empty for all"
  - unsubscribe: "Disable news in this channel"
  - categories: "Show news categories"
  - settings: "View and change server settings"
  - settings max_article_age_hours option: "Maximum article age in hours"
  - settings max_posts_per_cycle option: "Maximum articles per cycle"

- [ ] **Step 4: Run tests and check compile**

Run: `cargo test --test i18n_tests && cargo check --all-targets`
Expected: tests pass, check succeeds

- [ ] **Step 5: Commit**

```bash
git add src/bot tests/i18n_tests.rs
git commit -m "feat: localize slash command responses by guild locale"
```

---

### Task 5: `/language` command

**Files:**
- Create: `src/bot/commands/language.rs`
- Modify: `src/bot/commands/mod.rs` (add `pub mod language;`, add command definition)
- Modify: `src/bot/events.rs` (route `"language"`)
- Test: `tests/i18n_tests.rs` (append)

**Interfaces:**
- Consumes: `Locale`, `texts`, `locale_for_guild`, `guild_locale`, `set_guild_locale`.
- Produces:
  - `src/bot/commands/language.rs`
    - `pub async fn execute(ctx: &Context, command: &CommandInteraction, state: &Arc<AppState>) -> serenity::Result<()>`
    - `pub fn language_message(ui_locale: Locale, current: Locale, selected: Option<Locale>) -> String` — `Some(new)` → `format!(texts(new).language_set, new.display_name())`; `None` → `format!(texts(ui_locale).language_current, current.display_name())`
  - Definition:
    ```rust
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
            .description_localized("en-US", "New language for this server")
            .required(false)
            .add_string_choice("Bahasa Indonesia", "id")
            .add_string_choice("English", "en"),
        )
    ```

- [ ] **Step 1: Append failing tests to `tests/i18n_tests.rs`**

```rust
use pullconflict::bot::commands::language::language_message;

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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test i18n_tests`
Expected: compile error — module/function missing

- [ ] **Step 3: Implement `language.rs`, register command and handler**

`execute`:
1. `let locale = locale_for_guild(&state.pool, command.guild_id).await;`
2. If not admin (`ADMINISTRATOR` or `MANAGE_GUILD`, same check as `settings.rs`) → respond ephemeral `texts(locale).admin_only`.
3. `let Some(guild_id) = command.guild_id else { ... texts(locale).guild_only ... }`
4. Parse optional `language` option: string value mapped with `Locale::from_code`.
5. If `Some(selected)`: `match set_guild_locale(&state.pool, &guild_id.to_string(), selected).await` → Ok: `language_message(selected, locale, Some(selected))`; Err: `format!("{}: {error}", texts(locale).language_failed)`.
6. If `None`: `language_message(locale, locale, None)`.
7. Respond ephemeral `CreateInteractionResponseMessage::new().content(text)`.

Register in `mod.rs` (`pub mod language;` + definition) and `events.rs` (`"language" => commands::language::execute(ctx, &command, &self.state).await`).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test i18n_tests`
Expected: all tests pass

- [ ] **Step 5: Commit**

```bash
git add src/bot/commands/language.rs src/bot/commands/mod.rs src/bot/events.rs tests/i18n_tests.rs
git commit -m "feat: add per-guild /language command"
```

---

### Task 6: README + full verification

**Files:**
- Modify: `README.md` (commands table + language note)
- Verification only otherwise

**Interfaces:** none.

- [ ] **Step 1: Update `README.md`**

Add to the commands table:
```markdown
| `/language [language]` | View or change server language (`id` / `en`) | Admin |
```
And a line under Commands: "Default language is Indonesian; `/language` switches the server to English for command replies and embeds."

- [ ] **Step 2: Run full verification**

Run each and confirm exit 0:
```bash
cargo fmt --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test --all-targets --no-fail-fast
cargo build --release
```
Expected: all pass; test count increases by new tests.

- [ ] **Step 3: Commit and push**

```bash
git add README.md
git commit -m "docs: document /language command"
git push origin main
```
