# Amalgam: The Shattered Realms - Game Vision and Expanded Phase Plan

**Status:** working master plan, version 1.0  
**Date:** 2026-12-29  
**Baseline:** Veloren 0.18.0 source snapshot, rebrand branch `amalgam-rebrand`  
**Companion documents:** [launch roadmap](ROADMAP.md), [brand guidelines](BRAND.md), [provenance register](PROVENANCE.md), [realm atlas](EXPANSION_ATLAS.md), [Crowns & Charters](KINGDOMS_AND_STRUCTURES.md), [technology roadmap](TECH_ROADMAP.md), [expansion library](EXPANSION_LIBRARY.md), [monetization plan](MONETIZATION_PLAN.md), [implementation plan](../superpowers/plans/2026-12-29-amalgam-rebrand.md)

---

## 0. How this plan relates to the rebrand roadmap

The existing [ROADMAP.md](ROADMAP.md) answers: **how do we make the rebrand legal, buildable, owned, and launchable?** This document answers the next question: **how do we make Amalgam a genuinely exceptional game?**

This plan expands the original six-phase sketch into **four acts, eleven phases numbered 0-10, and a Slice and Capacity Gate (4.5)**. The mapping is:

| Original roadmap | Expanded plan |
|---|---|
| Phase 0 - Decisions and release gates | Phase 0 - Foundation and Trust |
| Phase 1 - Identity foundation | Phase 1 - Identity and First Contact |
| Phase 2 - Build, package, release engineering | Phase 2 - Build, Package, and Own the Front Door |
| Phase 3 - Own the player relationship | Phase 2 - Build, Package, and Own the Front Door |
| Phase 4 - Make it a different game | Phases 3-8 - Win the first hour, earn the next hundred hours, and create a real identity |
| Phase 5 - Alpha, launch, stewardship | Phases 9-10 - Reach, creators, alpha, launch, and living game |

`ROADMAP.md` remains the gate and release-task register. This document is the product and game-improvement master plan. The task-by-task package still lives in the [implementation plan](../superpowers/plans/2026-12-29-amalgam-rebrand.md); new features should get their own implementation plans after the relevant phase design is approved.

**Where the "a lot more" lives:** the [Expansion Atlas](EXPANSION_ATLAS.md) details nine realms in four waves; [Crowns & Charters](KINGDOMS_AND_STRUCTURES.md) adds NPC kingdoms, player-founded kingdoms, physical structures, and the kingdom simulation; the [Technology Roadmap](TECH_ROADMAP.md) covers sixteen tech tracks; and the [Expansion Library](EXPANSION_LIBRARY.md) holds prioritized extra modes, weapons, systems, accessibility, creator tools, and dream ideas. This document remains the single source of truth for the 1.0 core plan and phase gates.

**Planning assumption:** the public name gate is still open. The plan uses "Amalgam: The Shattered Realms" as the working brand, and Phase 0 decides whether that title survives clearance.

---

## 1. The honest premise

You asked for the best game ever. Nobody can promise that from a roadmap. What we can do is stack the odds: make the first minute feel superb, make the first hour impossible to put down, make the twentieth hour about mastery, and make the hundredth hour about people and stories. "Best game ever" is not a feature count. It is the density of moments a player wants to tell someone else about.

**One-line thesis:**

> Amalgam is a living voxel world where every shattered realm is a place to explore, a build to master, and a story to tell - alone, with friends, or with a hundred strangers.

**What makes it win:**

1. **Feel first.** Movement, camera, combat, hit feedback, and sound must be excellent before we add a hundred systems on top.
2. **A world that remembers.** Veloren already has `rtsim`, factions, quests, economy, and reports. Amalgam should make that simulation visible to players: towns change, storms reshape regions, deeds become sagas, communities push the world in a direction.
3. **One signature loop, finished.** Seamcraft turns loot, crafting, bosses, and realm events into one loop that is unmistakably Amalgam. Realm Storms and Seam Alliances make the world feel alive. Sagas make players feel remembered.
4. **Open to everyone.** Solo is complete. Accessibility, controller support, low-end performance, and localization are baseline requirements, not launch polish.
5. **Built to be continued.** The game must be cheap enough to keep updating: data-driven events, reusable systems, clear content pipelines, and a creator ecosystem.

**What "best in class" means for Amalgam:** the most alive-feeling co-op voxel RPG, with the best first hour and the strongest sense that the world notices what you did. Every phase below is measured against that bar, not against "more features than Veloren."

---

## 2. The 10/10 bar

Every phase serves at least one of these time horizons. A feature that does not improve one of them is not a priority.

| Time horizon | Promise to the player | How we know it is working | Primary phases |
|---|---|---|---|
| **60 seconds** | "Moving, aiming, and swinging feel good. I want to do that again." | 9 of 10 first-time players move, aim, evade, and land an attack without help; 80% rate feel 4/5 or better | 3 |
| **15 minutes** | "I know what to do next, and I want to do it." | 80% complete the first objective chain; 70% choose a second goal without being prompted | 4 |
| **2 hours** | "I have an idea for a build, and there is a place I want to see." | First build choice made, first dungeon cleared, a named landmark remembered; D1 return target on alpha cohort | 4-6 |
| **20 hours** | "I am chasing a build, a boss, a place, or a group." | Two or more builds tried, Seamcraft used, a boss cleared, group content seen, Seam Alliances entered | 5-7 |
| **100 hours** | "I belong here." | Guild or regular group, seasonal arc completed, positive community sentiment, at least two content updates consumed | 7-8, 10 |
| **1,000 hours** | "This is my world." | Lasting social bonds, creator content adopted, player-run events and stories, stable live cadence | 9-10 and beyond |

**Rule:** a phase exit gate is a testable threshold, not a vibe. Targets in this document are alpha/beta targets to validate; they are not marketing promises. If a phase misses its gate, fix or cut before moving on.

**Gate vs. stretch:** the phase gates are the minimum bar for progress. If we want to be best-in-class, the stretch band is:

- **60 seconds:** 90% rate movement, aiming, and hitting 4/5 or better (gate: 80%).
- **15 minutes:** 90% complete the first objective chain and 80% choose a second goal unprompted (gate: 80% / 70%).
- **2 hours:** D1 return of 45% or better in the alpha cohort (gate: 35%).
- **20 hours:** D7 return of 25% or better in beta and three or more builds tried by hour 15 (gate: 15% and two builds by hour 10).
- **100 hours:** 92% positive sentiment at 100+ reviews and D30 return of 12% or better (gate: 85% positive sentiment, with D30 tracked but not gated at 1.0).

Stretch numbers are ambitions to validate, not commitments. They exist so we do not mistake "acceptable" for "unforgettable."

---

## 3. The six pillars

| Pillar | What great looks like | What we test |
|---|---|---|
| **Feel** | Responsive controls, readable enemies, weighty hits, clean camera, stable frame time | Input-to-response experiments, combat survey, frame-time benchmarks |
| **Wonder** | A world with silhouettes you want to walk toward, secrets that reward curiosity, and systems that surprise you | Landmark recall, favorite-place survey, exploration time share, "wow" journal |
| **Mastery** | Legible builds, meaningful loot, crafting that matters, hard content that feels fair | Build diversity, boss clear rates, Seamcraft usage, "meaningful reward" survey |
| **Belonging** | Easy grouping, shared goals, persistent companies, opt-in competitive play, real moderation | Group join rate, guild participation, report resolution, repeat co-op sessions |
| **Living World** | Towns, factions, weather, resources, and events visibly respond to players and simulation | Event participation, rtsim state changes visible in UI, return visits to changed places |
| **Openness** | Mods, servers, docs, credits, source, localization, and accessibility invite more people in | Working mods, creator contributions, accessibility audit, locale coverage |

**Pillar balance:** when two features compete for the same sprint, choose the one that strengthens the weaker pillar for the next time horizon. A beautiful new biome does not fix a first minute that feels bad.

---

## 4. Design laws

1. **Earn the first minute before designing the hundredth hour.** Combat feel, camera, input, and performance come before breadth.
2. **Upgrade the system you already have.** Veloren already has quests, factions, crafting, rtsim, skills, groups, and plugins. Deepen those before adding a parallel system.
3. **One signature idea per phase, fully finished.** A half-built Seamcraft system is worse than no Seamcraft system.
4. **Every reward answers "what does this let me do?"** Cosmetics answer "who do I want to be?" Both are valid; neither should be a stat treadmill.
5. **No FOMO, no daily chores, no pay-to-win.** If a system needs anxiety or money to be fun, redesign it.
6. **The world must show its memory.** Simulation state that never reaches the player is not content. Surface it in towns, maps, dialogue, events, and Sagas.
7. **Solo is a complete game; multiplayer is a force multiplier.** Never gate the critical path behind a group. Group play gets exclusive moments, not exclusive basic dignity.
8. **Fair deaths only.** Every defeat should be explainable in one sentence: what hit me, why, and what to do differently.
9. **Accessible by default, scalable to low-end machines.** Controller, remapping, captions, colorblind palettes, motion reduction, and low-end presets are part of the feature, not a later patch.
10. **No feature without an owner, a metric, and a kill criterion.** Ambition needs a budget and a deadline.
11. **Cut ruthlessly, polish relentlessly.** The cut feature list is a strategy document.
12. **Open source, open credits, open modding.** The community should be able to inspect, extend, and host the world with us.

---

## 5. Signature systems: what makes Amalgam *Amalgam*

These are the systems that should make a player say "this is not just reskinned Veloren." They are deliberately few, tied to the shard-and-seam identity, and layered into the phases rather than launched as one impossible mega-feature.

### 5.1 Seamcraft - the build laboratory

**Phase 5. Teal and amber halves bind at a seam. So do items.**

At a Seamforge, a player combines two items (or an item and a realm shard) and chooses one inherited trait from each. The result keeps both traits, gains a visible seam, and carries a tradeoff. A later "tempering" step can stabilize the seam or push it into a build-defining overcharge. V1 can be implemented as data-driven modifier/trait fusion plus a visible seam VFX and item trim; bespoke hybrid 3D meshes are a later art upgrade.

- **Why it fits:** loot, crafting, bosses, exploration, and identity become one loop. Realm shards from bosses and storms are always valuable.
- **Guardrails:** preview possible outcomes before committing; no paid re-rolls; salvaging returns most rare materials; a bad craft teaches, it does not bankrupt. Dominant combos are tuned, not sold.
- **Success test:** 60% of alpha players use Seamcraft by hour 10; at least three distinct Seamcraft builds appear across playtesters; players can explain a favorite seam.

