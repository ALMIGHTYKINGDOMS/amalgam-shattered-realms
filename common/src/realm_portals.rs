//! Player-built realm portals.
//!
//! Each realm has its own glowing frame block. A player builds a rectangular
//! door frame from those blocks and uses the realm's shard on it. Realms that
//! have no generated content yet stay locked and show a "coming soon" message.

use crate::{
    bosses::{BOSSES, REALMS, RealmDef, RealmPortalDef},
    comp::{Inventory, inventory::item::tool::ToolKind},
    realm_blocks,
    terrain::{Block, BlockKind, block::BlockMiningRule},
};
use serde::{Deserialize, Serialize};
use vek::{Rgb, Vec3};

pub const RUNE_STONE_ITEM: &str = "common.items.realm_portals.rune_stone";
pub const RUNE_STONE_COLOR: (u8, u8, u8) = (196, 224, 255);

/// Frame block colours, one per realm in `bosses::REALMS` order.
pub const FRAME_COLORS: [(u8, u8, u8); 10] = [
    (244, 172, 92),
    (232, 96, 64),
    (126, 164, 228),
    (248, 216, 120),
    (80, 176, 216),
    (152, 144, 244),
    (176, 224, 244),
    (240, 112, 56),
    (188, 140, 248),
    (212, 212, 220),
];

/// Keystone block colours, one per realm in `bosses::REALMS` order.
pub const KEYSTONE_COLORS: [(u8, u8, u8); 10] = [
    (196, 120, 60),
    (150, 50, 40),
    (90, 110, 150),
    (200, 170, 70),
    (60, 130, 150),
    (110, 90, 190),
    (140, 190, 220),
    (210, 80, 40),
    (150, 110, 210),
    (140, 140, 150),
];

pub const MIN_FRAME_WIDTH: i32 = 3;
pub const MAX_FRAME_WIDTH: i32 = 5;
pub const MIN_FRAME_HEIGHT: i32 = 3;
pub const MAX_FRAME_HEIGHT: i32 = 5;

pub fn realm_ids() -> impl Iterator<Item = &'static str> {
    REALMS.iter().map(|realm| realm.id)
}

pub fn realm_for_index(index: usize) -> Option<&'static RealmDef> {
    REALMS.get(index)
}

pub fn frame_color(realm_id: &str) -> Option<(u8, u8, u8)> {
    REALMS
        .iter()
        .position(|realm| realm.id == realm_id)
        .and_then(|index| FRAME_COLORS.get(index).copied())
}

pub fn portal_frame_item_id(realm_id: &str) -> String {
    format!("common.items.realm_portals.{realm_id}_frame")
}

pub fn portal_frame_block(realm_id: &str) -> Option<Block> {
    let color = frame_color(realm_id)?;
    Some(Block::new(
        BlockKind::GlowingRealmBlock,
        Rgb::new(color.0, color.1, color.2),
    ))
}

pub fn realm_for_frame_block(block: Block) -> Option<&'static str> {
    if block.kind() != BlockKind::GlowingRealmBlock {
        return None;
    }
    let color = block.get_color()?;
    let rgb = (color.r, color.g, color.b);
    REALMS
        .iter()
        .zip(FRAME_COLORS.iter())
        .find_map(|(realm, frame)| (*frame == rgb).then_some(realm.id))
}

pub fn keystone_item_id(realm_id: &str) -> String {
    format!("common.items.realm_portals.{realm_id}_keystone")
}

pub fn keystone_color(realm_id: &str) -> Option<(u8, u8, u8)> {
    REALMS
        .iter()
        .position(|realm| realm.id == realm_id)
        .and_then(|index| KEYSTONE_COLORS.get(index).copied())
}

/// Keystone block for one realm. It is a rune stone with the realm colour.
pub fn keystone_block(realm_id: &str) -> Option<Block> {
    let color = keystone_color(realm_id)?;
    Some(Block::new(
        BlockKind::RuneStone,
        Rgb::new(color.0, color.1, color.2),
    ))
}

pub fn realm_for_keystone_block(block: Block) -> Option<&'static str> {
    if block.kind() != BlockKind::RuneStone {
        return None;
    }
    let color = block.get_color()?;
    let rgb = (color.r, color.g, color.b);
    REALMS
        .iter()
        .zip(KEYSTONE_COLORS.iter())
        .find_map(|(realm, keystone)| (*keystone == rgb).then_some(realm.id))
}

pub fn rune_stone_block() -> Block {
    Block::new(
        BlockKind::RuneStone,
        Rgb::new(
            RUNE_STONE_COLOR.0,
            RUNE_STONE_COLOR.1,
            RUNE_STONE_COLOR.2,
        ),
    )
}

pub fn is_rune_stone_block(block: Block) -> bool {
    block.kind() == BlockKind::RuneStone
}

