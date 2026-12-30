# Amalgam: The Shattered Realms - Technology Roadmap

**The systems behind the world, the feel, and the creators**  
**Status:** working technology plan, version 1.0  
**Date:** 2026-12-29  
**Companions:** [GAME_VISION.md](GAME_VISION.md), [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md), [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md), [ROADMAP.md](ROADMAP.md)

---

## 1. Read this first

Technology exists to make three things true:

1. **The game feels immediate.** Movement, combat, loading, joins, and updates do not get in the way of the first minute.
2. **The world can remember.** Kingdoms, storms, campaigns, towns, and Sagas are driven by durable, debuggable simulation state.
3. **Creators can multiply the game.** Tools, validation, and capability-based modding let more people make good content safely.

**What this roadmap is not:** an excuse to rewrite the engine, replace the ECS, or build a microservice empire. Amalgam already has a working Rust workspace, a custom voxel renderer, rtsim, networking, persistence, localization, and a plugin foundation. The plan upgrades those capabilities in place, behind tests and metrics.

**Costing rule:** technology tracks are included in the phase estimates in [GAME_VISION.md](GAME_VISION.md) and priced in detail at **Gate 4.5** in `CAPACITY_PLAN.md` and each wave's business case. Nothing here starts merely because it is listed.

---

## 2. Technology doctrine

1. **No engine rewrite.** Upgrade by capability, behind benchmarks and tests. The fastest route to a better game is a better first minute on the existing engine.
2. **Server-authoritative where it matters.** Items, trades, markets, campaign contributions, kingdom treasuries, and Saga deeds are decided by server-validated state, never by client claims.
3. **Data-driven where designers live.** Quests, events, items, abilities, storms, structures, laws, and loot tables are validated content, not constants scattered through engine code.
4. **Measure before optimizing.** Frame time, tick time, join latency, save size, and crash rate get baselines before targets.
5. **Ship behind flags.** New systems move through nightly, beta, and stable via feature flags, canaries, and rollback paths.
6. **Privacy is architecture.** Telemetry, Sagas, and presence are opt-in, minimized, locally previewable, and easy to delete.
7. **Accessible and open by default.** Controller journeys, localization-safe UI, readable fonts, open formats, and capability-based mods are part of the feature definition.
8. **Reuse the Rust toolbox.** Extend existing crates and modules before adding a new service or dependency for every problem.
9. **Compatibility is a feature.** Keep the Veloren-compatible protocol, plugin namespace, env vars, and userdata paths working while adding Amalgam layers around them.
10. **Delete and simplify.** Every new system needs an owner, a metric, and a kill line. Retired experiments do not stay in the build as zombie code.

---

## 3. What already exists to build on

| Layer | Current foundation | Useful anchor paths | Why it matters |
|---|---|---|---|
| **Client and rendering** | Rust client, winit, wgpu 27, custom voxel renderer with LOD, graphics presets, upscaling and weather/VFX systems | `voxygen/src/render/`, `voxygen/src/scene/`, `voxygen/src/mesh/`, `assets/voxygen/shaders/` | Visual identity and performance headroom without a renderer rewrite |
| **Gameplay and ECS** | specs ECS, shared gameplay crates, data-driven components, abilities, recipes, inventory, and skills | `common/src/comp/`, `common/systems/`, `common/src/combat.rs` | Fast iteration on combat, items, AI, and encounters |
| **Living-world simulation** | rtsim with sites, factions, quests, reports, NPC AI, resource replenishment, and site population; existing trade/pricing systems live outside rtsim | `rtsim/src/`, `common/src/rtsim.rs` | Starting material for storms, campaigns, towns, and Sagas; treasury, taxes, stockpiles, caravans, projects, and kingdoms are new state |
| **Networking** | Rust multiplayer networking and a bot/swarm client for load tests | `network/`, `client/`, `client/src/bin/swarm.rs` | Group play, server directory, and scale testing |
| **Persistence** | RON asset data, SQLite-backed server persistence, schema migrations | `server/src/persistence/`, `server/src/migrations/`, `assets/` | Durable worlds, safe migrations, and content iteration |
| **Localization** | Fluent locale files and i18n tooling | `assets/voxygen/i18n/`, `client/i18n/` | Global reach and brand consistency |
| **Plugins and creators** | WIT-defined WASM component plugins with commands, server events, animation, and entity info | `plugin/wit/veloren.wit`, `plugin/examples/`, `common/state/src/plugin/` | A real starting point for a creator ecosystem |
| **Operations** | Server CLI, Docker/compose examples, metrics, settings, and moderation primitives | `server-cli/`, `server/src/settings/`, `server/src/sys/metrics.rs` | Ownable servers; launcher, updater, and hosted services are new work |