### 5.2 Realm Storms - the world changes while you are in it

**Phase 6. The shattered realms do not sit still.**

A Realm Storm is a server-wide, time-boxed state (first target: 48-72 hours, weekends and special windows) driven by rtsim and the weather/time systems. A region gets altered skies and ambience, new enemy waves, rare resources, shifted trade demand, and a shared progress track. Players contribute through combat, exploration, crafting, and delivery. The aftermath persists: a scar, a new resource, a cosmetic title, a changed route, or a calmer region.

- **Why it fits:** it turns the existing simulation into a shared appointment players can choose to join - without punishing people who miss it.
- **Guardrails:** clearly signposted in the hub, map, and launcher; solo contributions scale; no unique story-critical rewards; catch-up windows and "echo storms" for latecomers; disabled on servers that want a calm sandbox.
- **Success test:** at least 30% of active players join a storm window in alpha; storm weekends raise returning-player rate without lowering next-week retention for people who missed it.

### 5.3 Seam Alliances - server-wide campaigns

**Phase 7. Groups compete and cooperate to shape the world.**

Server-wide alliances or factions campaign through rtsim-backed goals: clear a region, protect a trade route, hold an arena, restore a settlement. Progress is visible in the world and a campaign UI. Outcomes alter control, events, and cosmetic rewards, not basic access. PvP is always opt-in; PvE contributions count.

- **Why it fits:** gives guilds and solo players a shared reason to care about the simulation, and makes server identity matter.
- **Guardrails:** no permanent loss of story content; no forced PvP; campaign seasons reset cleanly; smaller servers get scaling; outcomes are legible and reversible.
- **Success test:** at least 40% of weekly active alpha players contribute to one campaign; players can name the current campaign goal without opening a wiki.

### 5.4 Sagas - the world remembers you

**Phase 8. Every character has a story worth telling.**

Sagas are a generated chronicle of real, verified deeds: first boss, hardest solo clear, Seamcraft discovery, alliance contribution, storm defense, rare exploration finds, and community milestones. They appear as a stylized character page with optional share cards. Key NPCs, bards, and town notices can reference a player's most notable deeds. The system builds on the existing diary/quest and rtsim report foundations, with no fake achievements.

- **Why it fits:** turns progression into identity and gives players stories to share outside the game.
- **Guardrails:** only real events; privacy toggle and per-entry visibility; local/offline characters get local sagas; no always-on recording; no dark-pattern streak mechanics.
- **Success test:** 20% of alpha testers generate at least one share card in their first week; 8 of 10 testers can name a deed from memory.

### 5.5 Realmwrights - the creator engine

**Phase 9. The community keeps the world alive.**

A creator program and toolchain for mods, events, cosmetic packs, and server experiences: plugin API v1, a mod CLI, a curated catalogue, server mod manifests, templates, and seasonal showcases. Moderation and compatibility are first-class so creators can build without breaking players.

- **Why it fits:** the fastest path to "best game ever" is letting thousands of creators build things the core team never could.
- **Guardrails:** capability-based WASM permissions, clear API versioning, no silent auto-download, no malware-friendly arbitrary file/network access, a review and takedown process.
- **Success test:** at least three non-trivial community mods work across a server join by the end of the phase; docs and templates are rated 4/5 or better.

### 5.6 Crowns & Charters - kingdoms that actually rule

**Phase 6 for NPC Kingdoms v1; Waves 1-3 for player kingdoms and full diplomacy.**

NPC crowns have rulers, courts, laws, treasuries, priorities, public works, standing, envoys, and memories. Players serve them, trade with them, petition them, and watch their projects change the world physically. In Wave 1, players can earn a charter and found their own kingdom: surveyed plots, blueprint structures, capped taxes, a transparent treasury, officers, edicts, succession, and diplomacy. Wave 2 adds full diplomacy and opt-in kingdom defense campaigns; no surprise PvP, no offline raiding, no permadeath for a kingdom.

- **Why it fits:** it turns the living-world simulation into the largest thing a player can help build, and gives guilds, crafters, explorers, and leaders a shared long-term story.
- **Guardrails:** surveyed plots and blueprints instead of unrestricted block claims; no forced citizenship or guest taxes; income/tax caps, double-approval for large spending, admin freeze/audit; no daily chores; wars only on opt-in rulesets with scheduled windows and protected core structures.
- **Success test:** 8 of 10 testers can name their capital crown's ruler and current priority; 60% complete a crown service action in the first session; 70% notice a completed public work changed the hub. Charter metrics begin in Wave 1.
- **Full design:** [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md).

---

## 6. Phase map at a glance

| Act | Phase | Window | Headline outcome | Primary exit gate | Core estimate |
|---|---|---|---:|---:|---:|
| I - Earn the Right | 0. Foundation and Trust | Weeks 0-2 | Legal, buildable, owned, measurable | G0-G2 evidence recorded | 10-16 pd |
| I - Earn the Right | 1. Identity and First Contact | Weeks 1-3 | Every first touch feels finished | 9/10 strangers say "polished"; brand check green | 8-12 pd |
| I - Earn the Right | 2. Build, Package, and Own the Front Door | Weeks 1-4 | Install, update, account, support all Amalgam | G4 services green; 5-minute install | 24-36 pd |
| II - Win the First Hour | 3. The 60-Second Hook | Weeks 3-7 | Combat, movement, camera, performance feel excellent | 16/20 win first fight unassisted; responsiveness 4/5 | 20-30 pd |
| II - Win the First Hour | 4. The First 30 Minutes | Weeks 6-9 | New players understand, care, and return | 80% tutorial completion; 70% choose a second goal | 18-26 pd |
| II -> III | Gate 4.5 - Slice and Capacity | Week 9-10 | One small vertical slice proves the loop and prices the full 1.0 floor | 10 external testers; 80% tutorial completion; discipline budgets signed | 8-12 pd |
| III - Earn the Next Hundred Hours | 5. The 20-Hour Obsession | Weeks 8-13 | Builds, loot, crafting, and Seamcraft have depth | 3 viable builds per archetype; 2+ builds tried by hour 10 | 28-40 pd |
| III - Earn the Next Hundred Hours | 6. The World Worth Loving | Weeks 10-16 | Exploration, dungeons, storms, NPC crowns, and living towns delight | 8/10 name a favorite place; 30% join a storm; crown/ruler recall passes | 38-56 pd |
| III - Earn the Next Hundred Hours | 7. Better Together | Weeks 12-18 | Grouping, guilds, campaigns, market, safety work | 50% group by day 7; 3-minute grouping; low incidents | 26-40 pd |
| IV - Become Unforgettable | 8. The Shattered Realms | Weeks 14-21 | Narrative, art, music, and Sagas make it iconic | 70% finish Act I; 8/10 name a realm or character | 34-52 pd |
| IV - Become Unforgettable | 9. Reach, Polish, and Creators | Weeks 16-23 | UX, accessibility, platforms, mods, and low-end reach | Controller-only full flow; 3 real mods | 24-36 pd |
| IV - Become Unforgettable | 10. Alpha, Beta, 1.0, and Living Game | Weeks 23-36+ | Launch, learn, and keep the world alive | All gates; launch metrics and stable live cadence | 30-50 pd + ongoing |

**Total core effort:** 268-406 person-days (about 270-410) for core design, engineering, content, QA, and live-readiness work, including Gate 4.5 and bounded NPC Kingdoms v1. It excludes commissioned art/audio hours, localization vendor hours, legal fees, and ongoing community operations; Gate 4.5 prices those explicitly. Expansion realms, player kingdoms, new weapon families, and the extra modes in the Expansion Library are post-launch waves with their own business cases and are not included in this 1.0 total. The windows assume a 4-5 person team running parallel tracks. A solo owner executes sequentially, treats person-days as the primary estimate, and should expect to cut scope.

---

## 7. Detailed phase plan

### Phase 0 - Foundation and Trust

**Window:** Weeks 0-2. **Question:** *Can we build, ship, and stand behind this legally and technically?*  
**Promise:** nothing flashy yet - just the right to exist without landmines.

**Why it matters:** name risk, restricted assets, and an unproven build will invalidate every later phase. Trust is also a feature: open credits and honest disclosures become part of the Amalgam brand.

**Player-facing and community upgrades**

1. **Open Ledger (publish-ready).** Maintain the asset audit and credit page source from `docs/amalgam/ASSET_AUDIT.csv` and `assets/credits.ron`; every soundtrack, model, font, and logo has a visible source and license. Publish it with the website in Phase 2.
2. **Clear name decision.** Record storefront, trademark, domain, and handle checks in `NAME_CLEARANCE.md`; choose keep, qualify, or replace before any final-brand domain, handle, store page, or merchandise spend.
3. **Internal nightly.** Publish an Amalgam-owned nightly channel to the core team once CI is green; invite external testers only after G0 asset clearance and a G1 work-use decision.
4. **Privacy-first feedback spec.** Define opt-in telemetry and crash reporting with a plain-language privacy page and local preview of what would be sent.
5. **Alpha panel (provisional).** Recruit 20-50 testers across Windows/Linux/macOS, solo and group players, low-end hardware, and controller users; send builds only after G0 and the G1 work-use decision.
6. **Music unblock.** Replace the seven restricted tracks with clearly licensed placeholders or finished replacements before any build leaves the team; record rights in `assets/credits.ron` so the release check has no restricted music.

**Under the hood**

- Install pinned `nightly-2026-06-13` or deliberately update the workspace toolchain; run `cargo fmt`, `cargo check`, tests, and a clean client/server launch.
- Finish the full asset audit and `ASSET_AUDIT.csv`. Replace the seven restricted tracks now with clearly licensed placeholders or finished tracks and update `assets/credits.ron`; do not wait for Phase 8. Internal-only local verification may keep upstream files temporarily, but nothing leaves the team until G0 is clean.
- Record owned repo, support inbox, staging hosts, and community server in `OPERATIONS.md`; use neutral working names until G1 closes, so no final-brand domain or handle purchase is tied to an un-cleared title.
- Decide monetization (plan in [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md)): noncommercial community project vs supporter cosmetics or paid product. The 3 noncommercial assets are already replaced or removed (2026-12-30).
- Define upstream sync cadence and merge owner; keep rebrand changes in small named hunks.
- Specify telemetry events and retention limits; default to off for gameplay data collection.

**Exit gate**

