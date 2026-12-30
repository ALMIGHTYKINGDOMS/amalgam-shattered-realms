# Amalgam: The Shattered Realms - rebrand and launch roadmap

Prepared 2026-12-29 from the Veloren 0.18.0 source snapshot.

> **Expanded game plan:** this document is the rebrand and launch gate register.
> For the full four-act, eleven-phase game-improvement plan - covering combat
> feel, onboarding, builds, Seamcraft, the living world, multiplayer, narrative,
> accessibility, creators, and live ops - read [GAME_VISION.md](GAME_VISION.md).
> It expands the six phases below into Phases 0-10 plus Gate 4.5 and adds the
> 10/10 player-experience bar, signature systems, metrics, kill lines, and
> revised effort estimates.
>
> **The wider expansion:** [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md) adds nine
> realms in launch and post-launch waves; [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md)
> designs NPC kingdoms, player-founded kingdoms, physical structures, and their
> simulation; [TECH_ROADMAP.md](TECH_ROADMAP.md) covers sixteen technology
> tracks; and [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md) prioritizes extra
> modes, weapons, systems, quality-of-life, accessibility, creators, and dream
> ideas. The release gates and rebrand tasks here still apply.

## 1. Executive assessment

**Verdict:** the rebrand is viable and the visual identity is now real, but
renaming Veloren is the easy fifth of the job. The leverage is real too:
Amalgam inherits a working Rust workspace, a voxel renderer, procedural world
generation, ECS gameplay, multiplayer, a real-time simulation layer, a plugin
interface, and years of upstream assets. Turning that into "Amalgam" is mostly
an identity, ownership, and distribution problem, not an engine problem.

What matters, in order:

1. **Clear the name or change it before spending on it.** "Amalgam" is already
   an announced Steam game (a roguelite movement FPS, app 4500700), and
   "Shattered Realms" is already an announced dark-fantasy roguelite ARPG from
   Spellbound Studios with a Steam demo and Early Access planned for Q1 2027.
   The combined title is more distinctive than either half, but it is not a
   clean search space. Treat public clearance as a hard gate before domains,
   merchandise, store pages, or paid marketing.
2. **Replace the music that cannot legally ship in another game.** Eight credit
   entries covering seven tracks carry an explicit "should not be used in other
   games than Veloren unless it is parody" restriction. No logo change fixes
   that. Replacing those seven files is the first real content task.
3. **Prove the build and run it.** On 2026-12-30 `cargo check --workspace
   --bins`, debug builds, and a release build (client, server, auth service)
   pass with the pinned nightly, the own account service passes its tests, and
   a portable Windows zip passed command-line smoke tests. On 2026-12-30 the release client opened its 1920x1080 title
   window with the new menu art, wordmark, `Pre-Alpha` label, and Amalgam
   account notice (a pre-existing firewall prompt hid the centre). A GUI login
   and join test and client builds in CI come before more feature work.
4. **Own the player relationship.** Amalgam now has its own account service,
   server defaults, website source, and operator files in the repository. A
   free alpha can ship before they are perfect, but public accounts, servers,
   website, and an update feed must be Amalgam-operated for a real launch.
5. **Give players a reason to choose Amalgam.** Veloren already exists and is
   free. A new logo does not create retention. The differentiator should be a
   tight vertical slice - one strong realm/event pillar, distinctive art and
   music, and a much better first 30 minutes - not a mass rewrite.

### Recommended path

Do not attempt a big-bang rename of the entire codebase. Ship a **rebranded
closed alpha** first, then a **differentiated open alpha**:

- keep internal and network compatibility names;
- rebuild the public identity, packaging, and first-run experience;
- replace restricted assets and stand up Amalgam services;
- add one clearly ownable gameplay/lore slice;
- invite a small alpha cohort before an open launch.

### Effort reality

| Scope | Person-days | Solo calendar | Small team calendar |
|---|---:|---:|---:|
| Finish rebrand-only release work (gates, packaging, locales, asset replacement, owned links) | 25-40 | 5-8 weeks | 2-3 weeks (2-3 people) |
| Differentiated alpha with owned services and a vertical slice | 70-110 | 14-22 weeks | 6-10 weeks (2-3 people) |
| Best-in-class 1.0 attempt (expanded Phases 0-10 plus Gate 4.5 and bounded NPC Kingdoms v1, core effort) | 268-406 | 15-23 months | 7-11 months (4-5 people) |

