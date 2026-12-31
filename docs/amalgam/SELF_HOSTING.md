# Self-hosting Amalgam (server, account service, website)

Status: the local stack is built and covered by tests; public deployment files
are examples and were not run on a server yet.

This guide shows how to run Amalgam with its own services:

- `amalgam-auth` - account API for the game plus a browser account portal.
- `veloren-server-cli` - the Amalgam game server (binary name kept for
  compatibility with Veloren 0.18.0).
- `website/` - the static website and server registry.
- `ops/` - backup script, reverse proxy example, and systemd unit examples.

See also: [OPERATIONS.md](OPERATIONS.md), [IMPROVEMENTS.md](IMPROVEMENTS.md),
[../ops/README.md](../../ops/README.md).

## 1. Local stack

Requirements: the pinned Rust toolchain (`nightly-2026-06-13`). The server and
account service do not need `shaderc`. The Windows client build needs a native
`shaderc_combined.lib` (see the repository README).

```sh
cargo build --release --bin amalgam-auth
cargo build --release --bin veloren-server-cli
cargo build --release --bin veloren-voxygen
```

Start the services in three terminals from the repository root:

```sh
cargo run --release --bin amalgam-auth
cargo run --release --bin veloren-server-cli
cargo run --release --bin veloren-voxygen
```

What happens:

1. `amalgam-auth` listens on `http://127.0.0.1:8081` and creates
   `userdata/auth/auth.sqlite`. Its account portal is at `/account/`.
2. `veloren-server-cli` listens on TCP 14004 (query UDP 14006) and uses
   `http://localhost:8081` for accounts by default. It creates
   `userdata/server/server_config/settings.ron` and
   `userdata/server/saves/db.sqlite` on first run.
3. The client's saved server list contains `localhost:14004`, and its trusted
   account service is `http://localhost:8081`. Create an account at
   `http://localhost:8081/account/`, then use the same name and password in
   the game's login prompt.

Local defaults live in `common/src/brand.rs`:

| Constant | Default | Build-time override |
|---|---|---|
| `AUTH_SERVER_URL` | `http://localhost:8081` | `AMALGAM_AUTH_SERVER_URL` |
| `OFFICIAL_SERVER_ADDRESS` | `localhost:14004` | `AMALGAM_SERVER_ADDRESS` |

The auth URL must have no trailing slash and no path: the client appends
`/register`, `/generate_token`, `/verify`, `/username_to_uuid`, and
`/uuid_to_username` to it.

## 2. Account service

### Game protocol

`services/amalgam-auth` speaks the same HTTP JSON protocol as the Veloren auth
server the game already uses:

| Path | Request JSON | Success response |
|---|---|---|
| `POST /register` | `{"username","password"}` where `password` is the client prehash | `200 ok` |
| `POST /generate_token` | `{"username","password"}` | `{"token":{"unique":<u64>}}` |
| `POST /verify` | `{"token":{"unique":<u64>}}` | `{"uuid":"<uuid>"}` |
| `POST /username_to_uuid` | `{"username"}` | `{"uuid":"<uuid>"}` |
| `POST /uuid_to_username` | `{"uuid"}` | `{"username"}` |

Errors use plain text (the game client shows the body text for server errors):
`400` bad input, `401` wrong credentials or bad token, `404` unknown user,
`409` username taken, `429` rate limited. `GET /health` returns `200 ok`.

Password handling: the game client sends `net_prehash(password)` (Argon2i,
time cost 3, memory 4096 KiB, salt = FXHash64 of the password, 32-byte output,
lowercase hex). The service verifies that prehash and stores a second Argon2id
hash with a random salt and memory cost 19456 KiB. The portal receives the
plain password over TLS, computes the same client prehash, and stores it the
same way. This keeps accounts created in the browser compatible with the game
client.

Usernames: 3 to 32 characters, ASCII letters, digits, `_`, or `-`, starting
with a letter or digit. Usernames are unique without regard to case. Portal
passwords: 8 to 128 characters.

### Browser portal