**What is not there yet:**

- An in-game updater. Update logic currently lives in the external Airshipper launcher, so the Amalgam launcher/updater is greenfield work.
- Amalgam-owned auth, account management, social/presence, party-finder, economy, and kingdom services.
- A kingdom/economy simulation layer. rtsim 0.18.0 has no treasury, tax, price, stockpile, trade, caravan, or project state; the Crown Ledger (1.0) and Crown Engine (Wave 1+) are new work.
- A curated mod catalogue, creator CLI, and full sandbox capability model.
- Structure plots, prefab stage-swap persistence, and blueprint ownership tooling. The 1.0 slice needs only nine authored hub stage swaps; the generic plot system is Wave 1.
- Authoring editors and comprehensive gameplay automation.
- A fully verified build on the pinned `nightly-2026-06-13` toolchain. Build proof is Phase 0 work, not an assumption.

---

## 4. The sixteen-track technology tree

| # | Track | What ships by 1.0 | Player or creator payoff | First phase | Post-1.0 ambition |
|---:|---|---|---|---|---|
| 1 | **Renderer and frame delivery** | Auto-quality presets, dynamic resolution/upscaling tuning, shader warm-up and cache, frame-time budgets, hitch reduction | The first minute feels smooth on real hardware; low-end and handheld reach | 3 | Volumetric weather/water at scale, richer skies, GPU-driven culling where measured |
| 2 | **World streaming and generation** | Streaming benchmarks, landmark/dungeon validation, low-end LOD, realm pipeline hooks, nine authored stage-swap hooks for NPC public works | A world that feels larger without stalling | 3, 6 | Generic plot ownership, structure streaming, skyline stitching, seamless high-speed flight |
| 3 | **Simulation (rtsim + Crown Engine)** | Storm/campaign state persistence, town change summaries, event scheduler, **bounded NPC Kingdoms v1 (Crown Ledger)**, deterministic tests | Towns, storms, crowns, and alliances visibly remember player actions | 6 | Full Crown Engine + Inspector, cross-server simulation federation, full dynasty memory, persistent world arcs |
| 4 | **AI and encounters** | Enemy role families, encounter director, boss state machines, companion AI, debug gizmos, ruler/steward dialogue hooks | Fair, varied fights and viable solo play; launch crowns feel present | 3, 6-7 | Court schedules, envoy NPCs, adaptive tactics, large-scale battlefield AI |
| 5 | **Networking and replication** | Bot-swarm load rig, interest management, snapshot budgets, reconnect, directory/party/friend APIs | Smooth group play and trustworthy server listings | 3, 7 | Cross-server travel and server-mesh experiments |
| 6 | **Accounts and identity** | Amalgam-owned, Veloren-compatible auth; recovery, optional passkeys/MFA, session/device management, rate limits, audit | An Amalgam front door players can trust | 2 | Portable identity across devices; account linking where policy allows |
| 7 | **Social and party services** | Presence, friends, party finder, invites, block/mute, guild/company services | Finding people takes minutes, not forum posts | 7 | Cross-server social graph and community hubs |
| 8 | **Economy, persistence, and ledger** | Server-authoritative inventory/trade/market ledgers, dupe tests, dashboards, backups, save migrations | Fair play and a trustworthy player economy | 5-7 | Kingdom treasury/tax/project ledger (Wave 1+), regional overlays, caravans, economic history |
| 9 | **Content platform and data tooling** | Schema validation, one-command preview, localization/license checks, SBOM | Faster, safer content updates | 0, 3 | Creator data packs, full structure blueprint validation, content parity checks |
| 10 | **Authoring tools and editors** | Quest graph/validator, dungeon validator, event scheduler, balance workbench, localization preview | Content velocity without engine specialists | 4-8 | Kingdom project tools (Wave 1+), visual scripting and no-code creator tools |
| 11 | **Modding and creator platform** | Capability API v1, mod CLI, templates, curated catalogue, server mod manifests | Community-built quests, events, abilities, and UI panels | 9 | API v1.1+ hooks, API v2, open data packs, visual editor, creator support policy |
| 12 | **QA, CI, and release automation** | CI matrix, bot swarm, smoke path, save-migration tests, frame benchmarks, canary/rollback | Releases players can trust | 0-2 | Structure blueprint/stage checks, replay/visual regression, automated gameplay health checks |
| 13 | **Observability and privacy-first telemetry** | Consent-based funnel, crash ingestion, server metrics, economy dashboard, local preview, deletion path | We learn what to fix without exploiting players | 0-2 | Kingdom-history dashboards, transparent health panels, opt-in research panels |
| 14 | **Launcher, packaging, and platform** | Installers, signed updater, Steam Deck-ready UI, opt-in cloud saves, offline single-player | Install and update anywhere without friction | 2, 9 | Companion web/app, console only after Gate 4.5 |
| 15 | **Accessibility and localization tooling** | Full controller journey, captions, colorblind checks, text scaling, pseudo-localization, RTL readiness, contrast/layout automation | More players can play comfortably in their language | 1, 9 | TTS/voice options and one-hand layouts where validated |
| 16 | **Security, trust, and supply chain** | Capability sandbox, admin RBAC, secrets handling, rate limits, audit logs, SBOM/license scan, vulnerability policy | A safe ecosystem for players, creators, and operators | 0, 7, 9 | External security audits and a coordinated disclosure program |

