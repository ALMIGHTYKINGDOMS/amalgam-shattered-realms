# Amalgam operations

How to run Amalgam's own account service, game server, and website. The
commands in section 1 are covered by automated tests for the auth service and
the website; the client window, full game join, systemd units, and Caddy
example were **not** run as part of the repository checks.

## 1. Local stack (one machine)

Build once (pinned toolchain `nightly-2026-06-13`):

```sh
cargo build --release --bin amalgam-auth
cargo build --release --bin veloren-server-cli
cargo build --release --bin veloren-voxygen
```

Run three terminals from the repository root:

| Terminal | Command | What it does |
|---|---|---|
| 1 | `cargo run --release --bin amalgam-auth` | Account API + portal on `http://127.0.0.1:8081`, database `userdata/auth/auth.sqlite` |
| 2 | `cargo run --release --bin veloren-server-cli` | Game server on TCP 14004, query on UDP 14006, world in `userdata/server/` |
| 3 | `cargo run --release --bin veloren-voxygen` | Client; the default server list holds `localhost:14004` |

Create an account at `http://localhost:8081/account/` (registration, sign-in,
password change, sign-out of game sessions, account deletion). If you open the
portal in a normal browser on localhost, plain HTTP is fine; add
`--insecure-cookies` only if your browser refuses the Secure cookie on
localhost.

Tested by `cargo test -p amalgam-auth`: token API payloads, the full portal
flow (register, login, CSRF, revoke sessions, change password, delete account),
closed registration, expiry, and rate limiting. Not tested here: signing in
from the game client window and joining the server.

## 2. Files the services create

| Path | Service | Notes |
|---|---|---|
| `userdata/auth/auth.sqlite` | `amalgam-auth` | Accounts, password hashes, game tokens, browser sessions |
| `userdata/server/server_config/settings.ron` | game server | Generated on first run; edit and restart |
| `userdata/server/server_config/description.ron` | game server | Server description and MOTD |
| `userdata/server/server_config/admins.ron` | game server | Admin and moderator roles |
| `userdata/server/server_config/whitelist.ron`, `banlist.ron` | game server | Access and ban records |
| `userdata/server/saves/db.sqlite` | game server | World and character database |

Set `VELOREN_USERDATA` to move the base `userdata` folder (the systemd example
uses this).

## 3. Account service options

| Flag | Environment variable | Default |
|---|---|---|
| `--bind` | `AMALGAM_AUTH_BIND` | `127.0.0.1:8081` |
| `--db` | `AMALGAM_AUTH_DB` | `userdata/auth/auth.sqlite` |
| `--token-days` | `AMALGAM_AUTH_TOKEN_DAYS` | `30` |
| `--close-registration` | `AMALGAM_AUTH_CLOSE_REGISTRATION` | registration open |
| `--trust-proxy` | `AMALGAM_AUTH_TRUST_PROXY` | off (set when behind Caddy/nginx) |
| `--insecure-cookies` | `AMALGAM_AUTH_INSECURE_COOKIES` | off (cookies are `Secure`) |

Boolean options set through environment variables must be `true` or `false`
(for example `AMALGAM_AUTH_TRUST_PROXY=true`); `1` is rejected.

Other commands:

```sh
amalgam-auth reset-password <username>     # new password, signs out all sessions
amalgam-auth --help
```

`reset-password` reads the new password from `--password`,
`AMALGAM_NEW_PASSWORD`, or standard input. Email-based password reset is not
built yet because there is no mail service.

## 4. Public deployment

1. **Domain and host.** Pick a domain and a machine. Use one name for accounts
   (`auth.<domain>`), one for the website (`<domain>`), and one for the game
   server (`play.<domain>`, pointing at the machine's IP). Example configs:
   `ops/Caddyfile.example`, `ops/amalgam-auth.service.example`,
   `ops/amalgam-server.service.example`.
2. **Account service.** Run `amalgam-auth --bind 127.0.0.1:8081 --trust-proxy
   --db /var/lib/amalgam/auth/auth.sqlite` behind the TLS proxy. Keep port 8081
   private. Never serve the portal over plain HTTP on a public name: browser
   passwords and cookies depend on TLS.
3. **TLS.** Terminate HTTPS at Caddy or nginx for the auth host and the website
   host. The game protocol on TCP 14004 is its own binary protocol; the query
   port 14006 is UDP. Open only those ports plus 80/443 for the proxy.
4. **Build with your addresses.** `common/src/brand.rs` reads these at compile
   time:

   ```sh
   AMALGAM_AUTH_SERVER_URL=https://auth.example.org   # no trailing slash or path
   AMALGAM_SERVER_ADDRESS=play.example.org:14004
   cargo build --release --bin veloren-voxygen
   cargo build --release --bin veloren-server-cli
   ```

   Build both binaries with the same variables: the server also reads them at
   compile time. Release client builds reject a plain `http://` auth URL on any
   host except `localhost`, so use HTTPS.
5. **Update player-facing URLs.** Replace the localhost account URL
   (`http://localhost:8081/...`) in `assets/voxygen/i18n/*/main.ftl` (English
   first, then the locale stopgaps), and fill the five `<url>` entries in
   `assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml`. Then run:

   ```sh
   python scripts/check-amalgam-brand.py --release
   python scripts/build_website.py --check
   ```

6. **Website.** Publish the `website/` folder on the main host and proxy
   `/account*` to the account service (see `ops/Caddyfile.example`).
7. **Server config.** Edit `settings.ron` (`server_name`, `max_players`,
   `moderation`, world seed), add moderators with
   `veloren-server-cli admin add <username> moderator`, and write the real
   rules before opening.

## 5. Backups and restores

```sh
python ops/backup_world.py --source /var/lib/amalgam/userdata/server/saves --dest /var/backups/amalgam/world --keep 14
```

The script uses the SQLite online backup function, checks `PRAGMA
integrity_check`, and keeps the newest copies. Back up the account database
too (`userdata/auth/auth.sqlite`; stop the auth service or use the same SQLite
backup method). Copy backups off the machine.

Restore drill (on a test copy, never on the live world first):

1. Stop the server.
2. Copy the chosen `world-*.sqlite` over `saves/db.sqlite`.
3. Start the server and confirm the world loads and players can join.
4. Record the date and result.

## 6. Security rules

- Keep the auth bind address private; only the reverse proxy should reach it.
- Use `--trust-proxy` only when a proxy overwrites `X-Forwarded-For`; otherwise
  clients could spoof the rate-limit address.
- Keep the database files and backups private; the auth database holds live
  game tokens.
- Do not use `--no-auth` on a public server. With auth off, any name is
  accepted and account UUIDs no longer match account-based characters.
- If the account service is down, new logins fail. Check the service first;
  do not switch the live server to `--no-auth`.
- Two-factor login and email verification are not built yet. Review the
  portal's registration and rate-limit settings before opening sign-ups.

## 7. Official server checklist (not done yet)

- [ ] Domain, host, TLS, and firewall ports
- [ ] Rules, support contact, and at least one moderator
- [ ] Backups on a schedule, copied off-site, restore drill recorded
- [ ] Uptime/disk/memory monitoring and a public status page
- [ ] Spawn area, starter route, and a feedback path
- [ ] First clean-machine install, join, and one-hour play test

## 8. Related documents

- [Self-host guide](../docs/amalgam/SELF_HOSTING.md)
- [Operations and ownership map](../docs/amalgam/OPERATIONS.md)
- [Improvement list](../docs/amalgam/IMPROVEMENTS.md)
- [Website source README](../website/README.md)
