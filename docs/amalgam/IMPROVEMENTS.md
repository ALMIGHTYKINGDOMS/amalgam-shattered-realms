# Amalgam: audit summary and improvement list (servers, website, and more)

Date: 2026-12-30 (state updated after the services pass)
Status: working plan. The owner is the operator. "Done" marks work that exists
in the repository and passes its checks. The source is public on GitHub and the
static website is live on Cloudflare (2026-12-30); the account service
and game server are not hosted yet.

This document answers one question: **what would make Amalgam better, and what
do we need for our own servers and website?** It builds on the measured audit
in [GAME_AUDIT_AND_PLAN.md](GAME_AUDIT_AND_PLAN.md), the phases in
[ROADMAP.md](ROADMAP.md), and the ownership map in [OPERATIONS.md](OPERATIONS.md).
Where those documents list gates and dates, this one lists concrete work in
priority order.

## 1. Where the game stands today (measured)

| Area | State on 2026-12-30 | Source |
|---|---|---|
| Build | `cargo check --workspace --bins` passes; debug and release client and server binaries build and link on Windows | cargo, 2026-12-30 |
| Run test | Client window launch, server join, and a long play session are **not yet tested** | not run |
| Release build | Built 2026-12-30: client 77 MB, server 47 MB, auth 2.4 MB; portable zip smoke-tested from an extracted copy; signing and the NSIS installer not tested | release build log, [PLATFORM_PORT_PLAN.md](PLATFORM_PORT_PLAN.md) section 5 |
| Commercial readiness | **Automated checks pass (2026-12-30):** 0 noncommercial, 0 uncredited, all audit paths exist, replacement models credited, release brand check 170/0. Open owner steps: name decision, seller/store account, tax and refunds, signed build, login/join window test, hosted services | `scripts/check_commercial_gate.py`, [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md) |
| Brand check | Development 159 passed, 0 failed; release 170 passed, 0 failed | `scripts/check-amalgam-brand.py` |
| Release blockers left | None automated: release check passes 170/0 (Rich Presence stays off until an Amalgam Discord app exists) | release check |
| Audio and model licensing | 7 restricted tracks and the uncredited title tune replaced with 8 CC0 procedural placeholders (Done); 72 soundtrack files credited under the repository default GPL-3.0-or-later (2026-12-30); 3 noncommercial models replaced or removed with CC0/GPL originals (2026-12-30); 0 uncredited entries left | `ASSET_AUDIT.csv` (668 rows: 668 documented, 0 review, 0 noncommercial) |
| Localization | Draft translations of the notice, login note, and loading tip for `de`, `es`, `fr`, `pt-BR`, and `ru` (need native review); 25 other non-English locales (plus `bg`) use the accurate English notice as a stopgap naming the Amalgam account service | `assets/voxygen/i18n/README.md` |
| Own services | **Done locally, not hosted.** `services/amalgam-auth` speaks the game login protocol and serves an account portal; `cargo test -p amalgam-auth` passes 19 tests (13 unit + 6 end-to-end); client and server default to `http://localhost:8081` and `localhost:14004` | `services/amalgam-auth`, `common/src/brand.rs`, test log |
| Website and registry | **Live on Cloudflare** at `https://amalgam-shattered-realms.amalgam-essentials.workers.dev/` (Worker `amalgam-shattered-realms`, source `ops/cloudflare/amalgam-site-worker.js`, serves `website/` from `main` with a five-minute edge cache); static site in `website/` passes `scripts/build_website.py --check` (550 checks); credits page generated from the asset audit; empty registry with schema in `website/servers.json` and `servers.schema.json` | website check |
| Brand art and UI theme | **Done (2026-12-30); main menu seen in the running client on 2026-12-30:** new crystal emblem and voxel key art (`brand/source/`); regenerated logo, icon, banner, installer, and main-menu art; restyled 33 UI widget images plus HUD and menu palette (ink, amber, teal), owned by `voxygen/src/ui/brand.rs` | brand check, website check, `cargo check --bin veloren-voxygen` |
| Gameplay identity | Kingdoms part 5 added (2026-12-31): trade pacts and walking caravan NPCs with two-treasury payout, war-only caravan raids with owner notices, dynasty heir selection/abdication/inactivity succession, a 3-job town-hall contract board (deliver goods, kill a realm mob, mine a node) with coin rewards and replacement jobs, and a tax-rate slider that raises farm coins, lowers happiness, and gates villager growth; English text plus stopgap in all 43 locales, server tests for each rule. Seamcraft v0 rules core and data/server layer added (2026-12-30): six traits, conflict checks, previews, persisted `SeamState`, `seam_traits` on 7 starter weapon defs, inventory `fuse_inventory`, `CraftEvent::SeamFuse` + server Anvil check, tooltip lines; 16 seam tests pass. The crafting window has a Seamcraft tab at an Anvil (two slots, trait choice, Stable/Overcharge toggle, preview, Fuse button); it is compile-checked but not yet tested in a running game. Its tab, trait, tradeoff, and error text now uses FTL keys (`voxygen/src/ui/widgets/seam_text.rs`), with English stopgaps in the other 34 locales; native translations are still open. Kingdoms part 1 added (2026-12-31): Kingdom Banner founding with square land claims, persisted kingdom records, Kingdom panel (`]` key or banner), owner/officer claim permissions in the edit policy, Farm Plot blocks, recruited villager NPCs, and daily data-driven yield. Kingdoms part 2 added (2026-12-31): Town Hall capital placement (owner only), automatic villager growth up to farm/Town Hall capacity, farm/water/hauler jobs, level 2 town unlock, Barracks and Storehouse Upgrade, three recruitable unit types with cost/upkeep/stats (Militia, Archer, Knight), tamed following squad, claim-attack defense report, and kingdom log lines for founding, capital, level up, unit recruit, and claim attack; unit tests cover growth caps, building unlocks, cost, upkeep, desertion, claim attack, and restart persistence. Kingdoms part 3 added (2026-12-31): villagers spawn as real farmer NPCs that walk to farm, well, or storehouse jobs and lower the count on death; units spawn with live health, attack, and armor matching the panel and leave the roster on death; outside attacks on claim blocks or villagers send the nearest units after the attacker while keeping the claim log line; Storehouse Upgrade raises real store capacity with used/total shown; a panel status row shows villager, treasury, or upkeep shortages with hover reasons; Kingdoms part 4 added (2026-12-31): kingdom wars from the panel (declare for a treasury cost, peace, one war per kingdom, deadline with defender keeping the land), rally up to 8 units at the town hall and walk them to the enemy claim, slower siege mining scored block by block with defending units fighting, and capture at the siege score with buildings kept and capital moving to the next town (or kingdom falling); translated war panel and message keys in all 43 locales; server tests cover declare/peace, rally, siege, capture, capital move, and war limits; text is in English plus English stopgaps in all 43 locales; tests cover spawn/death reconcile, live unit stats, store capacity, shortages, and defense queueing. Still open: full Wave 1 charters, NPC crowns, laws, diplomacy, warfare, structures, and in-game testing; storms, sagas, quests, combat feel: not started | code, test log |
| Sandbox building foundation | **Implemented in source (2026-12-31), compile-checked only, not tested in a game:** durable world edit journal with manifest and world UUID, once-only legacy chunk import, atomic chunk snapshots with three backups, startup replay, and old-record pruning with snapshot advancement and a journal size cap (`server/src/terrain_persistence.rs`); SQLite `terrain_edit_cursor` (migration V72) with inventory-delta reconciliation on load; placeable block items for earth, grass, sand, snow, ice, stone, and wood with images for the existing five and Crafting Bench recipes (planks from logs, stone blocks from stones and hammer, packed earth from stones and twigs, turf from packed earth and twigs, sand from a stone block and hammer); player placement from the hotbar with server validation, one-item cost, and journal record; natural-block mining rules for earth, grass, sand, snow, wood, rock, weak rock, and ice with tools, hit counts, drops (snow and ice now drop their block items), and journal records; `PlayerEditPolicy` enforced (singleplayer `ServerWide`, network `Disabled` or `BuildAreas`) with rate, stored-edit, retention, and journal-size limits and localized refusals; admin `/rollback_edits <player> <area> <minutes>` for online or offline players (offline resolves from the journal and uses journal state only) with conflict protection and an audit record. Open: snow/ice item images, Task 8 roadmap alignment, in-game test, release rebuild. Plan: [sandbox editing plan](../superpowers/plans/2026-12-30-persistent-sandbox-editing.md) | code, plan |
| Server browser | Client saved server list (add, select, delete) now defaults to `localhost:14004`; public registry format exists; no live server directory or player counts yet | `voxygen/src/settings/networking.rs`, `website/servers.json` |
| Upstream features | Full singleplayer and multiplayer sandbox, procedural world, crafting, modular weapons, skills, dungeons, rtsim economy, chat, mail, trading | upstream Veloren v0.18.0 |