- G0 provenance evidence recorded, including no restricted "Veloren-only" soundtrack entries in the active build and updated credits; G1 naming decision recorded; G2 clean build evidence on the reference machine.
- `python scripts/check-amalgam-brand.py --release` passes all checks (2026-12-30: 170 passed, 0 failed), including owned auth, owned URLs, support copy, and no upstream Discord app ID.
- 20+ provisional alpha testers are confirmed and a private feedback channel exists; external invites wait for G0 plus the G1 work-use decision.

**Estimate:** 10-16 person-days. **Kill line:** if the full asset audit finds broad unclear licensing, narrow the launch asset set immediately rather than auditing forever.

---

### Phase 1 - Identity and First Contact

**Window:** Weeks 1-3. **Question:** *Does the first screen, first error, and first launch feel like a real game?*  
**Promise:** every encounter with Amalgam before gameplay feels intentional.

**Why it matters:** the identity pass built the logo and title, but trust is lost at the first stale error, clipped translation, or unexplained account notice. This phase finishes the brand layer and makes the front door human.

**Player-facing upgrades**

1. **Finished in-game brand surfaces.** Full locale sweep, Discord application and Rich Presence art, new loading-screen art set, version stage tuning, menu QA at 1280x720, 1920x1080, and 2560x1440.
2. **Human error language.** Rewrite the top 50 player-facing error, login, server-list, and crash messages so each says what happened and what to do next, with a working help link.
3. **First-run clarity.** A one-screen "Welcome to Amalgam" notice explains lineage, account service, controls, and how to get help, without a wall of legal text.
4. **Good default settings.** Captions on, screen shake modest, sensible FOV and camera defaults, controller glyphs detected automatically, accessible menu defaults on first install.
5. **A landing page worth visiting.** Owned landing page with what Amalgam is, alpha status, changelog, credits, privacy note, support link, and brand assets; publish in Phase 2 under a neutral working name until G1 closes.
6. **Alpha identity kit.** New screenshots, a 60-second teaser, and a short press fact sheet that do not reuse upstream Veloren art.

**Under the hood**

- Complete `i18n` sweep and run the i18n checker; add a script that flags stale English brand strings in UI source.
- Centralize website/account/docs/issues/support URLs in `common::brand`; replace hardcoded URLs in crash handler, `/wiki`, i18n, and metadata.
- Set up the Discord application and upload asset keys used by Rich Presence.
- Audit first-run path with five fresh-profile captures on three resolutions.

**Exit gate**

- Development brand check passes; identity/copy items in the release check are green once G0 asset clearance is complete; local links resolve.
- 9 of 10 outside testers (invited only after G0 asset clearance) describe the game correctly after 30 seconds on the main menu; 8 of 10 know what to click next.
- No stale Veloren logo, banner, screenshot, or product name outside deliberate attribution.

**Estimate:** 8-12 person-days. **Kill line:** if first-contact comprehension is below 7/10, cut decorative copy and add functional signposting until it is clear.

---

### Phase 2 - Build, Package, and Own the Front Door

**Window:** Weeks 1-4. **Question:** *Can a stranger install Amalgam, get an account, and get help without touching Veloren?*  
**Promise:** five minutes from download to character creation, on every supported platform.

**Why it matters:** an independent game needs an independent front door. This phase completes the move from "Veloren-compatible alpha" to Amalgam-owned distribution and support, while keeping compatibility under the hood.

**Player-facing upgrades**

1. **One-click installers.** Windows installer/portable build, Linux packages (Flatpak/AppImage or distro package), macOS app bundle; platform metadata, icons, and uninstall entries all carry Amalgam.
2. **Amalgam launcher v1.** One window for Play, update channel, patch notes, server status, account link, and "report a problem"; no upstream launcher required. Server browser stays in-game until Phase 7.
3. **Five-minute onboarding path.** Download -> install -> create account -> create character in under five minutes on broadband, with resumable downloads and clear error recovery.
4. **In-game problem reporter.** A "Report a problem" button that collects a previewable log bundle, takes an optional description, and works without an account where practical.
5. **Owned account and server.** Amalgam-hosted, Veloren-compatible auth with TLS, account creation, recovery, rate limits, database backups, and a tested path to switch the default. Account service disclosure stays visible until the default changes.
6. **One-command server kit.** Docker/compose or native scripts to start an Amalgam server, configure name/MOTD/auth, schedule backups, and restore from snapshot; a simple admin dashboard for status and player counts.
7. **Release channels.** Nightly, beta, and stable builds with signed checksums, rollback instructions, and an update manifest; external channels open only after G0 asset clearance, and stable never receives an unverified nightly.

**Under the hood**

- Add Amalgam wrappers (`amalgam`, `amalgam-server`), Windows version resources, macOS `Info.plist`/`icns`, and Linux desktop/AppStream validation.
- Build CI and release pipelines; package with `scripts/package-amalgam.py`; sign artifacts and sign update manifests.
- Deploy auth, official server, website, support inbox, issue tracker, and community server on owned infrastructure using neutral working names until G1 closes; write runbooks for outage, restore, rollback, and account issues.
- Add crash/feedback ingestion with retention rules, deletion path, and a public privacy note.
- Harden server admin: roles, whitelist/banlist, logs, automod, and metrics export.
- Treat the launcher and updater as new code. The upstream project ships no in-game updater; update logic currently lives in the external Airshipper launcher. Budget the updater, manifest, signature verification, and rollback as greenfield work in this phase.

**Exit gate**

- G2 and G4 green: clean install, update, rollback, account creation, login, and join work on Windows/Linux/macOS from a fresh VM.
- A non-technical tester reaches character creation within five minutes without opening a terminal or reading a wiki.
- `check-amalgam-brand.py --release` passes for auth, Discord, support, AppStream URLs, and ownership gates.

**Estimate:** 24-36 person-days. **Kill line:** if the launcher, updater, or auth service slips, ship portable builds with signed launcher/manual update downloads and a clearly disclosed auth arrangement first; do not block gameplay improvements on polish infrastructure.

---

### Phase 3 - The 60-Second Hook: Combat, Movement, and Feel

**Window:** Weeks 3-7. **Question:** *Why does pressing a button feel good right now?*  
**Promise:** your first swing feels so good you swing again before the quest tells you to.

**Why it matters:** this is the highest-leverage phase for "best game ever." Players forgive missing content; they do not forgive mushy controls, unreadable hits, or stutter. Veloren already has deep combat components (`common/src/combat.rs`, `common/src/comp/ability.rs`, `common/src/comp/melee.rs`, `common/src/comp/character_state.rs`, `common/src/comp/phys.rs`, `common/systems/src/phys/`, `voxygen/src/hud/`). This phase is about feel, clarity, and fairness, not adding a new combat engine.

**Player-facing upgrades**

1. **Input responsiveness pass.** Add input buffering for attacks, dodge, jump, and ability swaps; consistent cancel windows; reduced input latency; controller deadzone, sensitivity, and aim-assist curves; optional soft target lock; verify hold-vs-toggle behavior everywhere.
2. **Weighty, readable hits.** Configurable hit-stop, directional hit sparks, camera kick with intensity slider, layered impact SFX, weapon trails, enemy hit flash, and clear poise/stagger feedback. Every weapon family gets a distinctive hit rhythm and silhouette.
3. **Fair enemies.** Every attack has a readable wind-up, a clear area-of-effect marker, and a consistent dodge/parry window. Enemy archetypes gain roles: grunt, skirmisher, brute, artillery, controller, elite. Bosses get two or three legible mechanics, not damage sponges.
4. **A fair-death rule.** Death and near-death feedback explains what happened: attack name, source direction, and one suggested counter. Players can turn on a combat log for learning.
5. **Movement that invites mastery.** Coyote time, small-ledge auto-vault, smoother stairs, consistent air control, roll/jump feel, improved glider launch/landing, mount summon convenience, boat handling, swimming readability, and at least two optional movement challenges per starting realm.
6. **Encounter direction in the open world.** Packs include roles, patrols, ambush opportunities, and retreat behavior; empty spaces become breathing room instead of accidental emptiness. Add three early mini-bosses that teach mechanics.
7. **PvE/PvP separation.** Separate tuning values for arena/PvP so PvE balance changes do not break duels and vice versa.
8. **Performance is a feature.** Hit frame-time targets on reference hardware: 1080p60 at Medium on a GTX 1060/RX 580-class GPU; 720p40 on a Steam Deck-class device with a low preset; main menu on SSD under 15 seconds, playable under 35 seconds. Reduce shader compilation hitches and measure 1% low FPS, not averages.
9. **Sound and VFX identity.** Adopt the seam motif in hit effects and ability sounds: gold-white on impact, teal light on arcane effects, ember orange on fire; respect particle and screen-shake settings; verify effects do not obscure enemy telegraphs.
10. **Controller and keyboard parity.** Every combat and movement action is reachable, remappable, and legible with the active device. On-screen glyphs switch automatically.

**Under the hood**

- Profile and tune the combat update loop, animation transitions, and network interpolation; add regression tests for damage, cooldowns, energy, poise, and status effects.
- Build a telemetry-lite combat session summary for opt-in testers: deaths by enemy/attack, time-to-kill by archetype, input latency estimate.
- Add a reference-hardware benchmark scene and capture frame-time data in nightly builds.
- Keep combat data-driven where possible: weapons, abilities, enemy stats, and telegraph timings in assets rather than scattered constants.
- Code anchors: `common/src/combat.rs`, `common/src/comp/ability.rs`, `common/src/comp/character_state.rs`, `common/src/comp/melee.rs`, `common/src/comp/phys.rs`, `common/systems/src/phys/`, `common/src/comp/stats.rs`, `common/src/comp/buff.rs`, `voxygen/src/hud/`, `voxygen/src/settings/`.

**Exit gate**

- 20 first-time playtesters: at least 16 (80%) complete the first fight without help; at least 18 (90%) land their first attack within 60 seconds of gaining control; at least 80% rate responsiveness and hit feedback 4/5 or higher.
- At least 80% of deaths in the test encounter are attributed correctly by the player ("I got hit by the wind-up slam because I rolled too early").
- Performance targets met on the reference desktop and handheld-class device; no unresolved critical combat bug.
- Median first-session length for new testers is at least 25 minutes; 80% say "I would play again."

**Estimate:** 20-30 person-days. **Kill line:** if responsiveness or fair-death comprehension misses target, freeze new enemies and content and spend one more two-week polish loop on feel.

---

