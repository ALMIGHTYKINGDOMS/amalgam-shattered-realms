# Amalgam: The Shattered Realms - Expansion Atlas

**The nine-realm world atlas, with links to the kingdom, technology, and feature expansions**  
**Status:** working expansion plan, version 1.0  
**Date:** 2026-12-29  
**Companion documents:** [GAME_VISION.md](GAME_VISION.md), [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md), [TECH_ROADMAP.md](TECH_ROADMAP.md), [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md), [ROADMAP.md](ROADMAP.md)

---

## 0. Read this first

This atlas answers the next question after the master plan: **what else could Amalgam become, and how do we get there without turning into a bloated checklist?**

It adds these layers:

1. **A nine-realm world atlas** with launch realms, expansion waves, new verbs, hazards, creatures, resources, factions, dungeons, and events.
2. **The nine-realm world and its waves** are covered in this document; the systems that make those realms feel inhabited are expanded in [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md) - Crowns & Charters: simulated NPC kingdoms, player-founded kingdoms, physical structures, and living-world rules.
3. **The enabling technology** is expanded in [TECH_ROADMAP.md](TECH_ROADMAP.md): sixteen tracks covering rendering, simulation, AI, networking, backend services, tools, modding, QA, platform, accessibility, and security.
4. **The "a lot more" catalogue** is expanded in [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md): additional modes, weapon families, systems, quality-of-life upgrades, accessibility work, creator tools, and horizon ideas, ordered into launch, first-year, and later priorities.

**Three rules protect the plan from its own ambition:**

- **The 1.0 launch set stays at three realms.** Six new realms are real, designed additions in Waves 1-3; they ship after launch, each behind its own business case and quality gate. If Gate 4.5 finds extra capacity, one Wave 1 realm may be pulled forward - never all of them.
- **Nothing enters production without a costed wave case.** Gate 4.5 prices the 1.0 floor. Each expansion wave gets its own smaller version of that gate: per-discipline person-days, owner, exit metrics, and cut list.
- **A new realm must add a new verb, a resource that matters to Seamcraft, and a reason to return.** New paint on old grass is not a realm. A new menu is not a feature. More is only better when it creates another story a player wants to tell.

**Working names:** realm, faction, creature, and dungeon names in this atlas are working names. They pass through narrative and trademark review before any public use. The overall title gate (G1) still applies.

---

# Part I - The Nine Realms

## 1. Realm doctrine

Every realm is built from the same ten-part "realm card." If a card cannot answer these questions, it is not ready for a wave business case.

| Part of the card | Question it must answer |
|---|---|
| Promise | What one feeling should a player remember after 10 minutes? |
| Look and sound | What makes it recognizable in a screenshot with the UI hidden? |
| New verb | What can the player do here that they cannot do, or cannot do as well, elsewhere? |
| Hazard and traversal | What changes how the space is crossed and read, without becoming a nuisance meter? |
| Creatures | What three enemies or animals make this place feel ecologically distinct? |
| Resource and Seamcraft hook | What resource drops here, and which build ideas does it unlock? |
| Landmark | What do players see from far away and say "I want to go there"? |
| Hub and faction | Who lives here, what do they want, and what do they sell or teach? |
| Dungeon and event | What is the repeatable 15-20 minute challenge and the 48-72 hour world moment? |
| Story and tech dependency | What does this realm add to the fracture myth, and which engine/service capability must exist first? |

**Realm tests before production:**

- **The silhouette test:** a player recognizes the realm from one uncaptioned screenshot.
- **The verb test:** the new verb changes moment-to-moment play, not just a resource count.
- **The return test:** there is a reason to come back after the first story completion - a storm, a boss tier, a build resource, a hidden place, or a friend's goal.
- **The memory test:** at least 8 of 10 playtesters can name a favorite place unprompted after 30 minutes.

## 2. Release waves at a glance

| Wave | Timing | Realms | New weapon family | Headline systems and tech | Required gate |
|---|---|---|---|---|---|
| **Wave 0 - 1.0 launch** | Weeks 23-36+ of the core plan | Hearthwake Reach, Cinderfall Marches, Veilwood | Six live families: sword, axe, hammer, bow, staff, sceptre | Three-realm pipeline, **NPC Kingdoms v1** (crowns, courts, visible public works), Seamcraft v1, Realm Storms v1, Sagas v1, party finder, guilds, mod API v1 | G0-G6 plus Gate 4.5 |
| **Wave 1 - Deepening** | First 6-12 months post-1.0 | Frostmere Expanse, Hollowroot | Dagger | **Crowns & Charters v1** (player kingdoms beta, structures tiers 1-3), Seam Expeditions v1, caravans, guild halls beta, first 8-player raid, creator API v1.1 | Wave 1 business case; prior-wave health |
| **Wave 2 - Sky and Sea** | Months 12-20 | Drowned Meridian, Skyreach Archipelago | Spear | **Crowns & Charters v2** (full NPC diplomacy, opt-in kingdom wars, tier 4 wonders), water/sailing upgrade, airship routes, 8-12 player raids | Wave 2 business case |
| **Wave 3 - Unmaking** | Year 2+ | Starfall Steppe, The Unmade | Shield | **Crowned Realms** (dynasties, wonders, crisis campaigns), Seamcraft overcharge v2, cross-realm Seam Expeditions, reality storms, server-mesh prototype | Wave 3 business case |
| **Wave 4 - Living World** | Horizon | No mandatory new realm; border-scar events across the nine | Blowgun | Cross-server travel and diplomacy, shared chronicles, creator tooling v2, replay/theater | Healthy live cadence and positive unit economics |

