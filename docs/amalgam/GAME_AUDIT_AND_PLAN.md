# Amalgam: The Shattered Realms - whole-game audit and execution plan

**Audit date:** 2026-12-30
**Baseline:** branch `amalgam-rebrand`, HEAD `b8b8bd4`, Veloren 0.18.0 source snapshot
**Scope:** what the repository actually contains today, which release gates are open, and the order to close them.

This document is the evidence-based companion to the existing plan set. The [Game Vision](GAME_VISION.md) says what the game should become; this audit says what the game is now and what to do next.

---

## 1. Verdict in one page

**The code base is a complete, playable base game (Veloren 0.18.0) with a finished visual rebrand on top. Almost nothing that makes it *Amalgam* exists yet.**

- Identity, docs, and planning are strong. The brand checker passes in development mode (159 passed, 0 failed).
- The workspace **builds and links**. `cargo check --workspace --bins` and `cargo build --bin veloren-voxygen --bin veloren-server-cli` both pass after installing Ninja 1.13.2 and a native `shaderc_combined.lib` (see section 4, P0 item 1). Both binaries start and print `--help`. On 2026-12-30 the release client (77 MB), server (47 MB), and `amalgam-auth` (2.4 MB) also linked, and a portable Windows zip was packed and smoke-tested from an extracted copy ([PLATFORM_PORT_PLAN.md](PLATFORM_PORT_PLAN.md) section 5). On 2026-12-30 the release client was also started from the repository and opened its 1920x1080 title window (`Amalgam: The Shattered Realms`) with the new crystal menu art, wordmark, `Pre-Alpha` label, the Amalgam account notice, and the Servers/Languages/Credits/Quit buttons; a pre-existing Windows firewall prompt for `veloren-server-cli` covered the centre of the screen. A login and join test is still the next proof step.
- The public release check now **passes** (170 passed, 0 failed on 2026-12-30). The AppStream URLs (homepage, source, issue tracker, help, contact), the support destination (the GitHub issue tracker in the first-run notice), and the restricted-music gate (seven restricted tracks replaced with CC0 placeholders) were filled on 2026-12-30; the upstream auth/server default gates pass; and Rich Presence uses no upstream Discord ID (it stays off until an Amalgam Discord app exists and turns on with `AMALGAM_DISCORD_APP_ID`).
- **Own services are public (2026-12-30):** `services/amalgam-auth` (Veloren-compatible login API plus browser account portal; 19 tests pass), default addresses in `common/src/brand.rs`, source on GitHub at `ALMIGHTYKINGDOMS/amalgam-shattered-realms`, static website live at `https://amalgam-shattered-realms.amalgam-essentials.workers.dev/` on Cloudflare (Worker `amalgam-shattered-realms`; 550 website checks pass), server registry, operator files in `ops/`, and `docs/amalgam/SELF_HOSTING.md`. Hosting the account service and game server (host, domain, TLS) and a real client-window login test are still open.
- The asset audit has **no uncredited or noncommercial entries** (668 rows, 668 documented on 2026-12-30). The 3 noncommercial-only models were replaced or removed; the 72 uncredited soundtrack files received credits entries under the repository default GPL-3.0-or-later; the uncredited title tune was replaced with a CC0 placeholder. Nine dead uncredited combat tracks were removed earlier.
- **Gameplay differentiation has started, but it is not yet tested in play.** Seamcraft now has a rules core plus a data and server layer (v0): `common/src/seamcraft.rs` (six traits, conflict checks, stable/overcharge previews, persisted `SeamState`), optional `seam_traits` on `ItemDef` (seven starter weapons tagged across all six traits), `Item.seam` saved with the item, inventory fusion in `common/src/comp/inventory/seam.rs` with 16 seam tests, a `CraftEvent::SeamFuse` request and server check that the player is near an Anvil, and item tooltip lines for the seam, traits, and tradeoffs. The crafting window also has a Seamcraft tab at an Anvil: the player drags two eligible items into slots, picks one trait from each (auto-picked for single-trait items), toggles Stable/Overcharge, previews the result from `fuse_traits`, and confirms the fusion. Unseamed items with traits list them in their tooltips. The tab is compile-checked and its strings pass the FTL test, but it was not opened in a running game yet. The tab, trait, tradeoff, and fusion-error text now goes through FTL keys (`voxygen/src/ui/widgets/seam_text.rs`) with English stopgaps in the other 34 locales, but native translations are not done. A dedicated Seamforge station, combat stat effects for traits and tradeoffs, and a quest or vendor introduction are still missing. Storms, sagas, kingdoms, new realms, authored quests, and combat-feel work are still plans.
- **Sandbox editing is implemented in source (2026-12-31), compile-checked only.** A durable, world-scoped terrain edit journal with a world UUID manifest, once-only legacy chunk import, atomic chunk snapshots with three backups, and startup replay replaces the experimental chunk-saving path. A SQLite `terrain_edit_cursor` table reconciles committed inventory deltas with character saves. Placeable block items exist for earth, grass, sand, snow, ice, stone, and wood; Crafting Bench recipes cover wood planks, stone blocks, packed earth, turf, and sand blocks using gatherable or craftable items, and every new character receives the default recipe group. `PlayerEditPolicy`/`PlayerEditLimits` settings default singleplayer to `ServerWide` and network servers to `Disabled` and add `journal_retention_hours` and `max_journal_bytes` limits. Normal placement uses a server-validated hotbar intent with a one-item cost; natural blocks (earth, grass, sand, snow, wood, rock, weak rock, ice) have tool, hit-count, and drop rules, with journal records and transient hit progress; snow and ice now drop their block items. The journal prunes old records and compacts to the size cap after advancing affected chunk snapshots. The policy and limits are enforced with localized refusals, and admins have `/rollback_edits <player> <area> <minutes>` for online or offline players (offline uses journal state only) with conflict protection and an audit record. The code passes `cargo check`, but it was not run or tested in a game. Snow and ice items have no image mapping yet, and Task 8 roadmap alignment is open; see [the sandbox plan](../superpowers/plans/2026-12-30-persistent-sandbox-editing.md).
- All pending rebrand, service, website, and documentation work was committed and pushed to the public GitHub repository (`ALMIGHTYKINGDOMS/amalgam-shattered-realms`) on 2026-12-30.

