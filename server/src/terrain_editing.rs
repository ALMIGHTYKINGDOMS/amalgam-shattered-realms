//! Server-side guards and validation helpers for ordinary player terrain edits.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use common::{
    CachedSpatialGrid,
    comp::{self, ChatType, Content, Player, inventory::slot::InvSlotId},
    terrain::Block,
};
use common_net::msg::{ServerGeneral, server::TerrainEditRejectReason};
use common_state::{AreasContainer, BuildArea};
use common::uuid::Uuid;
use specs::Entity as EcsEntity;
use tracing::warn;
use vek::*;

use crate::{client::Client, settings::PlayerEditPolicy};

const RATE_WINDOW: Duration = Duration::from_secs(1);
const NOTICE_COOLDOWN: Duration = Duration::from_secs(1);
const MAX_SEEN_REQUESTS: usize = 256;
const MINING_TIMEOUT_SECS: f64 = 15.0;
const MAX_TRACKED_MINING_CELLS: usize = 8192;

#[derive(Clone, Copy)]
struct MiningHit {
    block: Block,
    damage: u8,
    last_hit: f64,
}

/// Per-character edit rate limits, request deduplication, throttled refusal
/// notices, and transient mining progress for natural terrain blocks.
#[derive(Default)]
pub struct PlayerEditGuard {
    rate_windows: hashbrown::HashMap<i64, VecDeque<Instant>>,
    seen_requests: hashbrown::HashMap<i64, VecDeque<u64>>,
    last_notice: hashbrown::HashMap<i64, Instant>,
    mining_progress: hashbrown::HashMap<(EcsEntity, Vec3<i32>), MiningHit>,
}

impl PlayerEditGuard {
    /// Record an edit attempt for the character. Returns `false` when the
    /// character already reached the per-second limit.
    pub fn allow_rate(&mut self, character_id: i64, max_per_second: u32, now: Instant) -> bool {
        let window = self.rate_windows.entry(character_id).or_default();
        while window
            .front()
            .is_some_and(|then| now.saturating_duration_since(*then) >= RATE_WINDOW)
        {
            window.pop_front();
        }
        if window.len() as u32 >= max_per_second.max(1) {
            false
        } else {
            window.push_back(now);
            true
        }
    }

    /// Returns `true` when this request ID was already seen for the character,
    /// otherwise remembers it.
    pub fn is_duplicate_request(&mut self, character_id: i64, request_id: u64) -> bool {
        let seen = self.seen_requests.entry(character_id).or_default();
        if seen.contains(&request_id) {
            return true;
        }
        if seen.len() >= MAX_SEEN_REQUESTS {
            seen.pop_front();
        }
        seen.push_back(request_id);
        false
    }

    /// Throttle repeated refusal chat messages for a character.
    pub fn allow_notice(&mut self, character_id: i64, now: Instant) -> bool {
        let allowed = self
            .last_notice
            .get(&character_id)
            .is_none_or(|last| now.saturating_duration_since(*last) >= NOTICE_COOLDOWN);
        if allowed {
            self.last_notice.insert(character_id, now);
        }
        allowed
    }

    /// Record one accepted mining hit by an entity on a natural block and
    /// return the accumulated hit count. Stale or mismatched progress starts
    /// over, and progress is tracked per entity.
    pub fn mining_hit(&mut self, entity: EcsEntity, pos: Vec3<i32>, block: Block, now: f64) -> u8 {
        let key = (entity, pos);
        let hit = self
            .mining_progress
            .get(&key)
            .filter(|hit| {
                hit.block == block
                    && now >= hit.last_hit
                    && now - hit.last_hit <= MINING_TIMEOUT_SECS
            })
            .map(|hit| MiningHit {
                block,
                damage: hit.damage.saturating_add(1),
                last_hit: now,
            })
            .unwrap_or(MiningHit {
                block,
                damage: 1,
                last_hit: now,
            });
        let damage = hit.damage;
        self.mining_progress.insert(key, hit);
        if self.mining_progress.len() > MAX_TRACKED_MINING_CELLS {
            self.mining_progress.retain(|_, hit| {
                now >= hit.last_hit && now - hit.last_hit <= MINING_TIMEOUT_SECS
            });
        }
        damage
    }

    /// Forget this entity's transient mining progress for a cell.
    pub fn clear_mining(&mut self, entity: EcsEntity, pos: Vec3<i32>) {
        self.mining_progress.remove(&(entity, pos));
    }