### Phase 4 - The First 30 Minutes: Onboarding and the Player Journey

**Window:** Weeks 6-9. **Question:** *Do players understand the game, care about the next step, and want to come back tomorrow?*  
**Promise:** you never ask "what am I supposed to do?" and you always have a reason to see what is over the next ridge.

**Why it matters:** the first half hour decides whether the other hundred hours exist. Veloren has tutorials, quests, character creation, and a rich world, but a new player meets a lot of systems at once. This phase turns that into a deliberate journey.

**Player-facing upgrades**

1. **The First Seam (playable cold open).** A skippable, two-to-three-minute playable prologue with a preset hero: move, fight a scripted weak enemy, witness a realm-tear, and choose your character. It puts the premise in the player's hands before any menu explains it. Built from existing mechanics and assets, with one staged vista.
2. **Character creation with presets and meaning.** Three or four archetype presets ("Vanguard", "Seamcaller", "Wildbow", "Wayfinder") with clear playstyle tags, plus advanced body/height/face customization. No hidden bad choices; stats and starting gear are visible and previewed.
3. **The Road to the First Seam.** A guided first-hour quest chain that teaches by doing: movement, first fight, gather, craft, first dungeon, glide or sail, and join a group if desired. Each step unlocks a tool, place, or ability rather than a pop-up wall. Active quests stay capped at three.
4. **A starter hub with people.** A named settlement with a mentor (the first Seamwright), a vendor, crafting station, mission board, glider/boat access, and three or four named NPCs with small arcs. The hub visibly changes as the player completes early quests.
5. **A scheduled "wow" reveal.** When the player first leaves the hub, stage a vista: a colossal shattered bridge across regions, a storm-lit sky, and the music lifting. It must be visible from the actual playable path and never block control.
6. **Next-step clarity.** The quest tracker, map, and post-quest summary always answer: what happened, what changed, and what to do next. Optional goals are clearly optional. No dead-end dialogue screens.
7. **New-player safety.** Safe starter zone on official servers, opt-in PvP, anti-softlock unstuck button, item recovery grace, clear death explanation, and a "what did I miss?" recap after a break.
8. **Tutorials that respect you.** Contextual prompts, controller glyphs, replayable tutorials, skippable cutscenes, and settings suggestions when the first performance drop or keybind problem appears.
9. **First social bridge.** After the first hour, the game offers one low-pressure social option: join a mentor-partner group, match with another new player, or see the server's upcoming storm/event board. No forced partying.

**Under the hood**

- Build onboarding as data-driven quests and triggers using existing `rtsim/src/data/quest.rs`, `voxygen/src/hud/tutorial.rs`, `voxygen/src/hud/quest.rs`, and localization files; instrument a consent-based funnel (start, prologue complete, first kill, first craft, first dungeon, hub complete, hour-one).
- Add a clean-playtest preset and "start in new-player state" dev command so every build can be tested from scratch.
- Add a reset-tutorial option and robust trigger recovery if a quest step is skipped.
- Coordinate character presets with starter equipment and first-hour balance, not just labels.
- Code anchors: `voxygen/src/menu/char_selection/`, `voxygen/src/hud/tutorial.rs`, `voxygen/src/hud/quest.rs`, `voxygen/src/hud/diary.rs`, `rtsim/src/data/quest.rs`, `assets/voxygen/i18n/en/quest/`, `assets/voxygen/i18n/en/main.ftl` and locale copies.

**Exit gate**

- 80% of new testers complete the first objective chain without external help; tutorial skips tracked separately and do not count as completion.
- Median time from first control to the staged "wow" vista is under 10 minutes; 70% choose a second goal within 20 minutes of completing the chain.
- 90% can name the hub mentor and the next main goal when asked after 20 minutes.
- First-session exit survey: 4/5 or higher for "I knew what to do next" and "I want to play more."

**Estimate:** 18-26 person-days. **Kill line:** if tutorial completion is under 60%, remove steps before adding any; the shortest path to fun wins.

---

### Gate 4.5 - Slice and Capacity Gate

**Window:** Week 9-10. **Question:** *Does a small vertical slice prove the loop, and can we afford the full 1.0 floor?*  
**Promise:** no phase scales into full production on hope. The slice is the bridge between "the first hour works" and "the hundred-hour game is worth funding."

**What to build in two timeboxed weeks**

- One realm slice built from existing assets where possible: the new-player flow through first fight and first objective, one dungeon with one boss, Seamcraft v0 trait-fusion preview, one Realm Storm stub, and one Saga share card.
- Run 10 external first-time testers through the slice, plus 10 more from the Phase 3 combat cohort for comparison. Record time-to-task, deaths, survey scores, and any moment a tester describes as "I want to see what happens next."
- Run a 1-2 day feasibility spike inside the gate for the bounded Crown Ledger and one authored structure stage swap: prove that a crown progress state, a public-works stage, and a visible hub change can be saved, reloaded, and rendered inside the server and frame budgets.

**Capacity pricing**

- Publish `docs/amalgam/CAPACITY_PLAN.md`: the costed 1.0 content floor from Phase 10 broken down by discipline - gameplay engineering, backend/services, world/content, narrative, UI/UX and accessibility, art, audio, QA/community, localization, and live operations - with named owners or contractors and calendar estimates.
- Compare that floor honestly with real capacity. If the full floor does not fit, cut in this order: moonshot systems, number of headline realms/dungeons, optional social features, secondary launch languages. Protect the 60-second feel, the first 30 minutes, build/loot/craft depth, and fair multiplayer.
- The Gate 4.5 total in this plan (8-12 person-days) covers building the slice and writing the capacity plan; commissioned art/audio and vendor localization are priced separately here and added to the budget.

**Exit gate**

- At least 8 of 10 slice testers complete the flow without help; at least 80% rate feel 4/5 or higher; at least 7 of 10 can explain Seamcraft and the Realm Storm concept in their own words.
- `CAPACITY_PLAN.md` has per-discipline person-days, named owners, and a funded cut list. No discipline is left as "we will figure it out later."
- Decision recorded: go, rescope, or return to Phases 3-4. Full production for Phases 5-9 starts only after a go.

**Estimate:** 8-12 person-days. **Kill line:** if the slice does not beat the current baseline on feel or comprehension, do not fund Phase 5-9 production; return to the failed phase.

---

### Phase 5 - The 20-Hour Obsession: Builds, Loot, Crafting, and Seamcraft

**Window:** Weeks 8-13. **Question:** *Why do I want to try one more build, one more boss, one more idea?*  
**Promise:** every hour gives you a new idea to test, not just a bigger number.

**Why it matters:** long-term retention comes from mastery and self-expression. Veloren already has skills, modular items, recipes, crafting, loot, and rtsim quest rewards; this phase makes the choices legible, the rewards meaningful, and the combination space genuinely Amalgam.

**Player-facing upgrades**

1. **Four archetypes, flexible builds.** Vanguard, Seamcaller, Wildbow, and Wayfinder, each with two to three sub-builds. Every node explains its verb and synergy; hidden mechanics get surfaced. Free respec at the hub, loadouts with quick-swap, and shared gear sets make experimentation affordable.
2. **Weapon families with identity.** Each of the six live weapon families gets one unique mechanic and a mastery moment: parry/riposte timing for swords, commitment and bleed pressure for axes, poise breaks for hammers, positioning and ammo economy for bows, delayed area denial for staves, and channel risk/reward for sceptres. Modular weapon parts show their contribution clearly. Dagger, shield, spear, and blowgun exist in `ToolKind` (`common/src/comp/inventory/item/tool.rs`) as future/unfinished families; promoting one to a launch weapon is a separately budgeted move-set, animation, VFX, and balance project, not a tuning task.
3. **Loot 2.0.** Fewer, better drops with behavior-changing properties rather than flat stat inflation. Clear rarity tiers, smart-but-not-rigid loot bias, build-defining uniques with visible sources, item comparison with stat deltas, wishlist/collection marks, auto-salvage rules, and inventory search/filter/sort.
4. **Crafting 2.0.** Every material has a job; recipes show where to find ingredients and what stats change. Craft from stash; upgrade, salvage, and reforge with transparent costs; quality tiers show odds and guarantees. Consumables (food, potions, oils, ammunition) are useful in combat and worth making.
5. **Seamcraft v1 (signature).** Fuse two items or an item and a realm shard at a Seamforge; choose one trait from each; preview outcomes; accept a visible seam and tradeoff. "Tempering" stabilizes a seam or overcharges it for a build-defining effect. Rare realm shards come from bosses, storms, and exploration, creating a circular economy between content and crafting. V1 is data-driven trait fusion plus seam VFX and item trim; custom hybrid geometry comes later.
6. **Progression curve with plateaus.** Define clear milestones: learn (first hour), complete a set and first dungeon (1-5 hours), first unique and first Seamcraft build (5-10 hours), first boss/raid and mastery chase (10-30 hours). No exponential stat inflation; horizontal power and sidegrades carry the long tail.
7. **Chase goals.** Boss-specific uniques, a collection codex, transmog/cosmetic sets, titles, mount skins, and Saga deeds that show off what you did. Every chase goal names its source.
8. **Economy sanity.** Repair costs, vendor sinks, material exchanges, salvage options, and a monitored item-power/value curve. Prevent dupes and infinite-money loops before any market board ships.
9. **Build safety in UI.** Item locks, favorites, compare-in-place, "what changes if I equip this" previews, and a clean-up helper for stash overflow. No player should need a spreadsheet for basic play.

**Under the hood**

- Model build tags and trait data cleanly; add asset validation for item stats, abilities, recipe outputs, and loot tables.
- Add server-side inventory validation and dupe tests; log item creation/salvage with privacy-safe aggregate metrics; never trust client item state.
- Implement Seamcraft as data-driven trait fusion, validation, and transaction log; make previews deterministic from server state so tooltip and result cannot diverge.
- Instrument aggregate build usage, item power, Seamcraft adoption, material sinks/faucets, and "dead" items; run a balance dashboard weekly.
- Code anchors: `common/src/recipe.rs`, `common/src/comp/inventory/`, `common/src/comp/inventory/item/`, `common/src/comp/inventory/loadout_builder.rs`, `common/src/comp/skillset/`, `assets/common/items/recipes/`, `assets/common/recipe_book_manifest.ron`.

**Exit gate**