**Order of work:** prove the build, clear the legal asset blockers, commit the pending work, make the release check green, then build one small playable Amalgam slice before any broad feature work.

---

## 2. What the repository contains (measured)

| Area | Evidence |
|---|---|
| Workspace | 26 workspace members, including the new `services/amalgam-auth` account service |
| Source size | 1,025 `.rs` files; about 317,000 lines in `common`, `rtsim`, `server`, and `voxygen` |
| Tests | `#[test]` present in 61 source files; a previous `cargo test` log for common finished green (7m 49s) |
| Item and ability data | 1,312 `.ron` files under `assets/common/items`; 612 ability files under `assets/common/abilities`; 36 recipe files |
| World content | 10 dungeon kinds (`Gnarling`, `Adlet`, `Haniwa`, `SeaChapel`, `Terracotta`, `Cultist`, `Sahagin`, `Myrmidon`, `VampireCastle`, `DwarvenMine`); 5 settlement kinds; 10 dungeon asset folders |
| Quests | `rtsim` supports 3 kinds only: `Escort`, `Slay`, `Courier`. No authored quest layer. |
| Weapons | 6 live families (sword, axe, hammer, bow, staff, sceptre). Dagger, shield, spear, blowgun exist only as unfinished `ToolKind` variants. |
| Kingdoms | No treasury, tax, stockpile, trade, or public-works state in `rtsim`. Crowns & Charters is greenfield. |
| Modding | `plugin/wit/veloren.wit` plus two examples (`hello`, `anim`) |
| Localization | 44 locale folders; draft translations of the notice, login note, and loading tip for `de`, `es`, `fr`, `pt-BR`, and `ru` (need native review); 25 other non-English `main.ftl` files (plus `bg`) use the accurate English notice and login note as a stopgap naming Amalgam accounts (2026-12-30) |
| Assets audit | `ASSET_AUDIT.csv` has 668 rows: 668 documented, 0 uncredited music, 0 noncommercial models; 0 restricted music |
| Brand and audio assets | New mark, lockups, icons, installer art, menu background, and 7 valid CC0 placeholder tracks replacing the restricted music |

