//! Open-world delve sites: small ruin dungeons with three rooms and a boss
//! room. Each realm has one site in its biome, away from the realm gate.
//!
//! World generation builds the outside ruin door and a separate interior
//! space far away from the overworld. The outside door fades the player into
//! the interior. The deepest room door needs the realm's story shard.

use common_i18n::{Content, LocalizationArg};

use crate::{
    bosses::{BOSSES, RealmDef, RealmMobDef, boss, realm_def, realm_mob_drops},
    comp::{
        Item,
        inventory::Inventory,
        tool::ToolKind,
    },
    map::{Marker, MarkerKind},
};
use vek::Vec2;

/// Number of rooms in each delve: three normal rooms and one boss room.
pub const DELVE_ROOM_COUNT: usize = 4;
/// Normal rooms before the boss room.
pub const DELVE_NORMAL_ROOMS: usize = 3;
/// Time before a cleared delve resets and can be run again.
pub const DELVE_LOCKOUT_SECS: f64 = 1800.0;
/// Chance that the delve chest includes the realm's unique node item.
pub const DELVE_NODE_ITEM_CHANCE: f32 = 0.30;

/// Minimum and maximum enemies in one room. The boss room includes the boss.
pub const DELVE_MIN_ENEMIES: usize = 5;
pub const DELVE_MAX_ENEMIES: usize = 8;

/// Coin item dropped by every delve chest.
pub const DELVE_COIN_ITEM: &str = "common.items.utility.coins";

/// One room in a delve layout. Offsets and half sizes are local to the
/// interior origin. Rooms are laid out from west to east.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelveRoomDef {
    pub index: usize,
    pub offset: [i32; 2],
    pub half: [i32; 2],
    pub is_boss_room: bool,
}

/// Fixed room layout for every delve. Three small rooms lead to a bigger
/// boss room. Corridors run along y = 0 between each pair of rooms.
pub const DELVE_ROOM_LAYOUT: [DelveRoomDef; DELVE_ROOM_COUNT] = [
    DelveRoomDef {
        index: 0,
        offset: [14, 0],
        half: [14, 10],
        is_boss_room: false,
    },
    DelveRoomDef {
        index: 1,
        offset: [54, 0],
        half: [14, 10],
        is_boss_room: false,
    },
    DelveRoomDef {
        index: 2,
        offset: [94, 0],
        half: [14, 10],
        is_boss_room: false,
    },
    DelveRoomDef {
        index: 3,
        offset: [136, 0],
        half: [22, 14],
        is_boss_room: true,
    },
];

/// Local offset from the interior origin to the return door.
pub const DELVE_EXIT_DOOR_LOCAL: [i32; 2] = [1, 0];
/// Local offset where the player arrives inside the delve.
pub const DELVE_ENTRY_SPAWN_LOCAL: [i32; 2] = [7, 0];
/// Local offset of the door to the deepest boss room.
pub const DELVE_DEEP_DOOR_LOCAL: [i32; 2] = [111, 0];
/// Local offset where the player arrives in the boss room.
pub const DELVE_BOSS_SPAWN_LOCAL: [i32; 2] = [122, 0];
/// Local offset of the boss and the reward chest.
pub const DELVE_BOSS_LOCAL: [i32; 2] = [138, -4];
pub const DELVE_CHEST_LOCAL: [i32; 2] = [150, 4];
/// Local bounds of the whole interior, used by the server and world layers.
pub const DELVE_INTERIOR_MIN_LOCAL: [i32; 2] = [0, -16];
pub const DELVE_INTERIOR_MAX_LOCAL: [i32; 2] = [158, 16];

/// One delve row.
#[derive(Clone, Copy, Debug)]
pub struct DelveDef {
    pub id: &'static str,
    pub name: &'static str,
    pub realm: &'static str,
    /// Outside ruin and marker position in the realm biome.
    pub site_pos: [i32; 2],
    /// Marker position shown on the world map.
    pub marker_pos: [i32; 2],
    /// Origin of the separate interior space, far away from the overworld.
    pub interior_origin: [i32; 2],
    /// Name of the mini-boss at the end.
    pub boss_name: &'static str,
    /// Seconds before a cleared delve resets.
    pub lockout_secs: f64,
}

/// One delve site per realm, placed in the realm biome away from the gate.
pub const DELVES: &[DelveDef] = &[
    DelveDef {
        id: "hearthwake_meadows",
        name: "Ashborn Crypt",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [104, 96],
        marker_pos: [104, 96],
        interior_origin: [-6000, -6200],
        boss_name: "Ashborn Warden",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "hearthwake_emberwood",
        name: "Emberroot Warren",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [64, 72],
        marker_pos: [64, 72],
        interior_origin: [-5780, -6200],
        boss_name: "Emberroot Matron",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "hearthwake_oldgrowth",
        name: "Hearthstone Cellar",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [148, 74],
        marker_pos: [148, 74],
        interior_origin: [-5560, -6200],
        boss_name: "Oldgrowth Keeper",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "hearthwake_farmlands",
        name: "Old Mill Undercroft",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [56, 120],
        marker_pos: [56, 120],
        interior_origin: [-5340, -6200],
        boss_name: "Mill Revenant",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "hearthwake_riverbend",
        name: "Warden's Deep Keep",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [96, 138],
        marker_pos: [96, 138],
        interior_origin: [-5120, -6200],
        boss_name: "Deep Keep Gatekeeper",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "hearthwake_hollow",
        name: "Hearthwake Hollow",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [139, 109],
        marker_pos: [139, 109],
        interior_origin: [-6000, -6000],
        boss_name: "Hollow Warden",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "hearthwake_mistfen",
        name: "Sunken Granary",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [42, 98],
        marker_pos: [42, 98],
        interior_origin: [-4900, -6200],
        boss_name: "Granary Boglight",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "hearthwake_wildwood",
        name: "Hollow Bell Tower",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [140, 44],
        marker_pos: [140, 44],
        interior_origin: [-4680, -6200],
        boss_name: "Bell Tower Ravager",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "hearthwake_ashen_ridge",
        name: "First Flame Vault",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [104, 48],
        marker_pos: [104, 48],
        interior_origin: [-4460, -6200],
        boss_name: "First Flame Sentinel",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "hearthwake_tideglass",
        name: "Hearthwake Abyss",
        realm: crate::bosses::REALM_HEARTHWAKE,
        site_pos: [158, 92],
        marker_pos: [158, 92],
        interior_origin: [-4240, -6200],
        boss_name: "Tideglass Abyss Walker",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "cinderfall_crypt",
        name: "Cinderfall Crypt",
        realm: crate::bosses::REALM_CINDERFALL,
        site_pos: [176, 179],
        marker_pos: [176, 179],
        interior_origin: [-5780, -6000],
        boss_name: "Crypt Emberlord",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "crownless_vault",
        name: "Crownless Vault",
        realm: crate::bosses::REALM_BROKEN_THRONE,
        site_pos: [256, 190],
        marker_pos: [256, 190],
        interior_origin: [-5560, -6000],
        boss_name: "Vault Usurper",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "dawnlit_barrow",
        name: "Dawnlit Barrow",
        realm: crate::bosses::REALM_DAWN,
        site_pos: [283, 198],
        marker_pos: [283, 198],
        interior_origin: [-5340, -6000],
        boss_name: "Barrow Knight",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "tidewreck_grotto",
        name: "Tidewreck Grotto",
        realm: crate::bosses::REALM_DROWNED_MERIDIAN,
        site_pos: [496, 192],
        marker_pos: [496, 192],
        interior_origin: [-5120, -6000],
        boss_name: "Grotto Leviathan",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "thunderlost_mine",
        name: "Thunderlost Mine",
        realm: crate::bosses::REALM_STORMFALL,
        site_pos: [569, 350],
        marker_pos: [569, 350],
        interior_origin: [-4900, -6000],
        boss_name: "Mine Foreman",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "frostmere_ice_crypt",
        name: "Frostmere Ice Crypt",
        realm: crate::bosses::REALM_FROSTMERE,
        site_pos: [758, 299],
        marker_pos: [758, 299],
        interior_origin: [-4680, -6000],
        boss_name: "Icebound Queen",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "caldera_ash_pit",
        name: "Caldera Ash Pit",
        realm: crate::bosses::REALM_EMBERWASTE,
        site_pos: [719, 485],
        marker_pos: [719, 485],
        interior_origin: [-4460, -6000],
        boss_name: "Ash Pit Tyrant",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "starfall_meteor_vault",
        name: "Starfall Meteor Vault",
        realm: crate::bosses::REALM_STARFALL,
        site_pos: [837, 243],
        marker_pos: [837, 243],
        interior_origin: [-4240, -6000],
        boss_name: "Meteor Herald",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
    DelveDef {
        id: "unmade_reliquary",
        name: "Unmade Reliquary",
        realm: crate::bosses::REALM_UNMADE,
        site_pos: [645, 579],
        marker_pos: [645, 579],
        interior_origin: [-4020, -6000],
        boss_name: "Reliquary Keeper",
        lockout_secs: DELVE_LOCKOUT_SECS,
    },
];

pub fn delve(id: &str) -> Option<&'static DelveDef> {
    DELVES.iter().find(|delve| delve.id == id)
}

pub fn delve_for_realm(realm: &str) -> Option<&'static DelveDef> {
    DELVES.iter().find(|delve| delve.realm == realm)
}

pub fn delve_realm(def: &DelveDef) -> &'static RealmDef {
    realm_def(def.realm).expect("delve realm row must exist")
}

/// Mobs available to a delve, taken from the realm's own mob table.
pub fn delve_mobs(def: &DelveDef) -> &'static [RealmMobDef] {
    delve_realm(def).mobs
}

/// Drops for a delve mob, taken from the realm's own drop table.
pub fn delve_mob_drops(mob: &RealmMobDef) -> &'static [&'static str] {
    realm_mob_drops(mob)
}

/// Find the delve whose site is nearest to a world position.
pub fn delve_at_site_pos(pos: Vec2<f32>) -> Option<&'static DelveDef> {
    DELVES.iter().find(|def| {
        let dx = pos.x - def.site_pos[0] as f32;
        let dy = pos.y - def.site_pos[1] as f32;
        dx * dx + dy * dy <= 8.0 * 8.0
    })
}

/// Find the delve whose separate interior contains a world position.
pub fn delve_inside(pos: Vec2<f32>) -> Option<&'static DelveDef> {
    DELVES.iter().find(|def| {
        let min = delve_interior_min(def);
        let max = delve_interior_max(def);
        pos.x >= min[0] as f32
            && pos.x <= max[0] as f32 + 1.0
            && pos.y >= min[1] as f32
            && pos.y <= max[1] as f32 + 1.0
    })
}

pub fn delve_room(_def: &DelveDef, room_index: usize) -> Option<DelveRoomDef> {
    DELVE_ROOM_LAYOUT
        .get(room_index)
        .copied()
        .filter(|room| room.index == room_index)
}

/// Absolute minimum corner of a room inside the separate space.
pub fn delve_room_bounds(def: &DelveDef, room_index: usize) -> Option<([i32; 2], [i32; 2])> {
    let room = delve_room(def, room_index)?;
    let origin = def.interior_origin;
    Some((
        [
            origin[0] + room.offset[0] - room.half[0],
            origin[1] + room.offset[1] - room.half[1],
        ],
        [
            origin[0] + room.offset[0] + room.half[0],
            origin[1] + room.offset[1] + room.half[1],
        ],
    ))
}