- At least three viable builds per archetype in playtest, none with more than 40% usage among test-minded players; no single mandatory item.
- 60% of testers have tried two or more builds by hour 10; 60% have used Seamcraft; 70% rate loot/crafting "meaningful" 4/5 or higher.
- Economy test: weekly net faucet/sink ratio stays within a 10% target band after tuning; no critical dupe or item-loss bug.
- At least 15 build-defining uniques and 20+ Seamcraft traits exist and have working sources for a 1.0 content floor.

**Estimate:** 28-40 person-days. **Kill line:** if testers hoard and ignore crafting, cut material tiers and add outcome previews instead of more recipes.

---

### Phase 6 - The World Worth Loving: Exploration, Dungeons, Storms, and Living Towns

**Window:** Weeks 10-16. **Question:** *Do players want to explore for its own sake, and does the world feel alive?*  
**Promise:** you can see a place worth walking toward from far away, and when you get there, the world has changed.

**Why it matters:** procedural scale is not the same as wonder. Veloren already has procedural world generation, biomes, settlements, dungeons, airships, weather, rtsim sites/factions/reports, and trade and pricing systems. This phase gives that world a deliberate visual and experiential language.

**Player-facing upgrades**

1. **Three launch realms, each with a point of view.** First launch scope: Hearthwake Reach, Cinderfall Marches, and Veilwood - the first three of the nine realms in the [Expansion Atlas](EXPANSION_ATLAS.md). Each has a distinct skyline, palette, soundscape, hazard, signature creatures, one unique resource, one landmark type, and one story hook. "Shard scars" visually stitch adjacent realms together - a teal forest bleeding into amber ashlands across a cliff of fused glass. Six further realms are designed for post-launch waves, not 1.0.
2. **Landmark grammar.** Landmarks are readable at a distance, interesting from the approach, rewarding inside, and memorable after leaving. Each has a silhouette, an encounter, and a story beat. No copy-paste towers without purpose. Budget roughly one memorable thing per five minutes of glide.
3. **Exploration rewards.** Rumor leads from NPCs, treasure maps, hidden caves, glider/air currents, vertical routes, archaeology/relic collectibles, and a discovery codex. The map fills through discovery rather than dumping every icon at once.
4. **Dungeon 2.0.** Rework existing dungeons and add new ones with intentional room grammar: optional vaults, environmental story, one puzzle or traversal beat, mini-boss, boss with 2-3 mechanics, reward room, and a hidden secret. Target 15-20 minutes for the main path; solo and duo scaling; no trash-mob slog. First target: 6-8 strong dungeons rather than 20 shallow ones.
5. **Realm Storms (signature).** 48-72-hour regional storms with altered weather/skies, enemy waves, rare resources, trade shifts, and a shared progress track. Solo contributions scale. The aftermath persists as a scar, resource, or route change. Signposted in the hub, map, and launcher; echo-storm catch-up windows for anyone who missed it. Servers can disable storms for a calm sandbox.
6. **Towns that reflect the simulation.** Market prices, faction influence, prosperity, and recent events show up in banners, stock, street decoration, NPC barks, available quests, and rumors. A town that suffered a storm visibly repairs. Players can see why a price or quest changed.
7. **Travel worth doing.** Glider courses with medal rewards, airship routes that reveal map regions, earned fast-travel points rather than paid convenience, mount QoL, boats for coastal discovery, and return shortcuts that respect exploration.
8. **Photo mode and map tools.** Clean photo mode with hide-UI, camera height/FOV, and time-of-day controls in safe areas; custom waypoints, labels, and a share-current-location chat action. Photo mode shots can feed community showcases (never automatic uploads).
9. **Reward curiosity, not compulsion.** No daily checklist. Discoveries are permanent, scattered, and coverable at any pace; "return later" secrets are marked for the player, not lost forever.
10. **Crowned neighbours (NPC Kingdoms v1).** Each launch realm has a crown with 1 ruler NPC and 1 steward NPC, one active public-works chain of 3 visible stages, one repeatable service action, 3 standing bands (Guest/Friend/Honored), and a cut-down Crown tab with a "Why?" line. Public works visibly change hubs; steward dialogue remembers service. Full design in [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md). Player-founded kingdoms, multi-need kingdom AI, taxes, laws, envoys, LOD layers, the Kingdom Inspector, and wars are deliberately out of 1.0.

**Under the hood**

- Build landmark/dungeon data validation and generation tests so new content can be verified without full manual playthroughs.
- Build player-safe "what changed" summaries from existing settlement/faction/report state and the new Crown Ledger; surface them in town dialogue, map, and Saga events. rtsim 0.18.0 does not model treasury, taxes, trade stockpiles, caravans, or projects - the Crown Ledger/Crown Engine adds that state.
- Implement storm scheduling, persistence, contribution accounting, catch-up windows, and offline server configuration.
- Add fast-travel/unlock data, map waypoint persistence, and photo-mode rendering controls.
- Build the bounded Crown Ledger for 1.0: three authored launch crowns, one progress/treasury counter and one public-works chain of 3 visible stages per crown, standing (Guest/Friend/Honored), save/load, a "Why?" panel, one repeatable service action, and a read-only debug view. No LOD layers, multi-need AI, laws, taxes, or Kingdom Inspector in 1.0. Bounded NPC Kingdoms v1 is 10-16 person-days inside this phase's estimate; the full Crown Engine, charters, diplomacy, and inspector are Wave 1-2 work in [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md).
- Code anchors: `world/src/`, `world/src/site/`, `rtsim/src/data/site.rs`, `rtsim/src/data/faction.rs`, `rtsim/src/data/report.rs`, `common/src/region.rs`, `assets/world/features.ron`, `voxygen/src/hud/map.rs`, `voxygen/src/hud/minimap.rs`, `voxygen/src/scene/`.

**Exit gate**

- 8 of 10 testers name a favorite place unprompted; at least 60% enter an optional dungeon after the tutorial.
- 30% of active alpha players join a storm window; return rate for the following week does not fall for people who missed it.
- A "town change" test: after a storm or campaign shift, 7 of 10 testers notice a visible difference in the town and can explain one cause.
- At least 6 dungeons meet the 15-minute main-path target and pass fair-death checks after Phase 3 tuning.
- Crown clarity: 8 of 10 new testers can name their capital crown's ruler and current priority after 20 minutes; 60% complete at least one crown service action in their first session; 70% notice a completed public work changed the hub. Kingdom state survives save/load with no duplicate grants, and simulation stays within the reference server budget.

**Estimate:** 38-56 person-days for core design, engineering, content implementation, and bounded NPC Kingdoms v1 (10-16 person-days of that is Kingdom v1); commissioned environment art, structure art, and audio are priced at Gate 4.5. **Kill line:** if testers beeline between markers and ignore the world, remove map icons and strengthen landmark silhouettes before adding more landmass; if the bound Crown Ledger misses clarity or save/load gates, cut map layers and optional dialogue before cutting the three ruler/steward basics and nine public-works stages.

---

### Phase 7 - Better Together: Multiplayer, Economy, Community, and Safety

**Window:** Weeks 12-18. **Question:** *Is playing with other people easy, meaningful, and safe?*  
**Promise:** you can find a friend or a party in minutes, and the server feels like a place with a community, not a chat box with monsters.

**Why it matters:** multiplayer is the retention engine for a sandbox RPG. Veloren has groups, invites, trading, server settings, moderation tools, and a social HUD; this phase turns compatibility into hospitality.

**Player-facing upgrades**

1. **Server browser and "Play with others."** Filter by language, region/ping, population, playstyle (PvE/PvP, casual/competitive, roleplay), fresh-wipe status, and modded/vanilla. Plain-language population and freshness labels. Favorites and recent servers.
2. **Party finder that takes under three minutes.** Queue for a dungeon, storm, boss, or "anything"; role/style preferences without hard trinity requirements; lobby with ready check and kick; auto-reconnect to the party after a disconnect.
3. **In-game friends and recent players.** Account-level friend requests, recent players list, block/mute, private notes (local), and online status if the player opts in. Invite links that work across servers where supported.
4. **Co-op that respects time.** Shared quest credit, personal loot by default with optional group rules, level scaling, group XP, drop-in/drop-out, and at least three co-op boss encounters with mechanics that reward coordination without requiring voice chat.
5. **Companies/guilds.** Persistent name, tag, roster roles, company chat, goal board (campaign contribution, storm participation, dungeon clears), and a small cosmetic banner. Company finder; no pay-to-create; shared stash deferred until security review.
6. **Seam Alliances (signature).** Server-wide campaigns bridging PvE and opt-in PvP: protect or contest trade routes, stabilize storm zones, hold arenas, and restore settlements. Contributions change visible rtsim control and events; outcomes grant cosmetics and titles, never basic access. Seasons reset cleanly with scaling for small servers.
7. **Opt-in PvP with clear labels.** Duels, arena queues, and declared faction/PvP zones; PvE servers never surprise players. Arena gear normalization; anti-spawn-camp rules; separate PvP balance values.
8. **Trading and market.** Secure two-step trade window with clear item/value display and history; a regional consignment market for stackable goods in hubs with taxes and price discovery. Warnings for suspicious trades, block/mute in trade chat, and anti-dupe checks. No real-money trading.
9. **Safety and moderation.** One-click report with the last relevant chat/combat context, mute/block, appeal flow, staff roles, and visible action feedback where appropriate. Publish the conduct policy and privacy note. No always-on voice recording.
10. **Solo parity.** Solo players can complete the story and reach equivalent gear through scaling and player-facing companion NPCs. This is new work: the existing `NpcMsg::RequestHire` path is NPC-to-NPC pirate hiring, not a ready-made player companion system. Budget companion AI, progression, and command UI here; if capacity slips, cut companions and preserve story and gear parity through scaling.

**Out of scope for 1.0:** player-founded kingdoms, charters, structure claims, succession, and kingdom-vs-kingdom diplomacy. Phase 7's guilds, party finder, and Seam Alliances must work without kingdoms. Player charters and kingdom diplomacy enter as a Wave 1 beta with their own business case; see [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md).

**Under the hood**

