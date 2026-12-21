# pullConflict V1 Design

## Intent

Membangun platform berita developer Discord berbahasa Rust: satu binary modular monolith yang mengambil feed RSS/Atom, menyimpan artikel dan health source di SQLite, lalu memublikasikan update berbahasa Indonesia ke banyak guild. Single source collection untuk semua guild.

## Goals

- Satu proses, modular monolith.
- Rust 2024 sebagai bahasa backend eksklusif.
- Async collection terbatas, per-source failure isolation.
- Dedup persistent berbasis GUID atau canonical URL.
- Delivery state tidak pernah `published` sebelum Discord mengonfirmasi.
- Per-guild settings dan subscriptions terisolasi.
- Slash commands Serenity: `/news`, `/latest`, `/status`, `/help`, `/subscribe`, `/unsubscribe`, `/categories`, `/settings`.
- Test tanpa Discord credentials.
- Deploy VPS dengan binary release dan systemd.
- README English; pesan user-facing Discord Indonesia.

## Non-goals

- AI summary berbayar.
- Dashboard web.
- Community feed submission.
- Personalized ranking berbasis engagement.
- Multi-language bot.
- Docker wajib.

## Constraints

- Dependencies inti: Tokio, Serenity, Reqwest, feed-rs, URL, SQLx SQLite, dotenvy, serde/serde_json, tracing/tracing-subscriber, chrono.
- Feed definitions di `config/feeds.toml`; tidak hardcode source.
- Env vars required dan validasi saat startup.
- Input RSS dianggap tidak tepercaya.
- Jangan fabricate article metadata.
- Tidak menggunakan unwrap/expect pada path runtime yang bisa gagal.
- Discord permissions membatasi `/subscribe`, `/unsubscribe`, `/settings`.
- Max posts default `5`; max article age default `72h`; poll default `3600000ms`; concurrent feeds default `5`.
- User-Agent identifikasi aplikasi; HTTP timeout default `15s`.

## Approaches considered

1. Modular monolith (chosen).
2. Actor/task per subsystem.
3. Worker terpisah.

Monolith adalah pilihan untuk VPS dan ukuran V1; actor adds state and shutdown complexity; separate workers add deployment and coordination. Publisher behind trait keeps future queueing or worker split possible.

## Architecture

```
config -> feed registry -> HTTP collector -> feed-rs parser
      -> normalize/validate -> rank/filter -> SQLite
      -> publisher -> Serenity Discord embed
```

Application flow:

1. `config::load` reads env and TOML.
2. `database::migrate` applies SQL migrations.
3. `sources::registry::load` reads enabled feeds.
4. Serenity client connects.
5. Initial collection runs after ready.
6. Tokio interval collection, mutex prevents overlap.
7. Each collection creates run and collects feeds concurrently with bounded limit.
8. Each feed records health in `news_sources`; failures do not abort other feeds.
9. Articles normalized and validated; unique key prevents duplicate DB records.
10. Articles selected under age, ranking, and cycle limit.
11. Subscriptions select guild/channel/category targets.
12. Publisher sends one embed per article per target.
13. Delivery record only transitions to `published` after successful Discord response.
14. Shutdown waits for active cycle or cancels safely.

## Modules

- `config.rs`: env/TOML config and validation.
- `error.rs`: centralized error types.
- `constants.rs`: default brand, cache, and state constants.
- `bot/client.rs`: Serenity bootstrap.
- `bot/events.rs`: ready, interaction, connection logging.
- `bot/commands/*`: slash command parsing and response routing.
- `news/model.rs`: normalized Article.
- `news/collector.rs`: bounded HTTP fetch and retry.
- `news/parser.rs`: feed-rs parsing.
- `news/validator.rs`: title/url/date/HTML/whitespace validation.
- `news/processor.rs`: dedup, age filter, score, ranking.
- `news/publisher.rs`: embed construction and delivery.
- `database/connection.rs`: SQLx pool.
- `database/repositories.rs`: sources, articles, subscriptions, settings, runs.
- `database/migrations.rs`: migration runner.
- `scheduler/worker.rs`: interval and cycle orchestration.
- `sources/registry.rs`: TOML feed registry.
- `utils/formatting.rs`: Indonesian presentation.
- `utils/time.rs`: age/time helpers.

## Database

Tables and key constraints:

- `published_articles`: stable `id`; nullable `guid`; unique normalized `canonical_url`; discovery and optional published timestamps; `delivery_state` (`pending`, `sending`, `published`, `failed`); source/category; title/description; retry fields.
- `news_sources`: stable feed id/name; URL; category; enabled; last_attempted_at; last_success_at; last_error; discovered_count; health.
- `guild_settings`: guild ID, locale default Indonesia, max article age override, enabled.
- `channel_subscriptions`: guild ID, channel ID, JSON or relation categories, enabled; unique(guild, channel).
- `collection_runs`: started/finished, counts, success/failure summary.
- `article_deliveries`: unique(article, guild, channel), delivery state, attempts, last error, Discord message reference when available; this is the authoritative delivery-state boundary.

Indexes: source name, canonical URL uniqueness, source + discovered_at, article delivery state, guild/channel subscription lookups.

## Article identity

Prefer source GUID as identity, fallback normalized canonical URL. Normalize scheme/host/path/query; strip fragments. Reject invalid/missing title or URL. Missing publish time uses discovery time only for internal recency and is marked `published_at_is_estimated`; never present it as an original publication date. Clean HTML with text extraction or bounded safe handling; never render raw HTML.

## Ranking

Deterministic score = recency weight + source priority + category weight. No invented engagement metrics. Score and reason are explainable and stored/logged enough for diagnostics. Duplicate candidates excluded before selection.

## Discord commands

- `/news`: admin only; trigger one cycle and acknowledge immediately.
- `/latest`: recent articles in current guild, ephemeral where useful, capped pagination.
- `/status`: admin only; uptime, connection, feed counts, last collection/publish.
- `/help`: Indonesian command list.
- `/subscribe`: admin only; channel plus optional categories.
- `/unsubscribe`: admin only.
- `/categories`: known categories.
- `/settings`: admin only; safe guild setting display/update.

## Localization

Bot-facing intros and help in Indonesian, with original article title, technical terms, source names, and project names preserved. Descriptions use feed description as source material; do not claim to be an AI summary. Optional image only if valid feed image URL.

## Reliability

- Request timeout, bounded concurrency, retry with exponential backoff only for transient errors.
- Source health persisted.
- Database operations use transactions where atomicity matters.
- Discord publish failures leave delivery retryable.
- Tracing includes run IDs, feed names, source article IDs, guild/channel identifiers, but no token.
- SIGINT/SIGTERM graceful shutdown.
- Tests cover parse errors, HTML/URL cleanup, age/dedup/ranking, state transitions, scheduler non-overlap, embeds, and config validation.

## Verification

At settled state:

- `cargo fmt --check`
- `cargo check --all-targets`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --all-targets`
- `cargo build --release`
- Inspect migrations and feed startup config.
- No real Discord token needed for automated tests.
- Report Discord end-to-end verification as external setup if credentials unavailable.
