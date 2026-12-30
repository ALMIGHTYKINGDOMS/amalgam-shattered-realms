# Amalgam: The Shattered Realms - RPG remake blueprint

**Whole-game audit and the full list of what to add or upgrade to become an upgraded RPG fantasy remake of Minecraft.**

**Date:** 2026-12-30
**Baseline:** HEAD `bf22e92` (Veloren 0.18.0 source snapshot plus the Amalgam brand, UI theme, account service, and website)
**Companions:** [GAME_AUDIT_AND_PLAN.md](GAME_AUDIT_AND_PLAN.md) (release gates and evidence), [GAME_VISION.md](GAME_VISION.md) (phases 0-10 and signature systems), [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md) (nine realms), [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md) (Crowns & Charters), [TECH_ROADMAP.md](TECH_ROADMAP.md), [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md) (extra features), [IMPROVEMENTS.md](IMPROVEMENTS.md) (services and website), [ROADMAP.md](ROADMAP.md) (rebrand gates).

This document answers one question: **if Amalgam is going to be an upgraded RPG fantasy remake of Minecraft, what is missing today and what exactly should we add or upgrade?** It does not replace the other plans. It audits the game through that lens and turns the gap into one prioritized list.

---

## 0. The target in one paragraph

Minecraft is loved for five verbs: **explore, gather, build, craft, share**. It has almost no story, no classes, no quests, no living world, and thin combat. An *upgraded RPG fantasy remake* keeps those five verbs at full strength and wraps them in what Minecraft lacks: a real setting, classes and builds, authored quests and story, dungeon bosses, meaningful loot, factions and towns that react, and a world that remembers what players did.

Amalgam already has most of the RPG half (a living simulation, 10 dungeons, six weapon families, skill trees, 1,312 items, rtsim towns and factions). Its hole is the sandbox half. Players cannot place blocks in normal play, cannot dig into the terrain, cannot farm crops, and have no survival rules. Those are the core of Minecraft and the core of the "remake" part of the request.

**One-line thesis:** *Minecraft's freedom, plus an RPG's story, classes, dungeons, and living world, in Amalgam's own shattered-realms setting.*

**IP rule:** take the genre promise, not Minecraft's property. No Minecraft names, textures, sounds, recipes, logos, or copied systems in marketing or assets. "Minecraft" is not part of the product name or store copy. Original names for every system (for example **Seamworks**, not "redstone").

---

## 1. How this audit was done

Measured on 2026-12-30 from the code, assets, and checks at HEAD `bf22e92`.

| Area | Measured fact | Evidence |
|---|---|---|
| Workspace | 26 crates (including `services/amalgam-auth`); about 1,018 `.rs` files across the seven core crates, and about 317,000 lines in `common`, `rtsim`, `server`, and `voxygen` | `Cargo.toml`, file count |
| Build | `cargo check --workspace --bins` passes; debug client/server binaries link; `cargo check --bin veloren-voxygen` passes with the UI theme | cargo, 2026-12-30 |
| Run proof | Release client opened its 1920x1080 title window on 2026-12-30 (title, key art, notice, main buttons seen; a system prompt hid the centre); no join test recorded | partly run |
| Brand and UI | Brand check 159 pass / 0 fail (development), 170 pass / 0 fail (release); website check 550 / 0; 33 restyled UI widgets; HUD and menu palette owned by `voxygen/src/ui/brand.rs` | checks |
| Voxel world | 18 `BlockKind` values (`Air`, `Water`, `Rock`, `WeakRock`, `Lava`, `GlowingRock`, `GlowingWeakRock`, `Grass`, `Snow`, `ArtSnow`, `Earth`, `Sand`, `Wood`, `Leaves`, `GlowingMushroom`, `Ice`, `ArtLeaves`, `Misc`); each block stores a kind plus 3 data bytes (RGB color for filled blocks, sprite ID for non-filled blocks) | `common/src/terrain/block.rs` |
| Block editing | Admin-only build mode: `/build` toggles it, `/permit_build` grants a bounded box; primary removes a block, secondary places the selected block; roll copies the targeted block. Changes persist only with the experimental terrain-persistence flag | `voxygen/src/session/mod.rs`, `server/src/sys/msg/in_game.rs`, `server/src/terrain_persistence.rs` |
| Biomes | 11 real biomes plus `Void`: Lake, Grassland, Ocean, Mountain, Snowland, Desert, Swamp, Jungle, Forest, Savannah, Taiga | `common/src/terrain/biome.rs` |
| Sites | 10 dungeon kinds (Gnarling, Adlet, Haniwa, SeaChapel, Terracotta, Cultist, Sahagin, Myrmidon, VampireCastle, DwarvenMine); 5 settlement kinds (Default, CliffTown, DesertCity, SavannahTown, CoastalTown); extras in `SiteKind` (Citadel, GiantTree, PirateHideout, JungleRuin, RockCircle, TrollCave, Camp, GliderCourse, Bridges) | `common/src/terrain/site.rs`, `world/src/site/mod.rs` |
| Creatures | 165 wild, 85 dungeon, 14 village, 8 world, 13 calendar, 16 spot entity files | `assets/common/entity` |
| Items and abilities | 1,312 item files (447 armor, 43 weapons, 60 modular parts, 68 crafting ingredients, 32 minerals, 36 food, 36 recipe items); 612 ability files; 245 loot tables | `assets/common` |
| Skills | 6 live weapon families (sword, axe, hammer, bow, staff, sceptre); 4 unfinished `ToolKind` families (dagger, shield, spear, blowgun); tools: pick, farming, shovel, instrument, throwable; 43 skill files; about 115 skill entries in the skill-group manifest; presets rank 1-5 | `common/src/comp/inventory/item/tool.rs`, `assets/common/skill_trees` |
| Crafting | 36 recipe items plus the modular component recipe book; crafting stations are world sprites (Crafting Bench, Forge, Cauldron; also Anvil, Loom, Spinning Wheel, Tanning Rack, Repair Bench, Dismantling Bench) | `voxygen/src/hud/crafting.rs`, `assets/common/items/recipes` |
| Quests | `rtsim` has 3 quest kinds only: Escort, Slay, Courier (with message/deliver variants); quest HUD is 383 lines (diary is 3,271, crafting 2,447) | `rtsim/src/data/quest.rs` |
| NPC simulation | rtsim has factions, actors, professions, trades, sentiment, reports, resource depletion, NPC migration and sleep schedules, travelling traders, airships; no hunger, thirst, seasons, guilds, market, or claims in code | `rtsim/src`, `common/src` |
| Interaction systems | Player trade exists; pets (tameable: low, small, and medium quadrupeds except a few large species, medium birds, and crustaceans); mounts; gliders (17); boats and airships; instruments; two-way NPC conversation | `common/src/comp`, `assets/common` |
| UI surfaces | Main-menu screens (login, servers, world selector, connecting, credentials, credits, disclaimer), character selection, server info; HUD modules for bag, buffs, chat, crafting, diary, group, hotbar, map, minimap, quest, skillbar, social, trade, tutorial, subtitles; 11 settings tabs | `voxygen/src/menu`, `voxygen/src/hud`, `voxygen/src/settings` |
| Services | Own account service passes 19 tests; website live on Cloudflare Worker; GitHub Actions run #3 success; auth and game server not hosted; no Discord app; no launcher or updater | [IMPROVEMENTS.md](IMPROVEMENTS.md) |
| Assets | Audit has 668 rows, all documented: 0 uncredited music files, 0 noncommercial models; 3 NC models replaced with CC0/GPL originals and 8 tracks replaced with CC0 placeholders (2026-12-30) | `ASSET_AUDIT.csv` |