**Capacity clause:** the 1.0 launch set remains **three realms** even if Gate 4.5 finds extra capacity. Extra launch capacity goes into depth first (dungeon/boss polish, quests, storms, accessibility, localization) or brings one Wave 1 *system* forward (for example the Dagger or an early Seam Expeditions prototype). A fourth launch realm needs its own costed plan and a resized 1.0 total, not a side clause. Breadth is earned after depth.

**Wave health gate (all waves):**

- The previous wave's realms meet the favorite-place, dungeon-entry, and storm-participation targets.
- Crash-free sessions stay at or above the live target, and server joins stay above 98%.
- Live operations are not burning out the team: updates ship on cadence without sustained overtime.
- The next wave has a costed business case and a named owner for every discipline, priced separately for art, audio, engineering, design, community, and translation.

## 3. The nine-realm roster

| Wave | Realm | Biome and look | New verb | Signature hazard | Signature resource | Faction |
|---:|---|---|---|---|---|---|
| 0 | **Hearthwake Reach** | Green coast, fused sea-glass cliffs, colossal broken bridge | **Bind** | Realm tides and wind surges | Sea-glass | Hearthbinders |
| 0 | **Cinderfall Marches** | Amber savanna, black basalt mesas, glass craters | **Forge** | Ashstorms and heat vents | Embersteel, Cinder Crystal | The Kindled |
| 0 | **Veilwood** | Bioluminescent forest, giant roots, moonlit canopy | **Listen** | Dream-mist and night tides | Dreamsap | The Rootwardens |
| 1 | **Frostmere Expanse** | Glacier archipelago, frozen fleet, pale crevasses | **Endure** | Whiteout blizzards and thin ice | Pale Frostglass | Lantern League |
| 1 | **Hollowroot** | Cavern layers, glowing mycelium, buried brass machinery | **Dig** | Cave-ins and dark currents | Deepstone, Core Alloy | Delvers' Compact |
| 2 | **Drowned Meridian** | Turquoise shallows, sunken ruins, black-blue trenches | **Salvage** | Seam tides and whirlpools | Abyssal Pearl | Tidewrights |
| 2 | **Skyreach Archipelago** | Floating islands, wind bridges, hanging waterfalls | **Soar** | Wind shear and thin-air zones | Skyshard | Windward Concord |
| 3 | **Starfall Steppe** | Aurora highlands, crater lakes, star-metal fields | **Chase** | Starfall windows and gravity knots | Star-iron | Starwardens |
| 3 | **The Unmade** | Shifting shard desert, half-rendered ruins, seams of light | **Rewrite** | Reality erosion and moving paths | Voidseam | Blank Choir |

---

## 4. Realm cards

### 4.1 Hearthwake Reach - Wave 0 launch realm

**Promise:** *The first place that feels like yours, and the first place you choose to mend.*

- **Look and sound:** rolling green coast, pale timber and terracotta roofs, cliffs of fused sea-glass, the colossal Broken Span arcing across the sky. Warm strings, gulls, hammers on stone, wind through rigging. Palette: bone, moss green, teal glass, earned gold.
- **New verb - Bind:** the apprenticeship realm for Seamcraft and settlement restoration. Players gather sea-glass and hub materials to restore visible pieces of Hearthwake (docks, lanterns, bridge scaffold, forge), permanently changing the hub's skyline and services. The first Seamforge is built here.
- **Hazard and traversal:** realm tides - fast weather and wind shifts that open or close glider currents and expose tidal caves. Boats and gliders are the primary exploration tools; no survival meter.
- **Creatures:** Glassback Rams (armored chargers that shed shard dust and can be tricked into cliffs), Tidewraiths (appear during surges, telegraph a pull with a rising chord), Spanhawks (harass gliders and steal loose catches).
- **Resource and Seamcraft hook:** **Sea-glass**, the beginner-friendly stabilizer and trait carrier. Common shards teach fusion; refined storm-glass unlocks the first "steady seam" recipes.
- **Landmark and hub:** the **Broken Span** above, the town of **Hearthwake** below. The Span has three hanging sections visible from most of the realm.
- **Faction:** the **Hearthbinders** - menders, boatwrights, and keepers of the bound bridge. They believe a thing is worth keeping if people keep choosing it.
- **Dungeon and boss:** *Understory of the Span* - a scaffold-and-cave dungeon beneath the bridge, ending with **The Spanwarden**, a fused stone-and-bronze guardian that teaches readable multi-phase telegraphs.
- **Realm event:** **Rolling Tides** - wind-surge windows open temporary islands, glider routes, and storm-fed resources; hubs light their beacons and launch boat escorts.
- **Story hook:** the Hearthbinders can re-forge the old bridge to connect the realms, or let the sea take it and build something new. The choice changes the hub's skyline and later campaign rhetoric.
- **Tech dependency:** settlement state changes, weather windows, glider and boat handling, Seamcraft v1 data model. All in the 1.0 core.