**Verdict:** the singleplayer and multiplayer game already works as upstream
Veloren. The Amalgam layer now has its own account service, server defaults,
public source repository and issue tracker, live website, registry, and
operator files. The remaining gaps are hosting the account service and game
server, licensing cleanup, a first playable difference, and proof that a fresh
player can install, log in, and play without help.

### Done since the first draft (2026-12-30 services pass)

- Own account service (`services/amalgam-auth`) with Veloren-compatible login
  endpoints, browser account portal, password hashing, rate limits, and tests.
- Client and server defaults moved to our own account service and server
  (`common/src/brand.rs`, with build-time env overrides).
- English notice and multiplayer note, plus the remaining locale stopgaps,
  now name Amalgam accounts instead of Veloren accounts. Draft translations for
  the top five locales (`de`, `es`, `fr`, `pt-BR`, `ru`) were added; the
  checker requires them and a Fluent parser test guards their syntax.
- Real-client protocol proof: `tests/authc_client.rs` drives the game's own
  `authc` client library against the service (register, sign in, validate,
  name lookups, portal password cross-check) and passes.
- Static website source with generated credits page, server registry, privacy
  note, and build/check script.
- Self-host guide, operations runbook, backup script, proxy example, systemd
  unit examples, and Amalgam CI job definitions.