- Party finder and friends require Amalgam account identities and opt-in presence; keep the protocol Veloren-compatible where possible and avoid breaking server trust.
- Extend `common/src/comp/group.rs`, `invite.rs`, `common/src/trade.rs`, server chat/automod, and server settings; add integration tests for trade consent, dupe prevention, reconnect, and party invites.
- Build campaign state on rtsim factions/sites/quests: readable progress, contribution accounting, anti-abuse rate limits, season reset.
- Add moderation dashboards, report queues, audit logs, and response-time metrics; train moderators on escalation and privacy.
- Budget player companions as a new system; do not plan around the upstream NPC-to-NPC hiring path as if it already supports players.
- Code anchors: `common/src/comp/group.rs`, `common/src/comp/invite.rs`, `common/src/trade.rs`, `rtsim/src/data/faction.rs`, `rtsim/src/data/quest.rs`, `server/src/settings/mod.rs`, `voxygen/src/hud/group.rs`, `voxygen/src/hud/social.rs`, `voxygen/src/hud/trade.rs`.

**Exit gate**

- Median time from login to joining a group for a dungeon is under 3 minutes in a 30-person test.
- At least 50% of alpha players join a group by day 7; average group session is at least 25% longer than solo average.
- No critical trade dupe or party-invite griefing bug; 95% of test reports acknowledged within 24 hours during staffed tests.
- 70% of group players rate "finding people" 4/5 or higher; 40% of weekly actives contribute to a Seam Alliance campaign.

**Estimate:** 26-40 person-days. **Kill line:** if finding a group takes longer than three minutes, build party finder before adding any more group content; if moderation load exceeds team capacity, pause new social features and automate admin workflows.

---

### Phase 8 - The Shattered Realms: Narrative, Art, Audio, and Sagas

**Window:** Weeks 14-21. **Question:** *Do players remember this world, its people, and its music - not just its systems?*  
**Promise:** a world with a point of view, a song you hum, and a story about what you did.

**Why it matters:** systems create retention; identity creates devotion. This is where Amalgam stops being "Veloren with a new logo" and becomes a place with its own myths, look, sound, and memory.

**Player-facing upgrades**

1. **A lean lore bible.** 12-20 pages: the three launch realms (Hearthwake Reach, Cinderfall Marches, Veilwood) of the wider nine-realm [Expansion Atlas](EXPANSION_ATLAS.md), three or four factions, six to eight key characters, the fracture's rules, a timeline, naming rules, and a canonical glossary. Every entry has a gameplay or visual consequence. Original to Amalgam; upstream Veloren lore remains credited where inherited.
2. **A three-act main story for 1.0 (4-6 hours).** Act I in the starter hub and first realm; Act II through a dungeon and a realm storm; Act III through a co-op-capable climax in a third realm. The existing rtsim quest primitives cover Escort, Slay, and Courier only. Build a new authored-quest layer for dialogue choices, investigation steps, crafting deliveries, and faction consequences, reusing those primitives where they fit. That layer is new engineering and is budgeted in this phase. Story-critical rewards are power-neutral or easily replaceable; the story never becomes a group gate.
3. **Memory Echoes.** Environmental storytelling vignettes at ruins and landmarks: short, replayable, in-engine scenes or tableaux with a discovered relic, one line of lore, and a permanent codex entry. Cheap to produce, high wonder per hour.
4. **Art direction pass.** A clear "seam material" language in UI, props, armor trims, weapon skins, banners, and VFX: molten gold cracks, teal/amber glass, stitched stone and wood. Three realm palettes that read at a glance. New earnable armor sets and weapon skins; new menu, loading, and launcher key art. Keep strong upstream assets; replace icons, menus, and loading screens first.
5. **Music and sound identity.** The seven restricted tracks were removed or replaced in Phase 0. Now commission and integrate 30-45 minutes of original score built on three motifs: the Fracture, the Forge, the Dawn. Replace any Phase 0 placeholder cues with final music where needed. Adaptive layers for exploration, combat, boss, hub, and storm windows; distinct ambience per realm; signature impact SFX. Every music file carries recorded rights and the release check stays clean.
6. **Sagas (signature).** A real-deeds chronicle with a beautiful character page and optional share card. Show firsts, hardest clears, Seamcraft discoveries, campaign contributions, storm defenses, and rare exploration finds. NPCs and town notices can reference notable deeds via rtsim. Full privacy controls: every entry visible, local-only, or hidden; opt-in sharing.
7. **A named cast, not a wiki.** Six to eight key characters with wants, conflicts, and at least one memorable interaction each; a handful of recurring minor NPCs; barks that respond to time, weather, faction control, storms, and the player's Saga highlights.
8. **A codex worth reading.** Unlockable entries for realms, factions, creatures, relics, and story moments, grouped and searchable. Reading it should feel like exploring, not doing homework.
9. **Identity in the small things.** New item names, status text, loading tips, death-screen lines, and in-game holidays are part of the world's voice. No generic "fantasy" filler; keep the brand voice concrete and a little molten.

**Under the hood**

- Write and version the lore bible; every narrative fact should have an owner and a canonical spelling in the localization glossary.
- Build the authored-quest layer and its quests: data model, dialogue choices, triggers, testable state machines, skip/replay rules, and disconnect recovery; reuse Escort/Slay/Courier primitives where they fit. This is new engineering, not configuration of the existing quest board.
- Expand diary/quest state into Saga events with a server-validated, privacy-aware event stream; do not trust client claims for share cards.
- Build adaptive music zones/states on the existing audio system (`voxygen/src/audio`), with clean music asset metadata and runtime credit rendering from `assets/credits.ron`.
- Add codex content data, unlock conditions, and a clean reader UI; respect localization line length and font coverage.
- Code anchors: `rtsim/src/data/quest.rs`, `rtsim/src/data/report.rs`, `voxygen/src/hud/diary.rs`, `voxygen/src/audio/`, `assets/voxygen/audio/soundtrack.ron`, `assets/credits.ron`, `voxygen/src/ui/`, `i18n`.

**Exit gate**

- 70% of alpha players complete Act I; 8 of 10 can name an Amalgam-specific realm, faction, or character unprompted.
- 70% rate the soundtrack "memorable" 4/5 or higher; all restricted tracks remain removed by Phase 0 and every shipped track is credited.
- 20% of alpha testers create a Saga share card in their first week; 90% can find a deed they care about on their Saga page.
- A "blind lore" test: five new players read the codex intro and correctly answer three of four questions about the setting in their own words.

**Estimate:** 34-52 person-days for narrative design, authored-quest engineering, and integration; commissioned music, voice/art, and translation vendor hours are priced at Gate 4.5. **Kill line:** if story slows first-hour activation, move the critical path into optional dialogue/codex and keep the first 30 minutes systems-first.

---

### Phase 9 - Reach, Polish, and Creators: UX, Accessibility, Platforms, and Mods

**Window:** Weeks 16-23. **Question:** *Can everyone play comfortably, on the hardware they own, and can creators build on it?*  
**Promise:** no one is left out by interface friction, hardware, input device, or lack of tools.

**Why it matters:** a game cannot be "best ever" for most people if it is hard to read, hard to use on a controller, stutters on common hardware, or locked to a single input method. Creator tools multiply content faster than any internal team.

**Player-facing upgrades**

1. **UX audit with numbers.** Measure time-to-task for: join session, accept party invite, find a quest, craft an item, compare gear, trade with a friend, change a keybind, report a player. Cut clicks, unify patterns, add search/filter/sort everywhere, and verify every core task with a keyboard, mouse, and controller.
2. **Full controller journey.** From launcher to character creation to inventory to server browser to crafting to trading: no dead ends, no hidden mouse-only action. On-screen glyphs follow the active device.
3. **Accessibility baseline.** Text scaling, colorblind palettes (verify teal/gold distinguishability and add shape/pattern cues), captions for important sounds, screen-shake/flash intensity, reduced motion, hold/toggle for every repeated action, aim and difficulty assists, readable fonts, UI scaling, and remapping for all inputs. Publish an accessibility statement.
4. **Low-end and handheld modes.** One-click "Low-end / Handheld" preset based on the existing graphics presets; 720p40 target on a handheld-class device; readable Deck-sized UI; fast shader warm-up; optional FPS cap and battery-friendly background FPS. Measure 1% low FPS and memory, not just averages.
5. **Platform completeness.** Windows, Linux, and macOS installers; desktop/launcher integration; cloud-save option (explicit opt-in) or clear local save import/export; offline single-player fully supported; save backup/restore visible in settings.
6. **Localization that feels native.** Prioritize the top languages by player demand; run in-context UI review, not just Fluent checks; ensure brand/account disclosure is accurate in every locale; support RTL where applicable; avoid clipped buttons.
7. **Creator API v1.** Capability-based plugin APIs for commands, server events, animation, entity queries, custom quest/event hooks, and data packs where safe. Keep the existing `veloren:*` namespace working; add `amalgam:*` for new APIs. No silent filesystem/network access; explicit capabilities in `plugin.toml`; versioned compatibility.
8. **Mod tools and catalogue.** A CLI for `new`, `build`, `test`, and `pack`; templates for a quest mod, an event mod, a custom ability, and a UI panel; docs with examples; curated mod catalogue with version compatibility and checksums; server mod manifest so players know what a server requires before joining.
9. **Creator program.** Seasonal mod jam, featured creator spotlights, a clear content policy, and a path for creators to submit events/cosmetics. Compensation model decided with the monetization plan, not improvised.
10. **Operator tools.** Admin dashboard, scheduled backups, restore wizard, logs/report queue, config presets, upgrade guide, and metrics export. Server operators are a pillar of the ecosystem.

**Under the hood**

- Build a task-based UX test script and record completion times across devices; add automated contrast/color checks and layout tests at 1280x720, 1920x1080, and handheld dimensions.
- Expand plugin WIT and host capabilities with a permissions manifest; add sandbox tests that prove a plugin without a capability cannot read files, open sockets, or mutate disallowed state.
- Build the mod CLI and packaging format; validate plugin checksums and versions at server join; never auto-run unsigned arbitrary native code.
- Add CI jobs for low-end rendering benchmarks, save migration tests, controller glyph tests, and localization layout checks.
- Code anchors: `plugin/wit/veloren.wit`, `plugin/examples/`, `common/state/src/plugin/`, `voxygen/src/settings/`, `voxygen/src/ui/`, `voxygen/src/hud/settings_window/`, `voxygen/src/menu/`, `assets/voxygen/font/`.

**Exit gate**

- 90% of representative testers complete core tasks without help; controller-only testers complete onboarding and one dungeon.
- Accessibility audit passes with no critical blockers; handheld-mode performance target holds for a 30-minute session.
- Three non-trivial community mods work across a real server join; docs and templates score 4/5 or better with five external creators.
- Support tickets about "I can't find/do X" fall by at least 30% compared with the previous alpha.

**Estimate:** 24-36 person-days. **Kill line:** if moderation/ops load exceeds capacity, pause new platform and creator features and ship operator tooling first.