### 4.2 Cinderfall Marches - Wave 0 launch realm

**Promise:** *Everything here wants to burn. Learn to use it.*

- **Look and sound:** golden-amber savanna broken by black basalt mesas and glass craters, forge smoke on the horizon, red-gold sky at dusk. Low drums, ringing metal, hot wind through dry grass.
- **New verb - Forge:** the forge heartland. Seamforges here run **heat windows** - timed periods when overcharging a seam is stable, rewarding players who plan around the forge's rhythm. Smithing and Seamcraft become a performance, not a menu.
- **Hazard and traversal:** ashstorms cut visibility and favor close-range enemies; heat vents damage the unwary but feed glider updrafts. Caravans, mounts, and covered roads matter.
- **Creatures:** Cinder Boars (armored chargers whose plates crack after hitting stone), Embermane Stalkers (ambush predators that circle in ash), Slagborn (slow, poise-heavy enemies that leave burning pools when broken).
- **Resource and Seamcraft hook:** **Embersteel** and **Cinder Crystal**, driving burn, crit, and risk/reward traits. Overcharged seams are safest here and carry the best forge cosmetics.
- **Landmark and hub:** **The Anvil That Fell** - a colossal forge-temple lodged in a mesa, its seams glowing at night. The hub **Forgehold** is built around its cooling vents.
- **Faction:** **The Kindled** - smiths, caravan guards, and forge-priests who believe the shattered world should be reforged into one strong shape. A dissenting guild inside the city wants to keep realms separate.
- **Dungeon and boss:** *The Anvil's Belly* - a foundry dungeon of moving crucibles, heat vents, and timed bridges, ending with **The Slag Regent**, a molten-armored smith who forces players to manage vents while avoiding heavy slams.
- **Realm event:** **Ashfall** - an ashstorm front that raises forge quality, uncovers Cinder Crystal, reduces visibility, and turns trade routes into combat escort opportunities.
- **Story hook:** the Kindled hold a shard of the first fire and want the player to carry it to the other realms. Accepting makes "reforge one world" a real campaign option; refusing gives the shard a different home.
- **Tech dependency:** timed heat zones, line-of-sight weather, forge UI, event scheduling. All in the 1.0 core.

### 4.3 Veilwood - Wave 0 launch realm

**Promise:** *The forest is not dark. It is listening.*

- **Look and sound:** colossal trees, glowing fungi, silver moonlit canopy, root bridges over black water; soft chimes, frog song, low bells, distant wood knocks. Palette: midnight blue, moss, pale gold bioluminescence, soft violet mist.
- **New verb - Listen:** a light-and-sound awareness layer. Players carry lanterns or mist-charms to reveal true paths; some creatures react to noise or light; certain doors are opened by matching a short environmental melody or pattern. Stealth and observation matter without a binary "stealth mode."
- **Hazard and traversal:** dream-mist reduces map clarity and creates harmless-looking illusions; safe light circles let players hold ground. Vertical play uses root stairs, canopy bridges, and gliders; night brings different creatures and safer mist paths.
- **Creatures:** Gloamstalkers (stalk in mist and reveal a glowing weakness when lit), Lampwing Moths (drifting light swarms; starting a swarm causes a brief blinding burst), Thornback Wardens (territorial, parry-teaching beasts).
- **Resource and Seamcraft hook:** **Dreamsap**, driving utility traits: life recovery, stealth, movement, and crowd control. It is the main source of "quiet" builds and non-damage utility.
- **Landmark and hub:** **The Moonroot** - a tree-city grown around a shard of the fractured moon, with canopy bridges and root stairways. The hub is called **Rootmere**; a carved moon-shard hangs above it.
- **Faction:** the **Rootwardens** - memory-keepers, herbalists, and wardens of the forest's song. They believe some memories are medicine and some are rot.
- **Dungeon and boss:** *The Moonroot Hollow* - a descending root-cavern where players use light to reveal safe roots and silence to avoid waking the deep. Boss **The Hollow Antler**, a great stag of mist and root, teaches breaking lantern-wards, dodging its charge through the mist, and punishing the brief openings between.
- **Realm event:** **Lamplight Bloom** - a periodic bloom where rare fungi open, mist recedes, hidden paths and codex entries appear, and Dreamsap becomes plentiful for a short window.
- **Story hook:** the forest stores memories of the world before the fracture. The Rootwardens ask whether the player should carry those memories to the Unmade, bury them, or plant them as a new grove.
- **Tech dependency:** dynamic light volumes, sound/awareness AI, mist rendering, vertical traversal, Seamcraft utility tags. All in the 1.0 core.

### 4.4 Frostmere Expanse - Wave 1

**Promise:** *The cold does not hate you. It simply keeps score.*

