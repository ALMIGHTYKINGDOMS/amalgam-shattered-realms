# Amalgam Sandbox Editing and Terrain Persistence

- **Date:** 2026-12-30
- **Status:** draft for user review
- **Scope:** roadmap items A1, A2, A3, and K1: survival building, buildable blocks, real mining, and persistent terrain edits.
- **Related:** [RPG remake blueprint](../../amalgam/RPG_REMAKE_BLUEPRINT.md), [game vision](../../amalgam/GAME_VISION.md), [technical roadmap](../../amalgam/TECH_ROADMAP.md)

## 1. Product direction

Amalgam is an open-world voxel RPG with the exploration, gathering, building,
crafting, and sharing loop of a sandbox game. The player must be able to gather
materials, make or obtain block items, place those items in the world, and mine
terrain for useful drops. Those changes must belong to the correct world and
survive normal server restarts.

The repository roadmap is the complete pre-release scope. Its current Waves 0
through 5 become internal milestones for one public release; no roadmap wave is
scheduled after launch. This user-selected release constraint supersedes
existing roadmap text that currently labels waves as post-1.0; the roadmap
documents must be re-baselined to show those waves as pre-launch milestones.
The new character choices, unified character and
inventory screen, equipment, quest and skill tabs, searchable recipe catalog,
class and Origin progression, respec, weapon crafting, a realistic-material
pass that keeps the voxel look, and the remaining roadmap systems are part of
that same release. This design covers the sandbox foundation only. It does not
claim those other systems are complete.

The terrain art direction is approved as realistic materials in the existing
voxel style: keep the block silhouettes and Amalgam palette, then add original
tileable surface detail, restrained normal and roughness variation, and
world-aligned mapping that remains consistent across chunk seams and distant
terrain. That rendering work gets its own design and milestone.

The existing character creator remains the entry point and will be expanded in
its own design. Existing admin build tools remain available for administration
and world editing.

## 2. Goals

1. Let a normal singleplayer character place and mine blocks using inventory
   items and equipped tools.
2. Make the server authoritative for target positions, reach, tool tier,
   permissions, inventory costs, drops, and terrain mutations.
3. Keep edits isolated to a stable world identity and preserve them across
   server restarts, chunk unloads, and supported save migrations.
4. Provide a safe multiplayer permission model and a usable admin rollback
   path.
5. Reuse the existing terrain, inventory, recipe, and server systems rather
   than introducing a second game state or an external database service.

## 3. Approaches considered

| Approach | Benefits | Costs and risks | Decision |
|---|---|---|---|
| Keep chunk snapshots and save only on unload | Smallest code change; current `TerrainPersistence` already stores block overrides | A crash can lose recent edits; `maintain()` is empty; storage is not clearly scoped to a world; no edit audit for rollback | Rejected for player building |
| Add a versioned, append-only edit journal with atomic chunk snapshots | Durable accepted edits, replay after restart, edit history for rollback, and bounded snapshot loading; stays inside the server save system | Requires journal framing, recovery, compaction, and migration from current chunk files | **Chosen** |
| Move world state to a database service | Strong transaction and query tools | Adds operations, deployment, migration, and failure modes that do not fit the current standalone server | Rejected |

## 4. Player-facing behavior

### 4.1 Building

- A buildable block is a data-defined inventory item. Its definition maps to a
  legal `Block` or sprite configuration and declares placement rules. The
  client selects a stack and requests placement at a target cell; it never
  chooses an arbitrary raw `Block` value for normal play.
- The server checks that the player is alive and controlling their character,
  has the selected item, is within interaction reach, has permission in the
  target area, and is placing into a replaceable cell. It also rejects cells
  outside the world, cells occupied by an entity, and edits blocked by a
  protected area.
- The accepted operation consumes exactly one item and records the resulting
  block. A repeated request identifier cannot consume or place twice.
- Block placement uses the current inventory and hotbar model. It does not
  create a separate creative-only inventory for survival play.

### 4.2 Mining

- Mining targets a cell and selects a tool slot. The client may show predicted
  progress, but the server computes the required duration, validates the tool
  tier, and decides whether the block can be mined.
- Mineable block and sprite definitions provide hardness, required tool tier,
  and deterministic drop rules. Non-mineable world features remain protected
  unless an administrator uses the existing build tools.
- On completion, the server removes the block and grants its drop. If the
  inventory has no room, the drop becomes a collectible world item rather than
  being deleted.
- A valid but under-tier tool produces clear feedback and does not remove the
  block or create a drop.

### 4.3 Recipes and crafted equipment

Build items and mined materials use the existing recipe and inventory data
systems. This slice supplies the safe item-to-block and block-to-drop rules
that later recipes depend on. The separate crafting and character designs must
make crafted weapons equipable and usable, and must provide both an always
available searchable recipe catalog and a station view that enforces station
requirements.

## 5. Permission model

- Singleplayer worlds grant the controlling character world-wide building and
  mining access by default.
- Network servers default to no ordinary player edits. An administrator can
  enable server-wide editing or grant bounded `BuildArea` access using the
  existing permission tools. Mining and placement use the same area policy.
- Server settings can disable ordinary edits, set per-player edit and storage
  limits, and protect configured world regions. Administrative build actions
  can bypass player inventory costs but are still attributed in the edit log.
- Permission checks happen on the server for every operation. A client-side
  preview or permission indicator is advisory only.

## 6. Architecture and data flow

```text
Player input and selected inventory slot
        |
        v
Client intent: place build item / start or cancel mining
        |
        v
Server validates identity, reach, world, area, target, tool, and inventory
        |
        v
Terrain edit store appends a versioned, checksummed edit batch and flushes it
        |
        v
Server applies the inventory and terrain changes, then broadcasts the result
        |
        +--> chunk snapshot compaction and backup rotation
        +--> actor/time edit history for admin rollback
```