---

### Phase 10 - Alpha, Beta, 1.0, and the Living Game

**Window:** Weeks 23-36+. **Question:** *Is it good enough for strangers, and can we keep it good?*  
**Promise:** a launch people trust, and a world that keeps giving them reasons to return without manipulating them.

**Why it matters:** a launch is a beginning, not a finish line. This phase validates the whole plan with real players and sets the operating rhythm for the next year.

**Testing ladder**

1. **Internal smoke (1-2 weeks).** Full playthrough on reference PCs and handheld; no new features; bug burn-down, save migration, crash rate, packaging, rollback.
2. **Closed alpha (20-50 players, 2-3 weeks).** Weekly builds, recorded sessions, exit surveys, crash/log intake. Gates: crash-free sessions ≥98%, tutorial completion ≥80%, fair-death comprehension, D1 target set from first cohort, at least one Seamcraft build shared, one storm participated in, and at least 8 of 10 testers naming one Amalgam-specific difference unprompted (ROADMAP G5).
3. **Open beta / Early Access-style alpha (200-2,000 players).** Stability and economy at scale, moderation load, server join success ≥98%, group finder under three minutes at peak, localization feedback, creator beta. Gates: crash-free ≥99%, D7 target ≥15% (alpha/beta target to refine), first-100 review sentiment ≥85% positive, zero critical dupe/data-loss bugs.
4. **1.0 launch.** Content-complete core, all release gates green, known-issues page, clear roadmap, staffed support, rollback plan, launch-day patch process. The 1.0 content freeze lands at the end of Week 23, after Phase 9 closes.

**1.0 content floor (adjust with capacity; delay rather than ship hollow)**

- 3 headline realms with full art, sound, and narrative pass.
- 6-8 strong dungeons (reworked existing + new) with bosses and difficulty tiers.
- 4 archetypes with 2-3 viable builds each; the 6 live weapon families with distinct identity. Future `ToolKind` families (dagger, shield, spear, blowgun) count only if separately budgeted for move sets, animation, VFX, and balance.
- 15-20 build-defining uniques and 20+ Seamcraft traits with clear sources.
- 4-6 hour main story across three acts, 6-8 key characters, 20+ codex entries.
- 8-10 dynamic events and 2 Realm Storm templates; Seam Alliances campaigns.
- **NPC Kingdoms v1 (bounded Crown Ledger):** 3 launch crowns, each with 1 ruler + 1 steward NPC, 8-12 dialogue lines, 1 public-works chain of 3 visible stages, 1 repeatable service action, 3 standing bands, and a cut-down Crown tab with "Why?" explanations.
- Party finder, companies/guilds, regional market, opt-in PvP, 3 co-op boss encounters, solo companions.
- All 7 restricted tracks removed in Phase 0; 30-45 minutes of final original score integrated and credited.
- Creator API v1, mod CLI, 3 launch mods, operator kit.
- Launch localization set, accessibility statement, privacy note, support and moderation rota.

Post-launch realms, player-founded kingdoms, future weapon families, extra modes, and the technology moonshots are defined in [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md), [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md), [TECH_ROADMAP.md](TECH_ROADMAP.md), and [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md). They stay outside the 1.0 floor and outside the 268-406 core person-day total. Each wave carries its own aggregate business case: planning envelopes are 110-190 core person-days for Wave 1, 115-195 for Wave 2, and 85-150 for Wave 3, plus commissioned art/audio, localization vendors, and live operations (see Expansion Library section 13).

**Living-game cadence**

- **Every 1-2 weeks:** balance hotfixes, top bug fixes, community highlights, server events. Patch notes always published.
- **Every 6-8 weeks:** a "Realmfall" chapter: one narrative beat, one new event or dungeon variation, one cosmetic line, one systemic tweak. Free content; no pay-to-win; no mandatory daily grind.
- **Quarterly:** major update (new realm/dungeon/weapon family or creator-tool milestone), retrospective, roadmap refresh, economy health report.
- **Community rhythm:** monthly developer playtest or AMA, creator spotlight, community-chosen cosmetic contest. Community servers get a featured rotation with clear rules.
- **Feedback loop:** public roadmap, in-game issue reporting, alpha council, monthly metrics review. Every feature has an owner and a review date.

**Launch and live metrics (targets to validate, not guarantees)**

| Metric | Launch-stage target | Why it matters |
|---|---:|---|
| Crash-free sessions | ≥99.0% at open beta/1.0 | Trust and basic quality |
| Tutorial completion | ≥80% | First-hour clarity |
| First objective within 20 minutes | ≥70% | Pull of the opening |
| D1 return (alpha cohort) | ≥35% | Hook is working |
| D7 return (beta cohort) | ≥15% | Depth and social pull |
| Group join by day 7 | ≥50% of alpha players | Multiplayer is working |
| Median time to join a party | <3 minutes | Frictionless belonging |
| Build diversity | No archetype build >40% usage; 60% try 2+ builds by hour 10 | Mastery and balance |
| "Favorite place" recall | ≥8 of 10 testers | Wonder is landing |
| Review sentiment at 100 reviews | ≥85% positive | External proof, not internal hope |
| Support first response while staffed | <24 hours | Players feel heard |
| Brand release check | 0 failures | Legal and identity integrity |

**Estimate:** 30-50 person-days for alpha/beta/launch plus ongoing live operations. **Kill line:** if a launch metric misses by a wide margin, delay 1.0 and fix the weak phase; a quiet launch with a broken first hour is worse than a later launch with a great one.

---

## 8. Cross-cutting quality-of-life backlog

Small upgrades that make the whole game feel expensive. Each belongs to a phase; do not let them pile up as "someday."

| Quality-of-life upgrade | Player benefit | Phase |
|---|---|---:|
| Stat deltas and "what changes if I equip this" preview | Confident gear decisions | 5 |
| Build loadouts + free hub respec | Experimentation without punishment | 5 |
| Stash, inventory search/filter/sort, auto-salvage | Less menu friction | 5 |
| "Where to find this material" recipe view | Crafting without wiki tabs | 5 |
| Unstuck button + tutorial reset + "what did I miss?" recap | Recovery from every edge case | 4 |
| Custom map markers, labels, legend, shared location | Navigation and group coordination | 6 |
| Photo mode (hide UI, camera, time controls) | Shareable player stories | 6 |
| Server browser filters + favorites + recent servers | Find the right home | 7 |
| Party finder, reconnect, ready check | Grouping in under three minutes | 7 |
| Friends, recent players, block/mute, notes | Social safety and continuity | 7 |
| Secure trade confirmation + history + suspicious-trade warning | Trade without scams | 7 |
| Full controller navigation, automatic glyph switching | Couch and handheld play | 3, 9 |
| Captions, text scale, colorblind palettes, reduce motion, shake/flash sliders | Playable by more people | 9 |
| Low-end/Handheld preset with FPS cap and memory target | Reach more hardware | 9 |
| In-game problem reporter with previewed log bundle | Faster, more private support | 2 |
| Save backup/restore + visible cloud/import/export option | Confidence across devices | 2, 9 |
| Mod CLI + plugin template + curated catalogue | Creator on-ramp | 9 |
| Admin dashboard, scheduled backup, restore wizard | Healthier servers | 2, 9 |
| Patch notes in launcher + in-game "what changed" | Players know the world is alive | 2, 10 |
| Replayable tutorial lessons + practice arena | Skill improvement without rerolling | 4, 7 |

---

## 9. Team, sequencing, and budget

### 9.1 Pods

| Pod | Accountable for | Typical roles |
|---|---|---|
| Core game pod | Combat feel, onboarding, builds, loot, Seamcraft, encounters | Gameplay engineer, game designer, animator/VFX |
| World pod | Realms, dungeons, storms, towns, rtsim surfacing, traversal, NPC Kingdoms v1 (Crown Ledger) and the Wave 1+ Crown Engine | World/content designer, systems/simulation engineer, environment artist |
| Social & services pod | Accounts, servers, groups, guilds, market, moderation, operator tools; kingdom ledgers and diplomacy from Wave 1 | Backend engineer, platform engineer, community lead/mod |
| Identity & reach pod | Narrative, art direction, music/SFX, UX, accessibility, localization, creators | Writer/loremaster, UI/UX designer, artist, composer, translators, developer advocate |
| Owner | Gates, name, money, priority calls, partnerships, launch sign-off | Owner/product lead |

A solo owner can execute this by following phases sequentially, cutting the content floors by roughly half, and treating art/audio as contract work. A 4-5 person team can run the overlapping plan; larger teams add coordination cost without proportional speed before the core loop is proven.

### 9.2 Effort and calendar reality

| Stage | Core person-days | Solo calendar | 4-5 person team |
|---|---:|---:|---:|
| Minimal rebrand release (gates, identity, packaging, owned auth/server, locale) | 25-40 | 5-8 weeks | 2-3 weeks (2-3 people) |
| Expanded foundation (Phases 0-2 as written) | 42-64 | 9-14 weeks | 3-4 weeks |
| First-hour alpha + Slice Gate (Phases 0-4 + Gate 4.5) | 88-132 | 20-30 weeks | 5-7 weeks |
| Best-in-class 1.0 attempt (Phases 0-10 + Gate 4.5 + bounded NPC Kingdoms v1 core effort) | 268-406 | 15-23 months | 7-11 months (4-5 people) |

Add 15-25% contingency for bugs, external gates, rewrites, and live-ops. Core person-days exclude commissioned art/audio hours, localization vendor hours, legal fees, and ongoing community operations; Gate 4.5 prices the 1.0 floor in those disciplines and adds them to the budget. Expansion waves, player-founded kingdoms, new weapon families, and post-launch realms sit outside this 1.0 total and are priced in their own wave business cases. "Best game ever" is earned by iterations after launch as well; the calendar above is for reaching a credible 1.0, not for stopping there.

### 9.3 Master timeline (overlapping tracks)

