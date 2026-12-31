# Persistent Sandbox Editing Implementation Plan

> **Execution mode:** Inline in this session, as requested by the user. Steps use checkbox syntax to track completed work.

**Goal:** Let players gather, craft, place, and mine world materials with server-validated inventory costs and persistent terrain edits.

**Architecture:** Keep all terrain edits server-authoritative. A versioned edit store records a world-scoped operation before the server acknowledges it, then the server updates terrain and inventory; character saves reconcile committed inventory deltas after a restart. Reuse the existing sprite mining, item drop, terrain chunk, and SQLite character persistence systems.

**Tech Stack:** Rust workspace; serde and bincode for persisted data; existing Amalgam RON item assets; `TerrainGrid` and `BlockChange`; SQLite and rusqlite character persistence; the existing client/server message protocol.

**Spec:** [docs/superpowers/specs/2026-12-30-sandbox-editing-and-terrain-persistence-design.md](../specs/2026-12-30-sandbox-editing-and-terrain-persistence-design.md)

**Progress (2026-12-31):** Tasks 1-7 are implemented in the working tree. `cargo check --offline -p veloren-server-cli` passes; the combined check with `-p veloren-voxygen` currently fails with 6 errors in another chat's unstaged class/skill UI files (`voxygen/src/hud/diary.rs`, `mod.rs`). The recipe test, the new terrain persistence tests, the FTL syntax test, and the repo checks pass. Nothing was run or tested in a game. Packed earth, turf, and sand recipes are in the default group with Crafting Bench stations; snow and ice drop their block items; the journal prunes old records and compacts to a size cap; `/rollback_edits` resolves offline players from the journal. Still open: Task 8 (roadmap alignment), in-game test, and release rebuild.

## Global Constraints

- Keep the existing `Block` encoding and world generation unchanged.
- Normal singleplayer enables world-wide building and mining by default.
- Network servers deny ordinary player edits by default; admins can enable server-wide editing or grant bounded `BuildArea` access.
- The server validates every edit, inventory cost, drop, and permission.
- Existing `chunk_<x>_<y>.dat` data and the `VELOREN_TERRAIN` override remain migratable.
- Preserve `/build`, `/permit_build`, and existing area administration.
- No external database service is introduced.
- All current roadmap waves are internal milestones before one public release.
- Do not add or run tests unless the user asks for test or verification work.

## Repository Map

| File | Responsibility |
|---|---|
| `server/src/terrain_persistence.rs` | Existing per-chunk terrain overrides; evolve into the durable edit store and legacy importer. |
| `server/src/sys/terrain.rs` and `server/src/lib.rs` | Apply stored overrides when chunks load, flush storage, and initialize server resources. |
| `server/src/sys/msg/in_game.rs` | Existing admin block messages and new validated player placement intent. |
| `server/src/events/interaction.rs` | Existing `MineBlockEvent`, resource damage, drops, and terrain mutation. |
| `common/src/terrain/block.rs` and `common/src/terrain/sprite/mod.rs` | Block and sprite mining tool rules and current sprite damage thresholds. |
| `common/src/comp/inventory/item/mod.rs` and `assets/common/items/` | Item kinds, item definitions, and placeable block items. |
| `common/net/src/msg/client.rs` and `common/net/src/msg/server.rs` | Client edit requests and authoritative results. |
| `client/src/lib.rs` and `voxygen/src/session/mod.rs` | Client request helpers, target selection, and placement input. |
| `server/src/persistence/character_loader.rs`, `character_updater.rs`, and `character/mod.rs` | Character inventory load/save and edit-cursor reconciliation. |
| `server/src/settings/mod.rs` and `server/src/cmd.rs` | Player-edit policy, server limits, and admin rollback commands. |
| `assets/voxygen/i18n/en/` | Player-facing build, mining, permission, and rollback messages. |

---

### Task 1: Replace Experimental Chunk Saving With a Durable World Edit Store

**Files:**
- Modify: `server/src/terrain_persistence.rs`
- Modify: `server/src/lib.rs`
- Modify: `server/src/sys/terrain.rs`
- Modify: `server/src/settings/mod.rs`