pub fn delve_interior_min(def: &DelveDef) -> [i32; 2] {
    [
        def.interior_origin[0] + DELVE_INTERIOR_MIN_LOCAL[0],
        def.interior_origin[1] + DELVE_INTERIOR_MIN_LOCAL[1],
    ]
}

pub fn delve_interior_max(def: &DelveDef) -> [i32; 2] {
    [
        def.interior_origin[0] + DELVE_INTERIOR_MAX_LOCAL[0],
        def.interior_origin[1] + DELVE_INTERIOR_MAX_LOCAL[1],
    ]
}

/// Absolute positions of the outside door, entry spawn, return door, deep
/// door and chest.
pub fn delve_entry_spawn_pos(def: &DelveDef) -> [i32; 2] {
    [
        def.interior_origin[0] + DELVE_ENTRY_SPAWN_LOCAL[0],
        def.interior_origin[1] + DELVE_ENTRY_SPAWN_LOCAL[1],
    ]
}

pub fn delve_exit_door_pos(def: &DelveDef) -> [i32; 2] {
    [
        def.interior_origin[0] + DELVE_EXIT_DOOR_LOCAL[0],
        def.interior_origin[1] + DELVE_EXIT_DOOR_LOCAL[1],
    ]
}

pub fn delve_deep_door_pos(def: &DelveDef) -> [i32; 2] {
    [
        def.interior_origin[0] + DELVE_DEEP_DOOR_LOCAL[0],
        def.interior_origin[1] + DELVE_DEEP_DOOR_LOCAL[1],
    ]
}

pub fn delve_boss_spawn_pos(def: &DelveDef) -> [i32; 2] {
    [
        def.interior_origin[0] + DELVE_BOSS_SPAWN_LOCAL[0],
        def.interior_origin[1] + DELVE_BOSS_SPAWN_LOCAL[1],
    ]
}

pub fn delve_chest_pos(def: &DelveDef) -> [i32; 2] {
    [
        def.interior_origin[0] + DELVE_CHEST_LOCAL[0],
        def.interior_origin[1] + DELVE_CHEST_LOCAL[1],
    ]
}

/// The realm's story shard item, needed at the deepest room door.
pub fn delve_requires_shard(def: &DelveDef) -> &'static str {
    BOSSES
        .iter()
        .find(|boss| boss.realm == def.realm && boss.shard_item.is_some())
        .and_then(|boss| boss.shard_item)
        .expect("every delve realm must have a story shard")
}

/// True when the inventory holds the realm's story shard.
pub fn delve_deep_door_unlocked(def: &DelveDef, inventory: &Inventory) -> bool {
    let shard = delve_requires_shard(def);
    inventory.slots_with_id().any(|(_, slot)| {
        slot.as_ref().is_some_and(|item| {
            item.item_definition_id().itemdef_id() == Some(shard)
        })
    })
}

fn hash_u32(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^= value >> 16;
    value
}

fn text_seed(text: &str) -> u32 {
    text.bytes().fold(2_166_136_261u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}

/// One enemy spawned in a delve room.
#[derive(Clone, Copy, Debug)]
pub struct DelveSpawnDef {
    pub room: usize,
    pub slot: usize,
    pub entity_config: &'static str,
    pub mob_id: &'static str,
    pub level: u16,
    pub scale: f32,
    /// Absolute position inside the separate interior space.
    pub pos: [i32; 2],
    pub is_boss: bool,
}

/// Enemy count for a room. Always between 5 and 8. The boss counts as one.
pub fn delve_room_enemy_count(def: &DelveDef, room_index: usize) -> usize {
    let room = &DELVE_ROOM_LAYOUT[room_index.min(DELVE_ROOM_COUNT - 1)];
    let roll = hash_u32(text_seed(def.id) ^ (room.index as u32).wrapping_mul(0x9e37_79b9));
    DELVE_MIN_ENEMIES + (roll as usize % (DELVE_MAX_ENEMIES - DELVE_MIN_ENEMIES + 1))
}

/// The boss row used at the end of a delve. Every Hearthwake delve has its
/// own named boss from `HEARTHWAKE_DELVE_BOSSES`, matched by `boss_name`.
fn delve_boss_row(def: &DelveDef) -> &'static crate::bosses::BossDef {
    if def.realm == crate::bosses::REALM_HEARTHWAKE
        && let Some(boss) = crate::bosses::hearthwake_delve_boss_for_name(def.boss_name)
    {
        return boss;
    }
    if def.realm == crate::bosses::REALM_HEARTHWAKE
        && dungeon_for_delve(def.id).is_some_and(|row| row.floors == 50)
        && let Some(boss) = BOSSES.iter().find(|boss| boss.id == "forge_heart_warden")
    {
        return boss;
    }
    BOSSES
        .iter()
        .find(|boss| boss.realm == def.realm && boss.kind == crate::bosses::BossKind::MiniBoss)
        .expect("every delve realm must have a mini-boss")
}

/// Why a player should return to this delve after clearing it. Every
/// Hearthwake delve has its own rare dish/boss reward and reset timer.
pub fn delve_return_reason(def: &DelveDef) -> &'static str {
    match def.id {
        "hearthwake_meadows" => "Ashborn Crypt resets after 30 minutes. Its chest holds Glass Barley Porridge and a chance at Hearthwake meadow ore.",
        "hearthwake_emberwood" => "Emberroot Warren resets after 30 minutes. The Emberroot Matron guards Tide Oats Stew and emberbark-iron caches.",
        "hearthwake_oldgrowth" => "Hearthstone Cellar resets after 30 minutes. The Oldgrowth Keeper drops Cliff Cabbage Flatbread and old-growth silver.",
        "hearthwake_farmlands" => "Old Mill Undercroft resets after 30 minutes. The Mill Revenant yields Salt Beet Pie and mill stores of copper bars.",
        "hearthwake_riverbend" => "Warden's Deep Keep resets after 30 minutes. The Deep Keep Gatekeeper holds Sea-Glass Pea Stew and river-worn bars.",
        "hearthwake_hollow" => "Hearthwake Hollow resets after 30 minutes. The Hollow Warden guards Breakwater Berry Pie and deep ore.",
        "hearthwake_mistfen" => "Sunken Granary resets after 30 minutes. The Granary Boglight carries Hearth Wheat Porridge and bog iron.",
        "hearthwake_wildwood" => "Hollow Bell Tower resets after 30 minutes. The Bell Tower Ravager drops Dune Millet Flatbread and wildwood bars.",
        "hearthwake_ashen_ridge" => "First Flame Vault resets after 30 minutes. The First Flame Sentinel yields Kelp Kale Stew and ridge gold.",
        "hearthwake_tideglass" => "Hearthwake Abyss resets after 30 minutes. The Tideglass Abyss Walker holds Harbour Turnip Pie and tideglass lodestone.",
        "cinderfall_crypt" => "Cinderfall Crypt resets after 30 minutes. Its boss guards rare realm dishes and deep ores.",
        _ => "The delve resets after 30 minutes. Clear it again for realm loot and its node item.",
    }
}

/// Build the enemies for one room. Regular enemies fit the realm mob table;
/// the boss room ends with a realm mini-boss.
pub fn delve_room_spawns(def: &DelveDef, room_index: usize) -> Vec<DelveSpawnDef> {
    let room_def = &DELVE_ROOM_LAYOUT[room_index.min(DELVE_ROOM_COUNT - 1)];
    let mob_table = delve_mobs(def);
    let count = delve_room_enemy_count(def, room_index);
    let mut spawns = Vec::with_capacity(count);
    let cols = 4i32;
    let inner_x = (room_def.half[0] - 5).max(1);
    let inner_y = (room_def.half[1] - 5).max(1);
    for slot in 0..count {
        let is_boss = room_def.is_boss_room && slot + 1 == count;
        let (entity_config, mob_id, level, scale) = if is_boss {
            let boss_row = delve_boss_row(def);
            (
                boss_row.entity_config,
                boss_row.id,
                boss_row.level,
                boss_row.scale.max(1.8),
            )
        } else {
            let seed = hash_u32(
                text_seed(def.id)
                    ^ (room_index as u32).wrapping_mul(0x85eb_ca6b)
                    ^ (slot as u32).wrapping_mul(0xc2b2_ae35),
            );
            let mob = &mob_table[seed as usize % mob_table.len()];
            (mob.entity_config, mob.id, mob.level, mob.scale)
        };
        let local_pos = if is_boss {
            [
                room_def.offset[0] + (DELVE_BOSS_LOCAL[0] - 136),
                room_def.offset[1] + DELVE_BOSS_LOCAL[1],
            ]
        } else {
            let col = slot as i32 % cols;
            let rows = ((count as i32 - if room_def.is_boss_room { 1 } else { 0 })
                .max(1)
                + cols
                - 1)
                / cols;
            let row = slot as i32 / cols;
            let x = room_def.offset[0] - inner_x
                + if cols > 1 { col * (2 * inner_x) / (cols - 1) } else { 0 };
            let y = room_def.offset[1] - inner_y / 2
                + if rows > 1 { row * inner_y / (rows - 1) } else { 0 };
            [x, y]
        };
        spawns.push(DelveSpawnDef {
            room: room_def.index,
            slot,
            entity_config,
            mob_id,
            level,
            scale,
            pos: [
                def.interior_origin[0] + local_pos[0],
                def.interior_origin[1] + local_pos[1],
            ],
            is_boss,
        });
    }
    spawns
}

/// Loot table entry for a delve chest.
#[derive(Clone, Copy, Debug)]
pub struct DelveChestEntry {
    pub item: &'static str,
    pub min: u32,
    pub max: u32,
    /// Chance in `[0.0, 1.0)` for a rare entry. `None` means always given.
    pub chance: Option<f32>,
}

/// Result of rolling one delve chest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelveChestReward {
    pub coins: u32,
    pub items: Vec<(&'static str, u32)>,
    pub node_item: Option<(&'static str, u32)>,
}

/// Chest table for a delve: coins, realm loot and a chance at the node item.
pub fn delve_chest_table(def: &DelveDef) -> Vec<DelveChestEntry> {
    let realm = delve_realm(def);
    let mut entries = vec![DelveChestEntry {
        item: DELVE_COIN_ITEM,
        min: 6,
        max: 18,
        chance: None,
    }];
    let node_item = realm.node.map(|node| node.item);
    let mut added: Vec<&'static str> = Vec::new();
    let mobs = delve_mobs(def);
    for mob in mobs.iter() {
        for item in delve_mob_drops(mob) {
            if added.len() >= 3 {
                break;
            }
            if node_item == Some(*item) || added.contains(item) {
                continue;
            }
            added.push(*item);
            entries.push(DelveChestEntry {
                item: *item,
                min: 1,
                max: 2,
                chance: None,
            });
        }
        if added.len() >= 3 {
            break;
        }
    }
    if let Some(node_item) = node_item {
        entries.push(DelveChestEntry {
            item: node_item,
            min: 1,
            max: 1,
            chance: Some(DELVE_NODE_ITEM_CHANCE),
        });
    }
    entries
}

/// Roll the chest with a loot roll and a node-item roll, both in `[0.0, 1.0)`.
pub fn roll_delve_chest(def: &DelveDef, loot_roll: f32, node_roll: f32) -> DelveChestReward {
    let mut reward = DelveChestReward {
        coins: 0,
        items: Vec::new(),
        node_item: None,
    };
    for entry in delve_chest_table(def) {
        let count = if let Some(chance) = entry.chance {
            if node_roll < chance {
                entry.max.max(entry.min)
            } else {
                continue;
            }
        } else {
            let span = entry.max.saturating_sub(entry.min) + 1;
            let offset = ((loot_roll.clamp(0.0, 0.999_999) * 10_000.0) as u32) % span;
            entry.min + offset
        };
        if entry.item == DELVE_COIN_ITEM {
            reward.coins = count;
        } else if entry.chance.is_some() {
            reward.node_item = Some((entry.item, count));
        } else {
            reward.items.push((entry.item, count));
        }
    }
    reward
}

/// Lockout state for one cleared delve.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DelveLockout {
    cleared_at: Option<f64>,
}