---

## 3. Gate audit

Status values: **GREEN** = evidence passes now; **RED** = blocker present; **AMBER** = partial or unverified.

| Gate | Status | Evidence | What closes it |
|---|---|---|---|
| G0 - Provenance | GREEN | Restricted tracks and the uncredited title tune replaced with CC0 placeholders (2026-12-30); 72 soundtrack files credited under the repository default GPL-3.0-or-later; 3 NC models replaced or removed; audit has 668 of 668 rows documented and 0 missing paths; release music gate passes | Keep credits current; record the monetization decision ([MONETIZATION_PLAN.md](MONETIZATION_PLAN.md)) |
| G1 - Naming | RED | `NAME_CLEARANCE.md` records collisions on both halves of the title; owner decision open | Formal search and a recorded keep / qualify / replace decision |
| G2 - Build | AMBER | Pinned `nightly-2026-06-13` is installed and active. On 2026-12-30 `cargo check --workspace --bins` passed (exit 0), a debug build of `veloren-voxygen.exe` and `veloren-server-cli.exe` linked, and a release build of the client (77 MB), server (47 MB), and `amalgam-auth` (2.4 MB) linked and was packed into a smoke-tested portable Windows zip ([PLATFORM_PORT_PLAN.md](PLATFORM_PORT_PLAN.md) section 5). `amalgam-auth` passes 19 tests. Menu window opened 2026-12-30 (title, key art, notice; not full menu QA); no login or join test recorded yet | Launch the client and server on a clean profile and join a local game |
| G3 - Brand | AMBER | Development checker 159/0. Draft translations of the notice, login note, and loading tip exist for the top five locales (`de`, `es`, `fr`, `pt-BR`, `ru`) and need native review; other locales show the accurate English notice as a stopgap and their stale Veloren notice text is gone; first menu window seen 2026-12-30 (title, key art, notice; a system prompt hid the centre), no full menu QA runs | Native review of the five drafts; translate the rest; visual QA at 1280x720, 1920x1080, 2560x1440 |
| G4 - Services | AMBER | Source is public on GitHub; static website is live at `https://amalgam-shattered-realms.amalgam-essentials.workers.dev/` on Cloudflare; `ops/cloudflare/amalgam-site-worker.js` serves the site; GitHub Actions runs the checks; own auth service, account portal, registry, and owned defaults pass local checks; AppStream URLs and the support link (GitHub issue tracker) are owned. The auth service and game server are not hosted yet (no host or domain/TLS); Rich Presence is off until an Amalgam Discord app exists; no update feed or live official server | Host the auth service and game server with TLS; register the Discord app; open the official server |
| G5 - Experience | RED | No build shared with testers; no gameplay slice exists | Run the vertical slice and first-60-seconds tests after G2 |
| G6 - Launch | RED | Depends on G0-G5 | Only after all prior gates |

Automated check as run on 2026-12-30:

```
python scripts/check-amalgam-brand.py            -> 159 passed, 0 failed
python scripts/check-amalgam-brand.py --release  -> 170 passed, 0 failed
cargo check --workspace --bins                   -> exit 0, Finished `dev` profile in 55.6s (2026-12-30, after the services pass)
cargo test --locked -p amalgam-auth              -> 13 unit + 6 end-to-end tests pass (4 HTTP service, 2 real `authc` client library)
cargo test --locked -p veloren-voxygen-i18n-helpers --test ftl_syntax -> 3 passed (2026-12-31: priority main files, every locale FTL file, and all 44 Seamcraft keys in 35 crafting files)
cargo test --locked -p veloren-common --lib seam      -> 16 passed, 0 failed (Seamcraft rules and inventory fusion)
cargo check --offline -p veloren-client     -> exit 0 (2026-12-30, Seamcraft layer)
cargo check --offline -p veloren-server-cli -> exit 0 (2026-12-30, Seamcraft layer)
cargo check --offline -p veloren-voxygen --bin veloren-voxygen -> exit 0 (2026-12-30, Seamcraft layer; re-checked after adding the Seamcraft crafting tab)
cargo check --offline -p veloren-server-cli -p veloren-voxygen -> exit 0 (2026-12-31, sandbox placement, mining, edit policy, and rollback; not run in a game)
cargo test --offline -p veloren-server --lib persistence::json_models::tests -> 2 passed, 0 failed (seam item-properties roundtrip)
python scripts/build_website.py --check          -> 550 passed, 0 failed
python scripts/check_commercial_gate.py          -> exit 0 (all measured checks pass; owner steps remain)
```

---

## 4. Main findings

### P0 - Blockers that stop everything else

1. **Build environment (resolved 2026-12-30).** `shaderc-sys` could not build from source on this machine: first `ninja` was missing, then CMake's MSVC compiler test failed inside the cargo-spawned build with error D8050. The fix installed Ninja 1.13.2 in `C:\Users\David\.local\bin`, built `shaderc_combined.lib` once with the Visual Studio 2022 generator, copied it to `C:\Users\David\.local\shaderc`, and set the user environment variable `SHADERC_LIB_DIR` to that folder. `voxygen/Cargo.toml` now leaves `shaderc-from-source` out of its default features so the default build links the native library; source building remains opt-in with `--features shaderc-from-source`. `cargo check --workspace --bins` then passed. A debug build of the client and server binaries also linked (11m 02s), and both print `--help`. On 2026-12-30 the release binaries also linked (55m 39s) and were packed into a portable Windows zip ([PLATFORM_PORT_PLAN.md](PLATFORM_PORT_PLAN.md) section 5). Next: launch the client and server together in a window.

2. **Restricted music (resolved 2026-12-30).** All seven restricted tracks were replaced with valid CC0 procedural placeholders from `scripts/generate_placeholder_music.py`, credited in `assets/credits.ron`, and the six active `soundtrack.ron` entries were updated. The earlier placeholder was a zero-frame file because soundfile crashed when writing Ogg; the generator now encodes through `ffmpeg` and rejects zero-frame or wrong-length output.

3. **Uncredited soundtrack files (resolved 2026-12-30).** The 72 active tracks that `soundtrack.ron` named without a `credits.ron` entry are now credited in `assets/credits.ron` with title, artist, artist link, and license GPL-3.0-or-later (the repository default); the uncredited title tune was replaced with a CC0 placeholder. Nine unreferenced legacy combat tracks were deleted, and the audit has 668 of 668 rows documented. No unknown-license audio remains in the active manifests.

4. **Uncommitted work (resolved 2026-12-30).** The pending changes were committed and pushed to the public GitHub repository `ALMIGHTYKINGDOMS/amalgam-shattered-realms`; the working tree is clean after each commit.

### P1 - Gaps that block a credible alpha