- Release gates that guarded the old upstream service defaults now pass; three
  default-related release failures are gone (10 to 7).
- Published on 2026-12-30: public GitHub repository with GitHub Actions checks
  and a live Cloudflare website. AppStream URLs and the first-run support
  link now point at owned URLs; all seven release gates are cleared: the last
  one (Discord) now passes because Rich Presence uses no upstream app ID and
  stays off until an Amalgam app exists (2026-12-30).

## 2. Own servers: what we need and why

### 2.1 Account and authentication server (first priority)

The game server does not store passwords. It asks an auth server to turn a
player token into a user ID and name (`server/src/login_provider.rs`). At the
first draft the default was still `https://auth.veloren.net` and the first-run
notice linked players to Veloren's account page.

**Done on 2026-12-30:** `services/amalgam-auth` speaks the same protocol
(token validation and name lookup) and serves the account portal. The server
setting (`server/src/settings/mod.rs`), the client default server list, and the
client trusted auth server (`voxygen/src/settings/networking.rs`) now use
`common::brand::AUTH_SERVER_URL` and `common::brand::OFFICIAL_SERVER_ADDRESS`.
The release check guards all of them. Still open: deploy it on a domain with
TLS and test a real client login and join.

Build list:

1. **Core API:** register, log in, log out, validate token, name lookup,
   change password, request password reset. The client's existing login flow
   must work against it without patching the binary.
2. **Account page on the website:** sign up, log in, reset password, delete
   account, view active sessions. The account URL in `main.ftl` should point
   here.
3. **Security:** strong password hashing, short-lived tokens with revocation,
   rate limits on login and reset, email verification, no plaintext secrets in
   logs, HTTPS only, audit log of admin actions.
4. **Data:** own database with encrypted backups and a tested restore. Write a
   privacy notice and a deletion process.
5. **Staging first:** run it on a neutral domain, test with a staging game
   server, then change `auth_server_address` and publish the URLs.
6. **Failure plan:** if auth is down, players cannot join online. Show a clear
   error, keep a status page current, and document how to run offline or
   username-only servers for testing.

Done when: a test player creates an account on the Amalgam site, logs in to the
Amalgam client, joins an Amalgam server with a UUID owned by our database, sees
no upstream server or auth default in the client, and can delete the account.

**State:** the service, protocol endpoints, portal flows (sign-up, sign-in,
password change, session sign-out, deletion), and owned defaults are built and
tested locally. The client-window login and join test and the public deployment
(domain, host, TLS) are still open. See `docs/amalgam/SELF_HOSTING.md` and
`ops/README.md`.

### 2.2 Official game server (hubs)

Start with **one** official server (a PvE hub), not a network of servers.

1. **Config and hosting:** set `auth_server_address`, `server_name`,
   `max_players`, banned-words files, and whitelist/banlist policy. Pick one
   host region near the first players and measure what one machine holds
   before promising a player cap.