---

## 2. Minecraft-pillar scorecard

Grades: **Strong** = good base, polish only; **Partial** = exists but thin or unconnected; **Weak** = token code only; **Missing** = nothing usable; **Strong base, weak display** = the simulation exists but players cannot see it.

| # | Pillar of a Minecraft-style RPG remake | What Amalgam has today | Grade |
|---|---|---|---|
| 1 | **Voxel world to explore** | Procedural 11-biome world, caves, rivers, erosion, day/night, weather, paragliding, mounts, airships, boats, 10 dungeon kinds, 5 town kinds, ruins and camps | **Strong** |
| 2 | **Mining and gathering** | Collectible sprites (ores, gems, plants, food) with tool requirements; 32 mineral items; logs; pick ability; **but no digging into terrain blocks and no block drops** | **Partial** |
| 3 | **Building and creativity** | Build mode exists but is **admin-only**, places a single generic block or a copied block, and is **not persistent by default**; no block items, no palette UI, no creative mode | **Weak** |
| 4 | **Crafting and itemization** | 36 recipe items, modular weapon recipes, 245 loot tables, salvage, repair, quality colors, stations in the world; no recipe discovery, no affixes or set bonuses, no craft-from-storage | **Partial** |
| 5 | **Survival rules** | None: no hunger, thirst, temperature, or seasons in code; food only heals; beds and campfires set spawn | **Missing** |
| 6 | **Farming and animals** | Crop and food sprites exist (wheat, corn, carrot, tomato, lettuce, radish, turnip, pumpkin, flax, cotton) and a Farming tool kind; **no planting or growth loop**. Taming covers low, small, and medium quadrupeds (except four large species), medium birds, and crustaceans; no breeding | **Weak** |
| 7 | **Exploration and structures** | 10 dungeons with bosses, 5 towns, camps, ruins, giant tree, pirate hideout, rock circle, troll cave, glider courses, airship docks, taverns, market stands | **Strong** |
| 8 | **RPG progression** | Weapon skill trees (about 115 nodes) with ranks, weapon unlocks, climb and swim skills; no classes, no character level, no attributes, no respec screen, no loadouts | **Partial** |
| 9 | **Story, quests, and dialogue** | Three procedural quest kinds; two-way NPC conversation; diary and tutorial; **no authored quest, no main story, no dialogue choices** | **Weak** |
| 10 | **Combat and bosses** | Six live weapon families with deep trees, poise, energy, combos, rolls, parry; staff and sceptre magic; 250 creature files; dungeon bosses; combat AI aims well | **Partial** (strong base) |
| 11 | **Living world** | rtsim factions, professions, sentiment, resource depletion, travelling traders, NPC schedules, migration, reports; mostly hidden from players | **Strong base, weak display** |
| 12 | **Multiplayer and social** | Working multiplayer client/server, groups, invites, party chat, trade, social panel; **no guilds, no group finder, no server directory in the client, no hosted server** | **Partial** |
| 13 | **Sharing and creation** | Plugin WIT interface with 2 examples; no creative mode, no blueprint sharing, no mod catalog, no photo mode | **Weak** |
| 14 | **Onboarding and UX** | Tutorial system (949 lines), contextual hints, 11 settings tabs, controller support, subtitles, persistent HUD modules; no guided starter story, small quest tracker | **Partial** |
| 15 | **Identity, art, and audio** | New crystal emblem, key art, menu backdrop, 33 themed UI widgets, ink/amber/teal palette; most 3D models and item art are still upstream Veloren; all soundtrack files have recorded licenses (72 credited, 8 CC0 placeholders; 2026-12-30) | **Partial** |
| 16 | **Endgame and live cadence** | Repeatable dungeons, holiday calendar entities (Christmas, Easter, Halloween, April Fools); no raids, no seasons, no world bosses, no seasonal arcs, no live ops | **Weak** |

**Verdict:** Amalgam is ahead of a Minecraft-style game on combat, simulation, and world generation. It is far behind on sandbox agency: building, digging, farming, survival rules, and creative play. The shortest path to "upgraded RPG fantasy remake of Minecraft" is (a) make the sandbox half real and persistent, and (b) connect the RPG half (classes, story, quests, Seamcraft) to it so each feeds the other.

---

## 3. The master list: what to add or upgrade

**Priority:** **P0** = needed before the game can honestly call itself an upgraded RPG remake of Minecraft; **P1** = strongly needed for 1.0; **P2** = later wave or post-launch.
**Size** = core person-days for design, code, content, and QA (art, audio, and localization are extra): **S** 1-4, **M** 5-14, **L** 15-34, **XL** 35+.
**"Now"** states what exists in the repository today, so no item is built on a guess.