impl DelveLockout {
    pub fn new() -> Self { Self::default() }

    pub fn from_cleared_at(cleared_at: Option<f64>) -> Self { Self { cleared_at } }

    pub fn cleared_at(&self) -> Option<f64> { self.cleared_at }

    pub fn mark_cleared(&mut self, now: f64) { self.cleared_at = Some(now); }

    /// True while the delve is in its cleared lockout window.
    pub fn is_locked(&self, now: f64, lockout_secs: f64) -> bool {
        self.cleared_at
            .is_some_and(|cleared| now >= cleared && now < cleared + lockout_secs.max(0.0))
    }

    /// Seconds left before the delve resets. Zero means it can be run again.
    pub fn remaining_secs(&self, now: f64, lockout_secs: f64) -> f64 {
        self.cleared_at
            .map(|cleared| (cleared + lockout_secs - now).max(0.0))
            .unwrap_or(0.0)
            .min(lockout_secs.max(0.0))
    }

    pub fn is_ready(&self, now: f64, lockout_secs: f64) -> bool {
        !self.is_locked(now, lockout_secs)
    }

    /// Clear the record when the lockout is over. Returns true when it reset.
    pub fn reset_if_ready(&mut self, now: f64, lockout_secs: f64) -> bool {
        if self.cleared_at.is_some() && !self.is_locked(now, lockout_secs) {
            self.cleared_at = None;
            true
        } else {
            false
        }
    }
}

pub fn delve_lockout(def: &DelveDef, cleared_at: Option<f64>, now: f64) -> bool {
    DelveLockout::from_cleared_at(cleared_at).is_locked(now, def.lockout_secs)
}

pub fn delve_lockout_remaining(def: &DelveDef, cleared_at: Option<f64>, now: f64) -> f64 {
    DelveLockout::from_cleared_at(cleared_at).remaining_secs(now, def.lockout_secs)
}

/// Localized text helpers.

pub fn delve_name_key(def: &DelveDef) -> String { format!("hud-delve-{}-name", def.id) }

pub fn delve_entry_key(def: &DelveDef) -> String { format!("hud-delve-{}-entry", def.id) }

pub fn delve_clear_key(def: &DelveDef) -> String { format!("hud-delve-{}-clear", def.id) }

pub fn delve_locked_key(def: &DelveDef) -> String { format!("hud-delve-{}-locked", def.id) }

pub fn delve_boss_name_key(def: &DelveDef) -> String { format!("hud-delve-{}-boss", def.id) }

fn fallback(key: String, text: String) -> Content {
    Content::WithFallback(Box::new(Content::Key(key)), Box::new(Content::Plain(text)))
}

pub fn delve_name_content(def: &DelveDef) -> Content {
    fallback(delve_name_key(def), def.name.to_owned())
}

pub fn delve_entry_content(def: &DelveDef) -> Content {
    fallback(
        delve_entry_key(def),
        format!("You enter {}. Fight through the rooms to the mini-boss.", def.name),
    )
}

pub fn delve_clear_content(def: &DelveDef) -> Content {
    fallback(
        delve_clear_key(def),
        format!("{} is cleared! The chest opens.", def.name),
    )
}

pub fn delve_locked_content(def: &DelveDef) -> Content {
    let shard_boss = BOSSES
        .iter()
        .find(|boss| boss.realm == def.realm && boss.shard_item.is_some());
    let shard_name = shard_boss.map_or("realm shard", |boss| boss.name);
    fallback(
        delve_locked_key(def),
        format!(
            "The deep door in {} is locked. Bring the realm shard from {}.",
            def.name, shard_name
        ),
    )
}

pub fn delve_boss_name_content(def: &DelveDef) -> Content {
    fallback(delve_boss_name_key(def), def.boss_name.to_owned())
}

/// True when entity name content belongs to a delve boss.
pub fn delve_boss_for_content(content: &Content) -> Option<&'static DelveDef> {
    match content {
        Content::Plain(name) => DELVES.iter().find(|def| def.boss_name == name),
        Content::Key(key) => DELVES
            .iter()
            .find(|def| delve_boss_name_key(def) == *key),
        Content::Attr(key, _) | Content::Localized { key, .. } => DELVES
            .iter()
            .find(|def| delve_boss_name_key(def) == *key),
        Content::WithFallback(a, b) => {
            delve_boss_for_content(a).or_else(|| delve_boss_for_content(b))
        },
    }
}

pub fn delve_marker_label_content(def: &DelveDef, cleared: bool) -> Content {
    if cleared {
        let args = [(
            "name",
            LocalizationArg::Content(delve_name_content(def)),
        )];
        Content::WithFallback(
            Box::new(Content::localized_with_args(
                "hud-delve-marker-cleared",
                args,
            )),
            Box::new(Content::Plain(format!("{} (Cleared)", def.name))),
        )
    } else {
        delve_name_content(def)
    }
}

pub fn delve_marker_desc_content(def: &DelveDef) -> Content {
    let realm = delve_realm(def);
    let args = [
        ("realm", LocalizationArg::Content(crate::bosses::realm_name_content(realm))),
        ("name", LocalizationArg::Content(delve_name_content(def))),
    ];
    Content::WithFallback(
        Box::new(Content::localized_with_args("hud-delve-marker-desc", args)),
        Box::new(Content::Plain(format!(
            "{}: a delve in {}. Three rooms, a mini-boss and a chest.",
            def.name, realm.name
        ))),
    )
}

/// Map marker for a delve. The cleared flag adds the cleared mark.
pub fn delve_marker(def: &DelveDef, cleared: bool) -> Marker {
    Marker::at(Vec2::new(def.marker_pos[0] as f32, def.marker_pos[1] as f32))
        .with_id(("delve", def.id))
        .with_kind(MarkerKind::Delve)
        .with_label(delve_marker_label_content(def, cleared))
        .with_desc(delve_marker_desc_content(def))
        .with_quest_flag(true)
}

/// The realm node item that the chest can drop.
pub fn delve_node_item(def: &DelveDef) -> &'static str {
    delve_realm(def)
        .node
        .map(|node| node.item)
        .expect("every delve realm must have a node")
}

/// Validate tool helper used by tests.
pub fn delve_node_uses_pick(def: &DelveDef) -> bool {
    delve_realm(def)
        .node
        .is_some_and(|node| {
            node.sprite.mine_tool() == Some(ToolKind::Pick)
                && node.sprite.default_loot_spec().is_some()
        })
}

/// The boss row used at the end of a delve.
pub fn delve_boss_def(def: &DelveDef) -> &'static crate::bosses::BossDef {
    delve_boss_row(def)
}

/// The story shard boss of a realm.
pub fn delve_shard_boss(def: &DelveDef) -> Option<&'static crate::bosses::BossDef> {
    BOSSES
        .iter()
        .find(|boss| boss.realm == def.realm && boss.shard_item.is_some())
}

/// The mini-boss name content used for the delve boss entity.
pub fn delve_boss_display_content(def: &DelveDef) -> Content {
    delve_boss_name_content(def)
}

/// Check a delve row's boss exists in the boss table.
pub fn delve_boss_asset_ok(def: &DelveDef) -> bool {
    let boss_row = delve_boss_row(def);
    (boss(boss_row.id).is_some()
        || crate::bosses::hearthwake_delve_boss(boss_row.id).is_some())
        && Item::new_from_asset(boss_row.entity_config).is_err()
        && !boss_row.entity_config.is_empty()
}

/// Deep floor-stack dungeon rules.
pub const DUNGEON_ROOMS_MIN: usize = 3;
pub const DUNGEON_ROOMS_MAX: usize = 6;
pub const DUNGEON_MINI_BOSS_EVERY: usize = 10;
pub const DUNGEON_LIFT_EVERY: usize = 10;
pub const DUNGEON_TYPES_PER_REALM: usize = 10;
/// Floor tiers used by Hearthwake delves: every tier is a boss floor end.
pub const HEARTHWAKE_DELVE_FLOOR_TIERS: [usize; 5] = [3, 10, 20, 50, 200];
pub const DUNGEON_FLOOR_HEIGHT: i32 = 12;

/// Size band for a dungeon floor stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DungeonSize {
    Small,
    Medium,
    Large,
    Huge,
}

impl DungeonSize {
    pub fn id(self) -> &'static str {
        match self {
            DungeonSize::Small => "small",
            DungeonSize::Medium => "medium",
            DungeonSize::Large => "large",
            DungeonSize::Huge => "huge",
        }
    }

    pub fn min_floors(self) -> usize {
        match self {
            DungeonSize::Small => 3,
            DungeonSize::Medium => 10,
            DungeonSize::Large => 40,
            DungeonSize::Huge => 100,
        }
    }

    pub fn max_floors(self) -> usize {
        match self {
            DungeonSize::Small => 5,
            DungeonSize::Medium => 20,
            DungeonSize::Large => 80,
            DungeonSize::Huge => 200,
        }
    }

    fn level_per_floor(self) -> u16 {
        match self {
            DungeonSize::Small => 1,
            DungeonSize::Medium => 2,
            DungeonSize::Large => 4,
            DungeonSize::Huge => 8,
        }
    }

    fn mob_gain(self) -> usize {
        match self {
            DungeonSize::Small => 6,
            DungeonSize::Medium => 10,
            DungeonSize::Large => 16,
            DungeonSize::Huge => 24,
        }
    }

    fn elite_gain(self) -> usize {
        match self {
            DungeonSize::Small => 2,
            DungeonSize::Medium => 4,
            DungeonSize::Large => 8,
            DungeonSize::Huge => 14,
        }
    }

    fn hazard_gain(self) -> f32 {
        match self {
            DungeonSize::Small => 1.5,
            DungeonSize::Medium => 3.0,
            DungeonSize::Large => 5.0,
            DungeonSize::Huge => 8.0,
        }
    }

    fn loot_gain(self) -> f32 {
        match self {
            DungeonSize::Small => 0.5,
            DungeonSize::Medium => 1.0,
            DungeonSize::Large => 2.0,
            DungeonSize::Huge => 4.0,
        }
    }
}

/// One dungeon type. Each realm has at least ten.
#[derive(Clone, Copy, Debug)]
pub struct DungeonDef {
    pub id: &'static str,
    pub name: &'static str,
    pub realm: &'static str,
    pub theme: &'static str,
    pub loot_focus: &'static str,
    pub size: DungeonSize,
    pub floors: usize,
    /// Delve site that hosts this dungeon.
    pub delve_id: &'static str,
}