2. **Join path:** test the full flow from the real client: account, character
   select, join, play, reconnect, and server restart while players are online.
3. **Saves and backups:** automated world database backups (for example
   hourly, kept daily/weekly), off-site copies, and a rehearsed restore.
   Never test destructive commands on the live world.
4. **Moderation:** written rules, an admin team, in-game
   whitelist/banlist procedures, a report channel, and an appeal path. Keep an
   audit trail of admin actions.
5. **Monitoring:** uptime checks, disk/CPU/memory alerts, log retention, and a
   public status page. Know the restart schedule and announce it.
6. **Player experience:** spawn area setup, NPCs/vendors, a starter route,
   in-game events at set times, and a feedback form.
7. **Second server later:** only add a PvP or event server when the first one
   is stable and there are moderators to cover it.

Done when: a new player joins the official server from a fresh install on
another location with no direct owner help, and the world survives a planned
restart and a restored-backup drill.

**State:** the static website is live on Cloudflare; the account service
and game server are not hosted yet. The backup script (`ops/backup_world.py`)
is tested; proxy and systemd examples are untested.

### 2.3 Downloads, updates, and server list

1. **Download service:** versioned builds for Windows and Linux, SHA-256
   checksums, a changelog page, and a visible "alpha, not stable" label.
2. **Update feed:** signed update metadata before any auto-update claim. Keep
   an alpha channel and a stable channel separate.
3. **Server registry:** a small public JSON list of Amalgam servers (name,
   address, region, version, players, rules) that the website shows and the
   game can later read. The client already has a saved server list (add,
   select, delete) and a default address, but no public directory with live
   status or player counts. Build the registry first, then an in-game
   directory screen that reads it.
4. **Status page:** auth, official server, and website status on one page,
   updated automatically from checks.

**State:** the registry format (`website/servers.json`,
`website/servers.schema.json`), the generated table on `play.html`, the static
website, and the self-host guide exist. There are no public servers, downloads,
or live status checks yet.

### 2.4 Supporting services

- **Email:** a no-reply sender for verification and resets, plus a real support
  inbox (this also closes a release check failure).
- **Support and reports:** a ticketed or form-based path that does not depend
  on a single person's private messages.
- **Error and crash reports:** collect client and server crash data with
  player consent; keep it small, self-hosted or clearly disclosed.
- **Privacy-friendly game metrics:** only what launches need (new players,
  sessions, crash rate, where players stop). No hidden tracking.
- **Secrets and access:** owner-controlled domain, DNS, TLS certificates,
  host account, database credentials, and backup keys. Use a shared password
  manager with two-factor login.

### 2.5 Hosting shape (keep it small at first)

- **Stage 0 (now):** nothing public. Local builds only.
- **Stage 1 (private alpha):** one small website host, one auth service + its
  database, one game server; single region; daily backups. Expect to learn
  real resource use from logs instead of guessing.
- **Stage 2 (public alpha):** add a second game server only if full, add a
  CDN for downloads, add monitoring and a status page, then review cost.
- Use a reverse proxy with TLS in front of every service, a firewall that
  opens only needed ports, container or service isolation, automatic security
  updates, and a written one-page runbook per service. Do not put the game
  server, database, and website on one machine longer than the first test.

## 3. Website: what it should do

Build the website as a small, fast, accessible site in the same repository and
deploy it through CI. It has five jobs, in this order:

**State:** the static MVP is in `website/` and passes
`python scripts/build_website.py --check`. Accounts are served by
`amalgam-auth` at `/account/`. Deployment, real domain URLs, news cadence, and
the full policy pages are still open.

1. **Explain and download (MVP):** what Amalgam is, what is different from
   Veloren, honest alpha status, Windows/Linux downloads with checksums,
   system requirements, screenshots, and "based on Veloren (GPL-3.0); not
   affiliated with the Veloren project". Include a source-code link (needed
   for GPL compliance when we host binaries) and a server CLI download with a
   short self-hosting guide.
2. **Accounts:** sign up, log in, reset password, delete account, and connect
   to the auth service. This is the first interactive feature; do not launch
   the site without it because the client's login text sends players to the
   account page.
3. **Play and servers:** official server address, how to join, rules, status,
   whitelist or event sign-up, and a server list as the community grows.
4. **News and guides:** devlog with dates, roadmap, changelog, known issues,
   FAQ, a beginner guide, and a Seamcraft/how-to-play page once the slice
   exists. Each gameplay change gets a short devlog post; that cadence builds
   more trust than a big launch page.