pub fn mining_rule_for_block(block: Block) -> Option<BlockMiningRule> {
    if world_block_realm(block).is_some() {
        let realm = world_block_realm(block)?;
        let item = portal_frame_item_id(realm);
        let item: &'static str = Box::leak(item.into_boxed_str());
        return Some(BlockMiningRule {
            tool: ToolKind::Pick,
            required_hits: 3,
            drop: Some(item),
        });
    }
    if let Some(realm) = realm_for_keystone_block(block) {
        let item = keystone_item_id(realm);
        let item: &'static str = Box::leak(item.into_boxed_str());
        return Some(BlockMiningRule {
            tool: ToolKind::Pick,
            required_hits: 3,
            drop: Some(item),
        });
    }
    if is_rune_stone_block(block) {
        return Some(BlockMiningRule {
            tool: ToolKind::Pick,
            required_hits: 3,
            drop: Some(RUNE_STONE_ITEM),
        });
    }
    None
}

pub fn glow_for_block(block: Block) -> Option<u8> {
    if world_block_realm(block).is_some() || is_rune_stone_block(block) {
        Some(12)
    } else {
        None
    }
}

fn world_block_realm(block: Block) -> Option<&'static str> {
    realm_for_frame_block(block)
}

pub fn shard_item_for_realm(realm_id: &str) -> Option<&'static str> {
    let realm_name = realm_display_name(realm_id);
    BOSSES.iter().find_map(|boss| {
        (boss.realm == realm_name)
            .then_some(boss.shard_item)
            .flatten()
    })
}

/// Realms that are finished and playable. All other realms stay locked with
/// the "Coming soon" message, even when they have block and crop data.
pub const PLAYABLE_REALMS: [&str; 1] = ["hearthwake_reach"];

pub fn realm_has_content(realm_id: &str) -> bool {
    PLAYABLE_REALMS.contains(&realm_id) && realm_blocks::realm_content(realm_id).is_some()
}

/// True when a fixed realm gate opens a playable realm.
pub fn portal_opens_playable_realm(portal: &RealmPortalDef) -> bool {
    REALMS
        .iter()
        .any(|realm| realm.name == portal.opens_realm && realm_has_content(realm.id))
}

pub fn locked_message_for_name(realm_name: &str) -> String {
    match REALMS.iter().find(|realm| realm.name == realm_name) {
        Some(realm) => locked_message(realm.id),
        None => format!("{realm_name} is not ready yet. Coming soon!"),
    }
}