### A. The sandbox half: blocks, mining, building, farming, survival

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| A1 | **Survival block building** | Place and remove blocks anywhere in normal play, with real materials from the inventory. Changes save with the world. The server checks every edit and permission areas protect servers. | Admin-only `/build` and `/permit_build`; client places a white `BlockKind::Misc` or a copied block; persistence is an experimental flag | P0 | XL |
| A2 | **Block catalog and building items** | Turn block kinds and the existing sprite library (doors, chests, lamps, benches, tables, station sprites) into craftable items with icons, tooltips, and drop-back. | 18 block kinds, rich sprite system, station and furniture sprites exist; no item-to-block path | P0 | L |
| A3 | **Real mining and tool tiers** | Pickaxes break rock, earth, sand, ice, and ore veins and drop blocks and materials; tiers gate harder rock; caves get deeper strata. | Mining only collects sprites with `mine_tool` (pick for weak rock and ice); terrain blocks cannot be removed outside build mode | P0 | L |
| A4 | **Building tools** | Ghost preview with rotation, block palette with search, undo and redo, area fill, copy and paste blueprints for permitted builders, symmetry mode in creative. | A build ghost and pick-block on roll exist; nothing else | P1 | M |
| A5 | **Creative mode and private worlds** | World presets (survival, creative, flat, hardcore), fly and instant build, infinite palette; private worlds with invite codes and cloud saves. | World creation and singleplayer/multiplayer exist; no modes or private worlds | P1 | L |
| A6 | **Survival ruleset (optional per world)** | Hunger with cooked-food tiers, temperature and shelter, sleep, and hooks into seasons (seasons are owned by G5). Can be switched off for calm sandbox servers. | No hunger, thirst, or temperature in code; food heals; beds and campfires set spawn | P0 | L |
| A7 | **Farming and agriculture** | Till soil, plant seeds, watch crops grow through stages with time and season, irrigate, harvest and cook. Crop sprites already exist for wheat, corn, carrot, tomato, lettuce, radish, turnip, pumpkin, flax, and cotton. | Farming tool kind and a basic ability exist; crop sprites exist; no planting or growth loop | P0 | M |
| A8 | **Husbandry, breeding, and pet utility** | Breed tamed animals with inherited traits, add pet utility (light, carry, revive, find), stable care, and work toward more tameable species (large beasts and humanoids). | Collar taming covers low, small, and medium quadrupeds (except Catoblepas, Mammoth, Elephant, Hirdrasil), medium birds, and crustaceans; pets follow, sit, and attack; mounts exist | P1 | M |
| A9 | **Seamworks (contraptions)** | Original seam-tech logic: conduits, switches, pressure plates, gates, lifts, lamps, and later sorters. A creative toybox with puzzle and base-building uses. | Doors, chests, and some sprite interactions exist; no player logic layer | P2 | XL |
| A10 | **Decoration and furniture** | Placeable chairs, tables, beds, lamps, signs, rugs, banners, statues; sitting, sleeping, reading, and storage interactions. | Many sprites and sit-able sprites exist; no item or placement flow | P1 | M |
| A11 | **More biomes and terrain features** | Grow from 11 biomes to about 18 with strong silhouettes and a mechanic each; deeper cave layers; floating shard islands that fit the setting. Use [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md) realms as the content source. | 11 biomes, caves, rivers, erosion; 10 dungeon kinds | P1/P2 | XL |
| A12 | **Ruins, camps, and landmark density** | Scatter visible ruins, shrines, watchtowers, camps, and wrecks with encounters, loot, and lore so the world is worth walking through. | `SiteKind` already names Citadel, GiantTree, PirateHideout, JungleRuin, RockCircle, TrollCave, Camp, GliderCourse, and Bridges; Citadel, GiantTree, and GliderCourse already generate in the world (`world/src/civ/mod.rs`); most are rare | P1 | L |
| A13 | **Liquids, buckets, and irrigation** | Water and lava buckets, placing and moving fluids, dams, and irrigation channels that feed farms. | Water and lava are block kinds with fluid dynamics; no bucket item or player fluid placement | P1 | M |
| A14 | **World seeds and generation options** | See, copy, and enter a world seed; sliders for world size, day length, biome and structure density; share seeds with friends. | Multiple singleplayer worlds, a map-generation UI, and a day-duration slider exist; no seed input or sharing | P1 | S |
| A15 | **Fishing and water life** | Rod, fish species by biome, fishing spots, cooking, and collection goals. | An NPC Fisher profession exists in rtsim; no fish items or player fishing code | P2 | M |
| A16 | **Death, respawn, and recovery** | Grave marker or corpse that holds your items, keep-inventory world option, a clear death summary, and a quick return path. | Humanoid downed state, durability loss on death, bed and campfire spawn; no corpse recovery or keep-inventory option | P1 | M |

