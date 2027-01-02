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

    pub fn is_valid_in<V: ReadBlockVol + ?Sized>(&self, vol: &V) -> bool {
        let Some(frame_block) = portal_frame_block(&self.realm) else {
            return false;
        };
        self.perimeter_positions()
            .into_iter()
            .all(|pos| read_block(vol, pos) == frame_block)
            && self
                .interior_positions()
                .into_iter()
                .all(|pos| is_clear(read_block(vol, pos)))
    }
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerPortalSave {
    pub portals: Vec<PlayerPortalRecord>,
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
    format!("The {} portal opens.", realm_display_name(realm_id))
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
    }
}