macro_rules! dungeon {
    ($realm:expr, $delve:expr, $id:literal, $name:literal, $theme:literal, $focus:literal, $size:ident, $floors:expr) => {
        DungeonDef {
            id: $id,
            name: $name,
            realm: $realm,
            theme: $theme,
            loot_focus: $focus,
            size: DungeonSize::$size,
            floors: $floors,
            delve_id: $delve,
        }
    };
}

/// One hundred dungeon types: ten for each of the ten realms.
pub const DUNGEONS: &[DungeonDef] = &[
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_meadows", "hearthwake_ash_crypt", "Ashborn Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_emberwood", "hearthwake_emberroot_warren", "Emberroot Warren", "roots", "armor", Small, 3),
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_oldgrowth", "hearthwake_hearthstone_cellar", "Hearthstone Cellar", "cellar", "materials", Small, 3),
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_farmlands", "hearthwake_old_mill_undercroft", "Old Mill Undercroft", "ruin", "coins", Medium, 10),
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_riverbend", "hearthwake_wardens_deep_keep", "Warden's Deep Keep", "keep", "weapons", Medium, 10),
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_hollow", "hearthwake_briar_tunnel", "Briar Tunnel", "briar", "jewels", Medium, 20),
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_mistfen", "hearthwake_sunken_granary", "Sunken Granary", "flooded", "materials", Large, 50),
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_wildwood", "hearthwake_hollow_bell_tower", "Hollow Bell Tower", "tower", "weapons", Large, 50),
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_ashen_ridge", "hearthwake_first_flame_vault", "First Flame Vault", "vault", "rare", Huge, 200),
    dungeon!(crate::bosses::REALM_HEARTHWAKE, "hearthwake_tideglass", "hearthwake_hearth_abyss", "Hearthwake Abyss", "abyss", "rare", Huge, 200),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_slag_crypt", "Slag Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_soot_warren", "Soot Warren", "burrow", "materials", Small, 4),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_ember_cellar", "Ember Cellar", "cellar", "armor", Small, 5),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_charred_mill", "Charred Mill", "ruin", "coins", Medium, 11),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_cinder_keep", "Cinder Keep", "keep", "weapons", Medium, 15),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_ash_chapel", "Ash Chapel", "chapel", "jewels", Medium, 19),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_burning_granary", "Burning Granary", "flooded", "materials", Large, 50),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_smoke_tower", "Smoke Tower", "tower", "weapons", Large, 75),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_cinder_vault", "Cinder Vault", "vault", "rare", Huge, 110),
    dungeon!(crate::bosses::REALM_CINDERFALL, "cinderfall_crypt", "cinderfall_march_abyss", "Cinderfall Abyss", "abyss", "rare", Huge, 190),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_crown_crypt", "Crown Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_sewer_warren", "Sewer Warren", "sewer", "materials", Small, 4),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_king_cellar", "King's Cellar", "cellar", "armor", Small, 5),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_old_court", "Old Court", "ruin", "coins", Medium, 13),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_royal_keep", "Royal Keep", "keep", "weapons", Medium, 17),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_broken_chapel", "Broken Chapel", "chapel", "jewels", Medium, 20),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_drowned_granary", "Drowned Granary", "flooded", "materials", Large, 48),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_crown_tower", "Crownless Tower", "tower", "weapons", Large, 72),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_royal_vault", "Royal Vault", "vault", "rare", Huge, 130),
    dungeon!(crate::bosses::REALM_BROKEN_THRONE, "crownless_vault", "broken_throne_throne_abyss", "Throne Abyss", "abyss", "rare", Huge, 200),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_sun_crypt", "Sun Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_golden_warren", "Golden Warren", "burrow", "materials", Small, 4),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_light_cellar", "Light Cellar", "cellar", "armor", Small, 5),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_old_sanctum", "Old Sanctum", "ruin", "coins", Medium, 12),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_golden_keep", "Golden Keep", "keep", "weapons", Medium, 16),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_bright_chapel", "Bright Chapel", "chapel", "jewels", Medium, 18),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_sunlit_granary", "Sunlit Granary", "flooded", "materials", Large, 44),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_sunspire", "Sunspire", "tower", "weapons", Large, 68),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_golden_vault", "Golden Vault", "vault", "rare", Huge, 115),
    dungeon!(crate::bosses::REALM_DAWN, "dawnlit_barrow", "dawn_first_light_abyss", "First Light Abyss", "abyss", "rare", Huge, 170),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_drowned_crypt", "Drowned Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_shell_warren", "Shell Warren", "burrow", "materials", Small, 4),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_wreck_cellar", "Wreck Cellar", "cellar", "armor", Small, 5),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_old_quay", "Old Quay", "ruin", "coins", Medium, 11),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_coral_keep", "Coral Keep", "keep", "weapons", Medium, 14),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_flooded_chapel", "Flooded Chapel", "chapel", "jewels", Medium, 20),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_sunken_granary", "Sunken Granary", "flooded", "materials", Large, 42),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_meridian_tower", "Meridian Tower", "tower", "weapons", Large, 65),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_deep_vault", "Deep Tide Vault", "vault", "rare", Huge, 105),
    dungeon!(crate::bosses::REALM_DROWNED_MERIDIAN, "tidewreck_grotto", "tide_meridian_abyss", "Meridian Abyss", "abyss", "rare", Huge, 160),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_thunder_crypt", "Thunder Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_spark_warren", "Spark Warren", "burrow", "materials", Small, 4),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_mine_cellar", "Mine Cellar", "cellar", "armor", Small, 5),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_old_drift", "Old Drift", "ruin", "coins", Medium, 12),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_iron_keep", "Iron Keep", "keep", "weapons", Medium, 17),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_charged_chapel", "Charged Chapel", "chapel", "jewels", Medium, 20),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_flooded_mine", "Flooded Mine", "flooded", "materials", Large, 55),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_crag_tower", "Crag Tower", "tower", "weapons", Large, 78),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_crown_vault", "Storm Crown Vault", "vault", "rare", Huge, 125),
    dungeon!(crate::bosses::REALM_STORMFALL, "thunderlost_mine", "storm_crag_abyss", "Stormfall Abyss", "abyss", "rare", Huge, 195),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frost_ice_crypt", "Ice Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frost_snow_warren", "Snow Warren", "burrow", "materials", Small, 4),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frost_rime_cellar", "Rime Cellar", "cellar", "armor", Small, 5),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frost_old_fort", "Old Frost Fort", "ruin", "coins", Medium, 13),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frost_matriarch_keep", "Matriarch Keep", "keep", "weapons", Medium, 16),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frost_glacier_chapel", "Glacier Chapel", "chapel", "jewels", Medium, 19),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frost_frozen_granary", "Frozen Granary", "flooded", "materials", Large, 46),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frost_ice_tower", "Ice Tower", "tower", "weapons", Large, 76),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frostmere_vault", "Frostmere Vault", "vault", "rare", Huge, 140),
    dungeon!(crate::bosses::REALM_FROSTMERE, "frostmere_ice_crypt", "frostmere_abyss", "Frostmere Abyss", "abyss", "rare", Huge, 200),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_ash_crypt", "Ash Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_lava_warren", "Lava Warren", "burrow", "materials", Small, 4),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_caldera_cellar", "Caldera Cellar", "cellar", "armor", Small, 5),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_old_forge", "Old Forge", "ruin", "coins", Medium, 10),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_titan_keep", "Titan Keep", "keep", "weapons", Medium, 15),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_flame_chapel", "Flame Chapel", "chapel", "jewels", Medium, 18),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_magma_granary", "Magma Granary", "flooded", "materials", Large, 52),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_caldera_tower", "Caldera Tower", "tower", "weapons", Large, 74),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_heart_vault", "Emberheart Vault", "vault", "rare", Huge, 150),
    dungeon!(crate::bosses::REALM_EMBERWASTE, "caldera_ash_pit", "ember_caldera_abyss", "Emberwaste Abyss", "abyss", "rare", Huge, 200),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_meteor_crypt", "Meteor Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_void_warren", "Void Warren", "burrow", "materials", Small, 4),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_star_cellar", "Star Cellar", "cellar", "armor", Small, 5),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_old_observatory", "Old Observatory", "ruin", "coins", Medium, 12),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_archon_keep", "Archon Keep", "keep", "weapons", Medium, 16),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_star_chapel", "Star Chapel", "chapel", "jewels", Medium, 20),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_meteor_granary", "Meteor Granary", "flooded", "materials", Large, 60),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_spire", "Starfall Spire", "tower", "weapons", Large, 80),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_meteor_vault", "Starfall Meteor Vault", "vault", "rare", Huge, 160),
    dungeon!(crate::bosses::REALM_STARFALL, "starfall_meteor_vault", "starfall_void_abyss", "Starfall Abyss", "abyss", "rare", Huge, 200),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_void_crypt", "Void Crypt", "crypt", "weapons", Small, 3),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_husk_warren", "Husk Warren", "burrow", "materials", Small, 4),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_dread_cellar", "Dread Cellar", "cellar", "armor", Small, 5),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_old_court", "Unmade Court", "ruin", "coins", Medium, 13),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_reliquary_keep", "Reliquary Keep", "keep", "weapons", Medium, 17),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_hollow_chapel", "Hollow Chapel", "chapel", "jewels", Medium, 20),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_drowned_reliquary", "Drowned Reliquary", "flooded", "materials", Large, 66),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_dread_tower", "Dread Tower", "tower", "weapons", Large, 80),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_reliquary_vault", "Unmade Reliquary Vault", "vault", "rare", Huge, 180),
    dungeon!(crate::bosses::REALM_UNMADE, "unmade_reliquary", "unmade_void_abyss", "The Unmade Abyss", "abyss", "rare", Huge, 200),
];

pub fn dungeon(id: &str) -> Option<&'static DungeonDef> {
    DUNGEONS.iter().find(|dungeon| dungeon.id == id)
}

pub fn dungeon_types_for_realm(realm: &str) -> Vec<&'static DungeonDef> {
    DUNGEONS.iter().filter(|dungeon| dungeon.realm == realm).collect()
}

pub fn dungeon_for_delve(delve_id: &str) -> Option<&'static DungeonDef> {
    DUNGEONS.iter().find(|dungeon| dungeon.delve_id == delve_id)
}

/// Floor layout family used to vary a floor's rooms and paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloorLayoutKind {
    Loop,
    SplitPath,
    GreatHall,
    TallShaft,
    FloodedRoom,
    CollapsedWing,
}

impl FloorLayoutKind {
    pub fn id(self) -> &'static str {
        match self {
            FloorLayoutKind::Loop => "loop",
            FloorLayoutKind::SplitPath => "split_path",
            FloorLayoutKind::GreatHall => "great_hall",
            FloorLayoutKind::TallShaft => "tall_shaft",
            FloorLayoutKind::FloodedRoom => "flooded_room",
            FloorLayoutKind::CollapsedWing => "collapsed_wing",
        }
    }
}

/// One floor in a dungeon stack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DungeonFloorDef {
    pub floor: usize,
    pub layout: FloorLayoutKind,
    pub rooms: usize,
    pub doors: usize,
    pub has_hatch: bool,
    pub has_stairs_down: bool,
    pub is_boss_floor: bool,
    pub has_mini_boss: bool,
    pub has_big_chest: bool,
    pub has_lift: bool,
    pub hazard_strength: f32,
}

fn dungeon_seed(text: &str) -> u32 {
    text.bytes().fold(2_166_136_261u32, |acc, byte| {
        (acc ^ byte as u32).wrapping_mul(16_777_619)
    })
}