### B. RPG core: classes, progression, identity

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| B1 | **Callings (classes)** | Pick one of six callings at creation or in the first hour, each with a starting tree, a passive, a signature ability, and a calling quest. Suggested set: **Seamknight** (sword and hammer), **Shadeblade** (dagger and bow, agile), **Runecaster** (staff and sceptre), **Warden** (heavy armor, shields, group guard), **Songcaller** (instruments and support), **Realmstalker** (bow, taming, tracking). Callings guide builds; Seamcraft later lets players mix. | No classes; any character can unlock any weapon tree | P0 | L |
| B2 | **Character progression** | Clear XP and milestone unlocks, small attribute choices, and visible growth that is horizontal more than a stat treadmill. | Weapon skill trees, ranks 1-5, skill unlocks; no character level or attributes | P0 | M |
| B3 | **Respec, loadouts, and build codes** | Free respec in town, saved gear and skill loadouts, shareable build codes. | Preset files only (`assets/common/skillset/preset`); no screen or respec | P1 | M |
| B4 | **Player professions** | Player-facing gathering and crafting professions (miner, logger, farmer, cook, smith, alchemist, tailor, fisher) with perks, titles, and better recipes. rtsim teaches the economy model already. | Professions exist only for NPCs and the economy | P1 | L |
| B5 | **Seamcraft v1 (signature)** | Seamforge station: fuse two items with a realm shard, choose one trait from each, preview stable and overcharge results, server-validated, visible seam on the item. | Rules core plus data/server layer: six traits, previews, `SeamState` saved on items, `seam_traits` on 7 starter weapons, inventory fusion at an Anvil (`CraftEvent::SeamFuse`, 16 seam tests), tooltip lines, and a Seamcraft tab in the crafting window (not yet tested in play); no dedicated Seamforge station or stat effects yet | P0 | L |
| B6 | **Standing and reputation** | Standing tracks with factions, crowns, and realms that unlock vendors, quests, titles, and cosmetics; crimes and help both count. | rtsim sentiment exists for NPCs and crimes; no player-facing standing or rewards | P1 | M |
| B7 | **Deeds and Sagas** | A verified deed log and a character chronicle page: first boss, hardest clear, seam discovery, town saved; NPCs can mention deeds. | Tutorial events and diary exist; no deed stream or chronicle | P1 | L |

### C. Combat, weapons, and magic

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| C1 | **Combat feel pass** | Input buffering, hit stop, directional hit feedback, readable enemy wind-ups, stagger tuning, camera-shake slider, layered hit sounds. The cheapest way to feel different from upstream. | Base Veloren combat; no tuning pass recorded | P0 | M |
| C2 | **Weapon identity pass** | Each of the six live families gets a clear role, a unique mechanic, and a mastery moment, with animation and sound polish. | Six live families with deep trees; no identity pass recorded | P0 | L |
| C3 | **Magic schools and utility spells** | Readable spell families for staff and sceptre (fire, frost, storm, rune), tomes found in the world, utility spells such as light, ward, blink, and water walking. | Staff and sceptre abilities exist among 612 ability files; no school structure or tomes | P1 | L |
| C4 | **Enemy roles and encounter director** | Grunt, skirmisher, brute, artillery, controller, and elite packs that mix by biome and dungeon; terrain-aware placement and a shared telegraph language. | 165 wild and 85 dungeon creature files; rtsim spawns; most encounters are single creatures | P1 | L |
| C5 | **Boss standards and boss roster** | Every dungeon boss teaches one mechanic, has clear phases and fair recovery windows, and drops something memorable; add 4-6 new bosses. | 10 dungeon kinds each with a boss (Gnarling Chieftain, Forgemaster, Vampire Castle, and others) | P1 | L |
| C6 | **Status effects, elements, resistances** | Clear buff and debuff icons with timers, elemental damage and resistance gear, simple combos (wet then frost, burning then wind). | Buff system exists (burning, freezing, and others); no resistance depth | P1 | M |
| C7 | **Mounted, aerial, and naval play** | Mounted combat polish, glider courses and time trials (site kind exists), airship and boat travel, flying-mount pass. | Mounts, gliders, boats, airships, and a GliderCourse site exist | P2 | M |
| C8 | **PvP: duels, arenas, battlegrounds** | Normalized duels, opt-in flagging, arena modes in the existing desert-city arena, seasonal cosmetic titles only. | Arena building with friendly-fire auras; no structured PvP | P2 | L |
| C9 | **Difficulty options and combat accessibility** | World difficulty, damage-tuning settings, colorblind-safe telegraph shapes, damage-number toggle, motion reduction. | 11 settings tabs; accessibility tab exists; no difficulty options | P1 | M |
| C10 | **Training grounds and combat log** | Practice dummies, telegraph drills, damage and heal meter, boss replay after first clear. | None | P1 | S |
| C11 | **Four new weapon families** | Promote **Dagger**, **Spear**, **Shield**, and **Blowgun** from `ToolKind` variants to full families with movesets, items, and balance, one per post-launch wave. | Dagger, Shield, Spear, Blowgun exist only as `ToolKind` variants | P1/P2 | L each |

### D. Loot, items, crafting, and economy

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| D1 | **Loot 2.0** | Rarities, useful affixes, behaviour-changing set bonuses, unique boss drops, a wishlist with drop sources, and smart drops for your calling. | 245 loot tables, quality colors, 60 modular parts; the 4 `boss_drops` files are potion, flask, and lantern tables, not unique chase items | P0/P1 | L |
| D2 | **Crafting 2.0** | Craft from storage, recipe discovery and pinning, crafting queue, quality tiers, station upgrades, clear salvage preview. | Recipe book, Craft All, salvage, quality ratings, station sprites (Crafting Bench, Forge, Cauldron) | P1 | M |
| D3 | **Material tiers and refining** | Clear ore to ingot to alloy chains, refined wood, cloth, and leather, cut gems; every region and tier feeds crafting. | 68 crafting ingredients, 32 minerals, 6 logs, existing recipes | P1 | M |
| D4 | **Player market and shops** | Consignment board or stall rentals at market stands, regional prices driven by rtsim, sales history, safe trade upgrades. | Player-to-player trade, village shops, rtsim economy, market-stand sprites; no player market or auction house | P1 | L |
| D5 | **Storage and bags** | Placeable chests with shared access permissions, an account stash, craft-from-stash, search and sort. | 36-slot default inventory, bags, loot chests as world sprites; no player storage | P0 with A1 | M |
| D6 | **Transmog, dyes, and wardrobe** | Cosmetic appearance layer and dyes; every look shows where it was earned. | Block and item color support exists; no wardrobe | P2 | M |
| D7 | **Food, cooking, and buffs** | Timed, readable food buffs, ingredient tiers, group banquets, a cooking profession path. | 36 food items, potions, cooking stations, food heals | P1 | M |
| D8 | **Collections and codex** | Track weapons, armor, relics, and realm finds; small cosmetic rewards for completion. | None | P2 | M |