These estimates assume the existing Veloren build can be made to compile early
and that no engine rewrite, console port, or account-system merge is attempted.

## 2. What is already done in this pass

- Git baseline `ac1bebe` created from the untouched Veloren snapshot.
- Complete recognizable brand system: mark, compact and horizontal lockups,
  app icon, Windows ICO, README banner, and reproducible generator.
- Shared brand constants in `common/src/brand.rs`.
- Window title, Wayland app ID/class, main-menu compact logo, version labels,
  crash dialog, Discord presence note, client help, server CLI/TUI copy,
  default server name, and server description/MOTD updated.
- Desktop entry and AppStream metadata replaced with
  `com.amalgam.shatteredrealms`; upstream screenshots removed; runtime icons
  replaced; obsolete Veloren logo assets removed from active paths.
- English notice, multiplayer auth disclosure, loading tips, and one armor
  flavor line updated. Upstream credits, GPL license, and changelog preserved.
- Brand guidelines, provenance register, and an automated checker created.
- The brand check passes in development mode (159 assertions on 2026-12-30).

Status on 2026-12-30: the pinned nightly is installed, the workspace checks,
debug binaries, and release binaries build, the own account service passes its
tests, a portable Windows zip passed command-line smoke tests, the source is
public on GitHub with GitHub Actions checks, the website is live on Cloudflare
Pages, the AppStream URLs and support link are owned, and the seven restricted
tracks are replaced with CC0 placeholders. Soundtrack credits are recorded and the release check passes (2026-12-30).
The release client opened its title menu window on 2026-12-30 (login and join
not tested yet). Still open: GUI login/join test, hosting the account service and game server,
native review of the five draft translations, an Amalgam Discord app
(optional; Rich Presence stays off), store assets, trademark clearance, and
gameplay differentiation.

## 3. Definition of "rebrand complete"

The rebrand is complete when all of the following are true:

1. A player can install Amalgam from an Amalgam-owned distribution path and
   never see a Veloren logo or Veloren product name except in attribution,
   license text, compatibility notes, or a labeled upstream link.
2. First-run copy truthfully says what Amalgam is, what it is based on, and
   which account service it uses.
3. No public build contains an asset whose license forbids use in Amalgam.
4. The brand checker passes in `--release` mode and a clean build passes on
   Windows, Linux, and macOS with the chosen toolchain.
5. Amalgam owns its account, server, support, website, and update destinations
   (or has an explicit, time-boxed launch exception approved by the owner).
6. The public name has passed a documented storefront and trademark search.
7. The game has at least one visible, ownable difference that a player can
   describe without mentioning the logo.

## 4. Work plan

The tables below are the original six-phase rebrand and launch plan. In the
expanded plan, Phase 4 is developed into Phases 3-8 and Phase 5 becomes Phases
9-10; use [GAME_VISION.md](GAME_VISION.md) for the product phases and keep this
document as the release-task and gate reference.

### Phase 0 - Decisions and release gates (Week 0-1)

Purpose: stop expensive rework. Resolve the things that can invalidate the name,
the budget, or the release.

| Task | Deliverable | Done when | Estimate |
|---|---|---|---:|
| P0.1 Name clearance | `docs/amalgam/NAME_CLEARANCE.md` | Searches recorded for target stores, USPTO/EUIPO/WIPO where relevant, domain and handle availability; decision is keep, qualify, or replace the public title | 2-4 days |
| P0.2 Ownership map | `docs/amalgam/OPERATIONS.md` | Owned repo, domain, support inbox, community server, auth host, and release host are listed with their accountable owner | 1 day |
| P0.3 Full asset license audit | `docs/amalgam/ASSET_AUDIT.csv` | Every shipped music/art/model/font asset has path, author, source, license, commercial/rebrand status, and action | 3-5 days |
| P0.4 Monetization decision | [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md) and a section in `OPERATIONS.md` | Business model, prices, and channel chosen; asset-license scope resolved (3 NC models replaced or removed, 72 tracks credited, title tune replaced; 2026-12-30); owner decision pending | 1 day |
| P0.5 Upstream sync policy | Section in `OPERATIONS.md` | Cadence, merge owner, and conflict strategy for Veloren updates agreed | 1 day |