pub fn realm_display_name(realm_id: &str) -> &'static str {
    REALMS
        .iter()
        .find(|realm| realm.id == realm_id)
        .map(|realm| realm.name)
        .unwrap_or("This realm")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FrameAxis {
    /// Frame plane runs along the X axis at a fixed Y.
    X,
    /// Frame plane runs along the Y axis at a fixed X.
    Y,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PortalFrame {
    pub realm: String,
    pub axis: FrameAxis,
    /// Minimum corner of the outer frame rectangle.
    pub origin: [i32; 3],
    pub width: i32,
    pub height: i32,
}

impl PortalFrame {
    pub fn key(&self) -> String {
        let axis = match self.axis {
            FrameAxis::X => "x",
            FrameAxis::Y => "y",
        };
        format!(
            "{}:{}:{}:{}:{}:{}:{}",
            self.realm, axis, self.origin[0], self.origin[1], self.origin[2], self.width, self.height
        )
    }

    pub fn entry(&self) -> Vec3<f32> {
        let [ox, oy, oz] = self.origin;
        match self.axis {
            FrameAxis::X => Vec3::new(
                ox as f32 + self.width as f32 * 0.5,
                oy as f32 + 0.5,
                oz as f32 + 1.0,
            ),
            FrameAxis::Y => Vec3::new(
                ox as f32 + 0.5,
                oy as f32 + self.width as f32 * 0.5,
                oz as f32 + 1.0,
            ),
        }
    }

    pub fn contains_point(&self, pos: Vec3<f32>) -> bool {
        let entry = self.entry();
        let dx = pos.x - entry.x;
        let dy = pos.y - entry.y;
        let dz = pos.z - entry.z;
        dx * dx + dy * dy <= 1.0 && dz.abs() <= 2.5
    }

    fn perimeter_positions(&self) -> Vec<Vec3<i32>> {
        let [ox, oy, oz] = self.origin;
        let mut out = Vec::new();
        match self.axis {
            FrameAxis::X => {
                for x in ox..ox + self.width {
                    out.push(Vec3::new(x, oy, oz));
                    out.push(Vec3::new(x, oy, oz + self.height - 1));
                }
                for z in oz + 1..oz + self.height - 1 {
                    out.push(Vec3::new(ox, oy, z));
                    out.push(Vec3::new(ox + self.width - 1, oy, z));
                }
            },
            FrameAxis::Y => {
                for y in oy..oy + self.width {
                    out.push(Vec3::new(ox, y, oz));
                    out.push(Vec3::new(ox, y, oz + self.height - 1));
                }
                for z in oz + 1..oz + self.height - 1 {
                    out.push(Vec3::new(ox, oy, z));
                    out.push(Vec3::new(ox, oy + self.width - 1, z));
                }
            },
        }
        out
    }

    fn interior_positions(&self) -> Vec<Vec3<i32>> {
        let [ox, oy, oz] = self.origin;
        let mut out = Vec::new();
        match self.axis {
            FrameAxis::X => {
                for x in ox + 1..ox + self.width - 1 {
                    for z in oz + 1..oz + self.height - 1 {
                        out.push(Vec3::new(x, oy, z));
                    }
                }
            },
            FrameAxis::Y => {
                for y in oy + 1..oy + self.width - 1 {
                    for z in oz + 1..oz + self.height - 1 {
                        out.push(Vec3::new(ox, y, z));
                    }
                }
            },
        }
        out
    }

    /// Bottom centre frame position where the realm keystone sits.
    pub fn keystone_pos(&self) -> Vec3<i32> {
        let [ox, oy, oz] = self.origin;
        match self.axis {
            FrameAxis::X => Vec3::new(ox + self.width / 2, oy, oz),
            FrameAxis::Y => Vec3::new(ox, oy + self.width / 2, oz),
        }
    }

    /// True when the frame has the full door shape with a keystone in the
    /// bottom centre and clear interior. A wrong shape or missing keystone
    /// fails validation and cannot open.
    pub fn is_valid_in<V: ReadBlockVol + ?Sized>(&self, vol: &V) -> bool {
        let Some(frame_block) = portal_frame_block(&self.realm) else {
            return false;
        };
        let Some(keystone) = keystone_block(&self.realm) else {
            return false;
        };
        let keystone_pos = self.keystone_pos();
        self.perimeter_positions()
            .into_iter()
            .all(|pos| {
                if pos == keystone_pos {
                    read_block(vol, pos) == keystone
                } else {
                    read_block(vol, pos) == frame_block
                }
            })
            && self
                .interior_positions()
                .into_iter()
                .all(|pos| is_clear(read_block(vol, pos)))
    }

    /// Lit state of this frame: `Unlit` when the shape and keystone are valid
    /// but the portal is not open yet, `Lit` when the portal is open, and
    /// `Incomplete` when the shape or keystone is wrong.
    pub fn state_in<V: ReadBlockVol + ?Sized>(&self, vol: &V, open: bool) -> PortalFrameState {
        if !self.is_valid_in(vol) {
            PortalFrameState::Incomplete
        } else if open {
            PortalFrameState::Lit
        } else {
            PortalFrameState::Unlit
        }
    }
}

/// Lit state of a player-built portal frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalFrameState {
    /// Wrong shape, blocked interior, or missing keystone.
    Incomplete,
    /// Complete frame with a keystone, but the portal is not open yet.
    Unlit,
    /// Complete frame with a keystone and an open portal.
    Lit,
}

pub trait ReadBlockVol {
    fn block_at(&self, pos: Vec3<i32>) -> Block;
}

impl<V: crate::vol::ReadVol<Vox = Block>> ReadBlockVol for V {
    fn block_at(&self, pos: Vec3<i32>) -> Block {
        self.get(pos).ok().copied().unwrap_or_else(Block::empty)
    }
}

pub fn read_block<V: ReadBlockVol + ?Sized>(vol: &V, pos: Vec3<i32>) -> Block {
    vol.block_at(pos)
}

fn is_clear(block: Block) -> bool {
    block.kind().is_air()
        && block
            .get_sprite()
            .is_none_or(|sprite| sprite == crate::terrain::SpriteKind::Empty)
}

fn candidate_frames(seed: Vec3<i32>, realm: &str) -> Vec<PortalFrame> {
    let mut out = Vec::new();
    for axis in [FrameAxis::X, FrameAxis::Y] {
        for width in MIN_FRAME_WIDTH..=MAX_FRAME_WIDTH {
            for height in MIN_FRAME_HEIGHT..=MAX_FRAME_HEIGHT {
                let (ox_range, oy_range) = match axis {
                    FrameAxis::X => (
                        (seed.x - width + 1)..=seed.x,
                        seed.y..=seed.y,
                    ),
                    FrameAxis::Y => (
                        seed.x..=seed.x,
                        (seed.y - width + 1)..=seed.y,
                    ),
                };
                for ox in ox_range.clone() {
                    for oy in oy_range.clone() {
                        for oz in (seed.z - height + 1)..=seed.z {
                            let dx = seed.x - ox;
                            let dy = seed.y - oy;
                            let dz = seed.z - oz;
                            let along = match axis {
                                FrameAxis::X => dx,
                                FrameAxis::Y => dy,
                            };
                            let on_perimeter = along == 0
                                || along == width - 1
                                || dz == 0
                                || dz == height - 1;
                            if !on_perimeter || !(0..width).contains(&along) || !(0..height).contains(&dz) {
                                continue;
                            }
                            // Reject seed positions that are not on this axis plane.
                            match axis {
                                FrameAxis::X if dy != 0 => continue,
                                FrameAxis::Y if dx != 0 => continue,
                                _ => {}
                            }
                            out.push(PortalFrame {
                                realm: realm.to_owned(),
                                axis,
                                origin: [ox, oy, oz],
                                width,
                                height,
                            });
                        }
                    }
                }
            }
        }
    }
    out
}

