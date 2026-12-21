# pullConflict Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Binary Rust modular monolith yang mengambil feed RSS/Atom, menyimpan artikel di SQLite, dan memublikasikan embed berbahasa Indonesia ke Discord dengan delivery state yang benar.

**Architecture:** Pipeline async terpusat di `scheduler::worker::run_cycle`. Satu collector global; publisher di belakang trait agar bisa diuji tanpa Discord. SQLite adalah sumber kebenaran dedup dan delivery.

**Tech Stack:** Rust 2024, Tokio, Serenity 0.12, Reqwest 0.13, feed-rs 3, SQLx 0.9 SQLite, toml, tracing, chrono, sha2, thiserror.

**Spec:** `docs/superpowers/specs/2026-12-21-pullconflict-design.md`

## Global Constraints

- Rust edition 2024; backend Rust saja.
- Pesan Discord berbahasa Indonesia; kode dan docs English.
- Tidak ada `unwrap`/`expect` pada path runtime yang bisa gagal.
- Artikel tidak boleh ditandai `published` sebelum Discord mengembalikan message ID.
- Feed definitions hanya dari `config/feeds.toml`.
- Defaults: poll 3600000 ms, max posts 5, max age 72 jam, timeout 15 s, concurrency 5.
- Input RSS tidak tepercaya: strip HTML, jangan render HTML mentah.
- Automated tests tidak memakai token Discord.

## Review Focus

- RSS entry tanpa tanggal harus memakai discovery time dan ditandai estimated, bukan tanggal publikasi palsu.
- Dua entry dengan canonical URL sama dalam satu siklus tidak boleh dikirim dua kali.
- Kegagalan satu feed tidak boleh membatalkan feed lain atau siklus.
- Discord gagal kirim harus meninggalkan delivery yang bisa diretry, bukan `published`.
- Guild A tidak boleh melihat atau menerima konfigurasi guild B.

---

### Task 1: Foundation (config, error, constants, schema)

**Files:**
- Modify: `Cargo.toml`
- Create: `src/lib.rs`, `src/main.rs`, `src/config.rs`, `src/error.rs`, `src/constants.rs`
- Create: `src/database/mod.rs`, `src/database/connection.rs`, `src/database/migrations.rs`
- Create: `migrations/0001_initial.sql`
- Create: `.env.example`, `.gitignore`, `config/feeds.toml`
- Test: `tests/config_tests.rs`

**Interfaces:**
- Produces: `Config::from_map(iter) -> Result<Config, AppError>`, `Config::from_env()`, fields `discord_token`, `database_url`, `poll_interval: Duration`, `max_posts_per_cycle: usize`, `max_article_age_hours: i64`, `http_timeout: Duration`, `max_concurrent_feeds: usize`, `feeds_path: PathBuf`.
- Produces: `database::connect(&str) -> Result<SqlitePool, AppError>`, `database::migrate(&SqlitePool)`.
- Produces: `AppError` with `Config(String)` variant whose Display is Indonesian.

- [ ] Write `tests/config_tests.rs`: defaults with only `DISCORD_TOKEN`; missing token error contains `DISCORD_TOKEN`; invalid `MAX_POSTS_PER_CYCLE` error; `POLL_INTERVAL` parsed as ms.
- [ ] Run `cargo test --test config_tests`; expect compile failure.
- [ ] Implement `Config`, `AppError`, constants, connection, migrations, SQL schema with unique canonical URL and unique `(source_name, guid)` partial index, `article_deliveries` unique `(article_id, guild_id, channel_id)`.
- [ ] Run `cargo test --test config_tests`; expect pass.

### Task 2: Feed registry, collector, parser

**Files:**
- Create: `src/sources/mod.rs`, `src/sources/registry.rs`
- Create: `src/news/mod.rs`, `src/news/model.rs`, `src/news/collector.rs`, `src/news/parser.rs`
- Test: `tests/rss_tests.rs`