- **Look and sound:** a shattered glacier archipelago, pale blue crevasses, frozen masts, aurora light on the ice, low sun. Glassy chimes, muffled wind, groaning ice, distant bells from lost ships.
- **New verb - Endure:** expedition planning without a tedious hunger meter. Players activate ember braziers as warmth checkpoints along ice routes; caravans travel between shelters, and storms force route choices. Warmth is a tension and a resource, not a permanent chore.
- **Hazard and traversal:** whiteout blizzards close routes and hide enemies; thin ice cracks under sustained weight and pauses movement; ice-sleds, boats, and gliders cover different surfaces.
- **Creatures:** Rimebound Stags (blizzard herders whose antlers create wind walls), Frostmaw Seals (ambush from beneath thin ice), Glacier Tusks (huge, slow ice-breakers that reshape paths).
- **Resource and Seamcraft hook:** **Pale Frostglass** for defensive, stasis, and crowd-control traits; it makes "hold the line" builds possible.
- **Landmark and hub:** **The Frozen Fleet** - a thousand-mast armada locked into an ice shelf, its hulls cut open as streets. The hub **Lanternhold** sits around the flagship's lantern.
- **Faction:** the **Lantern League** - guides, salvagers, and keepers of the ember roads. They charge for safe passage but never let a brazier die.
- **Dungeon and boss:** *The Frozen Fleet* - a shipwreck dungeon through decks and ice caves, ending with **The Icebound Admiral**, bound to his flagship. Players alternate between breaking braziers that empower him and surviving cold waves.
- **Realm event:** **Whiteout Tide** - a 48-72 hour blizzard front; visibility drops, rare Frostglass surfaces, shelters open as social hubs, and caravans need escorts.
- **Story hook:** the fleet fled a realm that no longer exists. The Admiral's compass points to a place that has not been written yet - a rumor that leads toward Skyreach and the Unmade.
- **Tech dependency:** weather fronts, checkpoint/warmth state, ice surfaces, caravan system, improved snow/ice rendering. Some Wave 1 tech is already in the Phase 3-7 core; the caravan and blizzard front tooling is new.

### 4.5 Hollowroot - Wave 1

**Promise:** *Everything worth finding is buried under something heavier.*

- **Look and sound:** layered caverns, glowing mycelium ceilings, brass pipes and buried machinery threaded through ancient stone, steam shafts, distant turning gears. Dripping water, echoes, metallic groans, low string pulses.
- **New verb - Dig:** player-driven underground exploration. Survey breach points, stabilize tunnels, place lamps and rope-lifts, and open permanent shortcuts between layers. Vault layers hide behind excavation puzzles rather than loading screens.
- **Hazard and traversal:** cave-ins and dark currents; light radius matters; vertical paths use scaffolds, ramps, and lifts; some chambers require lighting braziers before the air is safe to cross.
- **Creatures:** Burrow Terrors (track players by vibration; walking quietly or using decoys works), Brass Wardens (ancient constructs, slow but deliberate, break when their control rods are struck), Mycelial Husks (ambush from ceiling growths).
- **Resource and Seamcraft hook:** **Deepstone** and **Core Alloy** for armor, fortification, constructs, and heavy defensive seams.
- **Landmark and hub:** **The Gearheart** - a buried engine the size of a town, still turning. The hub **Undergear** is built into its housing; every rotation shakes dust from the ceiling.
- **Faction:** the **Delvers' Compact** - engineers, salvagers, and historians who sell maps, lift access, and salvage rights. They want to wake the Gearheart; they disagree about what it will power.
- **Dungeon and boss:** *The Gearheart Vault* - a clockwork vault dungeon with rotating rooms and control levers, ending with **The Brass Warden**, a multi-limbed guardian whose mechanisms can be turned against it.
- **Realm event:** **Deep Tremor** - tremors open temporary vaults, close some tunnels, and create rescue/salvage windows. Players with maps and light are in high demand.
- **Story hook:** the Gearheart predates the fracture. Its blueprint includes two incompatible designs: one mends realms, one mines them. The Delvers want a decision; the Rootwardens and Kindled want a seat at the table.
- **Tech dependency:** layered cave streaming, dynamic light budgets, construct rigs and AI, interactive dungeon machinery. The first 8-player raid, *The Gearheart Cathedral*, enters Wave 1 with this realm.

### 4.6 Drowned Meridian - Wave 2

**Promise:** *The tide keeps what it takes - unless you learn its language.*

- **Look and sound:** turquoise shallows, white coral-tiled ruins, half-sunk lighthouses, then deep black-blue trenches veiled in current lines. Waves, whale-song synth pads, barnacled bells, creaking hulls.
- **New verb - Salvage:** sail between islands, read currents, dive through air-pocket ruins, and raise relics or caches. Boats and swimming become real exploration verbs; no single breath meter punishes casual play outside marked dive sites.
- **Hazard and traversal:** seam tides and whirlpools move routes and expose new wreck sites; currents offer speed or danger; dive zones use generous breath windows with visible air pockets and a clear return path.
- **Creatures:** Brinewardens (crab-knights guarding ruins; shield-and-pincer patterns), Glimmerrays (schools that reveal current paths and can be followed), Reef Colossus (rare open-water world boss).
- **Resource and Seamcraft hook:** **Abyssal Pearl** for water, current, mobility, and "flow" traits that reward stance changes and momentum.
- **Landmark and hub:** **The Inverted Lighthouse** - a lighthouse hanging downward into a trench, shining upward through the water; the hub **Saltwake** is a half-sunk harbor town with boats tied to bells.
- **Faction:** the **Tidewrights** - shipwrights, tide-callers, and salvage guilds. They chart the deep but refuse to name what the lighthouse is calling.
- **Dungeon and boss:** *The Inverted Lighthouse* - a descending, partly flooded dungeon with air-pocket chambers, currents, and rotating lens beams; boss **The Tidewright's Grief**, a drowned harbor-engine that fights with tide surges and anchored adds.
- **Realm event:** **Spring Tide** - sea levels shift, opening new ruins and swamping lower routes; rare pearls surface, and boat caravans run through temporary straits.
- **Story hook:** a lighthouse built to guide ships between realms now points into the deep. Its lamp is a shard of the fracture; whoever relights it chooses which shore it calls home.
- **Tech dependency:** upgraded water rendering and transparency, boat handling, current volumes, air-pocket/breath UI, underwater creature AI, water surface streaming. This is the main reason Drowned Meridian waits for Wave 2.