---

## 5. Critical tracks in detail

### 5.1 Renderer, performance, and frame delivery

**Goal:** smooth, readable, distinctive visuals on mainstream hardware and handhelds.

- **Frame-time budgets:** measure CPU game thread, render thread, GPU, and server tick separately on reference scenes. Optimize the biggest spike, not the average.
- **Shader pipeline:** warm shader caches during loading, reduce first-use hitches, and make first launch predictable.
- **Auto-quality:** a one-click "Recommended" mode chooses terrain view distance, shadow, cloud, particle, and upscale settings from a short benchmark; every knob stays available for players who want it.
- **Water, sky, weather:** upgrade water surfaces and underwater visibility for Drowned Meridian, layered sky and cloud readability for Skyreach, blizzard readability for Frostmere, and cave lighting for Hollowroot. Keep VFX under explicit budgets so combat telegraphs stay visible.
- **Structural budgets:** lanterns, banners, storm particles, kingdom structures, and distant realms all get per-scene limits and LODs; "more" must not mean "stutter."
- **Tooling:** an opt-in frame-time overlay for testers, automated benchmark capture on reference hardware, and per-scene budget reports in CI.

**Payoff:** the first 60 seconds feel premium, low-end players stay included, and the art team can add realms without shipping a stutter.

**Player-facing requirements:** 1080p60 Medium on a GTX 1060/RX 580-class GPU; 720p40 on a Steam Deck-class device with the handheld preset; menu <15s and playable <35s on SSD; 1% low frame time tracked, not just averages.

### 5.2 World streaming, generation, and physical structures

**Goal:** a world that feels large, loads predictably, and can change visibly without becoming a performance liability.

- **Streaming benchmarks:** capture chunk load, mesh, LOD, and memory costs at ground, glider, boat, and airship speeds. Fix spikes before adding new traversal speeds.
- **Realm data pipeline:** land, biome, site, landmark, and dungeon metadata validate on commit; content previews run with one command.
- **1.0 stage-swap slice:** nine authored public-works stages (three per launch crown) swap between authored assemblies at fixed hub/mission sites, with state persisted in the Crown Ledger. No plot ownership, player placement, or freeform building in 1.0.
- **Plot and blueprint system for kingdoms (Wave 1+):** surveyed plots, player-placed prefab structures with Foundation -> Frame -> Fit-out -> Open stages, palette/sigil variants, collision and navmesh validation. See [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md) section 4.
- **Lightweight persistence for distant structures (Wave 1+):** store state and prefab references, regenerate physical geometry when a player approaches. Dormant kingdoms stay cheap.
- **Cross-realm skyline:** distant landmark silhouettes and Shard Scars should read from safe viewpoints; no pop-in during the staged vista moments.

**Payoff:** more realms and visible kingdom growth without loading screens or memory blow-outs.

### 5.3 Simulation and the living world