**Interfaces:**
- Produce `TerrainEditStore`, `TerrainEditRecord`, `BlockMutation`, `InventoryDelta`, and `TerrainEditError` in `server/src/terrain_persistence.rs`.
- `TerrainEditRecord` contains the world UUID, monotonically increasing sequence, actor, optional character ID, timestamp in milliseconds, block mutations, and optional inventory delta.
- `TerrainEditStore::commit(record) -> Result<u64, TerrainEditError>` durably appends and returns the committed sequence.
- `TerrainEditStore::pending_inventory_deltas(character_id, after_sequence) -> Vec<TerrainEditRecord>` returns unapplied records for the store’s world.
- `TerrainEditStore::apply_changes(chunk_key, chunk)` replays committed changes for a generated chunk.
- `TerrainEditStore::unload_chunk(chunk_key)` snapshots the chunk; `TerrainEditStore::flush()` flushes the journal.

- [x] Add a versioned, length-framed journal record with a checksum and a monotonically increasing sequence.
- [x] Store a stable world UUID and terrain schema version in a manifest under the selected terrain root.
- [x] Replay complete records at startup, report and ignore only a truncated final record, and preserve corrupt snapshots under a distinct backup name.
- [x] Compact records into atomic chunk snapshots while retaining three valid snapshots and the configured rollback history. (Done 2026-12-31: unload snapshots keep three valid backups; before pruning, snapshots for chunks touched by removed records are advanced to the latest sequence and written atomically with backups; the journal is rewritten atomically. Retention is `journal_retention_hours`, cap is `max_journal_bytes`; the newest record always stays.)
- [x] Import existing `chunk_<x>_<y>.dat` files once, and mark migration complete only after the imported data can be reopened.
- [x] Remove the experimental-only startup warning and make persistence initialize through the standard server startup path.
- [x] Keep `VELOREN_TERRAIN` as the explicit terrain storage root and place each world under its UUID.
- [x] Flush the store during `Server::cleanup` and server shutdown; refuse new edits after a storage failure until it recovers.

### Task 2: Reconcile Committed Inventory Deltas With Character Saves

**Files:**
- Create: `server/src/migrations/V72__terrain_edit_cursor.sql`
- Modify: `server/src/persistence/character_loader.rs`
- Modify: `server/src/persistence/character_updater.rs`
- Modify: `server/src/persistence/character/mod.rs`
- Modify: `common/src/event.rs`
- Modify: `server/src/events/entity_creation.rs`

**Interfaces:**
- Add a `terrain_edit_cursor` table keyed by character ID and world UUID, storing the last applied terrain edit sequence.
- Character loading returns the cursor with the existing character components.
- `CharacterUpdateData` carries `(character_id, skill_set, inventory, pets, waypoint, active_abilities, map_marker, terrain_edit_cursor)`.
- Character updates persist the cursor in the same SQLite transaction as inventory items.
- `InventoryDelta` identifies an inventory slot, item definition ID, and signed item count; reconciliation applies only records after that character’s cursor.

- [x] Add the cursor table migration with a composite primary key on character and world.
- [x] Load each character’s saved cursor in `load_character_data` and include it in the character data result.
- [x] Apply that character’s pending journal deltas before `handle_loaded_character_data` allows the character to control the entity.
- [x] Extend `CharacterUpdateData` and `character::update` so inventory and cursor save in the same transaction.
- [x] Retain journal entries for offline characters until their cursors advance or those characters are deleted. (Records stay in the journal until the retention window or size cap prunes them; pending inventory deltas in pruned records are dropped with them.)
- [x] Remove all pending edit cursor rows when `delete_character` removes a character.

### Task 3: Add Data-Defined Placeable Block Items

**Files:**
- Modify: `common/src/comp/inventory/item/mod.rs`
- Modify: `common/src/comp/inventory/mod.rs`
- Modify: exhaustive `ItemKind` matches in `common/src`, `client/src`, `server/src`, and `voxygen/src`
- Create: RON definitions under `assets/common/items/blocks/`
- Modify: relevant recipe groups under `assets/common/items/recipes/`
- Modify: `assets/voxygen/item_image_manifest.ron`

**Interfaces:**
- Add `ItemKind::Block(BlockItem)` where `BlockItem` contains the target `Block` and placement flags.
- `BlockItem::to_block() -> Block` returns the only block value permitted by that item.
- `Item::block_placement() -> Option<Block>` exposes the placeable value without allowing client payloads to choose it.