### E. Quests, story, and narrative

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| E1 | **Authored main campaign (Acts I-III)** | A 4-6 hour Act I in the starter realm and a full three-act arc: gather realm shards, pick a crown or a Seam path, face the force that broke the world. Uses mining, building, crafting, and Seamcraft as story verbs. | No authored quest layer | P0 | XL |
| E2 | **Quest system upgrade** | Objective types beyond kill and deliver: gather, craft, build, discover, dungeon clear, escort, solve; quest chains, branching rewards, HUD tracker, map pins. | rtsim Escort, Slay, Courier only; quest HUD 383 lines | P0 | L |
| E3 | **Dialogue trees** | Branching conversations with standing and calling checks, vendors with character, rumor and direction options. | Two-way NPC conversation (0.18), linear | P1 | L |
| E4 | **Side quests and dynamic events** | 30-50 authored side quests and 20 dynamic events plus rtsim-generated tasks that surface in the HUD; treasure maps and rumor chains. | Procedural rtsim quests and events only | P1 | L |
| E5 | **Lore and discovery** | A lore bible, in-game books, murals, relics, and environmental story inside dungeons; a codex that fills in as you explore. | Item flavor text only | P1 | M |
| E6 | **Companions and hirelings** | Short-lived hirelings exist; add one companion per realm with a personal arc and a gameplay role. | NPCs can be hired for a short time | P1 | L |
| E7 | **Guided starter chain** | A 30-minute guided arc with a named mentor, a staged vista, and one lesson each for move, fight, craft, build, and fuse. | Tutorial system (949 lines) with contextual events; no authored chain | P0 | M |
| E8 | **Realmfall chapters** | 6-8 week free story beats that ripple through towns and storms. | None | P2 | L |

### F. Dungeons, bosses, raids, and endgame

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| F1 | **Dungeon 2.0** | Difficulty tiers, modifiers, optional secret rooms, solo and group scaling, and loot worth repeating for. Reuse geometry first; build new geometry later. | 10 dungeon kinds with fixed tiers; 85 dungeon entity files | P1 | L |
| F2 | **Raids (8-12 players)** | Two capstone raids with lane and role mechanics, tied to a realm's story. | None | P1 | XL |
| F3 | **Seam Expeditions** | Modular 3-player scalable runs: draft a rule, clear rooms, stabilize the seam, extract with a build-defining reward. The repeatable endgame loop. | None | P1 | XL |
| F4 | **World bosses and hunts** | Named rare bosses whose spawns react to weather and region state; difficulty scales with nearby players. | rtsim wild creatures and events; no named world bosses | P2 | M |
| F5 | **Boss practice and challenge modes** | Replay unlocked bosses, read a short combat log, try hard-mode remixes with modifiers. | None | P2 | S |
| F6 | **Endgame meta-goals** | Cosmetic titles, mounts, trophies, saga badges, and housing displays; no power creep or daily chores. | None | P2 | M |
| F7 | **Realm gates and portals** | Portals that link the hub to each realm and to special shard pockets: the travel verb that opens the atlas realms. | Dungeon portals exist inside dungeons; no realm travel network (realms are designed in [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md)) | P1 | M |

### G. Living world, simulation, and kingdoms

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| G1 | **Make the living world visible** | Town boards with notices and prices driven by rtsim, visible public works, NPC reactions to your deeds, and a settlement status panel. | rtsim factions, economy, sentiment, resource depletion, and reports exist but are mostly hidden | P0/P1 | L |
| G2 | **Crowns & Charters v1 (NPC kingdoms)** | Rulers, priorities, treasury, public works, standing, and envoys; players see a project change the town. Full design in [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md). | rtsim factions and sites; no crown, tax, or project state | P1 | XL |
| G3 | **Realm Storms** | A timed regional state with clear warnings, altered skies, new waves, rare resources, a shared progress track, and a lasting change in town. | Weather, time, and rtsim scheduling exist; no storms | P1 | L |
| G4 | **Seam Alliances** | Server-wide campaigns where groups and solo players contribute through PvE; outcomes change events and cosmetics, not access. | None | P2 | L |
| G5 | **Weather fronts and seasons (owns seasons)** | Weather that crosses regions plus a four-season cycle that changes crops, travel, and visuals; hooks into A6 and A7. | Weather and day/night; no seasons | P2 | M |
| G6 | **Settlement and structure expansion** | Grow from 5 town kinds to 9-10 (harbor towns, mountain holds, sky docks, shard camps) plus castles, forts, and festivals. | 5 settlement kinds, airship docks, taverns, market stands, barns, camps | P1 | L |
| G7 | **NPC daily-life upgrades** | Richer schedules, work, gatherings, tavern evenings, and relationships that read as a town, not spawn points. | Professions, sleep, migration, NPC talk, travelling traders, airships | P2 | M |

### H. Multiplayer, social, and community

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| H1 | **Guilds (companies)** | Roster, roles, chat, shared goal board, banner, and a hall later; the reason to keep playing with the same people. | Groups and invites only; no guilds in code | P1 | L |
| H2 | **Party finder and reconnect** | Queue for dungeons, raids, and expeditions; ready checks; role and style tags; rejoin after a disconnect. | Groups and invites | P1 | M |
| H3 | **Friends, recent players, block and mute** | Account-level social graph that survives server switches. | Session social panel only | P1 | M |
| H4 | **Server directory in the client** | Reads the Amalgam registry (`website/servers.json`) and live query data: rules, region, version, players, favorites, ping. | Registry format and website table exist (empty); client has a saved server list | P1 | M |
| H5 | **Hosted official services** | Hosted account service and one PvE official server, status page, backups, and a live registry entry. | Own auth service and ops scripts exist locally; nothing hosted | P0 | M |
| H6 | **Shops and trade upgrades** | Stall storefronts, trade history, better trade UI, commission crafting orders. | Secure P2P trade UI; no storefronts | P2 | M |
| H7 | **Moderation and trust tools** | Report flow, admin audit log, build claims, rollback for grief, clearer server rules. | Ban, kick, IP ban, areas, automod; no report UI or claims | P1 | M |
| H8 | **Events and community calendar** | Game and website calendar for storms, festivals, dev playtests, and creator events. | Holiday calendar entities (Christmas, Easter, Halloween, April Fools) | P2 | S |