### 6.1 Network protocol

Replace the normal-play use of `ClientGeneral::PlaceBlock(Vec3<i32>, Block)`
with intent messages that identify the requested inventory slot and target.
Mining messages identify a target and tool slot and support cancellation. Each
edit request has a bounded request identifier for deduplication. The server
returns an accepted result with authoritative terrain and inventory updates, or
a reason such as insufficient items, out of reach, protected area, invalid
target, or insufficient tool tier.

The old block-payload path remains only for the admin editing flow and is still
gated by administrative permissions. It must use the same persistence and
audit path so an admin edit cannot bypass save consistency.

### 6.2 Terrain edit store

- Replace the experimental-only persistence lifecycle with a supported
  `TerrainEditStore` owned by the server for each world.
- Each accepted batch contains a monotonically increasing sequence, world ID,
  actor, timestamp, affected positions, old/new block values, and the exact
  inventory delta for a player action. Records are length-framed and
  checksummed so startup can identify a truncated or corrupt tail.
- The server acknowledges an edit only after its batch is durably appended.
  Edits from one server tick can share one journal write and flush. If the
  journal cannot be flushed, the operation is rejected before inventory or
  terrain is changed, and the server reports that the world is read-only until
  storage is healthy.
- On startup, load the latest valid versioned chunk snapshots and replay newer
  journal records. A truncated final record is ignored and reported; earlier
  complete records remain available. A malformed snapshot is preserved as a
  named backup and is never silently treated as an empty edited chunk.
- On character load, reconcile that character's committed world-edit inventory
  deltas before allowing control. Persist a per-character, per-world edit
  cursor atomically with the inventory through the existing SQLite character
  updater. Reapply only records after that cursor, in journal order. Keep
  records needed by offline characters until their cursor is saved or their
  character is deleted. This closes the crash window between a durable terrain
  edit and the normal periodic character save.
- Compact journal history into atomic chunk snapshots at a bounded size or
  interval. Retain the last three valid snapshots and enough actor-attributed
  journal history to support the configured rollback window.
- Flush and close the journal during clean shutdown. A crash can discard only
  edits that were not acknowledged to clients.

### 6.3 World identity and migration

- Each saved world receives a stable UUID and a manifest containing its
  generator identity, seed or map identity, and terrain schema version. Its
  edits are stored beneath that world’s save root; two worlds cannot share
  block overrides accidentally.
- Keep the `VELOREN_TERRAIN` environment variable as an explicit storage-root
  override, while namespacing world data under the stable world UUID.
- On first startup after upgrade, import existing `chunk_<x>_<y>.dat` files
  into the new store once, record migration completion in the manifest, and
  preserve the source files until the imported snapshots have been reopened
  successfully. Existing world edits are not discarded.
- Replace the `experimental_terrain_persistence` warning-only setting with a
  supported save configuration. An old configuration file still loads; the
  old terrain files are migrated instead of being treated as an unsupported
  experimental format.

### 6.4 Audit and rollback

- Every player and administrator edit records actor, time, area, position, and
  before/after block values.
- Administrators can preview and apply rollback for one player or selected
  region and time window. Rollback restores a cell only if it still matches
  the edit being reversed; later edits are reported as conflicts and are not
  overwritten.
- Region limits and per-player rate/storage quotas are server-configurable.
  Refused actions provide a reason and do not consume items.

## 7. Compatibility and scope boundaries

- Keep the current `Block` encoding and world generation unchanged. New
  build/drop metadata refers to existing block and sprite identifiers.
- Preserve existing admin `/build`, `/permit_build`, and area management
  behavior while routing their mutations through the supported store.
- This foundation does not implement hunger, seasons, farming, personal land
  claims, the class/origin system, quest progression, the new menu, the
  searchable recipe UI, or the terrain material and shader pass. Each remains
  in the full pre-release roadmap and must be designed and completed before
  the single public launch.
- The game must not copy Minecraft names, code, art, sounds, recipes, or
  proprietary presentation. The implementation uses original Amalgam data and
  terminology.

## 8. Acceptance outcomes

1. In a new singleplayer world, a player can obtain or craft a block stack,
   place at least 20 blocks, restart the server, and see the same structure.
2. A player can mine an ordinary block and an ore node with a suitable tool,
   receive their configured drops, and collect drops after a full-inventory
   result. An under-tier tool cannot silently remove the target.
3. A modified client cannot place an arbitrary block, mine out of reach, spend
   inventory it does not own, edit a protected area, or replay one request to
   duplicate a block or item.
4. Two players attempting to edit the same cell produce one authoritative
   result and no duplicate inventory mutation.
5. Networked servers deny edits by default; a bounded administrator grant
   permits edits only inside its configured area.
6. Admin rollback can preview and restore a selected player’s edits while
   preserving later conflicting edits.
7. A clean restart replays acknowledged journal entries. A truncated journal
   tail does not erase earlier committed edits, and existing chunk persistence
   data is imported without losing the source copy during migration.
8. If durable storage fails, the server rejects further edits instead of
   acknowledging unsaved terrain or charging inventory for an uncommitted
   action.

## 9. Review checklist

- The first implementation plan should be limited to this foundation and its
  direct prerequisites; the full game remains one release with internal
  milestones.
- Do not start story quests that require construction or mining before this
  slice meets its acceptance outcomes.
- Later character, UI, recipe, quest, content, hosting, and release designs
  must use the same server-authoritative inventory and save rules.