**Goal:** make rtsim's state legible, persistent, and safe to build storms, kingdoms, and campaigns on.

- **Event scheduler:** one service for Realm Storms, Deep Tremors, Starfall, reality storms, seasonal beats, and community events, with preview, start/stop, catch-up windows, and per-server toggles.
- **Living Chronicle:** a structured, server-side event log for notable world and player deeds. Sagas, town notices, kingdom chronicles, and campaign summaries read from it; players control what is shared.
- **Town and kingdom change summaries:** convert simulation state into readable lines ("forge output rose after the storm"; "the crown is raising a granary") rather than raw data.
- **Crown Ledger (1.0) and Crown Engine (Wave 1+):** 1.0 ships a bounded per-crown progress/treasury counter, a three-stage public-works chain, standing, and a "Why?" state. Wave 1 adds needs -> priorities -> projects -> treasury -> standing -> diplomacy -> chronicle with near/active/dormant layers, as specified in [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md). This is new state; rtsim 0.18.0 has no economy or kingdom model. No generative AI rulers; deterministic rules plus authored content.
- **Transactional state:** save/restore/snapshot for campaign, kingdom, and storm state; golden-save migration tests; deterministic simulation tests for event scheduling and reward accounting.
- **Simulation inspector (Wave 1+):** a read-only developer/admin dashboard showing why a site, faction, crown, or event changed; essential for debugging and content tuning.

**Payoff:** storms, crowns, and alliances feel like the world is real, and the team diagnoses living-world bugs instead of guessing.

### 5.4 AI, encounters, and companions

**Goal:** fair, legible enemies; expressive bosses; court NPCs who feel present; a companion system that works for solo players.

- **Enemy role library:** grunts, skirmishers, brutes, artillery, controllers, and elites with shared tuning and readable telegraph language.
- **Encounter director:** composes packs by role and terrain, paces ambushes and retreats, and avoids unfair mixes without clear cues.
- **Boss state machines:** authored phase graphs with clear enter/exit conditions, mechanic previews, practice/replay after first clear, and no unrecoverable states.
- **Companion AI (new work):** player-facing companions are greenfield. Start with one flexible companion archetype, a compact command wheel, revive/leash rules, and scaling that keeps solo dodge-and-read gameplay intact. Do not assume the existing NPC-to-NPC pirate hiring path is a player system.
- **Rulers, stewards, and (Wave 1+) envoys:** 1.0 has ruler and steward dialogue hooks tied to the Crown Ledger; Wave 1+ adds schedules, court behavior, and envoys that reference real kingdom state and standing without inventing facts.
- **Tooling:** debug gizmos, pathfinding visualizers, attack-timing overlays, and replayable encounter logs for designers.

**Payoff:** every death feels fair, every boss teaches something, solo players are not locked out, and courts feel inhabited rather than decorative.

### 5.5 Networking, social, and party infrastructure

**Goal:** finding and playing with people is fast, resilient, and safe.

- **Load rig first:** use the existing bot/swarm client to build repeatable 20-, 100-, and 200+ participant tests for ticks, bandwidth, join storms, and reconnects. Targets come from measured baselines.
- **Reconnect and session recovery:** party membership, ready state, and dungeon progress survive a disconnect; a player who drops can rejoin without punishing the group.
- **Directory and matchmaking:** server directory metadata (tags, language, region, population, playstyle, mod manifest), party-finder queues, friendly lobbies, and ready checks.
- **Interest management and budgets:** keep bandwidth predictable in crowded hubs, co-op bosses, and kingdom capitals; snapshot size and update frequency get budgets.
- **Safety plumbing:** block/mute, report context, rate limits, invite-abuse checks, moderation queue metrics. No silent always-on recording.
- **No netcode rewrite by default:** keep the working transport; improve prediction, interpolation, and server authority only where measurements show pain.

**Payoff:** group play becomes the easiest part of the game to recommend.

### 5.6 Accounts, backend, and services

**Goal:** Amalgam owns the front door without building a microservice empire.

