# Article Translation (ID / EN) Design

Date: 2026-12-22
Status: Draft for review

## Intent

Feeds sometimes publish articles in languages other than Indonesian or English (for example, Chinese). Members who cannot read the source language should still understand what the article is about, without every user having to translate it themselves.

Add a server setting (via slash command) to translate article content shown by the bot into Indonesian (`id`) or English (`en`), plus an explicit way to return to the default behavior: no translation, original article text.

## Goals

- New admin, guild-only slash command `/translate [target]` with choices:
  - `id` — translate article text to Indonesian
  - `en` — translate article text to English
  - `off` — default: keep original article text (no translation)
- Without `target`, `/translate` shows the server's current setting (ephemeral, like `/language`).
- Store the setting per guild in `guild_settings.translation_target` (`NULL` = off, `'id'`, `'en'`). Default is off for every existing and new guild.
- Translate the article fields the bot displays: **title** and **description** from the feed. The original URL, source, category, publication date, and intro/fallback copy stay unchanged.
- Apply the setting consistently to:
  - automatically published article embeds (`/news` and scheduled cycles), including retried deliveries;
  - `/latest` embeds.
- UI language (`/language`, `guild_settings.locale`) and article translation target (`/translate`) are independent settings:
  - `/language en` only changes labels/replies/date formatting.
  - `/translate en` translates article title/description to English while labels still follow `/language`.
- Cache translations in SQLite per article and target language so retries, multiple channels/guilds, and repeated `/latest` calls do not re-call the translation API.
- Translation is best-effort: an API failure, quota error, or missing key must never block article delivery. Fall back to original text and log a warning.
- `/translate id` / `/translate en` refuses with a clear error when no translation provider is configured (no API key); `/translate off` and viewing the current value still work.
- Tests must not require a Discord token, a translation API key, or external network access.

## Non-goals

- Translating full article pages or fetching/scraping the canonical URL. Only stored feed `title` and `description` are translated.
- Auto-detecting an article's language to choose a target automatically. The target is always the server's `/translate` setting.
- Retroactively editing messages already posted to Discord. New publishes and `/latest` use the setting from that moment on.
- Per-channel translation targets. A single target per guild is enough for this pass; a channel override can be added later.
- Translating source names, categories, feed configuration, or bot UI text (UI text already follows `/language`).
- Multiple translation providers in the first implementation. The provider sits behind a trait so another provider can be added without changing commands, cache, or publisher flow.
- Human-quality review/editing of translations.

## Approaches Considered

### 1. Where the setting lives

- **Per guild (chosen)** — matches existing `/language` and `/settings` behavior; auto-published articles are delivered to guild channels without a per-user context.
- Per channel — allows mixed-language channels in one server, but adds a channel-resolution rule to `/translate` and complicates `/latest`/delivery tests. Deferred.
- Per invocation only (no saved setting) — does not solve automatic publishing, because users never invoke a command when articles arrive.

### 2. When translation happens

- **Lazy, on first display, cached in SQLite (chosen)** — only translate when a guild with translation enabled actually needs the article; the same translation is reused for `/latest`, retries, and other channels/guilds. Avoids paying quota for articles nobody requests, and keeps collection fast.
- Translate during ingestion for both languages — wastes API quota on every article even when no guild enables translation, and adds latency/cost to every feed cycle.
- No cache, translate on every embed build — repeated API calls on retries/`/latest`, slow `/latest`, and easy to hit rate limits. Rejected.

### 3. Translation provider

- **DeepL API (chosen for first implementation)** — good Indonesian/English/Chinese support, simple REST API, and a free tier (`DEEPL_API_KEY` with the free/pro endpoint selected automatically). Single HTTP dependency already present (`reqwest`).
- Google Cloud Translation v2 — broad language coverage, but requires a billing-enabled Google Cloud project; reasonable future implementation behind the same `Translator` trait.
- LibreTranslate — no vendor API key, but needs a self-hosted service or a rate-limited public instance; extra operational burden for a single-binary bot.

Provider details are isolated in one module and configured through environment variables. If a different provider is preferred, only the provider module, `.env` keys, and README change.

## Command and Settings UX

Command registration (`src/bot/commands/mod.rs`) and routing (`src/bot/events.rs`):