### 4.7 Skyreach Archipelago - Wave 2

**Promise:** *The ground is a suggestion. The sky is a route.*

- **Look and sound:** floating islands linked by rope bridges and drifting stones, hanging waterfalls dissolving into cloud, anvil-shaped stormheads below. Airy strings, wind chimes, wingbeats, far-off thunder.
- **New verb - Soar:** master wind corridors, launch from island to island, and board airships that travel between sky docks. Aerial routes are discoverable skills, not just fast-travel nodes; glider courses become a realm-wide sport.
- **Hazard and traversal:** wind shear and thin-air zones limit sustained gliding; vertical traversal relies on gliders, airships, and wind lifts. Falling returns the player to the last sky-anchor; no lost corpse runs.
- **Creatures:** Gale Wyverns (territorial glider hunters with readable dive lanes), Cloudrays (peaceful giants that create updrafts and can be followed), Stormbound Sentinels (patrol ancient ruins and test aerial dodging).
- **Resource and Seamcraft hook:** **Skyshard** for wind, glide, aerial, and speed traits that change traversal and repositioning.
- **Landmark and hub:** **The Chained Moon** - a crescent-shaped ruin held above the clouds by giant chains. The hub **Windward Rest** floats on a neighboring island and grows a dock each time a new island is charted.
- **Faction:** the **Windward Concord** - couriers, sky-sailors, and mapmakers who believe open sky is the only honest map.
- **Dungeon and boss:** *The Chained Moon* - an aerial ruin of leap platforms and wind puzzles, ending with **The Stormbound Regent**, a winged regent who fights with dive lanes, anchors, and wind corridors.
- **Realm event:** **Windfall** - shifting sky lanes open rare routes, airship races begin, and Skyshard drops cluster around storm edges. Glider festivals let non-combat players compete.
- **Story hook:** the Concord's charts show a path to the Unmade, but someone has been erasing islands from the map. The missing islands are not gone; they are being rewritten.
- **Tech dependency:** improved glider/airship handling, volumetric sky and clouds, wind-current volumes, high-altitude streaming, aerial AI, vertical world markers. Waits for Wave 2.

### 4.8 Starfall Steppe - Wave 3

**Promise:** *When the sky falls, be already moving.*

- **Look and sound:** high steppe under an aurora, crater lakes reflecting stars, shards of star-metal jutting from the grass, wide herd trails. Wide strings, hoofbeats, distant impact booms, clear cold wind.
- **New verb - Chase:** forecast impact corridors, mount up, and race rivals and creatures to fallen star-shards. Some falls are resource claims; others wake something sleeping in the crater.
- **Hazard and traversal:** starfall windows and gravity knots - localized low-gravity pockets that extend glider jumps and alter momentum. Open sightlines make mounted travel fast and dramatic; a few "fallwatch" posts offer one-way shortcuts.
- **Creatures:** Starborn Stags (migrating herds with electric antlers), Orbitals (floating sentinel-eyes that ring alarms), Impact Stalkers (burrowing hunters drawn to fresh craters).
- **Resource and Seamcraft hook:** **Star-iron** for rare high-variance traits - stronger at the top end, with a visible instability cost that fits the risk ethic of Seamcraft.
- **Landmark and hub:** **The Crown of Craters** - a concentric crater ring around a floating meteor shard, visible from across the steppe. The hub **Wayfarer's Rest** is a tent-city that moves closer to the next forecast fall.
- **Faction:** the **Starwardens** - astronomer-hunters, caravan scouts, and herders who keep the fall calendar and charge for forecasts.
- **Dungeon and boss:** *The Crown of Craters* - a crater-basin dungeon with gravity plates and falling debris lanes, ending with **The Falling Crown**, a meteor-bound colossus that turns gravity against the arena.
- **Realm event:** **Starfall** - timed meteor showers create shard sites, rare Star-iron, and race opportunities across the steppe. Everyone in the region can see the next fall coming.
- **Story hook:** star-iron is shrapnel from the thing that broke the realms. Enough of it could recreate the fracture - or mend it. The Starwardens want to find out; the Blank Choir wants to finish the job.
- **Tech dependency:** sky-event scheduler, gravity volumes, mounted traversal polish, dynamic event races, falling-object VFX budgets. Wave 3.