**Interfaces:**
- Produces: `FeedSource { name, url, category, enabled: bool, priority: i64 }`, `registry::load(&Path) -> Result<Vec<FeedSource>, AppError>`, `registry::enabled(Vec<FeedSource>) -> Vec<FeedSource>`.
- Produces: `collector::FeedClient::new(Duration) -> Result<FeedClient, AppError>`, `fetch(&self, &str) -> Result<Vec<u8>, AppError>`, `is_retryable_status(u16) -> bool`, `backoff_delay(u32) -> Duration`.
- Produces: `parser::parse_feed(&[u8], &FeedSource) -> Result<Vec<RawArticle>, AppError>`.
- Produces: `RawArticle` fields `guid: Option<String>`, `title: String`, `url: String`, `description: String`, `published_at: Option<DateTime<Utc>>`, `source_name: String`, `source_url: String`, `category: String`.

- [ ] Write `tests/rss_tests.rs`: RSS 2.0 sample parses title/link/description; Atom sample parses; invalid XML is `Err`; entry without title or link is skipped; missing date yields `None`.
- [ ] Run `cargo test --test rss_tests`; expect failure.
- [ ] Implement registry with URL validation and duplicate-name rejection; parser maps feed-rs entries; collector sets `User-Agent: pullConflict/0.1`, timeout, retries only 408/429/5xx/network with backoff.
- [ ] Run `cargo test --test rss_tests`; expect pass.

### Task 3: Validation, normalization, processing

**Files:**
- Create: `src/news/validator.rs`, `src/news/processor.rs`
- Create: `src/utils/mod.rs`, `src/utils/formatting.rs`, `src/utils/time.rs`
- Test: `tests/processor_tests.rs`

**Interfaces:**
- Produces: `Article` fields as in `news/model.rs` plus `published_at_estimated: bool`, `discovered_at`, `content_hash`.
- Produces: `validator::build_article(RawArticle, DateTime<Utc>) -> Result<Article, AppError>`, `normalize_url(&str) -> Result<String, AppError>`, `clean_text(&str) -> String`.
- Produces: `processor::is_fresh(&Article, DateTime<Utc>, i64) -> bool`, `processor::score(&Article, i64, DateTime<Utc>) -> f64`, `processor::rank(Vec<Article>, &HashMap<String,i64>, DateTime<Utc>, usize) -> Vec<Article>`.
- Produces: `formatting::truncate_chars(&str, usize) -> String`, `formatting::intro_for(&Article) -> &'static str`, `time::format_id(DateTime<Utc>) -> String`.

- [ ] Write `tests/processor_tests.rs`: URL normalization drops fragment and `utm_*`; HTML entities/tags cleaned; missing title/url rejected; future date beyond tolerance rejected; missing date sets estimated; age filter; score prefers fresher and higher priority; rank truncates and orders.
- [ ] Run `cargo test --test processor_tests`; expect failure.
- [ ] Implement validator/processor/utils.
- [ ] Run `cargo test --test processor_tests`; expect pass.

### Task 4: Repositories and delivery state

**Files:**
- Create: `src/database/repositories.rs`
- Test: `tests/database_tests.rs`

**Interfaces:**
- Produces: `repositories::upsert_sources`, `record_feed_result`, `insert_article -> Result<Option<i64>>`, `list_recent(limit)`, `feed_summary() -> FeedSummary`, `create_run`, `finish_run`, `guild_settings`, `upsert_guild_settings`, `add_subscription`, `remove_subscription`, `subscriptions_for(guild)`, `targets_for_category(category)`, `ensure_delivery`, `mark_delivery_sent`, `mark_delivery_failed`, `retryable_deliveries`.