5. **Trust and community:** credits and asset-license page generated from
   `credits.ron` and `ASSET_AUDIT.csv`, privacy policy, terms, code of
   conduct, security contact, bug tracker link, and links to the community
   space (Discord or Matrix is an owner decision).

Design rules:

- Mobile-friendly, keyboard navigable, readable contrast, no autoplay audio,
  works without JavaScript for news and downloads.
- No store, purchases, or rewards before the name check and monetization
  decision are closed.
- One search and one clear "Download alpha" button above the fold.
- The AppStream/desktop metadata in the repo must link to the real site pages
  so the release check turns green.
- Use a static-first stack with a small backend only for accounts, news
  edits, and status; keep dependencies minimal and patched.
- Measure: page speed, broken links, download success, sign-up completion, and
  whether players find the join instructions.

## 4. Everything else: improvements to the game

### 4.1 Make one thing feel different (highest gameplay priority)

1. **Finish the Seamcraft vertical slice.** Done in the rules/data/server
   layer (2026-12-30): `seam_traits` on 7 starter weapon defs, persistent
   `SeamState` saved on items, server-validated inventory fusion at an Anvil
   (`CraftEvent::SeamFuse`, `fuse_inventory`, 16 seam tests), tooltip lines
   for the seam, traits, and tradeoffs, and a Seamcraft tab in the crafting
   window at an Anvil with two item slots, trait choice, a Stable/Overcharge
   toggle, a live preview, and a Fuse button (compile-checked, not yet tested
   in a running game). Still open: a dedicated Seamforge station, combat stat
   effects for traits and tradeoffs, translated seam text, and a short quest or
   vendor that introduces it naturally.
2. **Test it with players.** Five to ten new players; can they find the forge,
   understand the tradeoff, and want a second fusion? Record the answers and
   fix the top three problems.
3. **Combat feel pass.** Hit stop and screen shake tuning, clearer enemy
   telegraphs, stronger hit sounds with variation, dodge-cancel rules, weapon
   combo identity. This is the cheapest way to make the game feel different
   without new content.

### 4.2 Onboarding and clarity

1. Test the first ten minutes on a clean machine: install, first launch,
   account notice, character creation, spawn, first fight, first craft.
   Fix every point where a new player stops.
2. Make the first-run notice short and link it to the website account page.
3. Add an in-game goal hint chain for the first hour, and make loading tips
   describe real Amalgam mechanics.
4. Clear singleplayer/multiplayer choice, the official server in the client's
   saved server list, and later a directory screen with live status.
5. Accessibility and controls: font scaling, colorblind-safe telegraphs and
   UI markers, full key remapping, controller support, and a keyboard-only
   pass over every menu.

### 4.3 Content and systems (after the slice)

1. **Storms:** timed regional weather events with clear warnings, a reward,
   and a way to shelter. Keep one storm type first.
2. **Sagas:** short, chainable NPC story arcs that use existing systems and
   end in a fusion recipe or boss. Three sagas is enough for alpha.
3. **Kingdoms and structures:** use the existing rtsim layer; start with one
   visible settlement change that players can influence. Part 1 (player
   founding, land claim, permissions, panel, farms, daily yield) is in place;
   NPC crowns, charters, and structures remain.
4. **More build variety:** loot tables, dungeon bosses, modular part balance,
   and reasons to keep old gear as fusion material.
5. **Bugs and balance:** fix the top upstream issues that hurt new players
   most; measure with playtests, not guesses.
6. **Performance targets:** measure load time, stutter, and frame time on
   mid-range hardware during playtests, then fix the worst three causes.

### 4.4 Audio, art, and localization

1. Soundtrack licenses: all 72 active tracks now have credits entries under the
   repository default GPL-3.0-or-later (2026-12-30); the uncredited title tune
   was replaced with a CC0 placeholder. Optional follow-up: ask the top artists
   for written confirmation and keep replies on file.
2. Replace the seven CC0 placeholders with a real score when budget allows
   (Phase 8); keep the placeholders until then.
3. Decide the business model in [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md);
   the 3 noncommercial models are already replaced or removed (2026-12-30).
4. Translate the first-run notice, login note, and loading tip into the top
   five player locales first; fix the rest when translators volunteer.
5. Add a credits and license page built from the asset audit so contributors
   see their work and players can check provenance.

### 4.5 Engineering, release, and trust