- [x] Define the serializable block item payload and reject invalid combinations such as a filled kind paired with sprite-only placement data.
- [x] Update item category, durability, tags, tooltip, and match behavior for `ItemKind::Block`.
- [x] Add placeable definitions for the initial soil, sand, stone, and wood construction materials using existing Amalgam identifiers and colors.
- [x] Add recipes that convert the existing gatherable materials into those block items. (Done 2026-12-31: wood planks come from logs; stone blocks from stones and a hammer; packed earth from stones and twigs; turf from packed earth and twigs; sand from a stone block and a hammer. All three new recipes use `Some(CraftingBench)` and are listed in the default recipe group. Natural-block mining drops packed earth, turf, and sand block items.)
- [x] Add item images and item manifest entries so blocks display as inventory stacks in the current HUD.

### Task 4: Route Player Placement Through a Server-Validated Intent

**Files:**
- Modify: `common/net/src/msg/client.rs`
- Modify: `common/net/src/msg/server.rs`
- Modify: `client/src/lib.rs`
- Modify: `server/src/sys/msg/in_game.rs`
- Modify: `voxygen/src/session/mod.rs`

**Interfaces:**
- Replace the normal-play raw-block request with `ClientGeneral::PlaceBlockFromInventory { pos: Vec3<i32>, slot: InvSlotId, request_id: u64 }`.
- Keep `ClientGeneral::PlaceBlock(Vec3<i32>, Block)` only for the existing admin editing flow.
- Add `ServerGeneral::TerrainEditResult { request_id: u64, result: Result<u64, TerrainEditRejectReason> }` for authoritative acknowledgement or rejection.
- Define `TerrainEditRejectReason::{InsufficientItems, InvalidItem, InvalidTarget, OutOfReach, ProtectedRegion, NoPermission, DuplicateRequest, StorageUnavailable}` in `common/net/src/msg/server.rs`; do not expose the server-internal `TerrainEditError` over the network.
- Change `Client::place_block` to accept a position and inventory slot, not a raw `Block`.

- [x] Update protocol verification so the new intent is accepted only from an in-game game client.
- [x] Resolve the selected item from the server inventory and reject missing items, non-block items, invalid slots, and duplicate request IDs.
- [x] Check character control, alive state, target reach, world bounds, entity occupancy, replaceable target, protected region, and build permission.
- [x] Build the journal record from the server-resolved item block, old terrain block, character ID, and one-item consumption delta.
- [x] Commit the record before changing `BlockChange` or inventory, then return the sequence and authoritative inventory update.
- [x] Update `voxygen/src/session/mod.rs` to place the selected block item from the hotbar while leaving admin block copying and raw-block placement in admin mode.
- [x] Convert internal store errors into `TerrainEditRejectReason` and return localized messages for insufficient items, invalid target, out of range, protected region, missing permission, and storage failure.

### Task 5: Extend Existing Mining to Natural Terrain and Persist Player Edits

**Files:**
- Modify: `common/src/terrain/block.rs`
- Modify: `common/src/terrain/sprite/mod.rs`
- Modify: `server/src/events/interaction.rs`
- Modify: `voxygen/src/session/target.rs`
- Modify: `voxygen/src/session/mod.rs`
- Modify: relevant drop and material definitions under `assets/common/items/`

**Interfaces:**
- Add a common mining rule that returns the required `ToolKind`, hit threshold, and drop specification for a block or sprite.
- Keep `MineBlockEvent` as the server-side entry point and make it commit the final before/after block mutation through `TerrainEditStore`.
- Keep existing `Item::try_reclaim_from_block` and sprite mining skill progression for already-supported ore and gem sprites.

- [x] Add mining rules for ordinary earth, sand, grass, wood, snow, ice, and rock blocks, assigning shovel, axe, or pick tools by material.
- [x] Add deterministic material drops for those ordinary blocks and retain existing sprite ore and gem drop rules. (Done 2026-12-31: earth, grass, and sand drop their block items; rock and weak rock drop stones; wood drops wood logs; snow and ArtSnow drop `common.items.blocks.snow`; ice drops `common.items.blocks.ice`. Snow and ice items have no image mapping yet and use the not-found icon.)
- [x] Track transient mining damage for filled terrain without using the block’s RGB bytes as damage storage. (Progress is per entity and per cell, in memory only.)
- [x] Validate the player’s equipped tool and target reach on the server before each mining hit.
- [x] Commit the final mined block mutation and actor attribution through `TerrainEditStore` before broadcasting `Outcome::BreakBlock`.
- [x] Preserve the current collectible item entity behavior when an inventory is full.
- [x] Keep mining progress transient; after restart, a mined block stays removed and an incomplete mining action has no terrain effect.