```text
/translate [target]
  target: id   -> Bahasa Indonesia / Indonesian
          en   -> English / Inggris
          off  -> Default (tanpa terjemahan) / Default (no translation)
```

- Admin check: `ADMINISTRATOR` or `MANAGE_GUILD` (same as `/language` and `/settings`).
- Guild-only; DM returns the existing localized `guild_only` message.
- All replies are ephemeral and use the guild UI locale (`/language`), not the translation target language.
- Reply examples (ID UI):
  - View current: `Terjemahan artikel saat ini: Default (tanpa terjemahan)`
  - Set: `Terjemahan artikel diatur ke: English`
  - Provider not configured: `Terjemahan belum dikonfigurasi. Isi DEEPL_API_KEY di .env.`
  - Save failure: `Gagal menyimpan pengaturan terjemahan`
- English equivalents live in `src/i18n.rs`; slash command description and option/choice names get `id` and `en-US` localizations.
- `/settings` output gains a `Terjemahan artikel` / `Article translation` line showing `Default (tanpa terjemahan)` / `Bahasa Indonesia` / `English`.
- `/help` lists `/translate` in both languages.
- `off` stores `NULL` (not the string `'off'`), so the default behavior is unchanged for existing rows.

## Data Model

New migration `migrations/0004_article_translation.sql`:

```sql
ALTER TABLE guild_settings ADD COLUMN translation_target TEXT
    CHECK (translation_target IS NULL OR translation_target IN ('id', 'en'));

CREATE TABLE article_translations (
    article_id INTEGER NOT NULL REFERENCES published_articles (id) ON DELETE CASCADE,
    target_locale TEXT NOT NULL CHECK (target_locale IN ('id', 'en')),
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    detected_source TEXT,
    source_hash TEXT NOT NULL,
    provider TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (article_id, target_locale)
);
```

Notes:

- `guild_settings.translation_target` is nullable; `NULL` = off. `upsert_guild_settings` must preserve this column on conflict, just like `locale`.
- `article_translations` is a cache separate from `published_articles`. Original `title`, `description`, `content_hash`, and dedupe fields are never overwritten, so switching back to `off` immediately restores original text.
- `source_hash` stores `published_articles.content_hash` used to create the translation. A cache row is valid only when `source_hash == article.content_hash`; otherwise treat it as a miss and upsert a fresh row.
- `detected_source` records the provider's detected source language for debugging/observability (e.g. `ZH`, `ID`, `EN`).
- Primary key `(article_id, target_locale)` allows upsert (`ON CONFLICT DO UPDATE`) and fast lookup.
- Repository additions in `src/database/repositories.rs`:
  - `guild_translation_target(pool, guild_id) -> AppResult<Option<Locale>>` (missing row/column/`NULL` → `None`; invalid value → `None` with warning or ignored).
  - `set_guild_translation_target(pool, guild_id, Option<Locale>) -> AppResult<()>` (upsert, does not touch `locale`/limits/enabled).
  - `get_article_translation(pool, article_id, Locale, content_hash) -> AppResult<Option<CachedTranslation>>`.
  - `save_article_translation(pool, ...) -> AppResult<()>` (upsert on article/locale).

## Translation Module

New module `src/translation/` (or `src/translation.rs`), independent from Discord:

```rust
pub struct TranslatedText {
    pub text: String,
    pub detected_source: Option<String>,
}

pub trait Translator: Send + Sync {
    async fn translate_batch(
        &self,
        texts: &[String],
        target: Locale,
    ) -> AppResult<Vec<TranslatedText>>;
}
```

- `TranslationService` holds `Option<Arc<dyn Translator>>`, a provider name (e.g. `"deepl"`), and exposes:
  - `enabled() -> bool` (provider configured),
  - `translate_article(pool, article_id, &Article, Locale) -> Article` — cache lookup → provider call if missing → cache save → return a cloned `Article` whose `title` and `description` are replaced. On any failure it logs a warning (with error cause chain) and returns the original article unchanged.
  - `translate_articles(pool, &[(i64, Article)], Locale) -> Vec<Article>` — bounded concurrency (for `/latest`, max 3 in flight) so a 5-article page stays responsive; order preserved.