### I. UX, HUD, UI, onboarding, and accessibility

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| I1 | **Finish the UI theme** | Carry the ink, bronze, amber, and teal theme from generic widgets into every window (skills, map, crafting, inventory, quest log, settings, trade) and redraw key icons. | 33 widget images and `voxygen/src/ui/brand.rs` palette on HUD and menu panels; main menu seen in a running window 2026-12-30, other windows not yet viewed | P0 | M |
| I2 | **First 30 minutes** | Guided start, clear "what next" tracker, one strong vista, early first build and first fuse; remove every stop point found in playtests. Overlaps E7. | Tutorial system and loading tips; no authored start | P0 | S (inside E7) |
| I3 | **Inventory and crafting UX** | Search, filters, sort, item compare, favorites, pinned recipes, multi-select, drag, craft-from-storage. | 0.18 inventory redesign, context menu, sort; crafting screen is 2,447 lines with known clutter | P1 | M |
| I4 | **Character and skill screens** | A full character sheet and skill tree screen with previews, respec, loadouts, standing, and deeds. | Skill unlocks exist in the HUD; no character sheet | P1 | L |
| I5 | **Map and navigation** | Custom waypoints and notes, shared party pins, dungeon entrances, unexplored fog, coordinate toggle. | Map and minimap, markers, coordinate option | P1 | M |
| I6 | **Accessibility baseline** | Full controller journey, colorblind palettes, motion reduction, text scaling, subtitles, photosensitivity options, low-end preset. | Accessibility tab, subtitles, remapping, controller settings, UI scale; gaps not yet audited | P1 | M |
| I7 | **Localization for new content** | Native review of the 5 draft locales, translation of every new system, shared glossary. | 44 locales; 5 drafts; 25+ English stopgaps | P1 | M per wave |
| I8 | **Photo mode and share cards** | Hide UI, free camera, filters, saga share cards for screenshots. | None | P2 | S |
| I9 | **Help and error UX** | Plain-language errors with a next step, an in-game help codex, and an owned wiki link (not the Veloren wiki). | `/wiki` opens the Veloren wiki; generic errors | P1 | S/M |

### J. Art, audio, and identity

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| J1 | **Art direction beyond the logo** | A style guide for materials, realm color scripts, silhouettes, VFX palette, and UI; apply it to screenshots, site, and store pages. | New mark, key art, menu backdrop, widget theme; [BRAND.md](BRAND.md) | P1 | S (guide) + art time |
| J2 | **Model and animation polish** | Refresh key armor, weapon icons, and enemy silhouettes; add idle, run, and attack variety. | Most 3D models and item art are upstream Veloren | P2 | XL (art) |
| J3 | **VFX and readability pass** | Hit sparks, spell trails, clear enemy telegraph decals, footstep dust, weather VFX; matched to the teal and amber identity. | Existing Veloren VFX; new palette | P1 | L |
| J4 | **Licensed original soundtrack** | The 72 uncredited files now carry credits under the repository default GPL-3.0-or-later and the title tune is a CC0 placeholder (2026-12-30); replace the 8 CC0 placeholders with a crafted score, add adaptive layers for combat, town, dungeon, and storms, 4-6 tracks per realm. | 8 CC0 placeholders; 0 uncredited tracks; no original score | P0 (legal) / score in later waves | XL (audio) |
| J5 | **Sound and UI audio pass** | More hit variation, themed UI click and confirm sounds, richer biome ambience. | Hit sounds, ambience, Kira audio; old generic UI sounds | P1 | M |
| J6 | **Loading art, vistas, and skies** | Painted loading screens per realm, storm skies, landmark vistas. | One menu backdrop and installer art | P1 | M |
| J7 | **Cosmetics and expression** | Dyes, capes, trophies, emotes, instrument bands (instruments and dances exist), pet cosmetics. | 17 gliders, instruments, dance state | P2 | M |

### K. Technology, tools, modding, and live operations

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| K1 | **Terrain-edit persistence at scale** | Production storage for player block edits, backups, region limits, and grief rollback. Required for A1. | Experimental terrain persistence behind build mode; `server/src/terrain_persistence.rs` | P0 | L |
| K2 | **Performance and low-end preset** | Frame-time budgets, graphics presets (low, medium, high), faster loads, server tick budget. | Graphics and network settings tabs; no presets | P1 | M |
| K3 | **Launcher, updater, signed builds** | Amalgam launcher with alpha and stable channels, delta updates, code signing. | Installer art and local wrappers; no updater | P1 | L |
| K4 | **Plugin API v1 and creator catalog** | Documented WASM plugins, templates, in-game catalog, server mod manifests, permissions. | `plugin/wit` plus 2 examples (`hello`, `anim`) | P1/P2 | XL |
| K5 | **Authoring tools** | In-game or editor tools for quests, dialogue, Seamcraft traits, world structures, validated in CI. | RON assets and scripts only | P1 | L |
| K6 | **Private worlds and cloud saves service** | Grow `amalgam-auth` into accounts for hosted private worlds with invite codes. | Local auth service with account portal; 19 tests | P2 | L |
| K7 | **Opt-in crash reports, metrics, status page** | Consent-based crash and session data, a public status page, privacy note. | Server Prometheus metrics; privacy page | P1 | M |
| K8 | **Server-authoritative hardening** | Validate building, quests, loot, and economy on the server; rate limits; admin audit log. | Server-authoritative core; build validation exists; new systems must follow | P0 (per feature) | M |
| K9 | **CI/CD and release pipeline** | Actions run tests, brand, website, and release artifacts with checksums. | Actions: brand, website, release-gate report, auth and FTL tests | P1 | M |
| K10 | **Moderation and ops tooling** | Report queue, dashboards, backup drills, incident runbook. | `ops/` backup script, proxy and systemd examples, runbook | P1 | S/M |

### L. Modes, seasons, and reasons to return