### 4.9 The Unmade - Wave 3

**Promise:** *There is no map here. There is only what you decide to hold together.*

- **Look and sound:** a shifting desert of floating shards, half-finished ruins that flicker between states, glass storms, seams of light in the sky. Broken choir pads, reversed bells, quiet piano notes between dissonant swells.
- **New verb - Rewrite:** the endgame experimentation realm. Players choose rule-bending "drafts" at Seam nodes before a run (for example: "healing is halved; rare shards are doubled"), overcharge their seams, and reshape a small part of the zone for everyone in the party. Its modular expeditions are the basis for **Seam Expeditions**.
- **Hazard and traversal:** reality erosion - marked safe paths dissolve on a visible timer, structures shift between layouts, and storms rewrite local rules. Stabilizing beacons create temporary safe hubs; expedition loadouts matter.
- **Creatures:** Echo Husks (copies of familiar enemies with one rule changed), The Unwritten (humanoid silhouettes that adapt to repeated attacks), The Blank (a rare world-scale absence that drains light and sound).
- **Resource and Seamcraft hook:** **Voidseam** for exotic traits and overcharge stabilization - the top of the risk/reward curve, with clear previews so it stays exciting rather than opaque.
- **Landmark and hub:** **The Loom of Names** - a colossal broken loom that seems to weave the realm into existence. There is no permanent city; the expedition camp **The Held Thread** moves with the beacon.
- **Faction:** the **Blank Choir** - a loose collective who believe the fracture is a wound that should close, even if the old world is erased. They are not a cartoon villain; their argument is the scariest one in the game.
- **Dungeon and boss:** *The Loom of Names* - a modular endgame dungeon where rooms and rules are drawn from a pool with clear previews, ending with **The Erasure**, a shifting boss that unmakes one of its own attacks when players repeat the same answer too often.
- **Realm event:** **Reality Storm** - an opt-in high-end 48-72 hour event where local rules mutate, rare Voidseam surfaces, and leaderboard-free cosmetic titles are earned for stabilizing zones. No basic story content is locked behind it.
- **Story hook:** the endgame question - is the amalgam a survival or a prison? Player and server choices shape which faction gets the next wave's resources; the story avoids declaring one canon ending.
- **Tech dependency:** modular dungeon rooms, rule modifiers, dynamic terrain masking, expedition persistence, event scheduling, robust reconnect/recovery. Wave 3.

---

## 5. Shard Scars - border zones that bind realms together

Shard Scars are the strips where two realms meet and fuse. They are how we get novelty without building a whole new biome: reuse the strengths of both realms, add one new encounter rule and one hybrid resource, and keep the content budget honest.

| Border | Shard Scar | Look and encounter identity | Hybrid resource or rule |
|---|---|---|---|
| Hearthwake x Cinderfall | **The Glass Shore** | Cooled lava meeting the sea; black-glass beaches, shipwreck ribs fused into basalt, sudden steam vents | **Tempered Glass**: reduces Seamcraft overheat risk; smugglers and mixed Hearthbinder/Kindled caravans |
| Veilwood x Hearthwake | **The Elder Strand** | Giant roots spilling over coastal cliffs, tide-fed glowing pools, wind chimes in roots | **Tidebloom**: healing-over-time traits; root-and-wave creatures |
| Frostmere x Hollowroot | **The Blue Vein** | Glacier melt pouring into cave mouths, ice caverns with steam vents, cliff lifts | **Rime-Alloy**: cold/poise traits; ice constructs and burrowers share tunnels |
| Drowned Meridian x The Unmade | **The Tidal Blank** | Water flowing upward into nothing, drowned ruins half-rewritten in air | **Still Pearl**: halves rule-bending costs; expedition route with shifting platforms |
| Skyreach x Starfall | **The Ladder of Storms** | Floating islands dropping into crater fields, gravity knots, wrecked skyships | **Storm-iron**: air/impact traits; falling-shard rescue events |
| Cinderfall x Starfall | **The Emberline** | Grasslands burned into glass channels, meteor glass forming at dusk | **Sunsteel**: crit/burn traits; comet-caravan escorts |

**Shard Scar rule:** each Scar needs only one new encounter family, one hybrid resource recipe, one landmark, and one repeatable event. If a Scar starts demanding its own full realm budget, it becomes a wave realm candidate instead.

## 6. Dungeons, bosses, and raids

The 1.0 launch needs 6-8 strong dungeons. Three come from the launch realms, and three to five are reworked existing Veloren dungeon types (gnarling warrens, adlet ice caves, sea chapels, terracotta ruins, and similar) re-framed as border-scar sites with new bosses, rewards, and readability standards. Expansion waves add one signature dungeon per realm, plus remixes and raids.