- Only feed text is translated:
  - Title: truncated to existing `MAX_EMBED_TITLE` (256 chars) before sending to provider.
  - Description: skip when empty/whitespace; otherwise truncated to `MAX_EMBED_DESCRIPTION` (2048 chars) before sending. The localized fallback description stays UI text and is not sent to the provider.
  - After translation, existing `embed_description` truncation and `build_latest_embeds` message-character budgeting still run, so translated text cannot exceed Discord limits.
- Already-target text: when the provider reports a detected source language matching the target (`ID*` for `id`, `EN*` for `en`), keep the original text for that item and cache it. Avoids unnecessary rewrites when an article is already in the requested language.
- Failed translations are never cached, so a later publish/retry/`/latest` can try again.
- No API key is never an error at startup: `TranslationService` is simply disabled. `/translate id|en` checks `enabled()` and refuses before saving; if the key is removed later while a guild target is stored, publishing falls back to original text with a warning.

### DeepL provider (`src/translation/deepl.rs`)

- Config in `src/config.rs`:
  - `DEEPL_API_KEY` — optional; whitespace/empty means translation disabled. Trim value; never log it.
  - `DEEPL_API_URL` — optional base URL override (testing/proxy); default:
    - `https://api-free.deepl.com` when the key ends with `:fx`
    - `https://api.deepl.com` otherwise
- Request: `POST {base}/v2/translate`
  - Header `Authorization: DeepL-Auth-Key <key>`
  - Form fields: `target_lang=ID` for `Locale::Id`, `target_lang=EN-US` for `Locale::En`; one `text` form field per input item (title, description) so one API call handles the article; omit `source_lang` for auto-detection; `preserve_formatting=1`.
  - Parse response `{"translations":[{"detected_source_language":"ZH","text":"..."}]}`; length must match input count, else treat as provider error.
- HTTP client reuses `HTTP_TIMEOUT_SECONDS` for overall timeout and the same capped `connect_timeout` policy as `FeedClient`.
- Retry policy: at most one retry for network errors, `429`, and `5xx`; do not retry `400`/`403`/`456` (quota exhausted) or parse errors. All failures become an `AppError::Translation` (or equivalent localized message) with the cause chain in logs; API key is never included in logs or user replies.
- Add `AppError::Translation(String)` to `src/error.rs` so logs are clear; `detailed()` still appends causes where available.

## Integration Points

- `AppState` (`src/app.rs`) gains `translator: Arc<TranslationService>`, built once in `main.rs` from `Config` so the HTTP client is reused by collector publishes and `/latest`.
- Publisher (`src/news/publisher.rs`):
  - Extract a guild embed builder (e.g. `build_embed_for_guild(pool, article_id, &article, guild_id, translator)`) that resolves:
    - UI locale (`guild_locale`),
    - translation target (`guild_translation_target`),
    - if target is `Some(locale)` and translator is enabled, gets a translated `Article` via `TranslationService` (reusing within the call for multiple channels in the same guild),
    - builds the embed with `build_embed(&display_article, ui_locale)`.
  - `publish_pending` takes `&TranslationService` and uses the helper per target. Its embed cache key becomes `(ui_locale, translation_target)` (or it caches translated `Article` per target) so channels in the same guild share work.
  - Worker retry path in `src/scheduler/worker.rs` uses the same helper instead of calling `build_embed` directly, so failed-delivery retries honor the current translation setting.
- `/latest` (`src/bot/commands/latest.rs`):
  - Fetch `list_recent` keeping stored `id` with each article (needed for cache key).
  - If guild translation target is `Some(target)` and translator is enabled:
    1. Defer the interaction response (`CreateInteractionResponse::Defer`, ephemeral/thinking) immediately, because translating up to 5 articles can exceed Discord's 3-second initial response deadline.
    2. Translate the selected articles via `TranslationService::translate_articles` (bounded concurrency, failures fall back to originals).
    3. Build `build_latest_embeds` from the translated article clones with the guild UI locale, then edit the original deferred response with the page header + embeds (or `latest_empty` if no rows).
  - When target is off or translator disabled, keep the existing immediate response path unchanged.