5. **Owned front door (mostly open).** The website, repository, issue tracker, AppStream links, and release-checker support link are owned now (2026-12-30). Still missing: a hosted account service and game server (needs a host and domain), an Amalgam Discord application (Rich Presence stays off until then), an update feed, and code signing. The release checker passes; keep it green.
6. **Monetization is undecided.** A recommended model is drafted in [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md). The three CC-BY-NC-SA model assets (glider `vroom.vox`, mineral ingots, wood log) were already replaced or removed on 2026-12-30, so the choice no longer depends on them; the owner still picks the model before any store page or price.
7. **Localization drift.** English is updated. Draft translations exist for the top five locales (`de`, `es`, `fr`, `pt-BR`, `ru`) and need native review. The other 25 locales (plus `bg` notice) show the accurate English notice and login note as a stopgap, with stale Veloren notice text removed. Native review and further translation are still pending.
8. **The game is still Veloren.** There is no Amalgam-specific content, loop, or verb. A new logo and menu art do not give players a reason to choose this over upstream.

### P2 - Gameplay depth gaps (already designed, not built)

| Planned system | Current code reality | Dependency |
|---|---|---|
| Authored quest layer / story acts | Only Escort, Slay, Courier quest primitives | New data model and UI |
| Seamcraft | Data/server layer v0 plus crafting-window tab (2026-12-30): `seam_traits` on 7 starter weapon defs (six traits), `SeamState` saved on `Item`, `fuse_traits` + `preview_fusion`, inventory `fuse_inventory`, client `CraftEvent::SeamFuse` + server Anvil check, tooltip lines; Seamcraft tab at an Anvil with two slots, trait choice, Stable/Overcharge toggle, live preview, and Fuse button (not yet tested in a running game); 16 seam tests; no dedicated Seamforge station or combat stat effects yet | Seamforge station, trait/tradeoff stat effects, translated seam text, realm shards |
| Sandbox building and mining | Implemented (2026-12-31): durable terrain edit journal and world manifest with pruning and a size cap, character edit-cursor reconciliation, placeable block items (earth, grass, sand, snow, ice, stone, wood) with images for the original five and Crafting Bench recipes for packed earth, turf, sand, stone, and wood, player placement from the hotbar with one-item cost, natural-block mining rules with tools, hit counts, and drops (including snow and ice), enforced `PlayerEditPolicy` and limits (singleplayer `ServerWide`, network `Disabled` or `BuildAreas`), admin `/rollback_edits` for online or offline players with conflict protection; compile-checked, not run in a game | Snow/ice item images, in-game test, release rebuild, roadmap alignment |
| Realm Storms | Nothing | `rtsim` scheduling and persistence |
| Seam Alliances | Nothing | Campaign state on factions and sites |
| Sagas | Nothing | Server-validated deed event stream |
| Crowns & Charters | Nothing (`rtsim` has no treasury, tax, or projects) | New Crown Ledger state and save data |
| New realms | 5 settlement kinds, 10 dungeon kinds, existing biomes only | Worldgen content and art |
| Combat feel (buffering, hit-stop, telegraphs) | Base Veloren combat only | Toggles, tests, tuning |
| Party finder, guilds, friends | Base groups and invites only | Account identity and new UI |
| Launcher / updater | Installer and `.cmd` wrappers added locally; no updater | Signing and release feed |

---

## 5. The plan

The product plan stays in [GAME_VISION.md](GAME_VISION.md) (Phases 0-10 plus Gate 4.5). This section turns it into the next concrete steps in dependency order. Do not start a later stage until the previous gate is green.

### Stage 0 - Prove and clean (target: 3-5 days)