Exit gate: name risk and asset risk are explicit decisions, not assumptions.

### Phase 1 - Identity foundation (Week 0-2, mostly done)

Purpose: make the brand coherent across every player-facing surface.

| Task | Deliverable | Done when | Estimate |
|---|---|---|---:|
| P1.1 This identity pass | Code, assets, docs | Development brand check passes | Done |
| P1.2 Build and menu QA | Fixed issues from a clean-profile run | Title, logo, version labels, icon, crash dialog verified on Windows, Linux, and macOS | 2 days |
| P1.3 Full localization sweep | Updated `assets/voxygen/i18n/*/main.ftl`, armor lines, and character-selection strings | Every locale names Amalgam, preserves the account-service disclosure, and passes the i18n checker | 4-6 days |
| P1.4 Link centralization | Brand URL constants in `common/src/brand.rs` and a single support/account/wiki mapping | No player-facing URL is hardcoded in more than one Rust file | 1-2 days |
| P1.5 Discord application | Amalgam Discord app ID and uploaded `logo`/background assets | Development Rich Presence shows Amalgam art and name | 1 day + review |

Exit gate: English and localized first-run screens are consistent, and the
main menu has been visually checked at 1280x720, 1920x1080, and 2560x1440.

### Phase 2 - Build, package, and release engineering (Week 1-3)

Purpose: make the rebrand reproducible and shippable.

| Task | Deliverable | Done when | Estimate |
|---|---|---|---:|
| P2.1 Build proof | Toolchain decision and green local build | Pinned nightly installed or workspace toolchain updated; client and server compile | 2-3 days |
| P2.2 CI | Pipeline running fmt, check, tests, brand check, release-packaging smoke | PR blocks on failure | 2-3 days |
| P2.3 Distribution naming | `amalgam` and `amalgam-server` launcher wrappers or aliases; unchanged compatibility binaries | Fresh install launches from Amalgam-named shortcuts while old commands still work | 2 days |
| P2.4 Windows resources | ProductName, FileDescription, CompanyName, and version metadata in `voxygen/build.rs` | File properties in Windows Explorer show Amalgam, not Veloren | 1 day |
| P2.5 macOS bundle and Linux packages | macOS bundle metadata/icon; `.desktop`, AppStream, Flatpak or distro packaging | Installers show the Amalgam name/icon and pass metadata validation | 3-5 days |
| P2.6 Launcher and updater | Amalgam-branded launcher + signed update manifest | Clean install updates to the next build without upstream tools | 5-8 days |

Exit gate: a fresh machine can install, launch, identify, and update Amalgam
without touching an upstream Veloren-branded path.

### Phase 3 - Own the player relationship (Week 2-5)

Purpose: stop borrowing the upstream product's front door.

| Task | Deliverable | Done when | Estimate |
|---|---|---|---:|
| P3.1 Domain and website | Static source in `website/` builds and passes checks; hosting, real domain URLs, AppStream links, and full policy pages still open | Site is live on owned infrastructure and linked from AppStream and in-game copy | 3-5 days (source done) |
| P3.2 Community and support | Amalgam Discord/Matrix, issue tracker, support inbox, moderation policy | Crash dialog and first-run copy point at working Amalgam support | 2 days |
| P3.3 Auth service | Service in `services/amalgam-auth` speaks the client login protocol and serves the account portal; client/server default to it; tests pass. Hosting, TLS, and public URL migration still open | Test client creates an account and logs in through the Amalgam endpoint; default config points at it | 6-10 days (service done, deploy open) |
| P3.4 Official server | Named Amalgam realm, rules, moderation tooling, backups, metrics, restart runbook | Server survives a 72-hour soak with restore drill completed | 4-6 days |
| P3.5 Update feed and download telemetry | Signed release feed, download page checksums, minimal privacy-respecting analytics | Release candidate can check, download, and verify an update | 2-3 days |

Exit gate: `python scripts/check-amalgam-brand.py --release` no longer fails on
auth or support destinations, and an account created on Amalgam auth can join
the Amalgam server.

### Phase 4 - Make it a different game (Week 4-10)

Purpose: answer "why not just play Veloren?" before asking strangers to care.