/// Key item dropped by the dungeon boss of a realm. Every realm maps to an
/// existing dungeon key asset so the drop is a real item.
pub fn dungeon_boss_key_item(realm: &str) -> &'static str {
    match realm {
        "hearthwake_reach" => "common.items.keys.bone_key",
        "cinderfall_marches" => "common.items.keys.rusty_tower_key",
        "broken_throne" => "common.items.keys.myrmidon_key",
        "new_dawn" => "common.items.keys.haniwa_key",
        "drowned_meridian" => "common.items.keys.sahagin_key",
        "stormfall_crags" => "common.items.keys.minotaur_key",
        "frostmere_expanse" => "common.items.keys.glass_key",
        "emberwaste_caldera" => "common.items.keys.terracotta_key_chest",
        "starfall_steppe" => "common.items.keys.vampire_key",
        "the_unmade" => "common.items.keys.terracotta_key_door",
        _ => "common.items.keys.bone_key",
    }
}

pub fn dungeon_floor_count(def: &DungeonDef) -> usize {
    def.floors.clamp(def.size.min_floors(), def.size.max_floors())
}

pub fn dungeon_floor_layout(def: &DungeonDef, floor: usize) -> FloorLayoutKind {
    let kinds = [
        FloorLayoutKind::Loop,
        FloorLayoutKind::SplitPath,
        FloorLayoutKind::GreatHall,
        FloorLayoutKind::TallShaft,
        FloorLayoutKind::FloodedRoom,
        FloorLayoutKind::CollapsedWing,
    ];
    let offset = dungeon_seed(def.id) % kinds.len() as u32;
    kinds[(offset as usize + floor.saturating_sub(1)) % kinds.len()]
}

pub fn dungeon_floor_room_count(def: &DungeonDef, floor: usize) -> usize {
    let span = (DUNGEON_ROOMS_MAX - DUNGEON_ROOMS_MIN + 1) as u32;
    let roll = dungeon_seed(def.id)
        .wrapping_add((floor as u32 + 1).wrapping_mul(0x9e37_79b9))
        % span;
    DUNGEON_ROOMS_MIN + roll as usize
}

/// Build one floor row. Returns None outside `1..=total`.
pub fn dungeon_floor(def: &DungeonDef, floor: usize) -> Option<DungeonFloorDef> {
    let total = dungeon_floor_count(def);
    if floor == 0 || floor > total {
        return None;
    }
    let layout = dungeon_floor_layout(def, floor);
    let rooms = dungeon_floor_room_count(def, floor);
    let is_bottom = floor == total;
    let is_boss_floor = is_bottom;
    let has_lift = floor % DUNGEON_LIFT_EVERY == 0;
    Some(DungeonFloorDef {
        floor,
        layout,
        rooms,
        doors: rooms.saturating_sub(1) + usize::from(matches!(layout, FloorLayoutKind::Loop | FloorLayoutKind::SplitPath)),
        has_hatch: !is_bottom,
        has_stairs_down: !is_bottom,
        is_boss_floor,
        has_mini_boss: floor % DUNGEON_MINI_BOSS_EVERY == 0,
        has_big_chest: is_boss_floor,
        has_lift,
        hazard_strength: dungeon_depth_scaling(def, floor).hazard_strength,
    })
}

pub fn dungeon_floors(def: &DungeonDef) -> Vec<DungeonFloorDef> {
    (1..=dungeon_floor_count(def))
        .filter_map(|floor| dungeon_floor(def, floor))
        .collect()
}

/// Depth curve for one floor. Floor 1 is easy and the bottom is very hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DungeonDepthScaling {
    pub mob_level: u16,
    pub mob_count: usize,
    pub elite_count: usize,
    pub hazard_strength: f32,
}

pub fn dungeon_depth_scaling(def: &DungeonDef, floor: usize) -> DungeonDepthScaling {
    let total = dungeon_floor_count(def);
    let floor = floor.clamp(1, total);
    let progress = if total <= 1 {
        0.0
    } else {
        (floor - 1) as f32 / (total - 1) as f32
    };
    let realm_tier = realm_def(def.realm).map_or(1, |realm| realm.tier);
    let level_bonus = ((floor - 1) as f32 * def.size.level_per_floor() as f32).round() as u16;
    DungeonDepthScaling {
        mob_level: realm_tier.saturating_add(level_bonus),
        mob_count: 4 + (progress * def.size.mob_gain() as f32).round() as usize,
        elite_count: (progress * def.size.elite_gain() as f32).round() as usize,
        hazard_strength: 1.0 + progress * def.size.hazard_gain(),
    }
}

/// Loot curve for one floor. Each drop gets a depth level and a loot tier.
/// The loot tier jumps every ten floors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DungeonLootScaling {
    pub depth_level: u16,
    pub tier: u32,
    pub rare_chance: f32,
    pub loot_multiplier: f32,
}

pub fn dungeon_loot_tier(floor: usize) -> u32 {
    1 + (floor.max(1) as u32) / DUNGEON_LIFT_EVERY as u32
}

pub fn dungeon_loot_scaling(def: &DungeonDef, floor: usize) -> DungeonLootScaling {
    let total = dungeon_floor_count(def);
    let floor = floor.clamp(1, total);
    let progress = if total <= 1 {
        0.0
    } else {
        (floor - 1) as f32 / (total - 1) as f32
    };
    let tier = dungeon_loot_tier(floor);
    let rare_chance = (0.08 + progress * 0.52 + (tier.saturating_sub(1)) as f32 * 0.03).min(0.95);
    DungeonLootScaling {
        depth_level: floor as u16,
        tier,
        rare_chance,
        loot_multiplier: 1.0 + progress * def.size.loot_gain() + (tier.saturating_sub(1)) as f32 * 0.1,
    }
}

/// Roll a dungeon floor chest with depth scaling. Deeper floors give more
/// loot and a higher rare-drop chance. Every item carries the depth level.
pub fn roll_dungeon_chest(
    def: &DelveDef,
    floor: usize,
    loot_roll: f32,
    node_roll: f32,
) -> DelveChestReward {
    let dungeon_def = dungeon_for_delve(def.id);
    let scaling = dungeon_def.map(|dungeon_def| dungeon_loot_scaling(dungeon_def, floor));
    let rare_chance = scaling.map_or(DELVE_NODE_ITEM_CHANCE, |scaling| scaling.rare_chance);
    let multiplier = scaling.map_or(1.0, |scaling| scaling.loot_multiplier);
    let mut reward = DelveChestReward {
        coins: 0,
        items: Vec::new(),
        node_item: None,
    };
    for entry in delve_chest_table(def) {
        let count = if let Some(chance) = entry.chance {
            let effective = if chance == DELVE_NODE_ITEM_CHANCE {
                rare_chance
            } else {
                chance
            };
            if node_roll < effective {
                entry.max.max(entry.min)
            } else {
                continue;
            }
        } else {
            let span = entry.max.saturating_sub(entry.min) + 1;
            let offset = ((loot_roll.clamp(0.0, 0.999_999) * 10_000.0) as u32) % span;
            entry.min + offset
        };
        let count = ((count as f32) * multiplier).round().max(1.0) as u32;
        if entry.item == DELVE_COIN_ITEM {
            reward.coins = count;
        } else if entry.chance.is_some() {
            reward.node_item = Some((entry.item, count));
        } else {
            reward.items.push((entry.item, count));
        }
    }
    reward
}

/// Lift progress for one dungeon run. Every tenth floor unlocks a lift.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DungeonLiftProgress {
    pub deepest_floor: usize,
}

impl DungeonLiftProgress {
    pub fn new() -> Self { Self::default() }

    pub fn from_deepest(deepest_floor: usize) -> Self {
        Self { deepest_floor }
    }

    /// Record a reached floor. Returns true when a new lift opens here.
    pub fn record_floor(&mut self, floor: usize) -> bool {
        if floor <= self.deepest_floor {
            return false;
        }
        self.deepest_floor = floor;
        dungeon_lift_unlocked(floor)
    }

    /// Highest unlocked lift floor. Zero means no lift yet.
    pub fn highest_lift(&self) -> usize {
        (self.deepest_floor / DUNGEON_LIFT_EVERY) * DUNGEON_LIFT_EVERY
    }

    pub fn can_resume_at(&self, floor: usize) -> bool {
        dungeon_lift_unlocked(floor) && floor <= self.deepest_floor
    }

    /// Floor where a resumed run starts. New runs start at floor 1.
    pub fn resume_floor(&self) -> usize {
        self.highest_lift().max(1)
    }
}

pub fn dungeon_lift_unlocked(floor: usize) -> bool {
    floor > 0 && floor % DUNGEON_LIFT_EVERY == 0
}

pub fn dungeon_lift_floors(def: &DungeonDef) -> Vec<usize> {
    (DUNGEON_LIFT_EVERY..=dungeon_floor_count(def))
        .step_by(DUNGEON_LIFT_EVERY)
        .collect()
}

/// One room dot on the small dungeon map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DungeonMapRoom {
    pub index: usize,
    pub pos: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DungeonMapMarkerKind {
    WayDown,
    Lift,
    MiniBoss,
    Boss,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DungeonMapMarker {
    pub kind: DungeonMapMarkerKind,
    pub room: usize,
    pub pos: [f32; 2],
}

/// Small map for one floor. The way down is always marked.
#[derive(Clone, Debug, PartialEq)]
pub struct DungeonFloorMap {
    pub floor: usize,
    pub total: usize,
    pub layout: FloorLayoutKind,
    pub rooms: Vec<DungeonMapRoom>,
    pub markers: Vec<DungeonMapMarker>,
    pub way_down: [f32; 2],
}

pub fn dungeon_floor_map(def: &DungeonDef, floor: usize) -> Option<DungeonFloorMap> {
    let floor_def = dungeon_floor(def, floor)?;
    let total = dungeon_floor_count(def);
    let rooms: Vec<DungeonMapRoom> = (0..floor_def.rooms)
        .map(|index| {
            let pos = if floor_def.layout == FloorLayoutKind::SplitPath && index % 2 == 1 {
                [0.75, 0.72]
            } else if floor_def.layout == FloorLayoutKind::Loop && index == floor_def.rooms - 1 {
                [0.5, 0.28]
            } else {
                [
                    0.12 + 0.76 * index as f32 / (floor_def.rooms.max(2) - 1) as f32,
                    if index % 2 == 0 { 0.42 } else { 0.58 },
                ]
            };
            DungeonMapRoom { index, pos }
        })
        .collect();
    let last = floors_room(floor_def.rooms - 1);
    let way_down = [0.88, 0.82];
    let mut markers = vec![DungeonMapMarker {
        kind: DungeonMapMarkerKind::WayDown,
        room: last,
        pos: way_down,
    }];
    if floor_def.has_lift {
        markers.push(DungeonMapMarker {
            kind: DungeonMapMarkerKind::Lift,
            room: 0,
            pos: [0.12, 0.82],
        });
    }
    if floor_def.has_mini_boss {
        markers.push(DungeonMapMarker {
            kind: DungeonMapMarkerKind::MiniBoss,
            room: floor_def.rooms / 2,
            pos: [0.5, 0.15],
        });
    }
    if floor_def.is_boss_floor {
        markers.push(DungeonMapMarker {
            kind: DungeonMapMarkerKind::Boss,
            room: last,
            pos: [0.72, 0.2],
        });
    }
    Some(DungeonFloorMap {
        floor,
        total,
        layout: floor_def.layout,
        rooms,
        markers,
        way_down,
    })
}

fn floors_room(index: usize) -> usize { index }

/// Always marked way-down point on a floor map.
pub fn dungeon_way_down_marker(def: &DungeonDef, floor: usize) -> Option<DungeonMapMarker> {
    dungeon_floor_map(def, floor)?
        .markers
        .into_iter()
        .find(|marker| marker.kind == DungeonMapMarkerKind::WayDown)
}

/// Realm block-set hook for delve and dungeon rooms. It reads the realm's
/// current palette. When the realm block-set chat lands, only this function
/// needs to change to return the new block set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelveBlockSet {
    pub floor: [u8; 3],
    pub stone: [u8; 3],
    pub dark: [u8; 3],
    pub accent: [u8; 3],
    pub wood: [u8; 3],
    pub glow: [u8; 3],
    pub ruin: [u8; 3],
}

