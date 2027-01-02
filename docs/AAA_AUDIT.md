# Amalgam: AAA audit (read-only review)

**Date:** 2026-12-31
**Scope:** one pass over the real files, plans, docs, and working tree.
**No code was edited and nothing was built in this audit.**
**Note:** `FinishPlan.md` does not exist in the repository. `docs/amalgam/GAME_AUDIT_AND_PLAN.md` is the nearest existing audit. The working tree has 58 uncommitted changes from a sandbox-editing pass in progress (2,930 insertions, 1,474 deletions) that has not been built or checked yet.

## Audit table

| Area | Status | Evidence | Work size | Priority |
|---|---|---|---|---|
| Workspace build (base game) | done | `cargo check --workspace --bins` passed 2026-12-30 (`.planning/check-workspace-5.log`, exit 0). Release client/server/auth linked 2026-12-30 (77/47/2.4 MB). Not re-run in this audit. | small | P1 |
| Base game tests | partly done | Targeted tests pass (2026-12-30): 16 seam tests, 19 auth tests, 1 FTL syntax test, 2 item-persistence tests. No full workspace `cargo test` log; uncommitted sandbox pass adds no tests (its plan says "do not add or run tests"). | medium | P1 |
| Client window / server join | partly done | Release client opened the 1920x1080 title window once (2026-12-30). Login, character select, join, play, and restart are not tested. `PLAY.txt` only checks `--help`. | medium | P0 |
| Seamcraft rules core | done | `common/src/seamcraft.rs`: 6 traits, conflict check, Stable/Overcharge, `fuse_traits`, `preview_fusion`, `SeamState`, 11 unit tests. | — | — |
| Seamcraft item data and save | done | `ItemDef.seam_traits` (`common/src/comp/inventory/item/mod.rs:839`), `Item.seam` saved in `server/src/persistence/json_models.rs:332`, roundtrip test passes. 7 starter weapons tagged across 6 traits (`assets/common/items/weapons/*`). | — | — |
| Seamcraft fusion server check | done | `CraftEvent::SeamFuse` (`common/src/comp/controller.rs:125`), `fuse_inventory` (`common/src/comp/inventory/seam.rs`), server Anvil check (`server/src/events/inventory_manip.rs:1006`). | — | — |
| Seamcraft crafting-window tab | partly done | Tab, 2 slots, trait pick, temper toggle, preview, Fuse button in `voxygen/src/hud/crafting.rs`; client request in `client/src/lib.rs:1606`; HUD hook in `voxygen/src/hud/mod.rs:727`. Compile-checked only; never opened in a running game. | small | P1 |
| Seamforge station | missing | Fusion only checks `SpriteKind::Anvil`; no station, block, recipe, or interaction exists (`server/src/events/inventory_manip.rs:1006`). | medium | P2 |
| Seamcraft combat effects | missing | No `seam` reference in `common/systems` or `common/src/comp/stats.rs`. Trait summaries and tradeoffs are text only; they change no stats. | big | P1 |
| Seamcraft seams in art / sound / particles | missing | No seam particle or sound asset; no seam visual on the item or character. | medium | P2 |
| Seamcraft localization | broken | Trait names, summaries, tradeoff text, errors, and tooltips are hardcoded English in `common/src/seamcraft.rs` and `voxygen/src/ui/widgets/item_tooltip.rs:489-499`. The uncommitted pass copies English Seamcraft tab text into all 30+ locale `crafting.ftl` files (and converts them to CRLF), so no locale is translated. | medium | P1 |
| Seamcraft content and intro (quest/vendor/gear tiers) | partly done | Only the 7 starter weapons have traits. No quest, vendor, or tutorial mentions Seamcraft. Upstream item quality and materials exist; no Amalgam gear tier system. | medium | P1 |
| Sandbox editing: place and mine (in progress, uncommitted) | partly done | Working tree adds: `ItemKind::Block(BlockItem)` and `block_placement()` (`common/src/comp/inventory/item/mod.rs`), 5 block item defs + models (`assets/common/items/blocks/`), 2 recipes (wood, stone), item images, `PlayerEditPolicy` setting, journal `commit/flush/apply_changes/unload_chunk` and world manifest (`server/src/terrain_persistence.rs`), V72 cursor migration. Still missing: normal-play place intent (protocol `common/net/src/msg/client.rs` still has raw `PlaceBlock(Vec3, Block)` only), client hotbar placement, natural-terrain mining rules and drops (`common/src/terrain` unchanged), policy enforcement in the message handler (`player_edit_policy` is read only in `server/src/settings/mod.rs`), rollback command, block item FTL keys. Calls pass placeholder `Uuid::nil()`/`sequence: 0` (`server/src/sys/msg/in_game.rs`). Not built or tested yet. | big | P0 |
| Terrain persistence | partly done | Uncommitted rewrite of `server/src/terrain_persistence.rs` (journal, checksum, manifest, legacy import). Not compiled or tested. No rollback/preview, no world-scoped verification, no storage-failure behavior proven. | big | P0 |
| CI | partly done | `.github/workflows/amalgam-checks.yml` runs brand check, website check, asset check, auth tests, FTL test. Release and commercial gates are non-blocking. No client/server build job on any OS; no seam or sandbox tests. Upstream `.gitlab-ci.yml` still present. | medium | P1 |
| Portable Windows zip | partly done | `dist/Amalgam-The-Shattered-Realms-0.18.0-windows-x64-portable.zip` (390 MB) built 2026-12-30 by `scripts/package_windows_portable.py`; checksum file present; only `--help` smoke test passed. It predates the uncommitted sandbox work and has no full play test. | small | P1 |
| Windows installer | partly done | `installer/Amalgam-Setup.nsi` and `scripts/build-windows-installer.ps1` exist. NSIS is not installed; installer was never built or tested; unsigned; installer does not include `amalgam-auth.exe` or account launcher. | small | P2 |
| Launcher / updater | partly done | Only three `.cmd` wrappers in `packaging/launchers/`. No GUI launcher, no updater, no signed update feed (`docs/amalgam/OPERATIONS.md`). | big | P2 |
| Hosted account service and game server | partly done | `services/amalgam-auth` speaks the login protocol and passes 19 tests; website live on Cloudflare. Both services still default to `localhost` and are not hosted; no TLS, domain, or email reset (`docs/amalgam/OPERATIONS.md`). | medium | P0 |
| Website | done | `website/` passes `build_website.py --check` (550 checks); live at Cloudflare Worker URL. Missing: download page with real builds, live status, full privacy notice. | small | P2 |
| Docs and plans | done | Strong doc set in `docs/amalgam/` and `docs/superpowers/`. Gap: no `FinishPlan.md`; sandbox design and plan checkboxes are still unticked. | small | P3 |
| Release gates and name clearance | partly done | Brand release check passes 170/0; asset audit 668/668; commercial gate exits 0. Name clearance (G1) is open (`docs/amalgam/NAME_CLEARANCE.md`); monetization decision open; no code signing. | small | P0 |
| Asset licenses and music | done | 0 restricted, 0 uncredited, 0 noncommercial rows; 7 CC0 placeholder tracks replace restricted music (`docs/amalgam/ASSET_AUDIT.csv`). | — | — |
| First-run guidance and tutorial | partly done | First-run notice and login note name Amalgam; upstream contextual tutorial (`voxygen/src/hud/tutorial.rs`, `tutorial.ftl`) exists. No Amalgam or Seamcraft onboarding, objective chain, or vendor intro. | medium | P1 |
| UI and menus | partly done | Branded main menu and UI theme seen once; no QA on login, character select, crafting, settings, or other screen sizes (`docs/amalgam/GAME_AUDIT_AND_PLAN.md`). | small | P1 |
| Localization | partly done | English is source. 5 draft locales (de, es, fr, pt-BR, ru) need native review; 25+ other locales use English stopgap notice; Seamcraft text and block item names are not translated. | medium | P2 |
| Quests, story, and content | missing | `rtsim` has only Escort, Slay, Courier quests (`rtsim/src/data/quest.rs:325`). No authored quest layer, saga, storm, kingdom, or new realm. Upstream has 10 dungeon kinds, 1,312 items, 6 weapon families. | big | P3 |
| Balance, performance, playtests | missing | No playtest record, no load-time or frame-time measurement, no balance pass. | big | P3 |
| Client/server checks in CI | missing | No automated client or server build on any OS; only `--help` local smoke (`docs/amalgam/PLATFORM_PORT_PLAN.md`). | medium | P1 |

## Summary

- The base Veloren game works and the rebrand is strong. Services, website, docs, and asset licensing are in good shape.
- The first real gameplay difference (Seamcraft) has a solid rules core and server path, but it changes no stats yet, has no station, and its text is English only. It has never been played.
- Sandbox editing is the largest active risk: a large uncommitted pass is only half wired, has no tests, and is not yet built.
- The project still lacks a proven full loop: install, launch, log in, join, play, and survive a restart.