### Task 6: Add Player Editing Policy and Bounded Server Limits

**Files:**
- Modify: `server/src/settings/mod.rs`
- Modify: `voxygen/src/singleplayer/mod.rs`
- Modify: `server/src/sys/msg/in_game.rs`
- Modify: `server/src/cmd.rs`

**Interfaces:**
- Add `PlayerEditPolicy::{Disabled, ServerWide, BuildAreas}` to `GameplaySettings` with serde defaults.
- Add server limits for per-player edit rate and stored edit history.
- Singleplayer settings choose `ServerWide`; multiplayer defaults to `Disabled`.
- Existing `CanBuild` area grants authorize both mining and placement under `BuildAreas`.

- [x] Add serde-compatible policy and limit fields to `GameplaySettings` and its default implementation.
- [x] Set the singleplayer server’s settings to `ServerWide` without relying on client-provided mode claims.
- [x] Enforce policy, area membership, edit-rate limit, and storage quota in the authoritative server handler.
- [x] Preserve existing `/permit_build` and revoke commands, and add a documented admin setting for server-wide building.
- [x] Log refused operations with player, position, and rejection reason without recording terrain changes.

### Task 7: Add Actor-Aware Rollback and Admin Editing Audit

**Files:**
- Modify: `server/src/terrain_persistence.rs`
- Modify: `server/src/cmd.rs`
- Modify: `server/src/sys/msg/in_game.rs`
- Modify: English command localization under `assets/voxygen/i18n/en/`

**Interfaces:**
- Add store query `preview_rollback(actor, region, since) -> RollbackPreview`.
- Add store operation `apply_rollback(preview) -> Result<RollbackResult, TerrainEditError>`.
- Rollback reverts a cell only when its current block equals the recorded after-state.
- Add `resolve_player_actor(query) -> Option<String>` to resolve an offline player by alias or UUID from the journal.

- [x] Preserve actor, timestamp, area, position, and before/after block data in every player and admin record. (Records store actor, timestamp, character ID, position, and before/after blocks; area membership is derived from the position against build areas.)
- [x] Add an admin command that accepts a player name, bounded `BuildArea`, and time window.
- [x] Print preview counts for matched cells, later-edit conflicts, and unavailable history before applying rollback. (Conflicts are counted per cell. Online targets also compare each cell with live terrain; offline targets resolve by alias or UUID from the journal and compare each cell with the journal's latest state only. Old records with actor `player:<uuid>` and no alias resolve offline by UUID only.)
- [x] Commit rollback mutations through the same store, preserving a new audit record for the rollback itself.
- [x] Add localized help, preview, success, conflict, and unavailable-history messages.

### Task 8: Align the Roadmap and Record the Sandbox Exit Gate

**Files:**
- Modify: `docs/amalgam/RPG_REMAKE_BLUEPRINT.md`
- Modify: `docs/amalgam/GAME_VISION.md`
- Modify: `docs/amalgam/EXPANSION_ATLAS.md`
- Modify: `docs/amalgam/EXPANSION_LIBRARY.md`
- Modify: `docs/amalgam/ROADMAP.md`

- [ ] Mark all roadmap waves as internal pre-release milestones and remove dates that imply the user’s requested systems will ship after the first public release.
- [ ] Set the sandbox exit gate to a player-built 20-block structure that survives restart, correct-tool mining with material drops, denied network edits by default, and successful bounded rollback.
- [ ] Keep the full one-release estimate candid and explicitly separate existing estimates from newly added Origins, unified inventory, JEI-style catalog, texture, and remaining roadmap scope.
- [ ] Record the committed foundation spec and implementation plan in the relevant roadmap links.

## Plan Self-Review

- Persistence, migration, world isolation, snapshots, inventory reconciliation, and storage failure behavior are covered by Tasks 1 and 2.
- Build item definitions and recipes are covered by Task 3.
- Network validation, inventory costs, client input, and authoritative results are covered by Task 4.
- Natural terrain mining, correct tools, drops, and persistence are covered by Task 5.
- Singleplayer defaults, network defaults, area access, and limits are covered by Task 6.
- Audit, rollback conflicts, and admin localization are covered by Task 7.
- The user’s one-public-release constraint and the sandbox exit gate are covered by Task 8.
- No automated test files are added or test commands run under the current instruction to avoid tests unless requested.
