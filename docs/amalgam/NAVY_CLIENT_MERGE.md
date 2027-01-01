# Navy Client Merge

Branch: `navy-pirates` (worktree `C:/tmp/navy-pirates`).
Client work (Voxygen) stays with the merge chat. This file lists every line
the client side needs from this branch and every file that clashes with
`origin/mythic-beasts`.

## Client lines needed

Players type `/ship ...` and `/rank`; the server sends localized chat text.
This round adds one small Voxygen sound hook (see below) plus the shared navy
assets/configs. The client needs the Fluent lines and the sound lines below.

### `assets/voxygen/i18n/en/command.ftl`

All navy lines live in `command.ftl:99-164`. Updated line 99 and new lines this round:

| Line | Key | Text |
| --- | --- | --- |
| 99 | `command-ship-desc` | Updated navy help with buy, market, manifest, upgrades, upgrade, fleet, work, crew, pay, break, navy, flagship and king. |
| 139 | `command-ship-fleet` | `Fleet order { $order } on { $ships } ships ({ $target }). { $message }` |
| 140 | `command-ship-fleet_failed` | `Cannot order fleet: { $reason }` |
| 141 | `command-ship-upgraded` | `Fitted { $upgrade } tier { $tier } to { $ship } for { $coins } coins.` |
| 142 | `command-ship-upgrade_failed` | `Cannot craft upgrade: { $reason }` |
| 143 | `command-ship-upgrades` | `{ $ship } upgrades: { $list }` |
| 144 | `command-ship-upgrades_failed` | `Cannot list upgrades: { $reason }` |
| 145 | `command-ship-market` | `Port market (tariff { $tariff }%): { $list }` |
| 146 | `command-ship-bought` | `Bought { $amount } x { $item } into { $ship } for { $coins } coins. Hold { $used }/{ $capacity }.` |
| 147 | `command-ship-buy_failed` | `Cannot buy cargo: { $reason }` |
| 148 | `command-ship-manifest` | `{ $ship } manifest: { $cargo }. Hold { $used }/{ $capacity } (free { $free }). Tariff { $tariff }%.` |
| 149 | `command-ship-manifest_failed` | `Cannot show manifest: { $reason }` |
| 150 | `command-ship-work` | `Harbour work: { $list }. Active: { $active }.` |
| 151 | `command-ship-contract` | `Accepted: { $title }. { $description } Reward { $reward } coins. Deadline day { $deadline }.` |
| 152 | `command-ship-work_failed` | `Cannot take harbour work: { $reason }` |
| 153 | `command-ship-crew` | `{ $ship } crew ({ $crew }): { $list }. Wages { $wages } coins per day, morale { $morale }.` |
| 154 | `command-ship-crew_failed` | `Cannot show crew: { $reason }` |
| 155 | `command-ship-paid` | `Paid { $paid } coins to { $crew } crew on { $ship }. Morale { $morale }.` |
| 156 | `command-ship-pay_failed` | `Cannot pay crew: { $reason }` |
| 157 | `command-ship-break` | `Blockade pressure { $progress }/{ $threshold }: { $status }. Helpers: { $contributors }. { $message }` |
| 158 | `command-ship-break_failed` | `Cannot break blockade: { $reason }` |
| 159 | `command-ship-navy_hired` | `Hired an NPC navy for blockade { $blockade }. It arrives in { $ticks } ticks.` |
| 160 | `command-ship-navy_failed` | `Cannot hire NPC navy: { $reason }` |
| 161 | `command-ship-flagship` | `{ $message }` |
| 162 | `command-ship-flagship_failed` | `Cannot mark flagship: { $reason }` |
| 163 | `command-ship-king` | `Pirate King fleet battle: { $status }. Your ships { $ships }, enemy ships { $enemy }. Flagship { $flagship } ({ $art }). Power { $power }. Reward stacks { $reward }. Quest step { $step }. { $message }` |
| 164 | `command-ship-king_failed` | `Cannot fight the Pirate King: { $reason }` |

### `assets/voxygen/i18n/en/name.ftl`

The navy block is `name.ftl:971-1023`. New lines this round:

| Line | Key | Text |
| --- | --- | --- |
| 1011 | `navy-fleet-order-patrol` | Patrol |
| 1012 | `navy-fleet-order-form` | Form Up |
| 1013 | `navy-fleet-order-focus` | Focus Fire |
| 1014 | `navy-fleet-order-hold` | Hold |
| 1015 | `navy-fleet-order-retreat` | Retreat |
| 1016 | `navy-upgrade-sails` | Sails |
| 1017 | `navy-upgrade-hull` | Reinforced Hull |
| 1018 | `navy-upgrade-cannons` | Cannons |
| 1019 | `navy-upgrade-figurehead` | Figurehead |
| 1020 | `navy-work-escort` | Escort a Trade Ship |
| 1021 | `navy-work-hunt` | Hunt a Named Monster |
| 1022 | `navy-work-rescue` | Rescue a Stranded Crew |
| 1023 | `navy-work-deliver` | Deliver Cargo |

### Sound hook (Voxygen)

Sea sounds now travel through the existing outcome/sound system:

- `common/src/outcome.rs:163-166` adds `Outcome::NavySfx { pos, kind }` (and
  the position arm at line 316). `common/src/navy.rs` defines `NavySfxKind`
  (17 events) and queues `pending_sfx`; `server/src/sys/navy.rs` drains it into
  `EventBus<Outcome>`.
- `voxygen/src/audio/sfx/mod.rs:100` imports `navy::NavySfxKind`, line 224 adds
  `SfxEvent::Navy(NavySfxKind)`, and lines 596-612 handle `Outcome::NavySfx` and
  call the normal `audio.emit_sfx` trigger table. `voxygen/src/scene/particle.rs:843`
  adds the new outcome to the no-particle match arm.
- `assets/voxygen/audio/sfx.ron:2711-2796` adds the 17 `Navy(...)` trigger
  entries pointing at `voxygen.audio.sfx.navy.*`.
- `assets/voxygen/i18n/en/item/items/internal.ftl:323` adds
  `sprite-navy-pirate_king_crown = Pirate King's Crown`.

### Shared asset configs

These files are on the branch and load through the existing asset pipeline.
No new client Rust line is needed for them.

- `assets/common/entity/navy/kraken.ron`
- `assets/common/entity/navy/leviathan.ron`
- `assets/common/entity/navy/pirate_captain.ron`
- `assets/common/loot_tables/navy/kraken.ron`
- `assets/common/loot_tables/navy/leviathan.ron`
- `assets/common/loot_tables/navy/pirate_captain.ron`
- New item config `assets/common/items/navy/pirate_king_crown.ron` plus
  `assets/voxygen/element/items/navy/pirate_king_crown.png` (unique Pirate King
  fleet-battle drop). Added to `item_i18n_manifest.ron`, `loot_tables/navy/pirate_king.ron`,
  `trading/unsellable_materials.ron` and `pirate_king_lair.ron`.
- New own-art assets for 14 entries (sail variants, cannons, figureheads, dock
  and harbour props, Pirate King flagship): VOX in `assets/voxygen/voxel/npc/navy/`,
  textures in `assets/voxygen/texture/navy/`, icons in
  `assets/voxygen/element/items/navy/`, animations in `assets/common/navy/animations/`,
  manifest `assets/common/navy/custom_art.ron`. Generator:
  `scripts/generate_navy_art.py`.
- New sea sound files in `assets/voxygen/audio/sfx/navy/`:
  `cannon_reload.ogg`, `wave_wash.ogg`, `rigging.ogg`, `boarding_clash.ogg`,
  `pirate_king_voice.ogg`, `ghost_whisper.ogg`, `kraken_call.ogg`,
  `leviathan_call.ogg` (all listed in `assets/common/navy/audio.ron`).

### Client art binding (this round)

- `voxygen/src/scene/navy_art.rs` is the client binding table. It lists all
  26 `NAVY_ART` entries with their client path (`ship_model`, `ship_sail_overlay`,
  `ship_cannon_overlay`, `ship_figurehead_overlay`, `flagship_model`,
  `harbour_prop_object`, `harbour_worker`, `night_creature`, `boss_model`).
  The common test `every_navy_manifest_entry_is_bound_in_client_path` checks
  every manifest id appears there and every model/texture file exists.