pub fn delve_block_set(def: &DelveDef) -> DelveBlockSet {
    let p = delve_realm(def).palette;
    DelveBlockSet {
        floor: p.floor,
        stone: p.stone,
        dark: p.dark,
        accent: p.accent,
        wood: p.wood,
        glow: p.glow,
        ruin: p.ruin,
    }
}

/// Dressing counts for one delve room. Used by world generation so every
/// Hearthwake delve has lit, dressed rooms with its own layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelveRoomDressing {
    pub room: usize,
    pub lights: u8,
    pub pillars: u8,
    pub ceiling_beams: u8,
    pub props: u8,
    pub chest_variant: u8,
}

/// Deterministic room dressing for a delve. The boss room gets extra lights,
/// beams and props; room layouts differ between delve ids.
pub fn delve_room_dressing(def: &DelveDef, room_index: usize) -> DelveRoomDressing {
    let room = room_index.min(DELVE_ROOM_COUNT - 1);
    let seed = hash_u32(text_seed(def.id) ^ (room as u32 + 1).wrapping_mul(0x9e37_79b9));
    let boss = room == DELVE_NORMAL_ROOMS;
    DelveRoomDressing {
        room,
        lights: if boss { 6 } else { 4 + (seed & 1) as u8 },
        pillars: 4,
        ceiling_beams: if boss { 7 } else { 4 + ((seed >> 4) & 3) as u8 },
        props: if boss { 8 } else { 4 + ((seed >> 8) & 3) as u8 },
        chest_variant: ((seed >> 12) % 5) as u8 + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::REALMS;
    use std::collections::HashSet;

    #[test]
    fn ten_dungeon_types_per_realm_and_size_bands() {
        assert_eq!(DUNGEONS.len(), REALMS.len() * DUNGEON_TYPES_PER_REALM);
        let mut ids = HashSet::new();
        let mut all_sizes = HashSet::new();
        for realm in REALMS {
            let rows = dungeon_types_for_realm(realm.name);
            assert!(
                rows.len() >= DUNGEON_TYPES_PER_REALM,
                "{} has only {} dungeon types",
                realm.name,
                rows.len()
            );
            let mut realm_sizes = HashSet::new();
            for def in rows {
                assert!(ids.insert(def.id), "duplicate dungeon id {}", def.id);
                assert!(!def.name.is_empty(), "{} has no name", def.id);
                assert!(!def.theme.is_empty(), "{} has no theme", def.id);
                assert!(!def.loot_focus.is_empty(), "{} has no loot focus", def.id);
                assert!(delve(def.delve_id).is_some(), "{} has no delve site", def.id);
                assert!(dungeon(def.id).is_some());
                assert_eq!(dungeon_for_delve(def.delve_id).map(|d| d.realm), Some(realm.name));
                let floors = dungeon_floor_count(def);
                assert!(
                    (def.size.min_floors()..=def.size.max_floors()).contains(&floors),
                    "{} floor count {} outside {:?}",
                    def.id,
                    floors,
                    def.size
                );
                assert_eq!(def.floors, floors, "{} floors must be in its size band", def.id);
                realm_sizes.insert(def.size);
                all_sizes.insert(def.size);
            }
            for size in [
                DungeonSize::Small,
                DungeonSize::Medium,
                DungeonSize::Large,
                DungeonSize::Huge,
            ] {
                assert!(realm_sizes.contains(&size), "{} has no {:?} dungeon", realm.name, size);
            }
        }
        assert_eq!(all_sizes.len(), 4);
        assert_eq!(DungeonSize::Small.min_floors(), 3);
        assert_eq!(DungeonSize::Small.max_floors(), 5);
        assert_eq!(DungeonSize::Medium.min_floors(), 10);
        assert_eq!(DungeonSize::Medium.max_floors(), 20);
        assert_eq!(DungeonSize::Large.min_floors(), 40);
        assert_eq!(DungeonSize::Large.max_floors(), 80);
        assert_eq!(DungeonSize::Huge.min_floors(), 100);
        assert_eq!(DungeonSize::Huge.max_floors(), 200);
    }

    #[test]
    fn dungeon_floor_stack_has_rooms_connectors_layouts_and_boss() {
        let mut layouts = HashSet::new();
        for def in DUNGEONS {
            let total = dungeon_floor_count(def);
            let floors = dungeon_floors(def);
            assert_eq!(floors.len(), total, "{} floor stack length", def.id);
            assert!(dungeon_floor(def, 0).is_none());
            assert!(dungeon_floor(def, total + 1).is_none());
            for floor in &floors {
                assert!((DUNGEON_ROOMS_MIN..=DUNGEON_ROOMS_MAX).contains(&floor.rooms));
                assert!(floor.doors > 0, "{} floor {} has no doors", def.id, floor.floor);
                assert_eq!(floor.has_stairs_down, floor.floor < total);
                assert_eq!(floor.has_hatch, floor.floor < total);
                assert_eq!(floor.is_boss_floor, floor.floor == total);
                assert_eq!(floor.has_big_chest, floor.floor == total);
                assert_eq!(floor.has_mini_boss, floor.floor % DUNGEON_MINI_BOSS_EVERY == 0);
                assert_eq!(floor.has_lift, floor.floor % DUNGEON_LIFT_EVERY == 0);
                assert!(floor.hazard_strength >= 1.0);
                layouts.insert(floor.layout);
            }
            let bottom = floors.last().expect("bottom floor");
            assert!(bottom.is_boss_floor && bottom.has_big_chest);
            for (index, floor) in floors.iter().enumerate() {
                if (index + 1) % DUNGEON_MINI_BOSS_EVERY == 0 {
                    assert!(floor.has_mini_boss, "{} floor {} needs a mini-boss", def.id, floor.floor);
                }
            }
        }
        for kind in [
            FloorLayoutKind::Loop,
            FloorLayoutKind::SplitPath,
            FloorLayoutKind::GreatHall,
            FloorLayoutKind::TallShaft,
            FloorLayoutKind::FloodedRoom,
            FloorLayoutKind::CollapsedWing,
        ] {
            assert!(layouts.contains(&kind), "missing floor layout {kind:?}");
        }
    }

    #[test]
    fn depth_scaling_curve_is_easy_at_floor_one_and_hard_at_bottom() {
        for def in DUNGEONS {
            let total = dungeon_floor_count(def);
            let realm_tier = realm_def(def.realm).expect("realm").tier;
            let first = dungeon_depth_scaling(def, 1);
            assert_eq!(first.mob_level, realm_tier, "{} floor 1 level", def.id);
            assert_eq!(first.mob_count, 4, "{} floor 1 count", def.id);
            assert_eq!(first.elite_count, 0, "{} floor 1 elites", def.id);
            assert_eq!(first.hazard_strength, 1.0, "{} floor 1 hazard", def.id);
            let bottom = dungeon_depth_scaling(def, total);
            assert!(bottom.mob_level > first.mob_level, "{} bottom level", def.id);
            assert!(bottom.mob_count > first.mob_count, "{} bottom count", def.id);
            assert!(bottom.elite_count > first.elite_count, "{} bottom elites", def.id);
            assert!(bottom.hazard_strength > first.hazard_strength, "{} bottom hazard", def.id);
            let mut previous = first;
            for floor in 2..=total {
                let next = dungeon_depth_scaling(def, floor);
                assert!(next.mob_level >= previous.mob_level);
                assert!(next.mob_count >= previous.mob_count);
                assert!(next.elite_count >= previous.elite_count);
                assert!(next.hazard_strength >= previous.hazard_strength);
                previous = next;
            }
        }
        let small = DUNGEONS
            .iter()
            .find(|def| def.size == DungeonSize::Small)
            .expect("small dungeon");
        let huge = DUNGEONS
            .iter()
            .find(|def| def.size == DungeonSize::Huge)
            .expect("huge dungeon");
        let small_bottom = dungeon_depth_scaling(small, dungeon_floor_count(small));
        let huge_bottom = dungeon_depth_scaling(huge, dungeon_floor_count(huge));
        assert!(huge_bottom.elite_count > small_bottom.elite_count);
        assert!(huge_bottom.hazard_strength > small_bottom.hazard_strength);
    }

    #[test]
    fn loot_tier_jumps_every_ten_floors_and_deeper_loot_is_better() {
        assert_eq!(dungeon_loot_tier(1), 1);
        assert_eq!(dungeon_loot_tier(9), 1);
        assert_eq!(dungeon_loot_tier(10), 2);
        assert_eq!(dungeon_loot_tier(11), 2);
        assert_eq!(dungeon_loot_tier(20), 3);
        assert_eq!(dungeon_loot_tier(30), 4);
        for floor in 1..=200 {
            assert_eq!(
                dungeon_loot_tier(floor),
                1 + floor as u32 / DUNGEON_LIFT_EVERY as u32
            );
        }
        let huge = DUNGEONS
            .iter()
            .find(|def| def.size == DungeonSize::Huge && def.floors == 200)
            .expect("200 floor dungeon");
        let total = dungeon_floor_count(huge);
        let first = dungeon_loot_scaling(huge, 1);
        let deep = dungeon_loot_scaling(huge, total);
        assert_eq!(first.depth_level, 1);
        assert_eq!(deep.depth_level, total as u16);
        assert!(deep.tier > first.tier);
        assert!(deep.rare_chance > first.rare_chance);
        assert!(deep.loot_multiplier > first.loot_multiplier);
        let def = delve_for_realm(huge.realm).expect("delve site");
        let shallow_chest = roll_dungeon_chest(def, 1, 0.5, 0.4);
        let deep_chest = roll_dungeon_chest(def, total, 0.5, 0.4);
        assert!(deep_chest.coins > shallow_chest.coins);
        assert!(shallow_chest.node_item.is_none(), "floor 1 rare roll must stay rare");
        assert!(deep_chest.node_item.is_some(), "bottom floor must improve rare drops");
        let deep_items: u32 = deep_chest.items.iter().map(|(_, count)| *count).sum();
        let shallow_items: u32 = shallow_chest.items.iter().map(|(_, count)| *count).sum();
        assert!(deep_items > shallow_items);
    }

    #[test]
    fn lift_unlocks_every_ten_floors_and_resumes_run() {
        let huge = DUNGEONS
            .iter()
            .find(|def| def.floors == 200)
            .expect("200 floor dungeon");
        assert_eq!(
            dungeon_lift_floors(huge),
            (10..=200).step_by(10).collect::<Vec<_>>()
        );
        assert!(!dungeon_lift_unlocked(0));
        assert!(!dungeon_lift_unlocked(9));
        assert!(dungeon_lift_unlocked(10));
        assert!(!dungeon_lift_unlocked(15));
        assert!(dungeon_lift_unlocked(200));
        let mut progress = DungeonLiftProgress::new();
        assert_eq!(progress.resume_floor(), 1);
        assert!(!progress.record_floor(9));
        assert_eq!(progress.highest_lift(), 0);
        assert!(progress.record_floor(10));
        assert_eq!(progress.highest_lift(), 10);
        assert_eq!(progress.resume_floor(), 10);
        assert!(progress.can_resume_at(10));
        assert!(!progress.can_resume_at(20));
        assert!(!progress.record_floor(15));
        assert_eq!(progress.resume_floor(), 10);
        assert!(!progress.can_resume_at(15));
        assert!(progress.record_floor(20));
        assert_eq!(progress.highest_lift(), 20);
        assert_eq!(progress.resume_floor(), 20);
        assert!(progress.can_resume_at(20));
        let reloaded = DungeonLiftProgress::from_deepest(progress.deepest_floor);
        assert_eq!(reloaded.resume_floor(), 20);
    }

    #[test]
    fn dungeon_map_marks_way_down_and_special_floors() {
        let huge = DUNGEONS
            .iter()
            .find(|def| def.floors == 200)
            .expect("200 floor dungeon");
        let total = dungeon_floor_count(huge);
        for floor in 1..=total {
            let map = dungeon_floor_map(huge, floor).expect("floor map");
            assert_eq!(map.floor, floor);
            assert_eq!(map.total, total);
            let floor_def = dungeon_floor(huge, floor).expect("floor row");
            assert_eq!(map.rooms.len(), floor_def.rooms);
            assert!(
                map.markers
                    .iter()
                    .any(|marker| marker.kind == DungeonMapMarkerKind::WayDown),
                "floor {floor} needs a way-down marker"
            );
            let way_down = dungeon_way_down_marker(huge, floor).expect("way down");
            assert_eq!(way_down.kind, DungeonMapMarkerKind::WayDown);
            assert_eq!(way_down.pos, map.way_down);
            assert_eq!(
                map.markers
                    .iter()
                    .any(|marker| marker.kind == DungeonMapMarkerKind::Lift),
                floor % 10 == 0
            );
            assert_eq!(
                map.markers
                    .iter()
                    .any(|marker| marker.kind == DungeonMapMarkerKind::MiniBoss),
                floor % 10 == 0
            );
            assert_eq!(
                map.markers
                    .iter()
                    .any(|marker| marker.kind == DungeonMapMarkerKind::Boss),
                floor == total
            );
        }
        assert!(dungeon_floor_map(huge, 0).is_none());
        assert!(dungeon_floor_map(huge, total + 1).is_none());
    }

    #[test]
    fn delve_block_set_reads_realm_palette() {
        for def in DELVES {
            let block_set = delve_block_set(def);
            let palette = delve_realm(def).palette;
            assert_eq!(block_set.floor, palette.floor);
            assert_eq!(block_set.stone, palette.stone);
            assert_eq!(block_set.dark, palette.dark);
            assert_eq!(block_set.accent, palette.accent);
            assert_eq!(block_set.wood, palette.wood);
            assert_eq!(block_set.glow, palette.glow);
            assert_eq!(block_set.ruin, palette.ruin);
        }
    }

    #[test]
    fn delves_cover_every_realm_with_a_site_away_from_the_gate() {
        let hearthwake_sites = DELVES
            .iter()
            .filter(|def| def.realm == crate::bosses::REALM_HEARTHWAKE)
            .count();
        assert_eq!(hearthwake_sites, 10, "one Hearthwake delve per land biome");
        assert_eq!(DELVES.len(), REALMS.len() + 9);
        let mut realms_seen = HashSet::new();
        let mut hearthwake_biomes = HashSet::new();
        let mut ids = HashSet::new();
        for def in DELVES {
            assert!(ids.insert(def.id), "duplicate delve id {}", def.id);
            if def.realm == crate::bosses::REALM_HEARTHWAKE {
                let pos = Vec2::new(def.site_pos[0] as f32, def.site_pos[1] as f32);
                let nearest = crate::realm_hearthwake::world::LAND_BIOMES
                    .iter()
                    .min_by(|a, b| {
                        let ca = Vec2::new(a.center[0] as f32, a.center[1] as f32);
                        let cb = Vec2::new(b.center[0] as f32, b.center[1] as f32);
                        (pos - ca)
                            .magnitude_squared()
                            .total_cmp(&(pos - cb).magnitude_squared())
                    })
                    .expect("hearthwake biome");
                assert!(
                    hearthwake_biomes.insert(nearest.id),
                    "{} does not sit in a new Hearthwake biome",
                    def.id
                );
                let c = Vec2::new(nearest.center[0] as f32, nearest.center[1] as f32);
                assert!(
                    (pos - c).magnitude() <= nearest.radius as f32,
                    "{} is outside its Hearthwake biome",
                    def.id
                );
            } else {
                assert!(
                    realms_seen.insert(def.realm),
                    "duplicate delve realm {}",
                    def.realm
                );
            }
            let realm = realm_def(def.realm).expect("delve realm exists");
            assert!(!def.name.is_empty());
            assert_eq!(def.marker_pos, def.site_pos);
            assert!(def.lockout_secs >= 60.0);
            let dx = def.site_pos[0] as f32 - realm.center[0] as f32;
            let dy = def.site_pos[1] as f32 - realm.center[1] as f32;
            let dist = (dx * dx + dy * dy).sqrt();
            if realm.biome_radius > 0 {
                assert!(
                    dist <= realm.biome_radius as f32 - 4.0,
                    "{} site outside biome",
                    def.id
                );
            } else {
                assert!(dist <= 80.0, "{} site too far from realm centre", def.id);
            }
            // The site must be away from the realm gate frame.
            let portal = crate::bosses::REALM_PORTALS
                .iter()
                .find(|portal| portal.realm == realm.name)
                .expect("realm portal exists");
            let px = def.site_pos[0] as f32 - portal.frame_pos[0] as f32;
            let py = def.site_pos[1] as f32 - portal.frame_pos[1] as f32;
            assert!(
                (px * px + py * py).sqrt() >= 25.0,
                "{} site too close to realm gate",
                def.id
            );
            // Interior space is separate and far from the overworld site.
            let ox = def.interior_origin[0] as f32 - def.site_pos[0] as f32;
            let oy = def.interior_origin[1] as f32 - def.site_pos[1] as f32;
            assert!(
                (ox * ox + oy * oy).sqrt() > 500.0,
                "{} interior is not separate",
                def.id
            );
            assert_eq!(
                delve_at_site_pos(Vec2::new(def.site_pos[0] as f32, def.site_pos[1] as f32))
                    .map(|d| d.id),
                Some(def.id)
            );
            assert!(delve_inside(Vec2::new(
                delve_entry_spawn_pos(def)[0] as f32,
                delve_entry_spawn_pos(def)[1] as f32
            ))
            .is_some());
        }
        for realm in REALMS {
            assert!(
                delve_for_realm(realm.name).is_some(),
                "{} has no delve site",
                realm.name
            );
        }
        assert_eq!(hearthwake_biomes.len(), 10, "all ten Hearthwake biomes have a delve");
        let mut tiers: Vec<usize> = DELVES
            .iter()
            .filter(|def| def.realm == crate::bosses::REALM_HEARTHWAKE)
            .filter_map(|def| dungeon_for_delve(def.id))
            .map(|dungeon| dungeon_floor_count(dungeon))
            .filter(|floors| HEARTHWAKE_DELVE_FLOOR_TIERS.contains(floors))
            .collect();
        tiers.sort_unstable();
        tiers.dedup();
        assert_eq!(tiers, HEARTHWAKE_DELVE_FLOOR_TIERS);
        for def in DELVES {
            if def.realm == crate::bosses::REALM_HEARTHWAKE {
                let dungeon = dungeon_for_delve(def.id)
                    .expect("every Hearthwake delve hosts a dungeon");
                assert_eq!(dungeon.realm, def.realm);
                assert!(
                    HEARTHWAKE_DELVE_FLOOR_TIERS.contains(&dungeon_floor_count(dungeon)),
                    "{} has floor tier outside 3/10/20/50/200",
                    def.id
                );
            }
        }
    }

    #[test]
    fn room_layout_has_three_rooms_and_a_boss_room_in_order() {
        assert_eq!(DELVE_ROOM_LAYOUT.len(), DELVE_ROOM_COUNT);
        assert_eq!(DELVE_ROOM_COUNT, DELVE_NORMAL_ROOMS + 1);
        let normal = DELVE_ROOM_LAYOUT
            .iter()
            .filter(|room| !room.is_boss_room)
            .count();
        let boss = DELVE_ROOM_LAYOUT
            .iter()
            .filter(|room| room.is_boss_room)
            .count();
        assert_eq!(normal, 3);
        assert_eq!(boss, 1);
        assert!(DELVE_ROOM_LAYOUT[3].is_boss_room);
        for (i, room) in DELVE_ROOM_LAYOUT.iter().enumerate() {
            assert_eq!(room.index, i);
            assert!(room.half[0] > 0 && room.half[1] > 0);
            if i > 0 {
                assert!(room.offset[0] > DELVE_ROOM_LAYOUT[i - 1].offset[0]);
            }
        }
        let boss_room = DELVE_ROOM_LAYOUT[3];
        assert!(boss_room.half[0] >= DELVE_ROOM_LAYOUT[0].half[0]);
        assert!(boss_room.half[1] >= DELVE_ROOM_LAYOUT[0].half[1]);

        for def in DELVES {
            let mut previous_max_x = i32::MIN;
            for room_index in 0..DELVE_ROOM_COUNT {
                let (min, max) = delve_room_bounds(def, room_index).expect("room bounds");
                assert!(max[0] > min[0] && max[1] > min[1]);
                assert!(
                    min[0] > previous_max_x,
                    "{} room {} overlaps or touches the previous room",
                    def.id,
                    room_index
                );
                previous_max_x = max[0];
                if room_index == DELVE_NORMAL_ROOMS {
                    let deep_y = def.interior_origin[1] + DELVE_DEEP_DOOR_LOCAL[1];
                    assert!(min[1] <= deep_y && deep_y <= max[1]);
                }
            }
            let deep = delve_deep_door_pos(def);
            let (room2_min, room2_max) = delve_room_bounds(def, 2).unwrap();
            let (boss_min, boss_max) = delve_room_bounds(def, 3).unwrap();
            assert!(deep[0] > room2_max[0] && deep[0] < boss_min[0]);
            assert!(deep[1] >= room2_min[1] && deep[1] <= boss_max[1]);
            let chest = delve_chest_pos(def);
            assert!(chest[0] >= boss_min[0] && chest[0] <= boss_max[0]);
            assert!(chest[1] >= boss_min[1] && chest[1] <= boss_max[1]);
            let spawn = delve_entry_spawn_pos(def);
            let (r0_min, r0_max) = delve_room_bounds(def, 0).unwrap();
            assert!(spawn[0] >= r0_min[0] && spawn[0] <= r0_max[0]);
            assert!(spawn[1] >= r0_min[1] && spawn[1] <= r0_max[1]);

            // Deepest door needs the realm's story shard.
            let shard = delve_requires_shard(def);
            assert!(Item::new_from_asset(shard).is_ok());
            assert!(delve_shard_boss(def).is_some());
            let mut inv = Inventory::with_empty();
            assert!(!delve_deep_door_unlocked(def, &inv));
            inv.push(Item::new_from_asset_expect(shard)).expect("shard fits");
            assert!(delve_deep_door_unlocked(def, &inv));
        }
    }

    #[test]
    fn every_room_has_five_to_eight_realm_enemies_and_a_mini_boss() {
        for def in DELVES {
            let realm = delve_realm(def);
            let boss_row = delve_boss_def(def);
            let mut total = 0usize;
            for room_index in 0..DELVE_ROOM_COUNT {
                let count = delve_room_enemy_count(def, room_index);
                assert!(
                    (DELVE_MIN_ENEMIES..=DELVE_MAX_ENEMIES).contains(&count),
                    "{} room {} has {} enemies",
                    def.id,
                    room_index,
                    count
                );
                let spawns = delve_room_spawns(def, room_index);
                assert_eq!(spawns.len(), count);
                total += spawns.len();
                let (min, max) = delve_room_bounds(def, room_index).unwrap();
                let boss_count = spawns.iter().filter(|spawn| spawn.is_boss).count();
                if room_index == DELVE_NORMAL_ROOMS {
                    assert_eq!(boss_count, 1, "{} boss room needs one mini-boss", def.id);
                    let last = spawns.last().unwrap();
                    assert!(last.is_boss);
                    assert_eq!(last.entity_config, boss_row.entity_config);
                    assert_eq!(last.mob_id, boss_row.id);
                    assert_eq!(last.level, boss_row.level);
                } else {
                    assert_eq!(boss_count, 0);
                }
                let mob_table = delve_mobs(def);
                for spawn in &spawns {
                    assert_eq!(spawn.room, room_index);
                    assert!(spawn.pos[0] >= min[0] && spawn.pos[0] <= max[0]);
                    assert!(spawn.pos[1] >= min[1] && spawn.pos[1] <= max[1]);
                    assert!(!spawn.entity_config.is_empty());
                    if spawn.is_boss {
                        assert_eq!(spawn.entity_config, boss_row.entity_config);
                    } else {
                        let mob = mob_table
                            .iter()
                            .find(|mob| mob.id == spawn.mob_id)
                            .unwrap_or_else(|| panic!("{}: unknown realm mob {}", def.id, spawn.mob_id));
                        assert_eq!(mob.entity_config, spawn.entity_config);
                        assert!(mob.level.abs_diff(realm.tier) <= 5);
                    }
                }
            }
            assert!(total >= DELVE_ROOM_COUNT * DELVE_MIN_ENEMIES);
        }
    }

    #[test]
    fn chest_table_gives_realm_loot_coins_and_a_chance_at_the_node_item() {
        for def in DELVES {
            let realm = delve_realm(def);
            let table = delve_chest_table(def);
            assert!(!table.is_empty());
            let coins = table
                .iter()
                .find(|entry| entry.item == DELVE_COIN_ITEM)
                .expect("coins entry");
            assert!(coins.min >= 1 && coins.min <= coins.max && coins.chance.is_none());
            assert!(Item::new_from_asset(coins.item).is_ok());
            let node_item = delve_node_item(def);
            if let Some(node) = realm.node {
                assert_eq!(node_item, node.item);
                assert!(delve_node_uses_pick(def));
            }
            assert!(Item::new_from_asset(node_item).is_ok());
            let node_entry = table
                .iter()
                .find(|entry| entry.item == node_item)
                .expect("node item entry");
            assert_eq!(node_entry.chance, Some(DELVE_NODE_ITEM_CHANCE));
            assert!(DELVE_NODE_ITEM_CHANCE > 0.0 && DELVE_NODE_ITEM_CHANCE < 1.0);

            let realm_loot: Vec<_> = table
                .iter()
                .filter(|entry| entry.item != DELVE_COIN_ITEM && entry.item != node_item)
                .collect();
            assert!(!realm_loot.is_empty(), "{} needs realm loot", def.id);
            for entry in &table {
                assert!(Item::new_from_asset(entry.item).is_ok(), "missing chest item {}", entry.item);
                assert!(entry.min >= 1 && entry.min <= entry.max);
            }
            // Every realm loot item comes from the realm mob drop table.
            let realm_drops: HashSet<&str> = delve_mobs(def)
                .iter()
                .flat_map(|mob| delve_mob_drops(mob).iter().copied())
                .collect();
            for entry in &realm_loot {
                assert!(
                    realm_drops.contains(entry.item),
                    "{}: chest item {} is not realm loot",
                    def.id,
                    entry.item
                );
            }

            let no_node = roll_delve_chest(def, 0.0, 1.0);
            assert!(no_node.coins >= coins.min && no_node.coins <= coins.max);
            assert!(no_node.node_item.is_none());
            assert_eq!(no_node.items.len(), realm_loot.len());
            let yes_node = roll_delve_chest(def, 0.5, 0.0);
            assert_eq!(yes_node.node_item, Some((node_item, 1)));
            assert!(yes_node.coins >= coins.min && yes_node.coins <= coins.max);
            let low = roll_delve_chest(def, 0.0, 0.0);
            let high = roll_delve_chest(def, 0.999, 0.0);
            assert!(low.coins < high.coins || coins.min == coins.max);
        }
    }

    #[test]
    fn lockout_clears_after_the_set_time_and_allows_a_new_run() {
        for def in DELVES {
            assert!(def.lockout_secs > 0.0);
            let mut lockout = DelveLockout::new();
            assert!(lockout.is_ready(100.0, def.lockout_secs));
            assert_eq!(lockout.remaining_secs(100.0, def.lockout_secs), 0.0);
            lockout.mark_cleared(1000.0);
            assert!(lockout.is_locked(1000.0, def.lockout_secs));
            assert!(lockout.is_locked(1000.0 + def.lockout_secs - 0.1, def.lockout_secs));
            assert!(!lockout.is_locked(1000.0 + def.lockout_secs, def.lockout_secs));
            assert_eq!(
                lockout.remaining_secs(1000.0 + def.lockout_secs * 0.25, def.lockout_secs),
                def.lockout_secs * 0.75
            );
            assert!(!lockout.reset_if_ready(1000.0 + def.lockout_secs - 1.0, def.lockout_secs));
            assert!(lockout.reset_if_ready(1000.0 + def.lockout_secs, def.lockout_secs));
            assert_eq!(lockout.cleared_at(), None);
            assert!(delve_lockout(def, Some(1000.0), 1000.0 + def.lockout_secs - 1.0));
            assert!(!delve_lockout(def, Some(1000.0), 1000.0 + def.lockout_secs));
            assert!(!delve_lockout(def, None, 5000.0));
            assert_eq!(delve_lockout_remaining(def, None, 5000.0), 0.0);
        }
    }

    #[test]
    fn marker_has_the_name_and_a_cleared_mark() {
        for def in DELVES {
            let fresh = delve_marker(def, false);
            assert_eq!(fresh.kind, MarkerKind::Delve);
            assert_eq!(fresh.wpos.x, def.marker_pos[0] as f32);
            assert_eq!(fresh.wpos.y, def.marker_pos[1] as f32);
            let fresh_label = fresh.label.as_ref().expect("fresh marker label");
            assert!(
                matches!(fresh_label, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text == def.name))
            );
            let cleared = delve_marker(def, true);
            assert!(cleared.is_same(&fresh), "cleared marker must match the site id");
            assert_eq!(cleared.wpos, fresh.wpos);
            let cleared_label = cleared.label.as_ref().expect("cleared marker label");
            assert!(
                matches!(cleared_label, Content::WithFallback(key, plain) if matches!(&**key, Content::Localized { key, .. } if key == "hud-delve-marker-cleared") && matches!(&**plain, Content::Plain(text) if *text == format!("{} (Cleared)", def.name)))
            );
            let desc = cleared.desc.as_ref().expect("marker desc");
            assert!(
                matches!(desc, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text.contains(def.name)))
            );

            for (content, expected_name) in [
                (delve_name_content(def), true),
                (delve_entry_content(def), true),
                (delve_clear_content(def), true),
                (delve_locked_content(def), true),
                (delve_boss_name_content(def), false),
            ] {
                assert!(
                    matches!(&content, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if (expected_name && text.contains(def.name)) || (!expected_name && text == def.boss_name)))
                );
            }
            assert!(matches!(
                &delve_locked_content(def),
                Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text.contains("locked") && text.contains("realm shard"))
            ));
            assert_eq!(delve(&def.id).map(|d| d.id), Some(def.id));
            assert_eq!(
                delve_boss_for_content(&delve_boss_name_content(def)).map(|d| d.id),
                Some(def.id)
            );
        }
    }

    #[test]
    fn hearthwake_delves_have_own_boss_loot_return_reason_and_dressing() {
        let heartwake: Vec<_> = DELVES
            .iter()
            .filter(|def| def.realm == crate::bosses::REALM_HEARTHWAKE)
            .collect();
        assert!(heartwake.len() >= 3, "at least three Hearthwake delves");
        assert_eq!(heartwake.len(), 10);
        let mut boss_ids = HashSet::new();
        let mut boss_names = HashSet::new();
        let mut loot_tables = HashSet::new();
        let mut reasons = HashSet::new();
        for def in &heartwake {
            let boss = delve_boss_def(def);
            assert_eq!(boss.name, def.boss_name, "{} boss name", def.id);
            assert!(boss_ids.insert(boss.id), "duplicate boss id {}", boss.id);
            assert!(boss_names.insert(boss.name), "duplicate boss {}", boss.name);
            assert!(loot_tables.insert(boss.loot_table), "{} shares loot table", def.id);
            assert!(crate::bosses::hearthwake_delve_boss(boss.id).is_some());
            assert!(delve_boss_asset_ok(def), "{} boss asset invalid", def.id);
            assert!(
                crate::lottery::LootSpec::LootTable(boss.loot_table.to_owned())
                    .to_items()
                    .is_some(),
                "{} boss loot table does not load",
                def.id
            );
            let reason = delve_return_reason(def);
            assert!(reason.contains(&def.name), "{} reason names the delve", def.id);
            assert!(reason.contains("resets"), "{} reason explains reset", def.id);
            assert!(reasons.insert(reason), "{} shares a return reason", def.id);
            for room in 0..DELVE_ROOM_COUNT {
                let dressing = delve_room_dressing(def, room);
                assert_eq!(dressing.room, room);
                assert!(dressing.lights >= 4);
                assert!(dressing.pillars >= 4);
                assert!(dressing.ceiling_beams >= 4);
                assert!(dressing.props >= 4);
                assert!((1..=5).contains(&dressing.chest_variant));
            }
            // The boss room gets extra dressing over a normal room.
            assert!(delve_room_dressing(def, DELVE_NORMAL_ROOMS).props
                > delve_room_dressing(def, 0).props);
        }
        // Boss spawns use each delve's own boss row.
        for def in &heartwake {
            let spawns = delve_room_spawns(def, DELVE_NORMAL_ROOMS);
            let boss = spawns.iter().find(|spawn| spawn.is_boss).expect("boss spawn");
            assert_eq!(boss.mob_id, delve_boss_def(def).id);
            assert_eq!(boss.entity_config, delve_boss_def(def).entity_config);
        }
    }
}