| Realm | Dungeon | Boss | Signature mechanic | Wave |
|---:|---|---|---|---|
| Hearthwake Reach | *Understory of the Span* | The Spanwarden | Read multi-phase telegraphs; use bridge debris as cover | 0 |
| Cinderfall Marches | *The Anvil's Belly* | The Slag Regent | Manage vent timers and molten pools while dodging slams | 0 |
| Veilwood | *The Moonroot Hollow* | The Hollow Antler | Light reveals weak points; silence controls the arena | 0 |
| Legacy / border scars | 3-5 reworked Veloren dungeon sites | 3-5 remixed bosses | New Amalgam resource drops, fair-death passes, difficulty tiers | 0 |
| Frostmere Expanse | *The Frozen Fleet* | The Icebound Admiral | Break braziers, survive cold waves, cross cracking decks | 1 |
| Hollowroot | *The Gearheart Vault* | The Brass Warden | Turn the room's machinery against its guardian | 1 |
| Hollowroot (raid) | *The Gearheart Cathedral* | The Iron Chorus | 8-player raid: split lanes, stabilize pistons, carry heat away from the party | 1 |
| Drowned Meridian | *The Inverted Lighthouse* | The Tidewright's Grief | Air-pocket rhythm, current lanes, breaking the lens anchors | 2 |
| Skyreach Archipelago | *The Chained Moon* | The Stormbound Regent | Wind-corridor dodges, anchor breaks, aerial phase transitions | 2 |
| Skyreach (raid) | *The Chained Moon Ascendant* | The Regent's Gale | 8-12 player raid: team wind-lane calling and chain-holding | 2 |
| Starfall Steppe | *The Crown of Craters* | The Falling Crown | Gravity plates, debris lanes, crater-edge positioning | 3 |
| The Unmade | *The Loom of Names* | The Erasure | Rule-draft rooms; adapt when your repeated answer stops working | 3 |

**Dungeon standards (all waves):**

- 15-20 minutes for the main path; optional vault and secret add depth without gating rewards.
- At most three boss mechanics at once, each readable in one sentence.
- A checkpoint before the boss; disconnect recovery; no unrecoverable states.
- Solo, duo, and group scaling; a solo companion path or scaling covers story-critical dungeons.
- Each dungeon has a named signature drop, a material drop, a cosmetic, and a codex entry.
- Every death can be explained in one sentence; a short practice/replay option appears after the first clear.
- Difficulty tiers reuse geometry and AI first; new dungeons add new geometry, not just higher numbers.
- No trash-mob padding. A room that cannot teach, surprise, or reward is cut.

## 7. World events

| Event | Realm | Window | What changes | Why players return |
|---|---|---:|---|---|
| Rolling Tides | Hearthwake Reach | 48-72 hours, every 2-3 weeks | Wind surges expose temporary islands and glider routes; storm-fed sea-glass | New routes, first "storm build" materials, hub restoration |
| Ashfall | Cinderfall Marches | 48-72 hours, every 2-3 weeks | Ash reduces visibility; forge quality rises; caravans need escorts | Cinder Crystal, overcharge crafting, escort play |
| Lamplight Bloom | Veilwood | 48-72 hours, every 2-3 weeks | Mist recedes; rare fungi and paths appear; Dreamsap blooms | Utility traits, hidden codex, exploration |
| Whiteout Tide | Frostmere Expanse | 48-72 hours, every 3 weeks | Blizzard front; shelters become social hubs; caravans reroute | Frostglass, shared shelter stories, caravan feats |
| Deep Tremor | Hollowroot | 48-72 hours, every 3 weeks | Vaults open, tunnels shift, salvage windows appear | Core Alloy, hidden rooms, rescue events |
| Spring Tide | Drowned Meridian | 48-72 hours, every 3-4 weeks | Sea level shifts; ruins reveal; temporary straits | Abyssal Pearl, wreck salvage, boat expeditions |
| Windfall | Skyreach Archipelago | 48-72 hours, every 3-4 weeks | Sky lanes shift; airship races; glider festivals; skyshard clusters | Skyshard, traversal cosmetics, races |
| Starfall | Starfall Steppe | 48-72 hours, every 4 weeks | Meteor corridors strike the steppe; shard sites surface | Star-iron, chase events, rare world bosses |
| Reality Storm | The Unmade | 48-72 hours, every 4-6 weeks | Local rules mutate; Voidseam surfaces; stabilization goals | Exotic traits, cosmetic titles, endgame experimentation |

**Event rules:** always signposted before and during; catch-up or echo windows for latecomers; solo contributions scale; no story-critical or permanently missable rewards; servers can disable storms for a calm sandbox. Events are content multipliers, not anxiety engines.

## 8. Factions and the larger story

