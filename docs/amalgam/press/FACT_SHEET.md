# Press fact sheet - Amalgam: The Shattered Realms

**Status:** draft for store forms and press. No press contact or store page exists yet. Update every field that changes before sending it out.  
**Date:** 2026-12-30

## Basics

| Field | Value |
|---|---|
| Title | Amalgam: The Shattered Realms (working title; name clearance G1 open, see [NAME_CLEARANCE.md](../NAME_CLEARANCE.md)) |
| Developer / publisher | [OWNER / TRADING NAME TO FILL] |
| Status | Alpha. A Windows release build exists locally and is not published. |
| Release date | Not announced. |
| Platforms | Windows 10/11 64-bit (built, smoke-tested, not released). Linux and macOS: source is available; builds are not tested here. Android, iOS, and web are planned only; no builds or dates. See [PLATFORM_PORT_PLAN.md](../PLATFORM_PORT_PLAN.md). |
| Price / model | Not set. Proposed in [MONETIZATION_PLAN.md](../MONETIZATION_PLAN.md): alpha Supporter Edition (pay-what-you-want, proposed $7 minimum / $10 suggested), paid 1.0 at about $12.99, cosmetic-only packs after launch. |
| Engine | Amalgam engine, based on Veloren 0.18.0 (Rust; GPL-3.0-or-later). |
| Accounts and servers | Own account service `services/amalgam-auth` (19 tests pass) and self-hosting guide. No official public server or hosted account service is live. |
| Contact | GitHub issues: https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/issues (no press email yet) |
| Source code | https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms |
| Website | https://amalgam-shattered-realms.amalgam-essentials.workers.dev/ |

## Verified facts about the current build

Measured on 2026-12-30 from the repository and the local smoke test:

- 0.18.0-based release client (77 MB), server CLI (47 MB), and account service (2.4 MB) link with the pinned nightly toolchain. A portable Windows zip (389.7 MB, 10,645 files; SHA-256 `f7134fb27e707148379bc0df1a33f7dd5d67b4d9fcaf966c196773426af4186b`) passed a command-line smoke test from an extracted copy: all three programs print help. An earlier packaging pass with the same asset and program set also showed that the client lists OpenGL, DirectX 12, and Vulkan backends, finds the GPU, and the packaged server listens on port 14004.
- On 2026-12-30 the Windows release client opened its 1920x1080 title window with the Amalgam title, crystal menu art, wordmark, Pre-Alpha label, and account notice. A pre-existing Windows firewall prompt covered the centre. Login, joining a game, other window sizes, and a clean-machine run were not tested.
- World and content counts: 11 biomes plus the Void; 10 dungeon kinds; 5 settlement kinds; 1,312 items; 612 abilities; 245 loot tables.
- Modes: singleplayer (embeds the server) and multiplayer. Saves stay compatible with Veloren 0.18.0 (the seam is an optional item property). Item and crafting messages gained Amalgam-only fields, so use an Amalgam client and server together; upstream 0.18.0 peers are not wire-compatible.
- Seamcraft v0: 7 starter weapons carry traits, fused items store a seam, the server validates fusion at an Anvil, tooltips list the seam or (for unseamed tagged items) their traits, and the crafting window has a Seamcraft tab at an Anvil (two slots, trait choice, Stable/Overcharge toggle, live preview, Fuse button). The tab passed compile checks but was not tested in a running game. 16 seam tests pass. Seamcraft trait, tradeoff, and error text now uses locale keys with English stopgaps in the other 34 locales. No dedicated Seamforge station or combat stat effects yet.
- Sandbox editing (in source on 2026-12-31, compile-checked, not in the release zip and not tested in a game): a durable world edit journal with a world UUID manifest and three snapshot backups, a per-character edit cursor with inventory-delta reconciliation (SQLite migration V72), placeable block items for earth, grass, sand, stone, and wood (recipes for planks and stone blocks; item images), hotbar placement with a server-validated one-item cost, natural-block mining with per-block tools, hit counts, and drops (snow and ice drop no item yet), enforced edit policy and limits (singleplayer `ServerWide`, network `Disabled` or `BuildAreas`, localized refusals), and admin `/rollback_edits` with later-edit conflict protection.
- Rebrand: title, logo, icon, banner, menu key art, 33 restyled UI widgets, and UI palette; brand check passes in development mode (393 passed, 0 failed).
- Asset audit: 668 rows, all 668 documented; 0 noncommercial models (the 3 CC-BY-NC-SA models were replaced or removed on 2026-12-30); 0 restricted tracks and 0 uncredited files (7 restricted tracks and the title tune were replaced with 8 CC0 placeholders; the other 72 soundtrack files are credited under the repository default GPL-3.0-or-later).
- No telemetry and no analytics.

## Not built yet (do not imply otherwise)

- No story campaign, quest lines beyond the existing rtsim contract kinds, dedicated Seamforge station, or Seamcraft combat stat effects (fusion is a tab in the crafting window, not yet tested in play), natural player building and mining (only the persistence foundation and block items exist in source), storms, kingdoms play, or new player-facing systems from [RPG_REMAKE_BLUEPRINT.md](../RPG_REMAKE_BLUEPRINT.md).
- No official public servers, no hosted account service, no public download, no store page, no mobile or console build.
- No finished original score (8 placeholder tracks are procedural stand-ins; the other 72 soundtrack files are credited under the repository default GPL-3.0-or-later).
- No code signing (planned before any sale), no installer test (NSIS not installed on the build machine), and no widescreen/visual review of the new art beyond the first 1920x1080 menu window (seen 2026-12-30).

## Brand assets

- Logo, icon, banner, and menu art: `brand/` (see [BRAND.md](../BRAND.md)); website copies in `website/assets/`.
- Current visuals: banner `brand/banner/amalgam-banner.png`, key art `brand/source/key-art.jpg`, emblem `brand/source/emblem.jpg`.
- No gameplay screenshots or trailer exist yet. Capture them from the running rebranded build before any store or press use.

## Disclosures

- **Lineage:** Amalgam: The Shattered Realms is an independent rebrand of Veloren 0.18.0. It is not affiliated with or endorsed by the Veloren project or its contributors.
- **License:** code is GPL-3.0-or-later; source is public at the repository above. Upstream Veloren license and credits are preserved.
- **Assets:** licenses and authors are listed in `docs/amalgam/ASSET_AUDIT.csv` and on the website credits page. All 668 rows are documented, and `scripts/check_commercial_gate.py` exits 0 on automated checks. Owner steps (title clearance, seller account, tax, signing, hosted services, window test) still apply.
- **Names:** "Amalgam" and "Shattered Realms" are each used by other commercial games; the combined title is a working title and is not trademark-cleared.

## Do not claim

- Any release date, price, platform, or feature that the owner has not committed to.
- Veloren affiliation, endorsement, or a "Veloren 2" relationship.
- That purchases, wishlists, or downloads are open before a real store page exists.
