//! Art catalog for noble castles, jails, festivals and their NPC models.
//!
//! The block colours below are the single source of truth. `nobility.rs` places
//! blocks with them, and `scripts/generate_overworld_textures.py` bakes the same
//! `(kind, rgb)` keys into exact block-type matches, so every castle, jail and
//! festival block gets its own texture set and never falls back to shared grey
//! stone.
//!
//! The three NPC model ids point at the noble, guard and prisoner art in
//! `assets/common/overworld_art/nobility_art.ron`.

use crate::terrain::{Block, BlockKind};
use vek::Rgb;

/// One noble/festival block with its own top, bottom and side layer ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NobleBlockArt {
    pub id: &'static str,
    pub name: &'static str,
    /// BlockKind byte used by the texture lookup (`0x10` = Rock).
    pub kind: u8,
    pub color: (u8, u8, u8),
    pub layer_top: &'static str,
    pub layer_bottom: &'static str,
    pub layer_side: &'static str,
}

impl NobleBlockArt {
    pub fn block(&self) -> Block {
        Block::new(
            BlockKind::Rock,
            Rgb::new(self.color.0, self.color.1, self.color.2),
        )
    }

    pub fn layer_ids(&self) -> [&'static str; 3] {
        [self.layer_top, self.layer_bottom, self.layer_side]
    }
}

pub const NOBLE_CASTLE_STONE: NobleBlockArt = NobleBlockArt {
    id: "noble_castle_stone",
    name: "Castle Stone",
    kind: 0x10,
    color: (132, 130, 126),
    layer_top: "noble_castle_stone_top",
    layer_bottom: "noble_castle_stone_bottom",
    layer_side: "noble_castle_stone_side",
};
pub const NOBLE_DRESSED_STONE: NobleBlockArt = NobleBlockArt {
    id: "noble_dressed_stone",
    name: "Dressed Stone",
    kind: 0x10,
    color: (146, 140, 128),
    layer_top: "noble_dressed_stone_top",
    layer_bottom: "noble_dressed_stone_bottom",
    layer_side: "noble_dressed_stone_side",
};
pub const NOBLE_TOWER_STONE: NobleBlockArt = NobleBlockArt {
    id: "noble_tower_stone",
    name: "Tower Stone",
    kind: 0x10,
    color: (118, 116, 112),
    layer_top: "noble_tower_stone_top",
    layer_bottom: "noble_tower_stone_bottom",
    layer_side: "noble_tower_stone_side",
};
pub const NOBLE_BATTLEMENT: NobleBlockArt = NobleBlockArt {
    id: "noble_battlement",
    name: "Battlement",
    kind: 0x10,
    color: (124, 120, 114),
    layer_top: "noble_battlement_top",
    layer_bottom: "noble_battlement_bottom",
    layer_side: "noble_battlement_side",
};
pub const NOBLE_ARROW_SLIT: NobleBlockArt = NobleBlockArt {
    id: "noble_arrow_slit",
    name: "Arrow Slit",
    kind: 0x10,
    color: (136, 132, 124),
    layer_top: "noble_arrow_slit_top",
    layer_bottom: "noble_arrow_slit_bottom",
    layer_side: "noble_arrow_slit_side",
};
pub const NOBLE_GATE_METAL: NobleBlockArt = NobleBlockArt {
    id: "noble_gate_metal",
    name: "Gate Metal",
    kind: 0x10,
    color: (70, 66, 62),
    layer_top: "noble_gate_metal_top",
    layer_bottom: "noble_gate_metal_bottom",
    layer_side: "noble_gate_metal_side",
};
pub const NOBLE_JAIL_BARS: NobleBlockArt = NobleBlockArt {
    id: "noble_jail_bars",
    name: "Jail Bars",
    kind: 0x10,
    color: (58, 60, 66),
    layer_top: "noble_jail_bars_top",
    layer_bottom: "noble_jail_bars_bottom",
    layer_side: "noble_jail_bars_side",
};
pub const NOBLE_JAIL_FLOOR: NobleBlockArt = NobleBlockArt {
    id: "noble_jail_floor",
    name: "Jail Floor",
    kind: 0x10,
    color: (84, 78, 68),
    layer_top: "noble_jail_floor_top",
    layer_bottom: "noble_jail_floor_bottom",
    layer_side: "noble_jail_floor_side",
};
pub const NOBLE_JAIL_WALL: NobleBlockArt = NobleBlockArt {
    id: "noble_jail_wall",
    name: "Jail Wall",
    kind: 0x10,
    color: (74, 72, 70),
    layer_top: "noble_jail_wall_top",
    layer_bottom: "noble_jail_wall_bottom",
    layer_side: "noble_jail_wall_side",
};
pub const FESTIVAL_BANNER_CLOTH: NobleBlockArt = NobleBlockArt {
    id: "festival_banner_cloth",
    name: "Festival Banner Cloth",
    kind: 0x10,
    color: (172, 40, 48),
    layer_top: "festival_banner_cloth_top",
    layer_bottom: "festival_banner_cloth_bottom",
    layer_side: "festival_banner_cloth_side",
};
pub const FESTIVAL_STALL_WOOD: NobleBlockArt = NobleBlockArt {
    id: "festival_stall_wood",
    name: "Festival Stall Wood",
    kind: 0x10,
    color: (150, 104, 62),
    layer_top: "festival_stall_wood_top",
    layer_bottom: "festival_stall_wood_bottom",
    layer_side: "festival_stall_wood_side",
};
pub const FESTIVAL_STALL_ROOF: NobleBlockArt = NobleBlockArt {
    id: "festival_stall_roof",
    name: "Festival Stall Roof",
    kind: 0x10,
    color: (188, 72, 64),
    layer_top: "festival_stall_roof_top",
    layer_bottom: "festival_stall_roof_bottom",
    layer_side: "festival_stall_roof_side",
};
pub const FESTIVAL_POST: NobleBlockArt = NobleBlockArt {
    id: "festival_post",
    name: "Festival Post",
    kind: 0x10,
    color: (160, 124, 76),
    layer_top: "festival_post_top",
    layer_bottom: "festival_post_bottom",
    layer_side: "festival_post_side",
};
pub const FESTIVAL_BUNTING: NobleBlockArt = NobleBlockArt {
    id: "festival_bunting",
    name: "Festival Bunting",
    kind: 0x10,
    color: (98, 140, 172),
    layer_top: "festival_bunting_top",
    layer_bottom: "festival_bunting_bottom",
    layer_side: "festival_bunting_side",
};