- `/translate` command: new `src/bot/commands/translate.rs`, registered in `mod.rs`/`events.rs`; reply helper functions testable without Discord (similar to `language_message`).
- `src/i18n.rs`: new strings listed above plus `/help` line updates; both `ID` and `EN` blocks filled.
- `settings.rs`: show translation target in `/settings` output.
- Documents: `.env.example` adds `DEEPL_API_KEY=` (and optional `DEEPL_API_URL=`), README command/config sections and privacy/cost note.

## Error Handling and Edge Cases

- Provider unavailable/timeout/quota/parse error → log warning with article id and target; return original article text; delivery proceeds and `/latest` still responds; no cache write.
- Translation successful but DB cache write fails → log warning; still return translated text for this embed; next request may retranslate.
- Article description empty → only title is translated; localized fallback description remains governed by UI locale.
- Article already in target language → original title/description kept (detected-source check) and cached.
- `/translate off` → clears target; existing cached translations stay in DB but are ignored; new embeds use original text.
- Changing `/translate` affects future publishes, retries, and `/latest`; previously posted Discord messages are not edited.
- Discord embed limits: translated title/description pass through existing truncation and total 6000-unit budget; no new size risk.
- API key absent: bot starts normally; existing untranslated behavior unchanged; `/translate id|en` returns the localized "not configured" message.
- Multiple guilds/channels requesting the same language share the SQLite cache; duplicate concurrent misses are harmless (upsert).

## Testing

No Discord token, translation key, or external network in automated tests.

- New `tests/translation_tests.rs`:
  - migration 0004 applies; `guild_translation_target` defaults to `None`; set/get `id`/`en`/`None`; other guild settings preserved; upsert settings preserves target.
  - cache get/save/upsert; invalidated when `content_hash` changes; cascade delete with article; cache hit does not call provider.
  - `TranslationService` with a fake `Translator`: translates title/description on miss and caches; second call uses cache; provider error returns original article and caches nothing; empty description only translates title; detected source matching target keeps original text; missing/disabled provider returns original.
  - DeepL request/response mapping tests (target `ID` / `EN-US`, response parse, error status handling) using pure helper functions and/or a local stub TCP listener; no real network.
- `tests/publisher_tests.rs`:
  - `publish_pending` with fake translator + fake sender uses translated title/description for guilds with target enabled; original for `off`; independent settings per guild in one call; retry path uses current target.
- `tests/i18n_tests.rs`:
  - `/translate` helper replies in ID/EN for current/set/off/unavailable/failure; help text includes `/translate`; `/settings` includes translation line.
- `tests/config_tests.rs`:
  - `DEEPL_API_KEY` unset/empty disables translation; free vs pro base URL selection; `DEEPL_API_URL` override; existing defaults unchanged.
- `/latest` tests:
  - translated article clones still respect marker text, page header, and 6000-unit embed limit; deferral branch helper tested without Discord if practical (discord response path itself remains manually verified).
- Existing test suite must stay green.

## Verification Plan

After implementation:

```bash
cargo fmt --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test --all-targets --no-fail-fast
cargo build --release
```

Manual smoke test with a real bot and DeepL key:
1. `/translate` shows default (off); `/latest` and `/news` show original text.
2. `/translate target:id` confirms; new article / `/latest` shows translated title + description with Indonesian UI labels; DB has cached row.
3. `/translate target:en` shows English article text while UI labels follow `/language`.
4. `/translate target:off` restores original text without deleting cache.
5. Simulate provider failure/timeout (temporary bad key/URL): delivery still posts original text and logs a warning; `/latest` still responds.
6. Without `DEEPL_API_KEY`: bot runs, `/translate id` returns the not-configured message.

## Open Decisions to Confirm

1. **Provider / API key**: design uses DeepL API key (`DEEPL_API_KEY`). Does the user have a DeepL key, or prefer Google Cloud Translation / LibreTranslate / another provider?
2. **Scope**: per-guild translation target (chosen) vs per-channel override. Per-guild is simpler; per-channel can be added later if servers have separate Indonesian and English news channels.
3. **Fallback on provider failure**: send original untranslated text (chosen) vs hold the delivery until translation succeeds. Fallback keeps news flowing; holding would delay/skip on API outages.