| Weeks | Phases running | Milestone |
|---:|---|---|
| 0-2 | 0, 1 | Decisions recorded; build proof; internal nightly; restricted music unblocked; brand completion |
| 1-4 | 1, 2, early 3 | Owned staging/auth/server on working names; installers; first combat experiments |
| 3-7 | 3, early 4 | Combat feel gate; first-hour paper prototype |
| 6-9 | 4, 5 | Onboarding gate; build/loot design lock |
| 9-10 | Gate 4.5 | Two-week vertical slice; costed 1.0 floor; go/rescope decision |
| 8-13 | 5, 6 (design from week 8, production after gate) | Seamcraft v1; three realm bibles; dungeon grammar; launch crown/court design |
| 10-16 | 6, 7, 8 | Realm Storms prototype; NPC Kingdoms v1; party finder; lore/art/audio production |
| 12-18 | 7, 8, 9 | Guilds/campaigns; first story act; UX/accessibility audit |
| 14-21 | 8, 9 | Original score; Saga share cards; mod CLI beta; lore/art feature lock |
| 16-23 | 9 | Accessibility gate; 3 launch mods; operator kit; closed-alpha tooling; 1.0 content freeze at end of Week 23 |
| 23-36+ | 10 | Internal smoke -> closed alpha -> open beta -> 1.0 -> Realmfall chapters |

**Sequencing rule for small teams:** run Phases 0-4 and Gate 4.5 in order, then interleave 5-9 by dependency. Do not start Phase 8 cinematic content before Phase 3 feel and Phase 4 onboarding are green. Production for Phases 5-9 is gated by the costed go decision at Gate 4.5.

### 9.4 Budget lines

Plan for a neutral working domain and email, server/auth hosting, backups and monitoring, code-signing certificates, macOS/Windows build access, storefront fees if applicable, art/audio commissions, translation, community moderation, and a 15-25% contingency. Do not spend on a final-brand domain, handles, merchandise, paid user acquisition, or a store page before the name gate (G1) is closed. If monetization is chosen, replace NC-licensed assets first and keep every offer cosmetic, convenience-free, and non-random.

---

## 10. Risks, anti-goals, and stop rules

### 10.1 Risk register for the expanded plan

| Risk | Impact | Probability | Mitigation |
|---|---|---|---|
| Scope creep across eleven phases plus Gate 4.5 | High | High | One signature idea per phase; gate metrics; cut list owned by the owner |
| Expansion breadth (nine realms, kingdoms, future weapons) outruns depth | High | Medium | 1.0 stays at three realms and NPC-only kingdoms; each wave has a costed business case and health gate; no new realm while favorite-place/return metrics fail |
| Capacity under-priced across art, audio, content, and community | High | High | Gate 4.5 vertical slice and `CAPACITY_PLAN.md` with per-discipline person-days; fund full production only after a costed go decision |
| Combat feel still misses after Phase 3 | High | Medium | Two-week polish loop; freeze content; bring in external playtesters; cut systems before shipping feel debt |
| Economy inflation, dupes, or market manipulation | High | Medium | Server-authoritative item state, aggregate faucet/sink dashboard, caps, taxes, dupe tests, staged market rollout |
| Live-ops burnout | High | High | 6-8 week chapter cadence, reusable event templates, admin tooling, scheduled on-call, community creators |
| Mod/API security incident | High | Medium | Capability-based WASM sandbox, checksums, no silent auto-download, security review, kill switch |
| Kingdom land grabs, treasury abuse, or griefing | High | Medium | Surveyed plots and claim caps, no forced/guest taxes, double approval on large spending, public ledger, inactivity/regency rules, admin freeze/audit, opt-in conflict only (see KINGDOMS_AND_STRUCTURES.md) |
| Performance regression from VFX/UI/events | Medium | High | Frame-time benchmarks in CI/nightly, reference hardware budget, particle/effect budgets, toggle controls |
| Name/trademark conflict after launch spend | High | Medium | G1 before final-brand domains/handles/merch/store spend; neutral working infrastructure until then; swap-ready title system around stable mark and short name |
| Narrative/art drift from brand | Medium | Medium | Lore bible, glossary, art direction review, brand check for visual and copy surfaces |
| Upstream drift breaks rebrand | Medium | High | Small brand hunks, regular upstream merges, checker after every merge, compatibility layer unchanged |
| Dominant build or mandatory item | Medium | High | Usage telemetry, weekly balance review, target nerfs, build diversity gate at every alpha milestone |
| Content treadmill outpaces creators | Medium | Medium | Data-driven events, reusable systems, templates, creator program, remixes before new engines |
| Community toxicity or moderation backlog | High | Medium | Conduct policy, report tooling, staffed alpha moderation, staff support, transparent escalation |

### 10.2 Anti-goals: things we will not do to chase "best ever"

- No pay-to-win, loot boxes, randomized paid power, or "buy a boost" shortcuts.
- No daily-login chores, streak guilt, energy timers, or FOMO events that punish real life.
- No battle pass at 1.0; cosmetic supporter packs may be considered later, after the monetization decision and name gate.
- No final-brand domain, handle, store page, merchandise, or paid advertising before G1 (name) closes; use neutral working names for repo, support, and staging infrastructure until then. No public distribution before G0 (provenance) closes.
- No always-on recording, silent telemetry, or sharing Saga cards without explicit opt-in.
- No mass rename of crates, binaries, userdata paths, protocol values, or plugin namespaces.
- No giant new game mode before the first-hour and combat-feel gates are green.
- No "content" measured by map size or icon count; measure moments remembered and stories told.
- No public promise of "best game ever" as a marketing claim; let players say it.

### 10.3 Stop rules

1. **Feel stops content.** If combat responsiveness misses its target, no new biome, boss, or system enters production until it passes.
2. **First hour stops second hour.** If onboarding comprehension misses target, cut quest steps and UI, not add tutorials.
3. **Two-strike feature rule.** If a new feature misses its target metric in two playtests, cut it or simplify it; do not add more UI to explain it.
4. **Ops stops platform.** If moderation or server support exceeds team capacity, pause new social features until admin tooling catches up.
5. **Live cadence stops crunch.** If a chapter cannot ship at quality without overtime, shrink the chapter; missed cadence is better than a burnt-out team.

---

## 11. Horizon: moonshots to keep on the shelf (post-1.0)

These are bold, expensive, and exciting. They stay parked until the first-hour and 1.0 gates are green and the live cadence is healthy.

The [Expansion Atlas](EXPANSION_ATLAS.md), [Crowns & Charters](KINGDOMS_AND_STRUCTURES.md), [Technology Roadmap](TECH_ROADMAP.md), and [Expansion Library](EXPANSION_LIBRARY.md) contain the full post-1.0 wave plan; this shelf lists only the largest bets already visible in the master plan.

1. **Persistent player-built settlements and freeform kingdom expansion.** Beyond the charter blueprint system and guild halls (which arrive earlier), allow players to expand, customize, and beautify settlements freely with permissions and cosmetic identity. Needs strong anti-grief, moderation, and save tooling first.
2. **Cross-realm Seam Expeditions.** Mirror-variant dungeons with modifiers and leaderboards, where parties chase build-defining Seamcraft materials. Low narrative cost, high replay value; start as a 1.1 event.
3. **Server-wide meta-campaign with real territory changes.** Seam Alliances evolve into persistent map control with visible borders and seasonal resets. Requires mature rtsim surfacing and anti-abuse.
4. **Co-op raids for 8-12 players.** Multi-phase bosses with role-flexible mechanics and private loot rooms. Build one exceptional raid, not five.
5. **Creator-authored cosmetic and event pipeline.** Vetted creators publish seasonal cosmetics or event templates with a transparent curation and compensation policy.
6. **Replay/theater and photo-story tools.** Saveable clips, camera paths, and shareable screenshots for community storytellers.
7. **Tablet/companion app or web chronicle.** Read your Saga, server status, campaign progress, and patch news away from the game.
8. **New weapon families (dagger, shield, spear, blowgun).** Each needs move sets, animations, VFX, items, and balance; treat one as a major content project only after the six live families are excellent.

Each moonshot needs its own design doc, metric, owner, and kill line before entering production. Being on this shelf is an honor, not a roadmap promise.

---

## 12. The first 30 days

1. **Week 1 - Prove and clear.** Install pinned nightly and get a clean client/server build; record name clearance; stand up owned repo, support inbox, and staging hosts on neutral working names (final-brand domain purchase waits for G1); finish the asset audit; replace the seven restricted tracks with clearly licensed placeholders or finished replacements before any build leaves the team.
2. **Week 2 - Front door.** Ship a staging Amalgam auth endpoint and official server; create website landing page, alpha signup, privacy note, and provenance page; finish locale sweep; start Discord application.
3. **Week 3 - First-minute experiments.** Prototype three combat changes (input buffering, hit-stop/impact feedback, enemy telegraph readability) behind toggles; run a 10-person "first 60 seconds" test; draft the playable cold open on paper and in-engine greybox.
4. **Week 4 - Gate review.** Review available G0-G4 evidence; if a gate is not met, re-baseline the schedule instead of declaring it passed. Draft the Gate 4.5 slice, lock the provisional 1.0 content floor and cut list, confirm the first three working realm names (Hearthwake Reach, Cinderfall Marches, Veilwood), and write the Phase 3 implementation plan for combat feel. Do not start Phase 5+ production before Gate 4.5 passes.

---

## 13. Decisions needed from the owner

These unlock the next phase and cannot be delegated to code:

1. **Public name after clearance:** keep, qualify, or replace. (Impacts every store page, domain, and asset subtitle.)
2. **Business model:** free noncommercial community project, donations/supporter cosmetics, or paid product. (Plan drafted in [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md); the NC assets are already replaced; impacts budget.)
3. **First three realm names and crown identities:** confirm or revise Hearthwake Reach, Cinderfall Marches, Veilwood, and their crowns from the Expansion Atlas/Crowns & Charters docs.
4. **Team capacity and contractors:** who owns engineering, world/content, art/audio, community/moderation, and localization.
5. **Platform priority:** Windows first vs simultaneous Windows/Linux/macOS/Steam Deck.
6. **Competitive appetite:** opt-in duels only, arenas, faction PvP zones, or none. (Affects balance and moderation.)
7. **Acceptable timeline and cut appetite:** which of the 1.0 content floor and moonshots are non-negotiable.
8. **Kingdom ruleset and charter limits:** confirm NPC-only official servers for 1.0 and the charter founding/claim/war settings for Waves 1-2 (see [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md) section 11).

---

## 14. Closing standard

The plan does not make Amalgam the best game ever. The first 60 seconds do, then the first 15 minutes, then the next 20 hours and the people players meet along the way. This document exists to make sure every phase improves one of those moments, every upgrade has a test, and every ambitious idea has a budget and a kill line.

**When in doubt, protect the feeling.** A smaller world that feels wonderful beats a larger one that feels like a spreadsheet. Build the feeling first, then earn the right to make it vast.