- **Auth and accounts:** deploy a Veloren-compatible Amalgam auth service first; add account recovery, optional passkeys/MFA, session/device management, rate limiting, audit logs, and clear failure messages. Keep upstream account services working and disclosed during transition.
- **Small service set:** start with a few deployables - auth/account API, game servers, website/update/crash intake, and a lightweight social/party/event service. Split further only when load, security, or ownership demands it.
- **Social API:** opt-in presence, friend requests, party/ready state, invite tokens, block/mute sync, guild membership. No global chat surveillance.
- **Economy and kingdom ledger:** server-authoritative item, trade, market, treasury, tax, and project transactions with idempotency keys, audit trails, anti-dupe checks, and a read-only economy dashboard.
- **Reliability:** staging/production separation, automated backups, tested restore, metrics/logs/traces, status page, incident runbooks, and rollback drills. Target a 30-minute rollback and a tested restore every release cycle.
- **Support workflow:** crash/report intake with consent and preview, ticket routing, first-response targets, and links from reports back to the player where practical.

**Payoff:** players get an Amalgam identity, recovery, and social continuity; the team can operate it without a dedicated SRE army.

### 5.7 Content platform, authoring tools, and localization

**Goal:** make new realms, quests, events, kingdoms, items, and structures cheap enough to produce *well*.

- **Schema-first content:** validate items, recipes, abilities, loot tables, quests, events, and realm metadata on every commit; preview diffs before merge. Structure/law schemas arrive in Wave 1.
- **Quest graph and state-machine tooling:** author branches, objectives, rewards, and failure/recovery states once, then test with scripted playthroughs. Existing rtsim quest primitives cover Escort, Slay, and Courier; the authored layer is new work.
- **Realm and dungeon validators (1.0), then structure and plot validators (Wave 1+):** check traversal, spawns, boss checkpoints, reward grants, landmark sightlines, nine 1.0 stage swaps, and later navmesh, stage variants, and plot adjacency before human QA.
- **Event scheduler and balance workbench:** edit storm windows, drop rates, build usage, TTK, and faucet/sink curves in 1.0; kingdom project costs and tax bands join in Wave 1+ against live-like test data.
- **Localization pipeline:** glossary enforcement, pseudo-localization for clipping, font-coverage checks, contextual screenshots for translators, RTL review, and no string concatenation in new UI.
- **Asset trust:** automated license/SBOM checks, credits completeness, and release checks for restricted content.

**Payoff:** content velocity grows without lowering the quality bar, and translators and creators work with real context.

### 5.8 Modding and creator platform

**Goal:** let creators add real value without compromising player safety or game stability.

- **Capability-based API:** keep `veloren:*` compatibility; add `amalgam:*` namespaces for new hooks. Each plugin declares capabilities (commands, entity queries, data packs, UI panels, server events, asset contributions, kingdom queries) in `plugin.toml`.
- **Sandbox discipline:** WASM components get no silent filesystem/network access. Tests prove a plugin without a capability is denied; signed/checksummed packages and server manifests make required mods visible before join.
- **CLI and templates:** `amalgam mod new`, `build`, `test`, `pack`; templates for a quest, event, custom ability, structure pack, and UI panel; hot reload for development.
- **Catalogue and compatibility:** curated index with versions, checksums, screenshots, dependency rules, and compatibility badges; no automatic execution of unsigned native mods.
- **Creator program:** seasonal jams, featured spotlights, documentation, and a compensation/curation policy decided with the monetization plan.

**Payoff:** the community can produce more quests, events, structures, and experiments than any internal team, safely.

### 5.9 QA, CI, and release automation

**Goal:** every release is boring to ship because the checks caught the drama early.

- **CI matrix:** formatting, manifests, unit tests, brand/license checks, client/server builds, save migrations, and packaging on Windows/Linux/macOS. Add the brand checker as a required job from Phase 0.
- **Bot swarm and smoke path:** automated clients log in, join a party, enter a dungeon, complete a trade, found/petition a kingdom (once available), and disconnect while metrics watch for regressions.
- **Performance and visual gates:** reference-scene frame-time capture, shader-warm-up checks, UI layout checks at target resolutions, and controller-only smoke paths.
- **Release channels:** nightly -> beta -> stable, signed artifacts, update manifest verification, canary percentage, rollback playbook, and SBOM per build.
- **Crash and bug intake:** deduplicated crash groups, log preview and consent, first-response targets, and issue links back to the player where practical.

**Payoff:** the live team ships confidently and spends its energy on the game, not firefighting.

### 5.10 Platform, launcher, and updater

**Goal:** install and update Amalgam without a terminal, on every supported platform.