    /// Forget all transient mining progress for a cell, such as when a block
    /// is placed there.
    pub fn clear_cell(&mut self, pos: Vec3<i32>) {
        self.mining_progress.retain(|(_, cell), _| *cell != pos);
    }
}

/// Check whether the entity may edit the given cell under the current policy.
///
/// An enabled `CanBuild` component is the existing admin build mode and is
/// always allowed. Otherwise the configured [`PlayerEditPolicy`] applies.
pub fn check_edit_permission(
    policy: PlayerEditPolicy,
    can_build: Option<&comp::CanBuild>,
    build_areas: &AreasContainer<BuildArea>,
    kingdoms: &crate::kingdom::KingdomManager,
    player_uuid: Option<Uuid>,
    pos: Vec3<i32>,
) -> Result<(), TerrainEditRejectReason> {
    if can_build.is_some_and(|can_build| can_build.enabled) {
        return Ok(());
    }
    if let Some(kingdom) = kingdoms.claim_at(pos) {
        return if player_uuid.is_some_and(|uuid| kingdom.can_build(uuid)) {
            Ok(())
        } else {
            Err(TerrainEditRejectReason::ClaimDenied)
        };
    }
    match policy {
        PlayerEditPolicy::Disabled => Err(TerrainEditRejectReason::NoPermission),
        PlayerEditPolicy::ServerWide => Ok(()),
        PlayerEditPolicy::BuildAreas => {
            let inside_area = can_build.is_some_and(|can_build| {
                can_build.build_areas.iter().any(|area| {
                    build_areas
                        .areas()
                        .get(*area)
                        .is_some_and(|aabb| aabb.contains_point(pos))
                })
            });
            if inside_area {
                Ok(())
            } else {
                Err(TerrainEditRejectReason::ProtectedRegion)
            }
        },
    }
}

/// Localization key for a refused edit.
/// True when mining this block must be refused because it belongs to a
/// protected structure: a town or village building, a dungeon block or a
/// kingdom structure block. Player-placed blocks and ordinary terrain stay
/// breakable.
pub fn structure_mining_forbidden(
    world: &world::World,
    kingdoms: &crate::kingdom::KingdomManager,
    block: Block,
    pos: Vec3<i32>,
    player_placed: bool,
) -> bool {
    if player_placed {
        return false;
    }
    if kingdoms.config().is_structure_block(block) {
        return true;
    }
    if world
        .overworld_places()
        .is_protected_structure_block(pos, block)
    {
        return true;
    }
    use world::layer::dungeons::{FOOTPRINT_MAX, FOOTPRINT_MIN};
    let surface_z = world
        .sim()
        .get(pos.xy())
        .map(|chunk| chunk.alt.floor() as i32)
        .unwrap_or(i32::MAX);
    world.dungeons().dungeons.iter().any(|dungeon| {
        let origin = dungeon.origin;
        pos.x >= origin.x + FOOTPRINT_MIN.x
            && pos.x <= origin.x + FOOTPRINT_MAX.x
            && pos.y >= origin.y + FOOTPRINT_MIN.y
            && pos.y <= origin.y + FOOTPRINT_MAX.y
            && pos.z < surface_z
    })
}

pub fn reject_message_key(reason: TerrainEditRejectReason) -> &'static str {
    match reason {
        TerrainEditRejectReason::InsufficientItems => "hud-edit-refused-insufficient_items",
        TerrainEditRejectReason::InvalidItem => "hud-edit-refused-invalid_item",
        TerrainEditRejectReason::InvalidTarget => "hud-edit-refused-invalid_target",
        TerrainEditRejectReason::OutOfReach => "hud-edit-refused-out_of_reach",
        TerrainEditRejectReason::ProtectedRegion => "hud-edit-refused-protected_region",
        TerrainEditRejectReason::NoPermission => "hud-edit-refused-no_permission",
        TerrainEditRejectReason::DuplicateRequest => "hud-edit-refused-duplicate_request",
        TerrainEditRejectReason::StorageUnavailable => "hud-edit-refused-storage_unavailable",
        TerrainEditRejectReason::RateLimited => "hud-edit-refused-rate_limited",
        TerrainEditRejectReason::EditLimitReached => "hud-edit-refused-edit_limit",
        TerrainEditRejectReason::ClaimDenied => "hud-edit-refused-claim_denied",
        TerrainEditRejectReason::ClaimRequired => "hud-edit-refused-claim_required",
        TerrainEditRejectReason::ClaimLimitReached => "hud-edit-refused-claim_limit",
        TerrainEditRejectReason::ClaimTooClose => "hud-edit-refused-claim_too_close",
        TerrainEditRejectReason::AlreadyInKingdom => "hud-edit-refused-already_in_kingdom",
    }
}

