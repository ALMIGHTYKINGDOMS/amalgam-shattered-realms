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

/// The realm's mini-boss row used at the end of a delve.
fn delve_boss_row(def: &DelveDef) -> &'static crate::bosses::BossDef {
    BOSSES
        .iter()
        .find(|boss| boss.realm == def.realm && boss.kind == crate::bosses::BossKind::MiniBoss)
        .expect("every delve realm must have a mini-boss")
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
    boss(boss_row.id).is_some()
        && Item::new_from_asset(boss_row.entity_config).is_err()
        && !boss_row.entity_config.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::REALMS;
    use std::collections::HashSet;

    #[test]
    fn delves_cover_every_realm_with_a_site_away_from_the_gate() {
        assert_eq!(DELVES.len(), REALMS.len());
        let mut realms_seen = HashSet::new();
        let mut ids = HashSet::new();
        for def in DELVES {
            assert!(ids.insert(def.id), "duplicate delve id {}", def.id);
            assert!(realms_seen.insert(def.realm), "duplicate delve realm {}", def.realm);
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
}