/// Find the smallest complete door frame that contains `seed` as one of its
/// frame blocks. An incomplete frame returns `None`.
pub fn detect_complete_frame<V: ReadVolBlock + ?Sized>(vol: &V, seed: Vec3<i32>) -> Option<PortalFrame> {
    let block = read_block(vol, seed);
    let realm = realm_for_frame_block(block)?;
    candidate_frames(seed, realm)
        .into_iter()
        .filter(|frame| frame.is_valid_in(vol))
        .min_by_key(|frame| (frame.width * frame.height, frame.origin))
}

/// Find every complete frame touching a cube around `center`.
pub fn detect_frames_near<V: ReadBlockVol>(
    vol: &V,
    center: Vec3<i32>,
    radius: i32,
) -> Vec<PortalFrame> {
    let mut frames = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for x in (center.x - radius)..=(center.x + radius) {
        for y in (center.y - radius)..=(center.y + radius) {
            for z in (center.z - radius)..=(center.z + radius) {
                let block = read_block(vol, Vec3::new(x, y, z));
                if realm_for_frame_block(block).is_none() {
                    continue;
                }
                if let Some(frame) = detect_complete_frame(vol, Vec3::new(x, y, z)) {
                    if seen.insert(frame.key()) {
                        frames.push(frame);
                    }
                }
            }
        }
    }
    frames.sort_by_key(|frame| frame.key());
    frames
}

pub trait ReadVolBlock: ReadBlockVol {}
impl<V: ReadBlockVol> ReadVolBlock for V {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerPortalRecord {
    pub id: String,
    pub realm: String,
    pub frame: PortalFrame,
    pub open: bool,
    pub entry: [f32; 3],
    pub exit: [f32; 3],
}

impl PlayerPortalRecord {
    /// Realm display name shown as the portal destination.
    pub fn destination_name(&self) -> &'static str { realm_display_name(&self.realm) }

    /// Readable destination label for prompts and logs.
    pub fn destination_label(&self) -> String {
        format!("Portal to {}", self.destination_name())
    }
}

/// State a UI page needs to draw one player-built portal: destination,
/// frame and travel status. The client page is drawn elsewhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortalPageState {
    pub id: String,
    pub realm: String,
    pub destination: String,
    pub label: String,
    /// "open", "broken_frame" or "unlit".
    pub status_key: String,
    pub status_text: String,
    pub open: bool,
    pub frame_intact: bool,
    pub entry: [f32; 3],
    pub exit: [f32; 3],
}