- [ ] Write `tests/database_tests.rs` against `sqlite::memory:`: migrations apply; duplicate canonical URL rejected; duplicate `(source, guid)` rejected; delivery starts `pending`, becomes `published` only via `mark_delivery_sent`, failed row is retryable; guild subscriptions do not leak.
- [ ] Run `cargo test --test database_tests`; expect failure.
- [ ] Implement repositories with SQLx runtime queries.
- [ ] Run `cargo test --test database_tests`; expect pass.

### Task 5: Embed builder and publisher

**Files:**
- Create: `src/news/publisher.rs`
- Test: `tests/publisher_tests.rs`

**Interfaces:**
- Produces: `publisher::build_embed(&Article) -> CreateEmbed` (brand color `#5865F2`, footer `pullConflict • The developer world, pulled together.`, title original, source/category/date fields, URL link).
- Produces: `publisher::publish_pending<S: DiscordSender>(&S, &SqlitePool, &Article, article_id, &[DeliveryTarget]) -> Result<usize, AppError>`; `trait DiscordSender { fn send_embed(...) -> impl Future<Output=Result<u64, AppError>>; }` implemented by Serenity sender and test fake.

- [ ] Write `tests/publisher_tests.rs`: embed respects Discord limits and keeps title/url; fake sender failure leaves delivery `failed`; retry success marks `published` and stores message id; second publish of published row sends nothing.
- [ ] Run `cargo test --test publisher_tests`; expect failure.
- [ ] Implement publisher.
- [ ] Run `cargo test --test publisher_tests`; expect pass.

### Task 6: Discord bot, commands, subscriptions

**Files:**
- Create: `src/bot/mod.rs`, `src/bot/client.rs`, `src/bot/events.rs`, `src/bot/commands/mod.rs`, `news.rs`, `latest.rs`, `status.rs`, `help.rs`, `subscribe.rs`
- Create: `src/app.rs` (AppState)

**Interfaces:**
- Produces: `AppState { pool, config: Arc<Config>, feeds: Vec<FeedSource>, started_at: DateTime<Utc>, http: Arc<Http>, collection_lock: Arc<Mutex<()>> }`.
- Produces: `commands::definitions() -> Vec<CreateCommand>`, `commands::handle(&AppState, &Context, &Interaction)`.
- Produces: `bot::client::start(AppState) -> Result<(), AppError>`.

- [ ] Implement `AppState`, command definitions with Indonesian descriptions, permission gate (`ADMINISTRATOR` or `MANAGE_GUILD`) for `/news`, `/status`, `/subscribe`, `/unsubscribe`, `/settings`, ephemeral admin responses, `/latest page` option, `/categories`, `/help`.
- [ ] `cargo check` after module wiring; expect success.

### Task 7: Scheduler, main wiring, shutdown

**Files:**
- Create: `src/scheduler/mod.rs`, `src/scheduler/worker.rs`
- Modify: `src/main.rs`, `src/lib.rs`

**Interfaces:**
- Produces: `scheduler::worker::run_cycle(&AppState, Trigger) -> Result<CycleReport, AppError>`, `scheduler::worker::spawn(AppState) -> JoinHandle<()>`.
- `CycleReport { feeds_total, feeds_ok, feeds_failed, discovered, inserted, published }`.

- [ ] Implement cycle: run row, concurrent fetch with `buffer_unordered`, per-feed health, validation, DB dedup, rank, targets, publish, retry failed deliveries, finish run.
- [ ] Scheduler: initial cycle after ready, then interval; `try_lock` skips overlap; graceful shutdown via signal and shard manager.
- [ ] `cargo check`; expect success.

### Task 8: Docs, deployment, final verification

**Files:**
- Create: `README.md`, `.env.example`, `deploy/pullconflict.service`, `LICENSE`, `data/.gitkeep`
- Test: full suite

- [ ] Write README English with setup, Discord app, permissions, commands, adding feeds, systemd, troubleshooting.
- [ ] Run `cargo fmt`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release`; fix findings.
- [ ] Report external-only items: real token, Discord invite, live end-to-end send.