Server-rendered HTML at `/account/`, no JavaScript:

| Path | Action |
|---|---|
| `GET /account/login`, `POST /account/login` | Sign in and set an HttpOnly, SameSite=Lax session cookie |
| `GET /account/register`, `POST /account/register` | Create an account and sign in |
| `GET /account/` | Account overview, active game sessions, password form, delete form |
| `POST /account/logout` | End this browser session |
| `POST /account/sessions/revoke-all` | Revoke all game login tokens |
| `POST /account/password` | Change password; revokes every game token and browser session |
| `POST /account/delete` | Delete the account with its tokens and sessions |

Form posts check the `Origin` header against `Host` when present, and signed-in
forms require a per-session CSRF token. Sign-in failures are rate limited to 10
per 10 minutes per address; registration attempts to 20 per hour. The database
stores only a SHA-256 hash of each browser session token. Game tokens expire
after 30 days by default.

### Options and operator commands

| Flag | Environment variable | Default |
|---|---|---|
| `--bind` | `AMALGAM_AUTH_BIND` | `127.0.0.1:8081` |
| `--db` | `AMALGAM_AUTH_DB` | `userdata/auth/auth.sqlite` |
| `--token-days` | `AMALGAM_AUTH_TOKEN_DAYS` | `30` |
| `--close-registration` | `AMALGAM_AUTH_CLOSE_REGISTRATION` | registration open |
| `--trust-proxy` | `AMALGAM_AUTH_TRUST_PROXY` | off |
| `--insecure-cookies` | `AMALGAM_AUTH_INSECURE_COOKIES` | off; cookies carry `Secure` |

Boolean options set through environment variables must be `true` or `false`
(for example `AMALGAM_AUTH_TRUST_PROXY=true`); `1` is rejected.

```sh
amalgam-auth reset-password <username>   # reads the new password from stdin, --password, or AMALGAM_NEW_PASSWORD
```

There is no email verification or email password reset yet (no mail service).
Reset uses the operator command above.

### Tests

```sh
cargo test -p amalgam-auth
```

Covers the password prehash, register/sign-in/validate/lookups, expiry,
password change, deletion, sessions, the full portal flow, CSRF and origin
checks, rate limiting, closed registration, and malformed requests.

## 3. Game server settings

`userdata/server/server_config/settings.ron` is generated on first run. Edit it
and restart the server. The fields that matter most:

| Field | Default | Notes |
|---|---|---|
| `auth_server_address` | `common::brand::AUTH_SERVER_URL` (`http://localhost:8081`) | `None` accepts usernames without passwords (LAN/testing only) |
| `server_name` | `Amalgam Server` | Shown in the server list |
| `max_players` | `100` | Measure your machine before promising a cap |
| `gameserver_protocols` | TCP 14004 on IPv6 and IPv4 | Open this port |
| `query_address` | UDP 14006 | Server query port; optional |
| `moderation.automod` | `false` | Enable chat filtering |
| `moderation.banned_words_files` | `[]` | Word lists in `server_config` |
| `gameplay.player_edit_policy` | `Disabled` | Ordinary player terrain edits: `Disabled`, `ServerWide`, or `BuildAreas` (uses `/permit_build` areas). Singleplayer uses `ServerWide`; admins in `/build` mode can still edit. |
| `gameplay.player_edit_limits` | `max_edits_per_second: 8`, `max_stored_edits: 100000`, `journal_retention_hours: 168`, `max_journal_bytes: 67108864` | Per-player edit rate limit, stored edit limit, journal retention window, and journal size cap. The journal keeps at most `max_stored_edits` records, prunes records older than `journal_retention_hours` (the newest record always stays), and compacts old records when the file passes `max_journal_bytes`. Pending inventory deltas in pruned records are dropped with them. `/rollback_edits <player> <area> <minutes>` previews and applies a safe rollback for an online or offline player (alias or UUID). Offline rollback checks only the journal's per-cell state; online rollback also checks live terrain. Journal records from before the alias was stored need an offline UUID lookup. `/clear_persisted_terrain` writes a journal clear marker, so rollback counts records from cleared chunks as conflicts. |