| Step | Action | Done when |
|---|---|---|
| 0.1 | Install Ninja and native `shaderc`; rerun `cargo check --workspace --bins` | Exit 0 (done 2026-12-30) |
| 0.2 | Build the client and server binaries (done 2026-12-30); launch them on a clean profile (release client title window opened 2026-12-30: title, key art, notice seen; login/join not tested) | Menu, window title, icon, server join work |
| 0.3 | Commit or discard the pending working-tree changes | Done 2026-12-30: committed and pushed to GitHub |
| 0.4 | Replace the restricted tracks with licensed audio and update `assets/credits.ron` | Done 2026-12-30: 7 valid CC0 placeholders, release music gate passes |
| 0.5 | Resolve the uncredited tracks: find source and license, or delete and update `soundtrack.ron` | Done 2026-12-30: 9 dead files removed; 72 active tracks credited under the repository default GPL-3.0-or-later; title tune replaced with a CC0 placeholder; audit 668/668 documented |
| 0.6 | Record the business-model decision in `OPERATIONS.md` | NC models retained or replaced |
| 0.7 | Record owner inputs: repo remote, support, hosting plan, title decision timeline | Repo, issue tracker, website, and CI are live (2026-12-30); still open: domain, host, private support mail, title timeline |

### Stage 1 - Green release check and front door (target: 1-2 weeks)

| Step | Action | Done when |
|---|---|---|
| 1.1 | Add CI that runs fmt, check, tests, and the brand check | GitHub Actions runs the brand check, website check, release-gate report, and Rust tests (2026-12-30) |
| 1.2 | Deploy a staging auth endpoint and server on neutral working names; test create account, log in, join | Works end to end without changing public defaults |
| 1.3 | Register the Amalgam Discord app, upload asset keys, and set `AMALGAM_DISCORD_APP_ID` (optional) | Rich Presence shows Amalgam art; the release check already passes 170/0 |
| 1.4 | Own domain, support, AppStream URLs, privacy note | AppStream URLs and issue-tracker support link done 2026-12-30; domain and full privacy note still open |
| 1.5 | Locale disclosure sweep, then visible name sweep | i18n checker passes; no stale English product name |
| 1.6 | Build and sign the Windows installer (and Linux/macOS when targeted) from a clean build | Fresh VM install in under 5 minutes |
| 1.7 | Commit pending menu art, installer, and launcher wrappers into the release pipeline | Release artifacts come only from CI |

**Gate:** `python scripts/check-amalgam-brand.py --release` passes, or fails only on exceptions the owner approved in writing. G0, G2, G4 closed.

### Stage 2 - The vertical slice (target: 2-3 weeks, Gate 4.5)

Build one small, playable Amalgam loop before any breadth:

1. **First 30 minutes:** a short guided start in one named starter settlement with a mentor NPC, three-step objective chain, and one staged vista. Use existing spells, items, and assets where possible.
2. **One dungeon with one readable boss** that teaches a mechanic.
3. **Seamcraft v0:** fuse two items at one station, preview the result, show a seam effect. Data-driven traits only. (Rules, item traits, server fusion at an Anvil, tooltip lines, and a Seamcraft preview/confirm tab in the crafting window are in; a dedicated Seamforge station, stat effects, and an in-game test remain.)
4. **One storm stub:** a timed regional state with a shared counter and one lasting change in town.
5. **One Saga card:** a generated summary of real deeds from the session.
6. **Combat feel pass:** input buffering, hit feedback, and enemy telegraph readability behind settings.
7. **Test with 20-30 fresh players.** Record first-fight success, time to first objective, and whether they can describe Seamcraft and the storm.

**Gate 4.5:** 8 of 10 finish the flow unaided, 80% rate feel 4/5, 7 of 10 can explain the signature systems. Write `CAPACITY_PLAN.md` with a costed per-discipline 1.0 floor before funding Stages 3+.

### Stage 3 - Depth and living world (Phases 5-7 in GAME_VISION)

Follow the phase order, each with its existing exit gate:

- Builds, loot, crafting, Seamcraft v1
- Three launch realms, dungeons 2.0, Realm Storms, towns that show rtsim state, bounded NPC Kingdoms v1
- Party finder, guilds, Seam Alliances, opt-in PvP, moderation

### Stage 4 - Identity, reach, launch (Phases 8-10)

- Three-act story, authored quest layer, lore bible, original score, Sagas
- Accessibility baseline, controller journey, low-end preset, creator API v1
- Alpha, beta, 1.0, and live cadence