- **Packaging:** Windows installer/portable, Linux Flatpak/AppImage or distro package, macOS app bundle and notarization checklist; desktop entry and AppStream valid.
- **Launcher and updater (new code):** Amalgam launcher with Play, channels, patch notes, server status, account link, and crash-report shortcut. Updater uses signed manifests, resumable downloads, verification, rollback, and delta-friendly packing.
- **Handheld and low-end:** controller-only flow, readable text, 720p40 preset, suspend/resume expectations, optional FPS cap, and battery-friendly background behavior.
- **Cloud saves:** opt-in sync or clear local export/import, conflict resolution that never silently overwrites a world.
- **Install-to-character path:** under five minutes on broadband without a terminal or wiki.

**Payoff:** the front door feels finished, and updates do not break trust.

### 5.11 Accessibility, localization, and reach

**Goal:** more people can play comfortably, in their language, on their hardware and input device.

- **Controller-first flow:** every core task works from launcher to trade/kingdom screens; on-screen glyphs follow the active device.
- **Visual accessibility:** text scaling, UI scale, high contrast, colorblind palettes with shape/pattern cues, reduced motion, screen-shake and flash intensity sliders, captions for important sounds and music cues.
- **Input accessibility:** full remapping for keyboard, mouse, and controller; consistent hold/toggle; aim and difficulty assists; future one-hand schemes.
- **Localization quality:** pseudo-localization and clipping detection in CI, contextual translator screenshots, font coverage, RTL review where applicable, and launch-locale QA.
- **Low-end/handheld:** one-click preset, FPS cap, memory target, readable Deck-sized UI, and benchmark scene in CI.
- **Statement and audit:** publish an accessibility statement after an external-style audit; keep known limitations visible.

**Payoff:** accessibility is not a post-launch patch; it widens the audience from day one.

### 5.12 Security, privacy, and trust

**Goal:** protect players, creators, and operators without invasive surveillance or kernel tricks.

- **Admin RBAC and audit logs:** least-privilege roles, scoped tokens, audit trails for bans, item grants, economy actions, and kingdom admin overrides.
- **Supply chain:** dependency review, license/SBOM generation, secret scanning, and a vulnerability response policy.
- **Player privacy:** data minimization, consent, local preview, deletion path, and no sale of player data. Sagas and presence are opt-in.
- **Moderation integrity:** report queues, context capture, appeals, and staff training; competitive servers publish their moderation and anti-cheat policies.
- **No kernel-level anti-cheat, no always-online single-player, no invasive DRM.**

**Payoff:** trust becomes a competitive advantage and an operational habit.

---

## 6. Technology delivery by phase

| Phase | Technology deliverables | Gate evidence |
|---|---|---|
| 0 - Foundation and Trust | Pinned toolchain, clean build, baseline CI, content/license/SBOM checks, telemetry/privacy spec, neutral working hosts | Build logs, brand check, audit CSV, privacy draft |
| 1 - Identity and First Contact | i18n checks, link centralization, first-run instrumentation spec, controller glyph/default settings audit | Brand check, comprehension test, missing-key report |
| 2 - Build, Package, Own the Front Door | Release pipeline, installers, launcher/updater v1, auth/site, crash intake, server kit, backups/runbooks | Fresh-VM install under five minutes; restore drill; release check |
| 3 - The 60-Second Hook | Combat regression tests, frame benchmark scene, input/gamepad plumbing, performance budgets, opt-in combat summary | Reference performance pass; first-fight and responsiveness gates |
| 4 - The First 30 Minutes | Onboarding funnel, save-safe triggers, clean-playtest preset, tutorial reset/recovery | Funnel numbers; comprehension and second-goal gates |
| Gate 4.5 | Slice analytics baseline, costed capacity plan, tech-debt register, 1.0 benchmark baseline, kingdom feasibility spike | Signed go/rescope; per-discipline budgets |
| 5 - The 20-Hour Obsession | Seamcraft server model and deterministic previews, inventory validation and dupe tests, economy dashboard, build telemetry | Build-diversity, economy-band, zero-critical-dupe gates |
| 6 - The World Worth Loving | Landmark/dungeon validators, storm scheduler, town change summaries, **bounded NPC Kingdoms v1 (Crown Ledger + 9 stage swaps)**, expedition persistence, map/photo tools | Storm participation; favorite-place, return-intent, crown-clarity, and 3-crown/9-stage save/load gates |
| 7 - Better Together | Presence/friends, party finder, server directory, trade/market ledger, moderation queues, swarm load tests | Three-minute grouping; 100-bot soak; trade safety |
| 8 - The Shattered Realms | Saga event stream, authored-quest tooling, codex pipeline, adaptive audio state, localized narrative assets | Act I completion; Saga share; soundtrack and lore tests |
| 9 - Reach, Polish, Creators | Accessibility/caption/pseudo-localization checks, auto-quality and handheld mode, creator API v1 + CLI + catalogue, operator kit | Controller-only full flow; accessibility audit; three real mods |
| 10 - Alpha, Beta, 1.0, Living Game | Feature flags, canary and rollback, live dashboards, incident runbooks, wave capacity gates, mod compatibility matrix | Launch metrics; first two live chapters shipped healthy |