1. **Repository remote and CI:** the public GitHub repository and GitHub
   Actions checks are live (2026-12-30): brand check, website check,
   release-gate report, auth tests, and the translation syntax test. Still
   wanted: clean Windows and Linux release builds in CI, the Seamcraft tests
   when the slice lands, and a mirror runner only if the project is mirrored.
2. **Release build and smoke tests:** the release profile now builds and a
   portable Windows zip passed command-line smoke tests (2026-12-30; see
   [PLATFORM_PORT_PLAN.md](PLATFORM_PORT_PLAN.md) section 5). Still open:
   launch the client window, join the staging server, play for an hour, check
   logs.
3. **Packaging and signing:** test the installer on a clean machine, sign
   Windows binaries when possible, document Linux packaging.
4. **Crash reporting and logging:** teach players where logs are; collect
   crashes with consent so fixes target real failures.
5. **Moderation and safety:** server-authoritative checks for movement and
   trades, chat filter review, report and appeal flow, and rules enforcement.
6. **Security:** dependency updates, secret handling, backup restore drills,
   and a vulnerability contact page.
7. **Self-hosting and mods:** document how to run the server CLI, publish a
   working server settings example, state the mod policy (allowed, tolerated,
   or blocked), and add a supported path for community servers.
8. **Owner decisions:** name clearance (G1), hosting/domain ownership, support
   inbox, monetization model, and moderation staffing. Most items above wait
   on these.

## 5. Priority order: first 30 days

| # | Action | Why it is first | Effort |
|---|---|---|---|
| 1 | Close owner decisions: name check, domain/host, private support mail, seller/tax details, monetization | Blocks store page, auth hosting, and price (release check now passes) | decision |
| 2 | Repo on GitHub and Amalgam GitHub Actions checks are live (2026-12-30); keep them green | Protects work; makes every later change safer | small |
| 3 | Launch staging auth + account pages on the website MVP, then switch server and client defaults | Removes the upstream login dependency | medium |
| 4 | Launch one official staging game server with backups and rules | Proves the online path end to end | medium |
| 5 | Build the Seamcraft slice on the existing rules core (item traits, saved seam, server fusion at an Anvil, tooltips, and a crafting-window fusion tab done 2026-12-30, tab not yet tested in play; dedicated station and stat effects open) | First real gameplay difference | medium-large |
| 6 | Run the first clean-machine install, join, and one-hour play test | Finds the real blockers early | small |
| 7 | Combat feel + first-ten-minutes fixes from that test | Makes the slice feel good | medium |
| 8 | Soundtrack credits and title tune are done (2026-12-30); keep artist replies on file if collected | Asset audit has 0 uncredited entries | done |
| 9 | AppStream URLs, support link, draft top-five translations, and release check are in/pass (translations need native review). Optional: register the Discord app | Release check is green; a Discord app only enables Rich Presence | small |
| 10 | Start a devlog and one community space with a moderation plan | Gives players a place to follow and report | small |

**State of the first 30 days (2026-12-30):** items 2, 8, and 9 are done:
the release check passes 170/0 (Rich Presence stays off until an Amalgam
Discord app exists) and the soundtrack credits are recorded; the draft
translations still need native review. Item 3 is partly done: the auth service,
portal, owned defaults, website (live on Cloudflare), registry, and
self-host guide exist; the hosted staging auth endpoint is not live yet.
Missing: domain and host, TLS deployment for the auth service and game server,
the Seamcraft vertical slice, native translation review, seller/store setup,
signing, and a window test. Items 1, 4, 5, 6, 7, and 10 are still open.

## 6. What not to do yet

- No public stable release, store page, or paid features before the name check
  and license work are done.
- No multiple public servers or PvP network until one server is stable and
  moderated.
- No auto-update claims before signed update metadata exists.
- No big new game systems before the Seamcraft slice is playable and tested.
- No custom account system that breaks the client's existing login flow.

## 7. Related documents

- [GAME_AUDIT_AND_PLAN.md](GAME_AUDIT_AND_PLAN.md) - measured audit and stage plan
- [ROADMAP.md](ROADMAP.md) - phases, gates, effort, and risks
- [OPERATIONS.md](OPERATIONS.md) - who owns what and the decisions needed
- [PROVENANCE.md](PROVENANCE.md) - asset licenses and open music issues
- [CHANGELOG.md](../../CHANGELOG.md) - what changed in the repository