/// The nine castle and jail block types.
pub const CASTLE_JAIL_BLOCKS: [NobleBlockArt; 9] = [
    NOBLE_CASTLE_STONE,
    NOBLE_DRESSED_STONE,
    NOBLE_TOWER_STONE,
    NOBLE_BATTLEMENT,
    NOBLE_ARROW_SLIT,
    NOBLE_GATE_METAL,
    NOBLE_JAIL_BARS,
    NOBLE_JAIL_FLOOR,
    NOBLE_JAIL_WALL,
];

/// The five festival block types.
pub const FESTIVAL_BLOCKS: [NobleBlockArt; 5] = [
    FESTIVAL_BANNER_CLOTH,
    FESTIVAL_STALL_WOOD,
    FESTIVAL_STALL_ROOF,
    FESTIVAL_POST,
    FESTIVAL_BUNTING,
];

/// All fourteen unique noble and festival block types.
pub const ALL_BLOCKS: [NobleBlockArt; 14] = [
    NOBLE_CASTLE_STONE,
    NOBLE_DRESSED_STONE,
    NOBLE_TOWER_STONE,
    NOBLE_BATTLEMENT,
    NOBLE_ARROW_SLIT,
    NOBLE_GATE_METAL,
    NOBLE_JAIL_BARS,
    NOBLE_JAIL_FLOOR,
    NOBLE_JAIL_WALL,
    FESTIVAL_BANNER_CLOTH,
    FESTIVAL_STALL_WOOD,
    FESTIVAL_STALL_ROOF,
    FESTIVAL_POST,
    FESTIVAL_BUNTING,
];

/// Own model id for a noble with a retinue.
pub const NOBLE_MODEL_ID: &str = "noble_lord";
/// Own model id for a helmeted guard with spear and shield.
pub const GUARD_MODEL_ID: &str = "guard_spearman";
/// Own model id for a chained prisoner.
pub const PRISONER_MODEL_ID: &str = "prisoner_convict";

/// The three noble-life NPC model ids. Each has its own VOX model, 512 texture
/// and animation set with idle, walk and jail escort walk clips.
pub const NPC_MODEL_IDS: [&str; 3] = [NOBLE_MODEL_ID, GUARD_MODEL_ID, PRISONER_MODEL_ID];

/// Worn by live town guards and retinue watchmen.
pub fn guard_model_id() -> &'static str { GUARD_MODEL_ID }
/// Worn by live noble figures.
pub fn noble_model_id() -> &'static str { NOBLE_MODEL_ID }
/// Worn by jailed offenders.
pub fn prisoner_model_id() -> &'static str { PRISONER_MODEL_ID }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noble_and_festival_blocks_have_unique_ids_colors_and_layers() {
        let mut ids = std::collections::HashSet::new();
        let mut colors = std::collections::HashSet::new();
        let mut layers = std::collections::HashSet::new();
        for art in ALL_BLOCKS {
            assert!(ids.insert(art.id), "duplicate block id {}", art.id);
            assert!(colors.insert(art.color), "duplicate block color for {}", art.id);
            for layer in art.layer_ids() {
                assert!(layers.insert(layer), "layer {layer} reused by {}", art.id);
            }
        }
        assert_eq!(ids.len(), 14);
        assert_eq!(layers.len(), 42);
        assert_eq!(CASTLE_JAIL_BLOCKS.len(), 9);
        assert_eq!(FESTIVAL_BLOCKS.len(), 5);
    }

    #[test]
    fn three_npc_model_ids_are_distinct() {
        let ids: std::collections::HashSet<_> = NPC_MODEL_IDS.into_iter().collect();
        assert_eq!(ids.len(), 3);
        assert_ne!(noble_model_id(), guard_model_id());
        assert_ne!(guard_model_id(), prisoner_model_id());
        assert_ne!(noble_model_id(), prisoner_model_id());
    }
}