| Faction | Home | Creed | What they want | What they fear | Gameplay face |
|---|---|---|---|---|---|
| **Hearthbinders** | Hearthwake Reach | "A thing is worth keeping if people keep choosing it." | Rebuild the Broken Span as a voluntary union | Being forgotten, or binding others by force | Hub restoration, boat/glider routes, first Seamforges |
| **The Kindled** | Cinderfall Marches | "A broken world should be reforged into one strong shape." | Carry the first fire through every realm | A world that stays scattered and weak | Forge windows, overcharge crafting, caravan guards |
| **The Rootwardens** | Veilwood | "Some memories are medicine; some are rot." | Keep the old world's memories from being weaponized | Reckless re-creation or total erasure | Utility Seamcraft, hidden paths, lore and codex |
| **Lantern League** | Frostmere Expanse | "No one walks into the white alone." | Keep the ember roads open for anyone who pays or pleads | Extinction by isolation | Caravans, shelter hubs, guide quests |
| **Delvers' Compact** | Hollowroot | "Everything worth finding is buried under something heavier." | Wake the Gearheart and sell the map | A machine nobody understands | Underground exploration, constructs, raid tech |
| **Tidewrights** | Drowned Meridian | "The sea keeps its promises; learn to read them." | Chart the deep and control the lighthouse | Whatever the lighthouse is calling | Boats, salvage, current puzzles |
| **Windward Concord** | Skyreach Archipelago | "Open sky is the only honest map." | Connect realms by air and expose erased islands | Maps that lie and routes that close | Airships, glider races, charting |
| **Starwardens** | Starfall Steppe | "When the sky falls, be already moving." | Find out what the fracture was and who sent it | A truth that shatters the last safe ground | Fall forecasts, chases, gravity puzzles |
| **Blank Choir** | The Unmade | "A wound should be allowed to close." | Unwrite the fractured world into silence | A world bound by force and never allowed to end | Rule-bending expeditions, endgame choices |

**Narrative architecture:** each launch realm holds one answer to "what should a shattered world become?" - mend it (Hearthbinders), forge it (Kindled), remember it (Rootwardens). Each expansion realm adds another answer: endure together, dig deeper, learn the deep, connect the sky, chase the truth, or let it end. Seam Alliances let servers decide which answers receive resources, without declaring a single canon winner. The story is an argument the player participates in, not a queue of cutscenes.

**Saga hooks:** each realm contributes named deeds to a character's Saga - first Seamcraft at a realm forge, clearing a storm while it peaks, finding a hidden vault, holding a bridge during a storm, sparing or defeating a realm boss. The world remembers what players chose, within privacy controls.

## 9. Realm production pipeline and wave budget

| Stage | Output | Exit condition | Planning range |
|---|---|---|---:|
| 1. Concept | Realm card, lore brief, art/audio mood board, new-verb prototype question | Realm tests answered; tech dependencies listed; no new verb means no realm | 2-4 days |
| 2. Greybox | Traversable slice, landmark sightline, one hazard, one enemy role | A player can cross it and remember one place; tech risk proven or retired | 1-2 weeks |
| 3. Vertical slice | 30-minute experience: hub, one landmark, one dungeon room, one event stub, one Seamcraft resource | 8 of 10 testers name a favorite place; feel and readability match the core plan | 2-3 weeks |
| 4. Content production | Realm map pass, 2-3 creature families, landmark set, hub, dungeon, event, faction/dialogue | All content passes data validation, fair-death checks, and asset audit | 4-8 weeks |
| 5. Art and audio pass | Final palette, sky, VFX budgets, ambience, music cues, UI icons, item art | Silhouette test passes; performance budget holds on reference hardware | Priced separately in wave case |
| 6. Hardening | Localization, accessibility review, load/soak tests, save migration, credit updates | Zero critical bugs; wave health gate passes | 1-2 weeks |
| 7. Release | Event calendar, patch notes, server configuration, community showcase | Realm can stand alone as a reason to return | 1 week |

**Planning budget:** core design, engineering, and content implementation for a new wave realm is roughly **15-30 person-days**, plus **4-8 person-days** if it needs a new traversal or world system (water, sky, underground, reality rules). Commissioned environment art, music, VO, and translation sit on top and must be priced in the wave business case. These are planning ranges to validate in each wave's mini capacity gate, not quotes.

**Wave business case template:** one page per wave covering: realms, new verb(s), tech dependencies, per-discipline person-days, owner, art/audio/translation quotes, expected content hours, success metrics, cut list, and the smallest shippable version. A wave with no funded cut list does not start.

**Wave health metrics (all realms):**

| Metric | Target after 4 weeks live | If missed |
|---|---:|---|
| Favorite-place recall | ≥60% of surveyed players name a place in the new realm as a favorite or second favorite | Do not start the next realm; deepen the current one |
| Optional dungeon entry | ≥50% of new-realm players enter its signature dungeon once | Redesign the landmark hook and reward preview before adding more dungeons |
| Storm participation | ≥25% of active players in the first event window | Strengthen signposting and solo contribution; shorten the window |
| Re-visit intent | ≥55% say they intend to return for a specific place, build, boss, or friend | Fix the return reason; more map does not fix a missing reason |
| Stability | Crash-free ≥99% and join success ≥98% in the realm's first month | Hotfix and rollback tools take priority over new realms |

**Stop rule:** if the previous wave misses its favorite-place or re-visit targets, no new realm enters production. The expansion stops at the last good realm until the world is worth returning to. "Best game ever" is not the largest map; it is the map players cannot stop describing to friends.

---

## Continue the atlas

- [Crowns & Charters](KINGDOMS_AND_STRUCTURES.md) - NPC kingdoms, player-founded kingdoms, structures, diplomacy, opt-in war, succession, and the living simulation underneath.
- [Technology Roadmap](TECH_ROADMAP.md) - sixteen technical tracks, delivery by phase, service levels, moonshots, and what not to build.
- [Expansion Library](EXPANSION_LIBRARY.md) - more modes, weapons, systems, quality-of-life, accessibility, creator tools, and dream backlog, prioritized by wave.