Pick **one** vertical slice and finish it. The recommended slice is a
distinctive starting realm with a strong first 30 minutes, new music, and one
repeatable world event tied to the "shattered realms bound by seams" premise.

| Workstream | Deliverable | Done when | Estimate |
|---|---|---|---:|
| P4.1 Restricted music replacement | Seven replacement tracks + credit updates | Release checker has no restricted soundtrack entries; all music has documented rights | 2 days temp / 10-15 days original |
| P4.2 UI and art skin | Main menu background, loading screens, HUD accent pass, launcher art, new screenshots | No stale Veloren brand art in shipped screenshots or menus; palette matches brand guide | 8-12 days |
| P4.3 Starting experience | New intro flow, starter objective chain, early guidance, rewritten first-run tips | 8 of 10 testers reach the first meaningful choice within 15 minutes | 5-8 days |
| P4.4 Ownable content pillar | One named realm/faction/event loop with unique reward and reason to replay | 8 of 10 testers can describe the pillar unprompted after one session | 8-12 days |
| P4.5 Localization and accessibility pass | Updated locale strings, contrast checks, readable UI at 1080p and Steam Deck-sized screens | i18n checker passes; no clipped critical controls at 1280x720 | 4-6 days |

Exit gate: a closed alpha tester plays for 45 minutes, sees no unexplained
Veloren branding, and can name one thing Amalgam does differently.

### Phase 5 - Alpha, launch, and stewardship (Week 10-14)

| Task | Deliverable | Done when | Estimate |
|---|---|---|---:|
| P5.1 Closed alpha | 20-50 testers, structured feedback form, crash/log intake | Crash-free session target met and top 10 blockers triaged | 5-7 days |
| P5.2 Fix pass and tuning | Bug fixes, onboarding tuning, server stability fixes | No open release-blocker bugs | 5-8 days |
| P5.3 Store and press kit | Store page copy, new screenshots, trailer, fact sheet, credits page, press contact | Assets pass brand check and name gate is signed off | 3-5 days |
| P5.4 Open alpha launch | Public download, launch post, support rota, rollback plan | Build is downloadable, patchable, and support channels are staffed | 3-5 days |
| P5.5 Post-launch cadence | Monthly patch notes, upstream merge review, brand drift check | Two consecutive monthly releases shipped with checker green | Ongoing |

## 5. Release gates

| Gate | Blocks | Required evidence |
|---|---|---|
| G0 - Provenance | Any public distribution | Full asset audit; no restricted "Veloren-only" assets; credits updated; GPL source availability confirmed; no upstream logo in active branding |
| G1 - Naming | Store pages, domains, merchandise, paid marketing | Recorded clearance search and owner decision on the public title |
| G2 - Build | Any release candidate | Clean builds on Windows, Linux, macOS; smoke test of title, menu, server join, crash dialog; CI green |
| G3 - Brand | Any public build | Development brand check passes; localized first-run disclosure accurate; screenshots use the new identity |
| G4 - Services | "Independent Amalgam" claim | Auth, server, support, website, and update feed are Amalgam-owned or an explicit time-boxed exception is documented |
| G5 - Experience | Open alpha | Closed alpha meets crash-free target, onboarding target, and "one ownable difference" target |
| G6 - Launch | Public launch | All prior gates signed off; press kit, privacy note, moderation plan, and rollback plan ready |

## 6. Risk register

| Risk | Impact | Probability | Mitigation |
|---|---|---|---|
| Name collision or trademark/store objection | High | High | Finish G1 before spending on name; keep the brand system able to swap the subtitle without redesigning the mark |
| Restricted music remains in a build | High | Medium | Hard release check and blocked release pipeline; replacement task is on the critical path |
| Noncommercial assets conflict with monetization | High | Medium | The 3 NC assets were replaced or removed (2026-12-30); decide the business model in Phase 0 ([MONETIZATION_PLAN.md](MONETIZATION_PLAN.md)) |
| Fork drifts from upstream fixes | Medium | High | Keep rebrand hunks small; merge upstream regularly; rerun brand/license checks after merges |
| Solo-bandwidth bottleneck | High | High | Finish the rebrand-only gates first; defer differentiation and account migration until alpha demand is shown |
| Auth migration locks players out | High | Medium | Defaults now point at Amalgam's own auth; test account creation, operator password reset, and server trust prompts before a public deployment; keep a rollback plan |
| "It's just Veloren with a new logo" | High | High | One focused vertical slice, new music, better onboarding, and visible art/UI changes before open alpha |
| Server abuse or moderation overload | Medium | Medium | Rules, roles, logging, backup/restore drills, and a written incident process before open alpha |
| Packaging complexity delays launch | Medium | Medium | Ship portable archives first on one primary OS, then add installers and launcher updates |
| Brand drift across languages | Medium | Medium | Glossary, translator brief, and i18n checks; avoid literal find-and-replace where names inflect |

