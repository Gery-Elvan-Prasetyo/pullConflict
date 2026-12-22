# Language Switch (ID / EN) Design

## Intent

Bot responses and embeds currently hardcode Indonesian. Add a per-guild `/language` slash command so admins can switch a server's bot language between Indonesian (`id`) and English (`en`).

## Goals

- `/language [language]` (admin, guild-only, choices `id` / `en`): view or set the guild's language.
- Store the setting in the existing `guild_settings.locale` column (migration 0003); default `id`.
- All user-facing responses follow the guild language: command replies, error/friendly messages, embed labels, intro/fallback description, date month names and "Ditemukan/Found".
- `/settings` shows the current language.
- Slash command descriptions and options get Discord localizations (`id` and `en-US`), base description stays Indonesian.
- Unknown/missing locale or DM context falls back to `id`.
- Existing tests keep passing with the default `id`.

## Non-goals

- Per-user language preference.
- Languages beyond `id` / `en`.
- Translating tracing logs, README, deploy docs, or feed content (article titles stay as published).
- Database migration (column already exists).

## Approach (chosen: A — per-guild)

Rejected: per-user setting (needs new table; auto-delivered channel embeds have no single target user) and global env var (all guilds share one language).

### Components

- `src/i18n.rs` (new)
  - `pub enum Locale { Id, En }` with `from_code(&str)` and `code()`.
  - Static `Texts` struct holding every user-facing string; `texts(locale) -> &'static Texts`.
  - Embed text helpers: field labels (`Kategori/Sumber/Tanggal` vs `Category/Source/Date`), intros, empty-description fallback, month names, "Ditemukan/Found".
- `src/database/repositories.rs`
  - `guild_locale(pool, guild_id) -> AppResult<Locale>` (missing row/column → `Id`).
  - `set_guild_locale(pool, guild_id, locale) -> AppResult<()>` (upsert without touching other settings).
  - `upsert_guild_settings` keeps existing locale on conflict (already does; verified).
- Commands (`src/bot/commands/*`)
  - New `language.rs`; register in `mod.rs` definitions + `events.rs` routing.
  - All command handlers resolve guild locale and use `texts(locale)`.
- Publisher (`src/news/publisher.rs`, `src/utils/formatting.rs`)
  - `embed_content(article, locale)` and `build_embed(article, locale)`; `format_id(timestamp, locale)`.
  - `publish_pending` builds embed per target using that guild's locale (cached per guild within the call).
  - Scheduler retry path resolves guild locale before building embed.
  - `latest.rs` uses the invoking guild's locale (DM → `Id`).
  - Footer stays the brand tagline for both languages.
- Localizations in `definitions()`: `.description_localized("id", ...)` / `.description_localized("en-US", ...)` on commands and options.

## Testing

- New tests: locale parsing, EN/ID embed labels + intro + fallback + month names, DB get/set locale, default `Id`, upsert settings preserves locale.
- Existing tests updated only for new signatures; default behavior unchanged.