Other files in `server_config`: `description.ron`, `admins.ron`,
`whitelist.ron`, `banlist.ron`.

Ports: TCP 14004 for the game, UDP 14006 for queries (optional). The server
CLI's status page listens on `127.0.0.1:14005` by default; keep it private.
Data directory: `userdata/server/` when run from the workspace, `<exe
dir>/userdata/server/` for a standalone binary outside the workspace, or under
`$VELOREN_USERDATA/server/` when that variable is set.

Admins (the account service resolves the username to its account ID):

```sh
veloren-server-cli admin add <username> moderator
veloren-server-cli admin add <username> admin
veloren-server-cli admin remove <username>
```

`--no-auth` skips the account service. Do not use it on a public server: any
username is accepted, and account IDs are derived from the name instead of
coming from the account database, so existing account characters are not
found.

## 4. Backups

```sh
python ops/backup_world.py --source userdata/server/saves --dest backups/world --keep 14
```

The script uses the SQLite online backup function (safe while the server
runs), verifies the copy with `PRAGMA integrity_check`, keeps the newest
copies, and removes older ones. Back up `userdata/auth/auth.sqlite` as well.
Copy backups off the machine and test a restore on a copy before you need it.

## 5. Public deployment

1. Get a domain and a host. Use `ops/Caddyfile.example` for TLS: one account
   host (`auth.<domain>`) in front of `amalgam-auth`, and the main host serving
   `website/` with `/account*` proxied to the account service.
2. Run `amalgam-auth --bind 127.0.0.1:8081 --trust-proxy --db ...` behind the
   proxy. Only the proxy should reach it. Never serve the portal over plain
   HTTP on a public name.
3. Build the client and server with your addresses:

   ```sh
   AMALGAM_AUTH_SERVER_URL=https://auth.example.org \
   AMALGAM_SERVER_ADDRESS=play.example.org:14004 \
   cargo build --release --bin veloren-voxygen
   AMALGAM_AUTH_SERVER_URL=https://auth.example.org \
   AMALGAM_SERVER_ADDRESS=play.example.org:14004 \
   cargo build --release --bin veloren-server-cli
   ```

   Build both binaries with the same variables: the server also reads them at
   compile time. Release client builds reject a plain `http://` auth URL except
   on `localhost`.
4. For a public account service, update `http://localhost:8081` in
   `assets/voxygen/i18n/en/main.ftl` and the other locale files. Run
   `python scripts/check-amalgam-brand.py --release`.
5. The project website is served from `website/` on `main` by a Cloudflare
   Worker (`ops/cloudflare/amalgam-site-worker.js`; see `website/README.md`);
   run `python scripts/build_website.py --check` after edits. For your own
   site, publish the same files.
6. Open TCP 14004 and UDP 14006 on the game host firewall; open 80/443 on the
   proxy host. Keep the account database and backups private.
7. `ops/amalgam-auth.service.example` and `ops/amalgam-server.service.example`
   are starting points for systemd; edit paths and users for your host.

## 6. Listing a server

Add it to `website/servers.json` (rules in `website/servers.schema.json`) and
run `python scripts/build_website.py`. Required fields: `name`, `address`,
`region`, `modes`, `auth`, `description`. Optional: `version`, `max_players`,
`whitelist`, `contact` (HTTPS only).

## 7. What is still missing for a public launch

- Domain and host for the account service and game server, with TLS
  certificates. (The source repository, issue tracker, and static website are
  live since 2026-12-30.)
- A private support email address and a mail sender for password reset.
- A status page and uptime monitoring.
- Real rules, moderators, and a support process.
- Resolution of the flagged asset entries and the name check; see
  [PROVENANCE.md](PROVENANCE.md), [NAME_CLEARANCE.md](NAME_CLEARANCE.md), and
  [ROADMAP.md](ROADMAP.md).
- A tested client-window login and join on a clean machine.