---

## 6. Scope rules for right now

Do **not** start these before Gate 4.5 passes:

- New realms, new weapon families, player kingdoms, diplomacy, wars, raids
- Custom hybrid 3D meshes for Seamcraft
- Console ports, paid mod marketplace
- Mass rename of crates, binaries, env vars, or protocol values

Do **not** cut these from the slice:

- Buildable and tested client and server
- Legal audio
- First-minute feel
- A first-run path that explains what Amalgam is

---

## 7. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Build environment breaks again (native C++ deps) | High | Document exact tool versions; container or CI image with Ninja and shaderc |
| Restricted or uncredited audio delays alpha | High | Replace with generated or CC0 tracks now; treat unknown files as removable |
| Name collision forces a title change | Medium | Keep subtitle strings in `common::brand`; regenerate lockups only |
| Solo owner bandwidth | High | Finish Stages 0-1 only; keep slice strictly timeboxed |
| Scope creep into new systems | High | Gate 4.5 is a hard stop; no Stage 3 work before it |
| Uncommitted changes get lost | Medium | Commit Stages 0.3 and 1.7 first |

---

## 8. Next ten actions

1. ~~Install Ninja and run `cargo check --workspace --bins`.~~ Done 2026-12-30: exit 0.
2. Build the client and server binaries and run a launch smoke test.
3. ~~Commit or discard the pending working-tree changes.~~ Done 2026-12-30: committed and pushed to GitHub.
4. ~~Replace the restricted tracks and update credits.~~ Done 2026-12-30.
5. ~~Audit the remaining uncredited music files; get a recorded license or replace them.~~ Done 2026-12-30: 72 tracks credited, title tune replaced with a CC0 placeholder.
6. Record the monetization decision ([MONETIZATION_PLAN.md](MONETIZATION_PLAN.md)); the 3 NC models are already replaced or removed.
7. Release brand check passes 170/0 (2026-12-30); keep it green and record owner decisions as they close.
8. Record owner inputs in `OPERATIONS.md` (domain and host for the auth service and game server, private support mail, title plan); the repo remote, issue tracker, website, and CI are done.
9. Stand up the staging auth and server and test the join flow.
10. Write the slice implementation plan for Stage 2 with a two-week timebox and named tests.

---

## 9. Document map

| Question | Read |
|---|---|
| What should we add or upgrade to be an upgraded RPG fantasy remake of Minecraft? | [RPG_REMAKE_BLUEPRINT.md](RPG_REMAKE_BLUEPRINT.md) |
| How do we make the game playable on PC, Android (APK), iOS, web, and other platforms? | [PLATFORM_PORT_PLAN.md](PLATFORM_PORT_PLAN.md) |
| How can the game make money? | [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md) |
| What is the game. What should it become? | [GAME_VISION.md](GAME_VISION.md) |
| What is the state today. What next? | This document |
| Which release gates are open? | [ROADMAP.md](ROADMAP.md), section 5 |
| Why are assets blocked? | [PROVENANCE.md](PROVENANCE.md), [ASSET_AUDIT.csv](ASSET_AUDIT.csv) |
| Can we use the title? | [NAME_CLEARANCE.md](NAME_CLEARANCE.md) |
| What realms and content? | [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md) |
| Kingdoms and structures? | [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md) |
| Technology tracks? | [TECH_ROADMAP.md](TECH_ROADMAP.md) |
| Extra features and modes? | [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md) |
| Brand rules? | [BRAND.md](BRAND.md) |
| Who owns what? | [OPERATIONS.md](OPERATIONS.md) |
| What improves first, with own servers and website? | [IMPROVEMENTS.md](IMPROVEMENTS.md) |
| How do we run servers, accounts, and backups? | [SELF_HOSTING.md](SELF_HOSTING.md), [ops/README.md](../../ops/README.md) |
| How do we build or check the website? | [website/README.md](../../website/README.md) |