/// Stable journal actor string for a player-controlled entity.
pub fn actor_for(player: Option<&Player>, fallback_entity: specs::Entity) -> String {
    player.map_or_else(
        || format!("entity:{fallback_entity:?}"),
        |player| format!("player:{}:{}", player.uuid(), player.alias),
    )
}

/// Send an authoritative rejection for a placement intent, plus a throttled
/// localized chat message.
pub fn send_edit_rejection(
    client: Option<&Client>,
    request_id: u64,
    pos: Vec3<i32>,
    reason: TerrainEditRejectReason,
    character_id: Option<i64>,
    alias: Option<&str>,
    guard: &mut PlayerEditGuard,
    now: Instant,
) {
    warn!(?alias, ?pos, ?reason, "Refused terrain edit");
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::TerrainEditResult {
            request_id,
            result: Err(reason),
        });
        if character_id.is_none_or(|character_id| guard.allow_notice(character_id, now)) {
            client.send_fallible(ServerGeneral::server_msg(
                ChatType::CommandError,
                Content::localized(reject_message_key(reason)),
            ));
        }
    }
}

/// Send a throttled localized refusal chat message for a mining hit.
pub fn notify_mining_refusal(
    client: Option<&Client>,
    character_id: i64,
    pos: Vec3<i32>,
    alias: Option<&str>,
    reason: TerrainEditRejectReason,
    guard: &mut PlayerEditGuard,
    now: Instant,
) {
    warn!(?alias, ?pos, ?reason, "Refused terrain edit");
    if guard.allow_notice(character_id, now)
        && let Some(client) = client
    {
        client.send_fallible(ServerGeneral::server_msg(
            ChatType::CommandError,
            Content::localized(reject_message_key(reason)),
        ));
    }
}

/// Returns `true` when an entity body overlaps the target cell.
pub fn cell_occupied(
    pos: Vec3<i32>,
    positions: &specs::ReadStorage<'_, comp::Pos>,
    bodies: &specs::ReadStorage<'_, comp::Body>,
    scales: &specs::ReadStorage<'_, comp::Scale>,
    pickups: &specs::ReadStorage<'_, comp::PickupItem>,
    spatial_grid: &CachedSpatialGrid,
) -> bool {
    let cell_min = pos.map(|e| e as f32);
    let cell_max = cell_min + 1.0;
    let center = (cell_min + 0.5).xy();
    for entity in spatial_grid.0.in_circle_aabr(center, 4.0) {
        if pickups.get(entity).is_some() {
            continue;
        }
        let (Some(entity_pos), Some(body)) = (positions.get(entity), bodies.get(entity)) else {
            continue;
        };
        let scale = scales.get(entity).map_or(1.0, |scale| scale.0);
        let radius = body.max_radius() * scale;
        let min = entity_pos.0 - Vec3::new(radius, radius, 0.0);
        let max = entity_pos.0 + Vec3::new(radius, radius, body.height() * scale);
        if min.x < cell_max.x
            && max.x > cell_min.x
            && min.y < cell_max.y
            && max.y > cell_min.y
            && min.z < cell_max.z
            && max.z > cell_min.z
        {
            return true;
        }
    }
    false
}

/// Predict the inventory slot `Inventory::push` will place an item in, so the
/// journal delta records the same slot before the item is granted.
pub fn find_inventory_push_slot(
    inventory: &comp::Inventory,
    item: &comp::Item,
) -> Option<InvSlotId> {
    if item.is_stackable()
        && let Some((slot_id, _)) = inventory.slots_with_id().find(|(_, slot)| {
            slot.as_ref().is_some_and(|existing| {
                existing == item && existing.amount() < existing.max_amount()
            })
        })
    {
        return Some(slot_id);
    }
    inventory
        .slots_with_id()
        .find(|(_, slot)| slot.is_none())
        .map(|(slot_id, _)| slot_id)
}