**Wave delivery:** Wave 1 adds guild/presence extensions, hot reload, weather-front scheduler, cave/ice streaming, player-kingdom service, structure plot system, and creator API v1.1. Wave 2 adds water/sailing, sky/airships, full diplomacy/war services, tier-4 wonders, kingdom mod hooks, and 8-12 player raid tooling. Wave 3 adds reality-rule modifiers, cross-realm expeditions, dynasty memory, and server-mesh research. All wave tech is costed in the wave business case.

---

## 7. Technology metrics and service levels

| Area | Metric | Gate target | Stretch target | Measured |
|---|---|---|---|---|
| Reliability | Crash-free sessions | ≥99.0% at open beta/1.0 | ≥99.5% | Continuous after Phase 2 |
| Client performance | 1080p Medium on reference GPU | 60 fps target scene, 1% low within budget | 1% low close to target with headroom | Phase 3 and every release |
| Handheld | 720p low preset on Deck-class device | 40 fps target scene for 30 minutes | Stable 40 fps with suspend/resume | Phase 9 |
| Loading | Main menu / playable on SSD | <15s / <35s | <10s / <25s | Phase 3 benchmark scene |
| Server load | 100-client overworld/dungeon soak | No tick overrun >1% at target view distance; no >250 ms stalls | 200 clients with the same health | Phase 7 and waves |
| Kingdom simulation (1.0 v1) | 3 crowns + 9 public-works stages | Clean save/load and trivial measured tick cost | No measurable tick increase | Phase 6 |
| Kingdom simulation (full engine) | Wave 1: 5 crowns + 3 charters + 100 structures per server; Wave 2-3 stress: 30 active polities + 100 structures across the cluster | Within server tick budget in the test scenario; save/load clean | 50 polities with headroom | Wave 1 and Wave 2-3 |
| Join flow | Click-to-in-world, warm client, valid account | p95 <15s | p95 <8s | Phase 7 |
| Auth | Valid login success | ≥99.0% | ≥99.5% | Phase 2 onward |
| Updates | Successful uninterrupted updates | ≥98% | ≥99% | Phase 2/10 |
| Content safety | Unvalidated asset or schema error merged | 0 | 0 | Every commit from Phase 0 |
| Moderation | First staff response during staffed hours | <24 hours | <4 hours | Phase 7/10 |
| Creator sandbox | Capability-denial tests | 100% pass | 100% plus external audit | Phase 9 |
| Release rollback | Time to restore previous stable build | <30 minutes | <10 minutes | Phase 10 |
| Privacy | Telemetry events with documented purpose and deletion path | 100% | 100% plus transparent research panels | Phase 0 onward |

**How targets are set:** Gate 4.5 records real baselines for frame time, load time, tick time, join latency, and server memory on reference hardware. Gates above are the minimum; a target proven unrealistic is revised with evidence, never quietly ignored.

---

## 8. Technology moonshots (post-1.0)