- `voxygen/src/scene/figure/load.rs` (`navy_ship_mesh`) loads the navy VOX hull
  and composes the sail, cannon and figurehead overlay layers. New ship bodies
  `NavySloop`, `NavyTradeCog`, `NavyWarship`, `GhostShip`, `PirateKingShip`
  are in `common/src/comp/body/ship.rs` and `ship_manifest.ron`.
- 13 prop art ids are new `object::Body` variants (76-88), listed in
  `assets/voxygen/voxel/object_manifest.ron`; `server/src/sys/navy.rs` spawns
  harbour props (`dock_jetty`, `harbour_crane`, `harbour_crate`,
  `harbour_tavern_sign`) from `NavyState::pending_prop_spawns`.
- `common/src/comp/body/object.rs` has `navy_prop_body(art_id)`.
- New FTL keys: `command-ship-ram`, `command-ship-ram_failed`,
  `command-ship-resist`, `command-ship-resist_failed`; `command-rank-info` now
  has `{ $pay }`; `command-ship-desc` lists `ram` and `resist`.
- New unique drop: `common.items.navy.mermaid_trident` (`Mermaid's Trident`)
  with config `assets/common/items/navy/mermaid_trident.ron`, icon
  `assets/voxygen/element/items/navy/mermaid_trident.png`, loot table
  `assets/common/loot_tables/navy/mermaid.ron`, unsellable entry and FTL.

### Not connected on the client side

- No Voxygen UI panel, button, keybind or prompt exists for crew, wages,
  blockades, the Pirate King chain, fleets, markets, upgrades, ranks, convoys,
  boarding or mermaid resist yet. All actions use `/ship` chat commands and
  `/rank`; replies arrive as localized chat text.
- Voxygen was checked with `cargo check --release -p veloren-voxygen` this
  round; the art binding compiles, but no in-window render was viewed on
  David's PC (batch/headless rule).

## Merge status with `origin/mythic-beasts`

`origin/mythic-beasts` was merged into `navy-pirates` in commit `8c4c78f
Merge origin/mythic-beasts into navy-pirates`. Conflicts were resolved keeping
both navy and mythic content; the tree merges cleanly now.

## Files that had clashes with `origin/mythic-beasts`

Computed with:

```sh
cd /c/tmp/navy-pirates
git diff --name-only $(git merge-base HEAD origin/mythic-beasts)..HEAD | sort > /tmp/ours.txt
git diff --name-only $(git merge-base HEAD origin/mythic-beasts)..origin/mythic-beasts | sort > /tmp/theirs.txt
comm -12 /tmp/ours.txt /tmp/theirs.txt
```

Clashing files (changed on both branches since the merge base):

- `assets/common/item_i18n_manifest.ron`
- `assets/voxygen/i18n/en/item/items/crafting.ftl`
- `assets/voxygen/i18n/en/name.ftl`
- `common/src/lib.rs`
- `server/src/character_creator.rs`
- `server/src/cmd.rs`
- `server/src/events/entity_creation.rs`
- `server/src/events/inventory_manip.rs`
- `server/src/events/mounting.rs`
- `server/src/lib.rs`
- `server/src/persistence/character/mod.rs`
- `server/src/persistence/mod.rs`
- `server/src/state_ext.rs`
- `server/src/sys/animals.rs`
- `server/src/sys/mod.rs`

Notes for the merge chat:

- `assets/voxygen/i18n/en/name.ftl` and `server/src/cmd.rs` have direct line
  clashes. Keep both sides: mythic strings/commands and the navy block above.
- The other shared server/common files were changed on `navy-pirates` to repair
  stale server compile errors (`tech_era`, arrow/saddle borrows, mount/comm and
  animal systems). Re-apply those minimal fixes if `origin/mythic-beasts` wins
  a hunk, or use the fixed version from this branch.
- `docs/amalgam/NAVY_CLIENT_MERGE.md` is new on this branch and does not clash.