## 7. Staffing and budget choices

Minimum viable team:

- **Owner/product:** gates, name decision, scope, partnerships, launch sign-off.
- **One engineer:** build proof, CI, packaging, auth/server deployment, launcher.
- **One artist/UI designer (part-time):** menu art, loading screens, HUD accent
  pass, store screenshots, launcher art.
- **Composer/sound designer (contract):** replacement soundtrack, or a shorter
  CC0/CC-BY placeholder set for alpha.
- **Translators/community (part-time):** locale sweep, Discord/Matrix
  moderation, support.

Budget lines to plan for: domain and email, game/server hosting, code-signing
certificates, macOS/Windows build access, a storefront fee if distributing
there, music/art commissions, and optionally a trademark search. Do not buy
merchandise or print the current subtitle before G1 closes.

## 8. Metrics for alpha

Track the smallest set that changes decisions:

- Crash-free sessions: target at least 98%.
- First objective completion: at least 70% of new players within 20 minutes.
- Session length and D1 return rate for alpha testers.
- Unprompted description of one Amalgam difference: at least 8 of 10 testers.
- Time to first multiplayer join and account success rate.
- Top support themes and release-blocker bug count.
- Release checker status: zero failures in `--release` mode.

No public telemetry should ship without a plain-language privacy note.

## 9. What I would cut or defer

- **Crate and binary mass-renaming.** High risk, near-zero player value.
- **Replacing every piece of Veloren art at once.** Replace what players see
  first: menus, loading, first region, screenshots, icons, music.
- **A bespoke auth rewrite before alpha proves demand.** Ship on an
  Amalgam-hosted, Veloren-compatible auth service and defer a ground-up
  identity system until scale, privacy, or product needs justify it.
- **Console certification, a paid mod marketplace, and esports ambitions.**
  Premature for a pre-alpha fork.
- **Unplanned new combat or economy systems before the first-hour gates pass.**
  The expanded plan upgrades combat feel, builds, Seamcraft, and the economy
  later; skip any new system that is not tied to a phased metric and owner.

## 10. Next 10 days

1. Run the client-window login and join test and a one-hour session from the
   portable build on a clean machine (the release build is done).
2. The GitHub repo, issue tracker, website hosting, and public support link are
   live (2026-12-30). Still open from this item: the domain, a private support
   email, and a community server.
3. Run and record the naming clearance search; decide whether the public title
   changes before any domain or store spend.
4. The 73 soundtrack files are credited, the title tune is a CC0 placeholder,
   and the 3 noncommercial models are replaced or removed (2026-12-30).
   Decide the business model in [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md).
5. Keep `check-amalgam-brand.py --release` passing (170 passed, 0 failed on
   2026-12-30; Rich Presence stays off until an Amalgam Discord app exists).
6. The website is live on Cloudflare. Deploy the Amalgam auth service and
   one staging game server on a real domain with TLS; test the full account and
   join flow.
7. Capture new screenshots and a 60-second gameplay clip using the rebranded
   build.
8. Recruit 20 closed-alpha testers and schedule the first playtest.

## 11. Inputs needed from the owner

These are decisions, not technical unknowns:

- Final public title after the naming search (keep, qualify, or replace).
- Owned domain for the account and game servers, private support email, and
  community platform (the GitHub repository, issue tracker, and website
  hosting are live).
- Business model: free/noncommercial, donations, cosmetics, or paid product
  (plan drafted in [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md); owner decision open).
- One vertical-slice premise and the first realm/faction name.
- Target alpha dates and the people/contractors assigned to each workstream.

The expanded product decisions (public name, business model, realm names,
platform priority, competitive appetite, and cut list) are listed in
[GAME_VISION.md](GAME_VISION.md) section 13.