/// Build the portal page state for one portal record.
pub fn portal_page_state(record: &PlayerPortalRecord, frame_intact: bool) -> PortalPageState {
    let (status_key, status_text) = if !record.open || !frame_intact {
        (
            "broken_frame",
            format!(
                "Broken frame: the portal to {} cannot be used.",
                record.destination_name()
            ),
        )
    } else {
        (
            "open",
            format!("Open portal to {}", record.destination_name()),
        )
    };
    PortalPageState {
        id: record.id.clone(),
        realm: record.realm.clone(),
        destination: record.destination_name().to_string(),
        label: record.destination_label(),
        status_key: status_key.to_string(),
        status_text,
        open: record.open && frame_intact,
        frame_intact,
        entry: record.entry,
        exit: record.exit,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerPortalSave {
    pub portals: Vec<PlayerPortalRecord>,
}

/// Decide whether a player can travel through an open portal pair.
/// A broken frame blocks travel first, then the per-player cooldown applies.
pub fn travel_check(
    record: &PlayerPortalRecord,
    frame_intact: bool,
    last_travel_at: Option<f64>,
    now: f64,
) -> PortalTravelOutcome {
    let destination = record.destination_name().to_string();
    if !record.open || !frame_intact {
        return PortalTravelOutcome::FrameBroken {
            realm: record.realm.clone(),
            message: broken_frame_message(&record.realm),
        };
    }
    if let Some(last) = last_travel_at {
        let elapsed = (now - last) as f32;
        if elapsed >= 0.0 && elapsed < PORTAL_TRAVEL_COOLDOWN_SECS {
            return PortalTravelOutcome::Cooldown {
                destination,
                remaining: PORTAL_TRAVEL_COOLDOWN_SECS - elapsed,
            };
        }
    }
    PortalTravelOutcome::Allowed { destination }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PortalUseOutcome {
    Incomplete,
    Locked { realm: String, message: String },
    MissingShard { realm: String, shard: String, message: String },
    /// The player has the shard and stands in a complete frame. The ritual
    /// runs for `remaining` seconds before the portal opens.
    RitualStarted { realm: String, message: String, remaining: f32 },
    Opened { record: PlayerPortalRecord, message: String },
}

/// Time in seconds a player must stay in a complete frame with the shard to
/// finish the portal ritual.
pub const PORTAL_RITUAL_SECS: f32 = 3.0;

pub fn ritual_start_message(realm_id: &str) -> String {
    format!(
        "The {} portal frame takes the ember and rune. Hold your place while the ritual opens it ({:.0}s).",
        realm_display_name(realm_id),
        PORTAL_RITUAL_SECS
    )
}

pub fn ritual_complete_message(realm_id: &str) -> String {
    format!(
        "The ritual ends in a ring of embers. The {} portal is open! Give the shard to the gate.",
        realm_display_name(realm_id)
    )
}

pub fn locked_message(realm_id: &str) -> String {
    format!(
        "{} is not ready yet. Coming soon!",
        realm_display_name(realm_id)
    )
}

pub fn missing_shard_message(realm_id: &str, shard: &str) -> String {
    let shard_name = shard
        .rsplit('.')
        .next()
        .unwrap_or(shard)
        .replace('_', " ");
    format!(
        "{} frame is sealed. Bring the {} to open it.",
        realm_display_name(realm_id),
        shard_name
    )
}

pub fn open_message(realm_id: &str) -> String {
    format!("The portal to {} opens.", realm_display_name(realm_id))
}

/// Time in seconds a player must wait between two portal trips.
pub const PORTAL_TRAVEL_COOLDOWN_SECS: f32 = 5.0;

/// Result of trying to travel through an open player portal.
#[derive(Clone, Debug, PartialEq)]
pub enum PortalTravelOutcome {
    /// Travel is allowed. `destination` is the realm display name.
    Allowed { destination: String },
    /// Travel is blocked until the cooldown runs out.
    Cooldown { destination: String, remaining: f32 },
    /// Travel is blocked because the frame is broken.
    FrameBroken { realm: String, message: String },
}

pub fn broken_frame_message(realm_id: &str) -> String {
    format!(
        "The portal to {} is sealed: its frame is broken. Rebuild the frame and keystone to travel.",
        realm_display_name(realm_id)
    )
}

pub fn travel_message(destination: &str) -> String {
    format!("You step through the portal to {destination}.")
}

/// Take one shard item from the inventory. Returns false when it is missing.
pub fn consume_shard(inventory: &mut Inventory, shard_item: &str) -> bool {
    let slot = inventory.slots_with_id().find_map(|(slot_id, slot)| {
        let item = slot.as_ref()?;
        (item.item_definition_id().itemdef_id() == Some(shard_item)).then_some(slot_id)
    });
    let Some(slot_id) = slot else {
        return false;
    };
    let empty = {
        let Some(slot) = inventory.slot_mut(slot_id) else {
            return false;
        };
        let Some(item) = slot.as_mut() else {
            return false;
        };
        if item.amount() > 1 {
            if item.decrease_amount(1).is_err() {
                return false;
            }
            false
        } else {
            true
        }
    };
    if empty {
        inventory.remove(slot_id);
    }
    true
}

/// Try to open a built portal at the given frame position.
///
/// `exit` is the return point on the far side. A locked realm never consumes
/// the shard and never creates a portal record.
pub fn use_portal_at<V: ReadVolBlock + ?Sized>(
    vol: &V,
    seed: Vec3<i32>,
    inventory: &mut Inventory,
    exit: Vec3<f32>,
) -> PortalUseOutcome {
    let Some(frame) = detect_complete_frame(vol, seed) else {
        return PortalUseOutcome::Incomplete;
    };
    if !realm_has_content(&frame.realm) {
        return PortalUseOutcome::Locked {
            realm: frame.realm.clone(),
            message: locked_message(&frame.realm),
        };
    }
    let Some(shard) = shard_item_for_realm(&frame.realm) else {
        return PortalUseOutcome::Locked {
            realm: frame.realm.clone(),
            message: locked_message(&frame.realm),
        };
    };
    if !inventory_has_shard(inventory, shard) {
        return PortalUseOutcome::MissingShard {
            realm: frame.realm.clone(),
            shard: shard.to_owned(),
            message: missing_shard_message(&frame.realm, shard),
        };
    }
    if !consume_shard(inventory, shard) {
        return PortalUseOutcome::MissingShard {
            realm: frame.realm.clone(),
            shard: shard.to_owned(),
            message: missing_shard_message(&frame.realm, shard),
        };
    }
    let entry = frame.entry();
    let record = PlayerPortalRecord {
        id: frame.key(),
        realm: frame.realm.clone(),
        open: true,
        frame,
        entry: [entry.x, entry.y, entry.z],
        exit: [exit.x, exit.y, exit.z],
    };
    PortalUseOutcome::Opened {
        message: open_message(&record.realm),
        record,
    }
}

pub fn inventory_has_shard(inventory: &Inventory, shard_item: &str) -> bool {
    inventory.slots_with_id().any(|(_, slot)| {
        slot.as_ref().is_some_and(|item| {
            item.item_definition_id().itemdef_id() == Some(shard_item)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::Item;
    use hashbrown::HashMap;

    #[derive(Default)]
    struct TestVol {
        blocks: HashMap<Vec3<i32>, Block>,
    }

    impl ReadBlockVol for TestVol {
        fn block_at(&self, pos: Vec3<i32>) -> Block {
            self.blocks.get(&pos).copied().unwrap_or_else(Block::empty)
        }
    }

    fn build_frame(vol: &mut TestVol, realm: &str, axis: FrameAxis, origin: [i32; 3], width: i32, height: i32) {
        let frame = PortalFrame {
            realm: realm.to_owned(),
            axis,
            origin,
            width,
            height,
        };
        let block = portal_frame_block(realm).unwrap();
        for pos in frame.perimeter_positions() {
            vol.blocks.insert(pos, block);
        }
        for pos in frame.interior_positions() {
            vol.blocks.insert(pos, Block::empty());
        }
        vol.blocks.insert(
            frame.keystone_pos(),
            keystone_block(realm).unwrap(),
        );
    }

    #[test]
    fn incomplete_frame_does_nothing() {
        let mut vol = TestVol::default();
        let block = portal_frame_block("hearthwake_reach").unwrap();
        // Three sides only: the top row is missing.
        for x in 10..13 {
            vol.blocks.insert(Vec3::new(x, 5, 10), block);
        }
        for z in 11..13 {
            vol.blocks.insert(Vec3::new(10, 5, z), block);
            vol.blocks.insert(Vec3::new(12, 5, z), block);
        }
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let before = inv.slots_with_id().count();
        assert_eq!(
            use_portal_at(&vol, Vec3::new(10, 5, 10), &mut inv, Vec3::new(0.0, 0.0, 70.0)),
            PortalUseOutcome::Incomplete
        );
        assert_eq!(inv.slots_with_id().count(), before);
        assert!(detect_complete_frame(&vol, Vec3::new(10, 5, 10)).is_none());
    }

    #[test]
    fn complete_frame_with_shard_opens() {
        let mut vol = TestVol::default();
        build_frame(
            &mut vol,
            "hearthwake_reach",
            FrameAxis::X,
            [10, 5, 10],
            4,
            4,
        );
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let outcome = use_portal_at(
            &vol,
            Vec3::new(10, 5, 10),
            &mut inv,
            Vec3::new(104.5, 96.5, 70.0),
        );
        let PortalUseOutcome::Opened { record, .. } = outcome else {
            panic!("complete frame should open, got {outcome:?}");
        };
        assert!(record.open);
        assert_eq!(record.realm, "hearthwake_reach");
        assert_eq!(record.frame.width, 4);
        assert_eq!(record.exit, [104.5, 96.5, 70.0]);
        assert!(!inventory_has_shard(
            &inv,
            "common.items.boss_drops.realm_shard_ember"
        ));
        // The interior is clear so the player can step into it.
        assert!(record
            .frame
            .interior_positions()
            .iter()
            .all(|p| is_clear(read_block(&vol, *p))));
    }

    #[test]
    fn locked_realm_shows_coming_soon_message() {
        let mut vol = TestVol::default();
        build_frame(
            &mut vol,
            "drowned_meridian",
            FrameAxis::Y,
            [20, 20, 10],
            3,
            4,
        );
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_tide"))
            .unwrap();
        let before = inv.slots_with_id().count();
        let outcome = use_portal_at(
            &vol,
            Vec3::new(20, 20, 10),
            &mut inv,
            Vec3::new(512.5, 376.5, 70.0),
        );
        match outcome {
            PortalUseOutcome::Locked { message, realm } => {
                assert_eq!(realm, "drowned_meridian");
                assert!(message.contains("Coming soon"), "message was {message}");
            },
            other => panic!("locked realm should not open: {other:?}"),
        }
        // The shard is kept and no portal opens.
        assert_eq!(inv.slots_with_id().count(), before);
    }

    #[test]
    fn other_realms_stay_coming_soon_even_with_content() {
        for realm in REALMS {
            if realm.id == "hearthwake_reach" {
                assert!(realm_has_content(realm.id));
            } else {
                assert!(
                    !realm_has_content(realm.id),
                    "{} must stay locked",
                    realm.id
                );
            }
        }
        // Cinderfall has block and crop data, but no playable loading path yet.
        let mut vol = TestVol::default();
        build_frame(
            &mut vol,
            "cinderfall_marches",
            FrameAxis::X,
            [30, 5, 10],
            4,

            4,
        );
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_cinder"))
            .unwrap();
        let before = inv.slots_with_id().count();
        let outcome = use_portal_at(
            &vol,
            Vec3::new(30, 5, 10),
            &mut inv,
            Vec3::new(224.5, 160.5, 70.0),
        );
        match outcome {
            PortalUseOutcome::Locked { realm, message } => {
                assert_eq!(realm, "cinderfall_marches");
                assert!(message.contains("Coming soon"), "message was {message}");
            }
            other => panic!("cinderfall must stay locked: {other:?}"),
        }
        assert_eq!(inv.slots_with_id().count(), before);
        for portal in crate::bosses::REALM_PORTALS {
            assert!(
                !portal_opens_playable_realm(portal),
                "fixed gate {} must stay locked",
                portal.id
            );
            assert!(locked_message_for_name(portal.opens_realm).contains("Coming soon"));
        }
    }

    #[test]
    fn missing_shard_keeps_frame_closed() {
        let mut vol = TestVol::default();
        build_frame(
            &mut vol,
            "hearthwake_reach",
            FrameAxis::X,
            [10, 5, 10],
            3,
            3,
        );
        let mut inv = Inventory::with_empty();
        let outcome = use_portal_at(&vol, Vec3::new(10, 5, 10), &mut inv, Vec3::new(0.0, 0.0, 0.0));
        assert!(matches!(outcome, PortalUseOutcome::MissingShard { .. }));
    }

    #[test]
    fn portal_pair_survives_save_and_reload() {
        let mut vol = TestVol::default();
        build_frame(
            &mut vol,
            "hearthwake_reach",
            FrameAxis::X,
            [10, 5, 10],
            4,
            5,
        );
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let exit = Vec3::new(104.5, 96.5, 70.0);
        let PortalUseOutcome::Opened { record, .. } =
            use_portal_at(&vol, Vec3::new(10, 5, 10), &mut inv, exit)
        else {
            panic!("complete frame with shard should open");
        };
        let save = PlayerPortalSave {
            portals: vec![record.clone()],
        };
        let json = serde_json::to_string_pretty(&save).unwrap();
        let reloaded: PlayerPortalSave = serde_json::from_str(&json).unwrap();
        assert_eq!(reloaded, save);
        let pair = reloaded.portals.first().unwrap();
        assert_eq!(pair.id, record.frame.key());
        assert_eq!(pair.frame, record.frame);
        assert_eq!(pair.realm, "hearthwake_reach");
        assert_eq!(pair.entry, record.entry);
        assert_eq!(pair.exit, [exit.x, exit.y, exit.z]);
        assert!(pair.open);
    }

    #[test]
    fn frame_items_and_recipes_exist_for_every_realm() {
        for realm in REALMS {
            let block = portal_frame_block(realm.id).expect("frame block");
            assert_eq!(realm_for_frame_block(block), Some(realm.id));
            let item = portal_frame_item_id(realm.id);
            assert!(
                Item::new_from_asset(&item).is_ok(),
                "missing frame item {item}"
            );
            assert!(shard_item_for_realm(realm.id).is_some());
        }
        assert!(Item::new_from_asset(RUNE_STONE_ITEM).is_ok());
        assert!(is_rune_stone_block(rune_stone_block()));
        assert_eq!(
            mining_rule_for_block(rune_stone_block()).unwrap().drop,
            Some(RUNE_STONE_ITEM)
        );
        for realm in REALMS {
            let keystone = keystone_item_id(realm.id);
            assert!(
                Item::new_from_asset(&keystone).is_ok(),
                "missing keystone item {keystone}"
            );
            let block = keystone_block(realm.id).expect("keystone block");
            assert_eq!(realm_for_keystone_block(block), Some(realm.id));
            assert_eq!(
                mining_rule_for_block(block).unwrap().drop,
                Some(keystone.as_str())
            );
        }
    }

    #[test]
    fn wrong_shape_or_missing_keystone_does_not_open() {
        // A full frame with the keystone removed does not open.
        let mut vol = TestVol::default();
        build_frame(&mut vol, "hearthwake_reach", FrameAxis::X, [10, 5, 10], 4, 4);
        let frame = PortalFrame {
            realm: "hearthwake_reach".to_owned(),
            axis: FrameAxis::X,
            origin: [10, 5, 10],
            width: 4,
            height: 4,
        };
        assert!(frame.is_valid_in(&vol));
        assert_eq!(frame.state_in(&vol, false), PortalFrameState::Unlit);
        vol.blocks.insert(frame.keystone_pos(), Block::empty());
        assert!(!frame.is_valid_in(&vol));
        assert_eq!(
            frame.state_in(&vol, false),
            PortalFrameState::Incomplete
        );
        assert_eq!(
            frame.state_in(&vol, true),
            PortalFrameState::Incomplete
        );
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let outcome = use_portal_at(
            &vol,
            Vec3::new(10, 5, 10),
            &mut inv,
            Vec3::new(0.0, 0.0, 70.0),
        );
        assert_eq!(outcome, PortalUseOutcome::Incomplete);
        assert!(inventory_has_shard(
            &inv,
            "common.items.boss_drops.realm_shard_ember"
        ));

        // Put the keystone back: the frame is lit only when the portal opens.
        vol.blocks.insert(
            frame.keystone_pos(),
            keystone_block("hearthwake_reach").unwrap(),
        );
        assert!(frame.is_valid_in(&vol));
        assert_eq!(frame.state_in(&vol, false), PortalFrameState::Unlit);
        let PortalUseOutcome::Opened { record, .. } = use_portal_at(
            &vol,
            Vec3::new(10, 5, 10),
            &mut inv,
            Vec3::new(0.0, 0.0, 70.0),
        ) else {
            panic!("frame with keystone must open");
        };
        assert_eq!(
            record.frame.state_in(&vol, record.open),
            PortalFrameState::Lit
        );

        // A wrong shape (one side block missing) does not open either.
        let mut wrong = TestVol::default();
        build_frame(&mut wrong, "hearthwake_reach", FrameAxis::X, [10, 5, 10], 4, 4);
        wrong
            .blocks
            .insert(Vec3::new(13, 5, 11), Block::empty());
        assert!(!frame.is_valid_in(&wrong));
        assert_eq!(
            frame.state_in(&wrong, false),
            PortalFrameState::Incomplete
        );
    }

    #[test]
    fn travel_shows_destination_uses_cooldown_and_blocks_broken_frame() {
        let mut vol = TestVol::default();
        build_frame(&mut vol, "hearthwake_reach", FrameAxis::X, [10, 5, 10], 4, 4);
        let frame = PortalFrame {
            realm: "hearthwake_reach".to_owned(),
            axis: FrameAxis::X,
            origin: [10, 5, 10],
            width: 4,
            height: 4,
        };
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let exit = Vec3::new(104.5, 96.5, 70.0);
        let PortalUseOutcome::Opened { record, .. } =
            use_portal_at(&vol, Vec3::new(10, 5, 10), &mut inv, exit)
        else {
            panic!("frame with keystone must open");
        };
        assert_eq!(record.destination_name(), "Hearthwake Reach");
        assert_eq!(record.destination_label(), "Portal to Hearthwake Reach");
        assert!(record.frame.is_valid_in(&vol));

        // Round trip: the exit point leads back to the entry point.
        assert_eq!(record.exit, [exit.x, exit.y, exit.z]);
        assert_eq!(record.entry, [frame.entry().x, frame.entry().y, frame.entry().z]);

        // First trip is allowed and names the destination.
        match travel_check(&record, true, None, 100.0) {
            PortalTravelOutcome::Allowed { destination } => {
                assert_eq!(destination, "Hearthwake Reach");
            }
            other => panic!("first trip must be allowed, got {other:?}"),
        }
        // A second trip inside the cooldown is blocked.
        match travel_check(&record, true, Some(100.0), 102.0) {
            PortalTravelOutcome::Cooldown { destination, remaining } => {
                assert_eq!(destination, "Hearthwake Reach");
                assert!(remaining > 0.0 && remaining <= PORTAL_TRAVEL_COOLDOWN_SECS);
            }
            other => panic!("cooldown must block travel, got {other:?}"),
        }
        // After the cooldown, travel is allowed again.
        assert!(matches!(
            travel_check(&record, true, Some(100.0), 105.1),
            PortalTravelOutcome::Allowed { .. }
        ));

        // Break the frame by mining the keystone: the intact check fails and
        // travel is blocked with a clear message.
        vol.blocks.insert(frame.keystone_pos(), Block::empty());
        let intact = record.frame.is_valid_in(&vol);
        assert!(!intact);
        match travel_check(&record, intact, None, 200.0) {
            PortalTravelOutcome::FrameBroken { realm, message } => {
                assert_eq!(realm, "hearthwake_reach");
                assert!(message.contains("broken"), "message was {message}");
            }
            other => panic!("broken frame must block travel, got {other:?}"),
        }
    }

    #[test]
    fn portal_page_state_names_destination_and_status() {
        let frame = PortalFrame {
            realm: "hearthwake_reach".to_owned(),
            axis: FrameAxis::X,
            origin: [10, 5, 10],
            width: 4,
            height: 4,
        };
        let record = PlayerPortalRecord {
            id: frame.key(),
            realm: frame.realm.clone(),
            frame,
            open: true,
            entry: [10.5, 5.5, 11.0],
            exit: [104.5, 96.5, 70.0],
        };
        let open = portal_page_state(&record, true);
        assert_eq!(open.destination, "Hearthwake Reach");
        assert_eq!(open.label, "Portal to Hearthwake Reach");
        assert_eq!(open.status_key, "open");
        assert!(open.open);
        assert_eq!(open.entry, record.entry);
        assert_eq!(open.exit, record.exit);
        let broken = portal_page_state(&record, false);
        assert_eq!(broken.status_key, "broken_frame");
        assert!(!broken.open);
        assert!(broken.status_text.contains("Broken frame"));
        let mut closed = record.clone();
        closed.open = false;
        assert_eq!(portal_page_state(&closed, true).status_key, "broken_frame");
    }
}