1. **Server mesh and cross-realm travel.** One persistent social world across multiple game servers, with instanced dungeons and cross-realm party play. Needs mature directory, identity, economy ledger, and load data first.
2. **Simulation federation.** Let rtsim campaigns, kingdoms, and storms span connected servers and influence shared world events without a single central bottleneck.
3. **Replay, theater, and creator camera tools.** Saveable clips, photo stories, and cinematic camera paths for community storytellers; privacy controls on who can record whom.
4. **Visual quest and event editor.** A no-code graph editor for creators that compiles to the same validated content schemas the core team uses.
5. **Evolving weather fronts and fracture phenomena.** Storms that cross Shard Scars, change resources and trade routes, and leave visible, persistent scars in the world.
6. **Web chronicle and companion app.** Read Sagas, server status, campaign progress, kingdom chronicles, and patch news away from the game; opt-in and read-only by default.
7. **Accessibility expansion.** Validated text-to-speech for chat and key menus, one-hand control schemes, and deeper difficulty personalization.
8. **Dynamic kingdom federation.** Shared chronicles, inter-server diplomacy, and joint wonder projects without merging every server into one shard.

Every moonshot needs a funded design doc, a technical sponsor, a measurable player outcome, and a kill criterion. Being on this list is not a commitment.

---

## 9. What we will not build

- No engine or renderer rewrite. Upgrade measured bottlenecks and keep the working game.
- No microservice explosion. Split services only when load, security, or ownership requires it.
- No blockchain, tokens, NFTs, or play-to-earn economies.
- No kernel-level anti-cheat, always-online single-player, or invasive DRM.
- No generative AI content factory as a substitute for authored quests, art, voices, or music; human-authored content with clear provenance remains the rule.
- No generative-AI-run kingdom rulers; deterministic rules plus authored tone.
- No silent auto-download of mods or execution of unsigned native code.
- No console port, cloud-streaming service, or esports platform before Gate 4.5 and the first-hour gates are green.
- No telemetry without consent, no sale of player data, and no dark-pattern analytics.
- No second account system before the Amalgam-owned compatible auth path is stable and proven.

---

## 10. Risk register and delivery hygiene

| Risk | Impact | Probability | Mitigation |
|---|---|---|---|
| Upstream Veloren changes collide with rebrand or feature branches | High | High | Keep rebrand hunks small, merge upstream on cadence, checker after every merge, compatibility layer isolated |
| Performance regressions from new realms, VFX, structures, or UI | High | High | Reference-scene benchmarks in CI/nightly, per-scene budgets, auto-quality, low-end gate at Phase 9 |
| Schema or save migrations corrupt worlds | High | Medium | Versioned data, migration tests with golden saves, backups, staged rollouts, rollback drill |
| Service outage or data loss during alpha/beta | High | Medium | Managed hosting, automated backups, tested restore, status page, incident runbooks, second region only after demand |
| Creator API sandbox escape or malicious mod | High | Medium | Capability-based WASM permissions, sandbox tests, checksums, curation, kill switch, disclosure policy |
| Telemetry or Saga sharing leaks player data | High | Medium | Data minimization, opt-in, local preview, deletion path, privacy review before launch |
| Kingdom simulation overloads or destabilizes worlds | High | Medium | Layered LOD ticks, benchmark scenario, project caps, dormant catch-up rules, feature flags, rollback |
| Tooling scope distracts from game feel | Medium | High | Tools earn their place through measured content velocity; Gate 4.5 and phase metrics decide priority |
| Dependency or supply-chain vulnerability | Medium | Medium | SBOM, dependency review, patching cadence, least-privilege build credentials |
| Server operator overload after launch | Medium | High | One-command kit, admin dashboard, scheduled backups, documentation, community operator program |
| Moderation queue grows faster than staff | High | Medium | Report triage, automod tuning, clear escalation, staffed alpha, least-privilege community moderators |
| Technical debt accumulates in rebrand-adjacent modules | Medium | High | Quarterly tech-debt review, explicit owner in Gate 4.5 capacity plan, delete dead experiments |

**Tech-debt rule:** every phase leaves the codebase at least as diagnosable as it found it. New systems need tests, a metric, and documentation; abandoned flags and one-off scripts are removed at the end of the phase that created them.

**Upstream sync rule:** rebrand changes stay in named files and small hunks; feature branches merge upstream Veloren on a fixed cadence; the brand checker and license audit run after every merge. A feature that makes future upstream merges impossible needs a very good reason.

---

## 11. Closing standard

The best technology is the technology players forget about: the frame that does not hitch, the join that just works, the storm that changes the town, the ruler who remembers what you did, the mod that appears with one click, and the update that finishes before the kettle boils.

Build the benchmarks before the boasts. Make the first 60 seconds sing. Give the simulation a memory. Give creators a safe door. Then scale the world - one measured, tested, reversible step at a time.
