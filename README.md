# pullConflict

> Developer news, pulled into Discord.

Discord bot that collects RSS/Atom feeds and posts developer news in Indonesian or English to your server.

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)
![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)
![Discord Bot](https://img.shields.io/badge/Discord-Bot-5865F2?logo=discord&logoColor=white)
![SQLite](https://img.shields.io/badge/Storage-SQLite-003B57?logo=sqlite&logoColor=white)
![Tokio](https://img.shields.io/badge/Async-Tokio-000000)
![Status](https://img.shields.io/badge/status-active-success)

Single binary. Fetch, dedupe, store, publish, retry.

## What it does

- **Collect** — pulls from RSS/Atom feeds you configure
- **Dedupe** — canonical URL / source GUID, no repeats
- **Store** — articles + delivery state in SQLite
- **Publish** — Indonesian/English Discord embeds, only after Discord confirms
- **Retry** — failed sends stay retryable
- **Schedule** — runs on interval, or on demand with `/news`

Default feeds: Hacker News, GitHub Blog, DEV Community.

## Quick start

### 1. Create a Discord bot

- Create an app in the [Discord Developer Portal](https://discord.com/developers/applications)
- Add a bot and copy the token
- Invite it with scopes `bot` + `applications.commands`

Example invite URL (replace `YOUR_APP_ID`):

```text
https://discord.com/oauth2/authorize?client_id=YOUR_APP_ID&permissions=84992&scope=bot%20applications.commands
```

`84992` includes View Channels, Send Messages, Embed Links, and Read Message History.

### 2. Configure

```bash
cp .env.example .env
```

Set your token in `.env`:

```env
DISCORD_TOKEN=your_token_here
```

### 3. Run

```bash
cargo build --release
RUST_LOG=info ./target/release/pullconflict
```

In Discord:

```text
/subscribe
/news
```

`/subscribe` picks the current channel. Admin permission required for admin commands.

## Commands

| Command | Description | Access |
| --- | --- | --- |
| `/news` | Fetch feeds and publish now | Admin |
| `/latest [page]` | Show recent stored articles | Everyone |
| `/status` | Show bot/feed health | Admin |
| `/help` | Show command list | Everyone |
| `/subscribe [category]` | Subscribe current channel | Admin |
| `/unsubscribe` | Unsubscribe current channel | Admin |
| `/categories` | List feed categories | Everyone |
| `/settings [max_article_age_hours] [max_posts_per_cycle]` | View/update guild settings | Admin |
| `/language [language]` | View or change server language (`id` / `en`) | Admin |

Admin = `Administrator` or `Manage Server`.

Default language is Indonesian (`id`); `/language` switches the server to English (`en`) for command replies and embeds.

## Configuration

| Variable | Default | Description |
| --- | --- | --- |
| `DISCORD_TOKEN` | required | Discord bot token |
| `DATABASE_URL` | `sqlite://data/pullconflict.db` | SQLite database path |
| `POLL_INTERVAL` | `3600000` | Poll interval in milliseconds (min `60000`) |
| `MAX_POSTS_PER_CYCLE` | `5` | Max articles published per cycle |
| `MAX_ARTICLE_AGE_HOURS` | `72` | Skip older articles |
| `HTTP_TIMEOUT_SECONDS` | `15` | Feed request timeout |
| `MAX_CONCURRENT_FEEDS` | `5` | Concurrent feed fetch limit |
| `RUST_LOG` | `info` | Log filter |
| `FEEDS_PATH` | `config/feeds.toml` | Feed config path |

## Feeds

Feeds are configured in `config/feeds.toml`:

```toml
[[feeds]]
name = "Hacker News"
url = "https://hnrss.org/frontpage"
category = "Tech Community"
enabled = true
priority = 3
```

No hardcoded sources.

## Deployment (Alpine Linux / OpenRC, auto-update)

On a small Alpine Linux server, pullConflict can follow `main` on the server:
a cron job checks GitHub, pulls, builds natively on Alpine (static musl
binary), installs the new binary, and restarts the OpenRC service. Runtime
files stay outside the clone and are never touched by updates.

Rust 1.85+ is required (edition 2024); Alpine 3.24 packages Rust 1.96.

```bash
apk add git rust cargo build-base cmake perl ca-certificates
addgroup -S pullconflict
adduser -S -D -H -s /sbin/nologin -G pullconflict pullconflict

mkdir -p /opt/pullconflict/data /opt/pullconflict/config
chown -R pullconflict:pullconflict /opt/pullconflict
git clone https://github.com/Gery-Elvan-Prasetyo/pullConflict.git /opt/pullconflict/src

cp /opt/pullconflict/src/.env.example /opt/pullconflict/.env
chown root:pullconflict /opt/pullconflict/.env
chmod 640 /opt/pullconflict/.env
vi /opt/pullconflict/.env   # set DISCORD_TOKEN
cp /opt/pullconflict/src/config/feeds.toml /opt/pullconflict/config/feeds.toml

cd /opt/pullconflict/src
CARGO_BUILD_JOBS=2 cargo build --release --locked
install -m 0755 target/release/pullconflict /opt/pullconflict/pullconflict
git rev-parse HEAD > /opt/pullconflict/.last-deploy

install -m 0755 deploy/pullconflict.openrc /etc/init.d/pullconflict
rc-update add pullconflict default
rc-service pullconflict start

echo '*/5 * * * * /opt/pullconflict/src/deploy/auto-update.sh >> /var/log/pullconflict-update.log 2>&1' >> /etc/crontabs/root
rc-update add crond default
rc-service crond restart
```

The first build takes roughly 20–40 minutes on a Celeron 1005M; later updates
are incremental. `CARGO_BUILD_JOBS=2` is the default in `auto-update.sh`; add
swap if the compiler gets killed for running out of memory on 4 GB RAM.

What `deploy/auto-update.sh` does every 5 minutes:

- fetches `origin/main`; exits when there is no new commit;
- fast-forwards the clone and runs `cargo build --release --locked`;
- installs the binary atomically, restarts `pullconflict`, checks its status,
  and rolls back to the previous binary if the new one fails to start;
- logs to `/var/log/pullconflict-update.log`.

Notes:

- Only commits pushed to `main` are deployed.
- `.env`, the runtime copy of `config/feeds.toml`, and `data/` are not touched
  by updates. Add new environment variables to `/opt/pullconflict/.env`.
- SQLite migrations run automatically when the new binary starts.
- If the repository is private, give root git credentials (deploy key/token).
- A failed `git merge --ff-only` (for example after local edits in
  `/opt/pullconflict/src`) leaves the running bot untouched and is logged.
- Service logs: `/var/log/pullconflict.log`; update logs:
  `/var/log/pullconflict-update.log`.

## Deployment (systemd)

A sample unit is included at `deploy/pullconflict.service`.

```bash
sudo mkdir -p /opt/pullconflict
sudo cp target/release/pullconflict /opt/pullconflict/
sudo cp .env /opt/pullconflict/
sudo cp -r config /opt/pullconflict/
sudo mkdir -p /opt/pullconflict/data
sudo cp deploy/pullconflict.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now pullconflict
```

## Development

```bash
cargo fmt --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

Tests do not require a Discord token.

## License

MIT. See [LICENSE](LICENSE).