| ID | Add or upgrade | What it gives the player | Now | Priority | Size |
|---|---|---|---|---|---|
| L1 | **World rulesets and server templates** | Survival RPG, creative, calm sandbox, hardcore, opt-in PvP, and seasonal rules, published as server templates. | Single rule set; auras and areas adjust pieces | P1 | M |
| L2 | **Seasonal world arcs** | 6-8 week chapters that change what towns and crowns care about; cosmetic rewards, no power loss for late players. | None | P2 | L |
| L3 | **Community challenges** | Build showcases, glider trials, photo contests, boss speed runs with cosmetic medals. | Glider courses, instruments | P2 | M |
| L4 | **Hardcore and challenge worlds** | Hardcore flag, no-death runs, remix dungeons, seasonal ladders. | None | P2 | M |
| L5 | **Dev log and update cadence** | Monthly patch notes, roadmap updates, and a news post for every gameplay change. | Website news page with three articles | P1 | S |

---

## 4. Wave order: what to build first

The phases in [GAME_VISION.md](GAME_VISION.md) still set the order. This blueprint inserts the missing **sandbox floor** at the front of the RPG work, because a Minecraft-style remake without building and mining has no foundation for classes, quests, or Seamcraft to stand on.

**Effort note:** [GAME_VISION.md](GAME_VISION.md) prices the RPG, world, social, and launch half at 268-406 core person-days (pd). The sandbox floor (A1, A2, A3, A6, A7, D5, K1) is **new scope** not in that total: A1 40-60 + A2 18-26 + A3 18-26 + A6 15-25 + A7 8-12 + D5 8-12 + K1 15-25 = 122-186 pd, written as 120-185 below. So a 1.0 with the Minecraft half is about **390-590 core person-days**. Optional sandbox extras in Wave 4 (A5, A8, A10, A12, A13, F7) add about 70-105 pd; Seamworks (A9) adds 40-60 pd after launch; realms (A11), raids, and expeditions are priced in their own atlas and expansion waves. **Overlap rule:** items in Waves 2-4 that already appear in GAME_VISION count inside 268-406; items marked *new* are incremental. Wave 1 also pulls GAME_VISION Phase 4 onboarding and theme items (E7, I2, I1, A4) forward; if those are already counted inside 268-406, the incremental Wave 1 cost is only the sandbox floor. These are planning ranges, not promises; the solo owner should treat the sandbox floor as the first funded scope.

| Wave | Window (small team) | Theme | Main items | Exit gate | Core effort |
|---|---|---|---|---|---|
| **0** | Weeks 0-2 | **Trust and proof** | Track licenses recorded (2026-12-30; optionally register a Discord app); host auth service and one PvE server (H5); launch GUI (title window seen 2026-12-30), join, restart, and backup-restore test; release build; view the new UI in a running window (main menu seen; other screens open); CI and ops basics (K9, K10, L5); license part of J4 done | Release check green; a fresh player installs, signs in on an Amalgam account, joins the hosted server; release build recorded | 15-30 pd (partly done) |
| **1** | Weeks 2-7 | **It is Minecraft too** | A1, A2, A3, A4, A6, A7, A14, A16, D5, E7, I1, I2, J1, K1 | A fresh tester mines ore, builds and keeps a 20-block house across a restart, grows and cooks food, and finishes the guided start without help | About 160-245 pd; new sandbox floor 120-185 pd |
| **2** | Weeks 5-12 | **It is an RPG** | B1, B2, B5, C1, C2, C4, C5, D1, D2, E1, E2, E3, I3, I4, I9, J3 | 4-6 hour authored Act I is completable; six callings play differently; 60% of testers use Seamcraft by hour 10; first boss clear rate healthy | Inside GAME_VISION 268-406 (phases 3-5, 8) |
| **3** | Weeks 10-18 | **It is alive and social** | B3, B4, B6, B7, D3, D4, D7, F1, G1, G2, G3, G4, H1, H2, H3, H4, H7, K7 | Guild and party finder work end to end; 8 of 10 testers can name the capital crown's ruler and current priority; 30% join a storm; town state is visible without a wiki | Inside GAME_VISION 268-406 (phases 5-7) |
| **4** | Weeks 16-24+ | **It is unforgettable (1.0)** | A5, A8, A10, A12, A13, C3, C6, C9, C10, E4, E5, E6, F7, G5, G6, I5, I6, J4, J5, J6, K2, K3, K4, K5, L1 | Launch gates; 8 of 10 testers name a favorite place and a realm; full controller journey; 3 working community mods; two monthly releases shipped | Inside GAME_VISION 268-406 (phases 6-10) plus optional sandbox extras (about 70-105 pd) |
| **5** | After launch | **Live and expansion** | A9, A11, A15, C7, C8, C11, D6, D8, E8, F2, F3, F4, F5, F6, G7, H6, H8, I8, J2, J7, K6, L2, L3, L4 | Each wave gets a business case, owner, and gate; raids, Seam Expeditions, new weapon families, and realm waves ship here | Outside 268-406; priced per wave in [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md) and [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md) |
| **All** | Every wave | **Standing work** | I7 (localization of new content), K8 (server-side validation for each new system) | No untranslated new UI; every new system rejects invalid client requests in tests | Fits within each wave |

**Coverage check:** all 103 items have a home wave. Counts: Wave 0 = 5, Wave 1 = 14, Wave 2 = 16, Wave 3 = 18, Wave 4 = 25, Wave 5 = 24, standing = 2. That is 104 slots for 103 items because J4 appears in Wave 0 (license part) and Wave 4 (score part).

**Rule:** do not start Wave 2 story content before A1-A3 and K1 pass their gate. Story quests that ask the player to build, dig, or fuse are only real when those verbs work.

---

## 5. If you do only twelve things

Ranked by impact toward the target:

1. **Survival building, real mining, and persistent edits** (A1, A2, A3, K1). Nothing else says "Minecraft-style" without this.
2. **A guided first 30 minutes** (E7, I2) that teaches move, fight, craft, build, and fuse in one arc.
3. **Callings and Seamcraft v1** (B1, B2, B5): class identity plus one finished signature loop.
4. **Authored Act I and the quest system upgrade** (E1, E2): story verbs that use building, mining, and fusion.
5. **Combat feel, enemy roles, and boss standards** (C1, C4, C5): the 60-second hook.
6. **Loot 2.0 and crafting 2.0** (D1, D2): reasons to mine, farm, and kill bosses again.
7. **Optional survival rules and farming** (A6, A7): the survival layer Minecraft players expect, switchable off.
8. **Hosted account service and official server** (H5, plus the Discord app): players can actually join.
9. **Guilds, party finder, and the client server directory** (H1, H2, H4): the multiplayer spine.
10. **Visible living towns and one Realm Storm** (G1, G3): show the simulation that already exists.
11. **UI theme completion, inventory UX, and accessibility baseline** (I1, I3, I6).
12. **A licensed original score** (J4): the 73 tracks are credited under the default license (2026-12-30); replace the 8 placeholders when budget allows.

---

## 6. Rules and anti-goals for this remake

1. **Take the genre, not the property.** No Minecraft names, art, sounds, recipes, or code. Do not call the game a "Minecraft clone" in store copy; say "voxel sandbox RPG" or "open-world voxel RPG". System names stay Amalgam-owned (Seamworks, Seamcraft, Sagas).
2. **The sandbox must be optional.** Survival rules (hunger, temperature, seasons) and PvP are world and server toggles. Existing calm RPG worlds and servers must keep working unchanged.
3. **Building is sacred.** Every edit saves, every server can grant or deny building, and grief can be rolled back. A block game that loses builds is dead.
4. **Depth over breadth.** One finished pillared wave per gate. A half-built class system or farm system is worse than none.
5. **No pay-to-win, no daily chores, no fear-of-missing-out.** Cosmetics are earned or bought transparently; story and power are never time-limited.
6. **Solo is complete.** Building, farming, story, and dungeons scale down; groups get moments, not exclusive basic content.
7. **Upgrade what exists before adding a parallel system.** Use the existing rtsim, loot, skill, quest, crafting, and group systems. Do not mass-rename crates, binaries, protocol values, or environment variables.
8. **Every item needs an owner, a metric, and a kill line** (GAME_VISION section 4).
9. **Keep the GPL and asset audit clean.** New art, audio, and code follow the provenance rules in [PROVENANCE.md](PROVENANCE.md).

---

## 7. How we know the remake works

| Promise | Measure | Target (alpha, then beta) |
|---|---|---|
| It feels good to move and fight | First-time players move, aim, and land a hit unaided; feel rating | 9 of 10; 80% rate 4/5 |
| It is a real sandbox | New players place a block, mine a block, and keep a build across a restart | 80% within the first 30 minutes; 0 lost builds in tests |
| It is a real RPG | Finish the guided start and the first calling quest; choose a second goal unaided | 80% / 70% |
| The signature loop lands | Seamcraft use; can describe a favorite seam; builds tried | 60% by hour 10; 7 of 10 explain it; 2+ builds by hour 10 |
| The world is alive and social | Join a group or guild; name the crown's ruler and priority; join a storm | 50% grouped by day 7; 8 of 10 recall; 30% join a storm |
| It stays healthy | Crash-free sessions; release check failures; open release blockers | 98%+; 0; 0 |

---

## 8. Where this fits the other documents

| Question | Read |
|---|---|
| How do we make the game playable on PC, Android (APK), iOS, web, and other platforms? | [PLATFORM_PORT_PLAN.md](PLATFORM_PORT_PLAN.md) |
| How can the game make money? | [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md) |
| What is missing and what to add or upgrade for the remake? | This document |
| What does the repository contain and which release gates are open? | [GAME_AUDIT_AND_PLAN.md](GAME_AUDIT_AND_PLAN.md) |
| What are the phases, signature systems, and gates? | [GAME_VISION.md](GAME_VISION.md) |
| Which realms, biomes, dungeons, and hazards? | [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md) |
| How do kingdoms, rulers, and player charters work? | [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md) |
| More weapons, modes, quality-of-life, creators, dream ideas? | [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md) |
| Rendering, simulation, networking, modding, QA, security? | [TECH_ROADMAP.md](TECH_ROADMAP.md) |
| Services, hosting, website, and the current improvement list? | [IMPROVEMENTS.md](IMPROVEMENTS.md), [SELF_HOSTING.md](SELF_HOSTING.md), [OPERATIONS.md](OPERATIONS.md) |
| Release gates, effort reality, risks? | [ROADMAP.md](ROADMAP.md) |
| Brand, provenance, and asset licenses? | [BRAND.md](BRAND.md), [PROVENANCE.md](PROVENANCE.md), `ASSET_AUDIT.csv` |

---

## 9. Decisions needed from the owner

1. **Positioning:** do we market Amalgam as a voxel sandbox RPG with a Minecraft-style sandbox? This affects the name search, store copy, and legal review.
2. **Survival defaults:** are hunger, temperature, and seasons on by default in new worlds, or opt-in? (The blueprint recommends opt-in at first, then switching defaults only if playtest data supports it.)
3. **Business model:** see [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md) (recommended: Supporter Edition now, paid 1.0 later, cosmetic-only extras). This decides whether private-world hosting can be paid.
4. **Title:** keep, qualify, or replace after the name clearance search.
5. **Canon names:** approve the six callings and the three launch realms, or send changes.
6. **Capacity:** who owns each wave, and the date when the sandbox floor (Wave 1) starts. Gate 4.5 from GAME_VISION still applies before broad funding.

---

## 10. Next ten actions

1. Run the game window with the new theme and record what needs fixing (I1).
2. Write the technical design for A1-A3 and K1: block inventory, place and break, edit storage, permissions, and rollback.
3. Prototype the smallest vertical slice: mine one block, place it, restart, keep it, plus 5 minutes of guided start.
4. Draft the six callings and their first trees on paper (B1).
5. Write the Act I outline using only working verbs (E1, E2).
6. Write the quest schema upgrade (objective types, chains, tracker).
7. Host the auth service and one server; close the Discord gate (H5, Wave 0).
8. Soundtrack credits are recorded (2026-12-30, J4 legal part); keep artist replies on file if collected.
9. Recruit 20 alpha testers for the Wave 1 gate.
10. Record owner decisions from section 9 in [OPERATIONS.md](OPERATIONS.md).

