# Changelog

All notable changes to pullConflict are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Alpine Linux (OpenRC) deployment files: `deploy/pullconflict.openrc` service and `deploy/auto-update.sh` to pull `main`, rebuild, restart, and roll back on the server.
- README guide for Alpine deployment with automatic updates via cron.

### Fixed

- `.env.example` now uses `DISCORD_TOKEN=` instead of the `tDISCORD_TOKEN=` typo.

## [0.2.0] - 2026-12-22

### Added

- Per-guild language switching between Indonesian (`id`, default) and English (`en`) via the admin-only `/language` command, stored in `guild_settings.locale`.
- Localized slash command descriptions, command replies, help text, embed labels, retry notices, and month names.
- Per-embed markers on `/latest` so each article card is clearly separated: `Artikel 1 dari 5 · Halaman 1` / `Article 1 of 5 · Page 1`.

### Changed

- Published article embeds, retry notifications, and `/latest` now follow each guild's selected language.
- README documents `/language` and the localization behavior.

### Fixed

- `/latest` no longer exceeds Discord's 6000-character message embed limit: descriptions are trimmed evenly across embeds using UTF-16 units (emoji-safe), category/source metadata is capped at 80 characters on `/latest`, and extra embeds are dropped if fixed fields alone would not fit.
- Feed fetching no longer stalls on one unreachable edge IP: the HTTP client now uses a bounded connect timeout (max 10 seconds, split across resolved DNS addresses) so it fails over to the next address within the overall request timeout.
- Feed failure logs now include the underlying error cause chain (DNS, TCP, TLS, or timeout) instead of only reqwest's top-level "error sending request for url" message.

## [0.1.0] - 2026-12-21

### Added

- Initial release: single-binary Rust 2024 Discord bot built with Tokio, Serenity, Reqwest, feed-rs, and SQLx/SQLite.
- Concurrent RSS/Atom collection from `config/feeds.toml`, with Hacker News, GitHub Blog, and DEV Community as default feeds.
- Article deduplication, age filtering, source priority ranking, and per-cycle publish limits.
- SQLite persistence for articles, delivery state, feed health, guild settings, and channel subscriptions.
- Slash commands: `/news`, `/latest`, `/status`, `/help`, `/subscribe`, `/unsubscribe`, `/categories`, and `/settings`.
- `published` state recorded only after Discord confirms a message ID; failed deliveries remain retryable.
- Test suite that runs without a Discord token.

[0.2.0]: https://github.com/Gery-Elvan-Prasetyo/pullConflict/compare/6828b4e...HEAD
[0.1.0]: https://github.com/Gery-Elvan-Prasetyo/pullConflict/commit/6828b4e
