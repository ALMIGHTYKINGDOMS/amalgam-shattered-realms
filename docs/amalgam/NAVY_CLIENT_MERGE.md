# Navy Client Merge

Branch: `navy-pirates` (worktree `C:/tmp/navy-pirates`).
Client work (Voxygen) stays with the merge chat. This file lists every line
the client side needs from this branch and every file that clashes with
`origin/mythic-beasts`.

## Client lines needed

This round adds no Voxygen Rust code. Players type `/ship ...` and `/rank`;
the server sends localized chat text. The client needs the Fluent lines below
and the shared navy assets/configs already on the branch.

### `assets/voxygen/i18n/en/command.ftl`

All navy lines live in `command.ftl:99-152`. New lines this round:

| Line | Key | Text |
| --- | --- | --- |
| 99 | `command-ship-desc` | Updated navy help with buy, market, manifest, upgrades, upgrade, fleet and work. |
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

### Shared asset configs

These files are on the branch and load through the existing asset pipeline.
No new client Rust line is needed for them.

- `assets/common/entity/navy/kraken.ron`
- `assets/common/entity/navy/leviathan.ron`
- `assets/common/entity/navy/pirate_captain.ron`
- `assets/common/loot_tables/navy/kraken.ron`
- `assets/common/loot_tables/navy/leviathan.ron`
- `assets/common/loot_tables/navy/pirate_captain.ron`
- Existing sea-loot items in `assets/common/items/navy/`: `ghost_sails.ron`,
  `serpent_fang.ron`, `crew_relic.ron`, `mermaid_pearl.ron` (used by upgrade
  recipes; no new item configs this round).

### Not connected on the client side

- No Voxygen UI panel, button, keybind or prompt exists for fleets, markets,
  upgrades or harbour work yet. All actions use `/ship` chat commands and
  `/rank`; replies arrive as localized chat text.
- No new Voxygen source file is changed by this branch. The merge chat only
  needs to take the Fluent lines above (or merge the two FTL files) and keep
  the shared config assets.

## Files that clash with `origin/mythic-beasts`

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
