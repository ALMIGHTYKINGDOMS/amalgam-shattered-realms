//! Round 6 mythic content rules: territories, hunt gear sets, titan fights
//! and the drop-table ownership manifest.
//!
//! Everything here is static, testable data. The server command layer reads it
//! for `/hunt territory` and `/hunt gear` so players can plan a hunt in the
//! world without extra client work.

use crate::mythic_beasts::{MYTHIC_BEASTS, MERIDIAN_LEVIATHAN};
use vek::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerritoryDef {
    pub beast_id: &'static str,
    pub region_name: &'static str,
    pub center: Vec2<i32>,
    pub radius: i32,
    pub biome: &'static str,
    pub weather: &'static str,
    pub prey: &'static [&'static str],
    pub signs: &'static [&'static str],
    pub lair: &'static str,
}

macro_rules! territory {
    ($beast:literal, $region:literal, $cx:expr, $cy:expr, $radius:expr, $biome:literal, $weather:literal, $prey:expr, $signs:expr, $lair:literal) => {
        TerritoryDef {
            beast_id: $beast,
            region_name: $region,
            center: Vec2::new($cx, $cy),
            radius: $radius,
            biome: $biome,
            weather: $weather,
            prey: $prey,
            signs: $signs,
            lair: $lair,
        }
    };
}

pub const TERRITORIES: &[TerritoryDef] = &[
    territory!("drake", "Emberfall Mire", 1800, -2200, 420, "lowlands", "warm ash haze", &["deer", "boar"], &["scorched claw marks", "warm red mud"], "drake nest"),
    territory!("wyrm", "Frostspine Heights", -2600, -1800, 460, "mountains", "driving snow", &["mountain goat", "snow hare"], &["ice-split boulders", "pale shed scales"], "ice rift"),
    territory!("elder_dragon", "Crown of Cinders", 4200, 2600, 520, "rare lair", "smoky red dusk", &["elk", "bear"], &["melted gold veins", "huge wing shadows"], "dragon hoard cave"),
    territory!("bridge_troll", "Old Stonewater Bridge", -1200, 900, 240, "bridges and caves", "cold river mist", &["river fish", "deer"], &["trampled reeds", "broken bridge beams"], "under-bridge hollow"),
    territory!("griffin", "Stormpeak Eyrie", 900, -3400, 380, "high peaks", "thin winds and sleet", &["mountain goat", "ibex"], &["white feathers on rock", "screech echoes"], "mountain nest"),
    territory!("swamp_hydra", "Ssethra's Mire", -3200, 2800, 440, "swamp", "hot green rain", &["frog", "river fish"], &["trampled reeds", "three-toed slime trails"], "swamp den"),
    territory!("ember_phoenix", "Cinder Dunes", 2800, 5200, 500, "hot desert and volcanic", "dry heat and drifting embers", &["lizard", "snake"], &["glassed sand", "falling ember feathers"], "ash spire"),
    territory!("ancient_titan", "Titan's Sleeping Vale", 6200, 1200, 560, "mountains and wasteland", "rock dust storms", &["mammoth", "bear"], &["broken standing stones", "huge footprints"], "titan standing ring"),
    territory!("meridian_leviathan", "Meridian Deep", -5200, -3400, 700, "deep ocean", "heavy sea squalls", &["tuna", "reef shark"], &["tall fin wake", "floating whale plates"], "sunken meridian trench"),
];

pub fn territory_for(beast_id: &str) -> Option<&'static TerritoryDef> {
    let beast_id = match beast_id {
        "hydra" => "swamp_hydra",
        "phoenix" => "ember_phoenix",
        "titan" => "ancient_titan",
        "leviathan" => "meridian_leviathan",
        other => other,
    };
    TERRITORIES.iter().find(|t| t.beast_id == beast_id)
}

/// Territory that contains a world position, if any.
pub fn territory_at(pos: Vec3<f32>) -> Option<&'static TerritoryDef> {
    TERRITORIES.iter().find(|t| {
        let dx = pos.x - t.center.x as f32;
        let dy = pos.y - t.center.y as f32;
        dx * dx + dy * dy <= (t.radius as f32) * (t.radius as f32)
    })
}

/// Nearest territory and its horizontal distance to the player.
pub fn nearest_territory(pos: Vec3<f32>) -> Option<(&'static TerritoryDef, f32)> {
    TERRITORIES
        .iter()
        .map(|t| {
            let dx = pos.x - t.center.x as f32;
            let dy = pos.y - t.center.y as f32;
            (t, (dx * dx + dy * dy).sqrt())
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Local signs a player can see near a world position.
pub fn territory_signs_near(pos: Vec3<f32>, range: f32) -> Vec<(&'static str, &'static str)> {
    let mut signs = Vec::new();
    for t in TERRITORIES {
        let dx = pos.x - t.center.x as f32;
        let dy = pos.y - t.center.y as f32;
        let distance = (dx * dx + dy * dy).sqrt();
        if distance <= t.radius as f32 + range {
            for sign in t.signs {
                signs.push((t.region_name, *sign));
            }
        }
    }
    signs
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearSlot {
    Weapon,
    Armor,
    Trinket,
}

impl GearSlot {
    pub fn label(self) -> &'static str {
        match self {
            GearSlot::Weapon => "weapon",
            GearSlot::Armor => "armour",
            GearSlot::Trinket => "trinket",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GearPieceDef {
    pub beast_id: &'static str,
    pub slot: GearSlot,
    pub item: &'static str,
    pub stats: &'static str,
    pub power: f32,
    pub protection: f32,
}

macro_rules! piece {
    ($beast:literal, $slot:ident, $item:literal, $stats:literal, $power:expr, $prot:expr) => {
        GearPieceDef {
            beast_id: $beast,
            slot: GearSlot::$slot,
            item: $item,
            stats: $stats,
            power: $power,
            protection: $prot,
        }
    };
}

pub const GEAR_SETS: &[GearPieceDef] = &[
    piece!("drake", Weapon, "common.items.mythic.drake_ember_maul", "power 2.25, speed 0.72, burn 1.15", 2.25, 0.0),
    piece!("drake", Armor, "common.items.mythic.drake_scale_harness", "protection 13.5, poise 8.0", 0.0, 13.5),
    piece!("drake", Trinket, "common.items.mythic.drake_heart_charm", "fire ward 0.32 for 36s", 0.0, 0.32),
    piece!("wyrm", Weapon, "common.items.mythic.wyrm_frost_glaive", "power 1.95, reach 1.25, frost 1.3", 1.95, 0.0),
    piece!("wyrm", Armor, "common.items.mythic.wyrm_scale_hauberk", "protection 12.5, energy 5.0", 0.0, 12.5),
    piece!("wyrm", Trinket, "common.items.mythic.wyrm_fang_pendant", "cold ward 0.38 for 42s", 0.0, 0.38),
    piece!("elder_dragon", Weapon, "common.items.mythic.elder_dragon_greatblade", "power 2.45, fire 1.35", 2.45, 0.0),
    piece!("elder_dragon", Armor, "common.items.mythic.elder_dragon_wing_mail", "protection 15.0, poise 9.5", 0.0, 15.0),
    piece!("elder_dragon", Trinket, "common.items.mythic.elder_dragon_eye", "dragon ward 0.46 for 50s", 0.0, 0.46),
    piece!("bridge_troll", Weapon, "common.items.mythic.troll_bridge_club", "power 2.0, knockback 1.2", 2.0, 0.0),
    piece!("bridge_troll", Armor, "common.items.mythic.troll_hide_belt", "protection 10.5, poise 9.0", 0.0, 10.5),
    piece!("bridge_troll", Trinket, "common.items.mythic.troll_tooth_charm", "stone ward 0.34 for 44s", 0.0, 0.34),
    piece!("griffin", Weapon, "common.items.mythic.griffin_greatsword", "power 2.05, speed 0.78", 2.05, 0.0),
    piece!("griffin", Armor, "common.items.mythic.griffin_chestguard", "protection 11.0, precision 0.05", 0.0, 11.0),
    piece!("griffin", Trinket, "common.items.mythic.griffin_talon_trinket", "wind ward 0.30 for 38s", 0.0, 0.30),
    piece!("swamp_hydra", Weapon, "common.items.mythic.hydra_spear", "power 1.9, venom 1.25", 1.9, 0.0),
    piece!("swamp_hydra", Armor, "common.items.mythic.hydra_leggings", "protection 11.5, energy 4.0", 0.0, 11.5),
    piece!("swamp_hydra", Trinket, "common.items.mythic.hydra_venom_flask", "poison ward 0.36 for 40s", 0.0, 0.36),
    piece!("ember_phoenix", Weapon, "common.items.mythic.phoenix_blade", "power 2.15, fire 1.3", 2.15, 0.0),
    piece!("ember_phoenix", Armor, "common.items.mythic.phoenix_feather_mantle", "protection 9.0, energy 8.0", 0.0, 9.0),
    piece!("ember_phoenix", Trinket, "common.items.mythic.phoenix_ember_ring", "flame ward 0.40 for 44s", 0.0, 0.40),
    piece!("ancient_titan", Weapon, "common.items.mythic.titan_breaker", "power 2.5, stagger 1.3", 2.5, 0.0),
    piece!("ancient_titan", Armor, "common.items.mythic.titan_plate_chest", "protection 16.0, poise 10.0", 0.0, 16.0),
    piece!("ancient_titan", Trinket, "common.items.mythic.titan_core_sigil", "titan ward 0.52 for 56s", 0.0, 0.52),
    piece!("meridian_leviathan", Weapon, "common.items.mythic.leviathan_tide_trident", "power 2.1, reach 1.35, tide 1.4", 2.1, 0.0),
    piece!("meridian_leviathan", Armor, "common.items.mythic.leviathan_scale_coat", "protection 14.0, energy 7.0", 0.0, 14.0),
    piece!("meridian_leviathan", Trinket, "common.items.mythic.leviathan_pearl_amulet", "tide ward 0.44 for 48s", 0.0, 0.44),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetBonusDef {
    pub beast_id: &'static str,
    pub set_name: &'static str,
    pub two_piece_damage_mult: f32,
    pub three_piece_damage_mult: f32,
    pub three_piece_armour_bonus: f32,
    pub effect: &'static str,
}

macro_rules! bonus {
    ($beast:literal, $name:literal, $two:expr, $three:expr, $armour:expr, $effect:literal) => {
        SetBonusDef {
            beast_id: $beast,
            set_name: $name,
            two_piece_damage_mult: $two,
            three_piece_damage_mult: $three,
            three_piece_armour_bonus: $armour,
            effect: $effect,
        }
    };
}

pub const SET_BONUSES: &[SetBonusDef] = &[
    bonus!("drake", "Drake Ember Set", 1.10, 1.20, 3.0, "Melee hits leave a short burn."),
    bonus!("wyrm", "Wyrm Frost Set", 1.08, 1.17, 4.0, "Frost hits slow the target."),
    bonus!("elder_dragon", "Elder Dragon Hoard Set", 1.14, 1.26, 5.0, "Fire damage reflects a share back."),
    bonus!("bridge_troll", "Bridge Troll Set", 1.07, 1.15, 6.0, "Taking a hit builds poise."),
    bonus!("griffin", "Griffin Storm Set", 1.09, 1.19, 2.5, "Dodging grants a short speed burst."),
    bonus!("swamp_hydra", "Hydra Mire Set", 1.11, 1.22, 3.5, "Poison lingers on struck foes."),
    bonus!("ember_phoenix", "Phoenix Ash Set", 1.12, 1.24, 2.0, "Once per fight, survive a killing blow at 10% health."),
    bonus!("ancient_titan", "Ancient Titan Set", 1.15, 1.28, 7.0, "Ground slams stagger nearby enemies."),
    bonus!("meridian_leviathan", "Meridian Deep Set", 1.13, 1.25, 4.5, "Water slows are resisted."),
];

pub fn gear_pieces_for(beast_id: &str) -> Vec<&'static GearPieceDef> {
    let beast_id = match beast_id {
        "hydra" => "swamp_hydra",
        "phoenix" => "ember_phoenix",
        "titan" => "ancient_titan",
        "leviathan" => "meridian_leviathan",
        other => other,
    };
    GEAR_SETS.iter().filter(|g| g.beast_id == beast_id).collect()
}

pub fn set_bonus_for(beast_id: &str) -> Option<&'static SetBonusDef> {
    let beast_id = match beast_id {
        "hydra" => "swamp_hydra",
        "phoenix" => "ember_phoenix",
        "titan" => "ancient_titan",
        "leviathan" => "meridian_leviathan",
        other => other,
    };
    SET_BONUSES.iter().find(|b| b.beast_id == beast_id)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetBonusState {
    pub pieces: usize,
    pub damage_mult: f32,
    pub armour_bonus: f32,
    pub effect: Option<&'static str>,
}

/// Set bonus for the equipped item ids. Wrong or mismatched pieces count for
/// nothing; two matching pieces give a small bonus, all three the full bonus.
pub fn set_bonus_state(beast_id: &str, equipped: &[&str]) -> SetBonusState {
    let pieces = GEAR_SETS
        .iter()
        .filter(|g| g.beast_id == beast_id && equipped.contains(&g.item))
        .count()
        .min(3);
    let Some(bonus) = set_bonus_for(beast_id) else {
        return SetBonusState {
            pieces,
            damage_mult: 1.0,
            armour_bonus: 0.0,
            effect: None,
        };
    };
    let (damage_mult, armour_bonus, effect) = match pieces {
        0 | 1 => (1.0, 0.0, None),
        2 => (bonus.two_piece_damage_mult, bonus.three_piece_armour_bonus * 0.5, Some("2-piece bonus active")),
        _ => (bonus.three_piece_damage_mult, bonus.three_piece_armour_bonus, Some(bonus.effect)),
    };
    SetBonusState {
        pieces,
        damage_mult,
        armour_bonus,
        effect,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitanDef {
    pub beast_id: &'static str,
    pub name: &'static str,
    pub min_group_size: u32,
    pub phases: &'static [&'static str],
    pub hazard: &'static str,
    pub hazard_kind: &'static str,
    pub telegraph_secs: f32,
}

pub const TITANS: &[TitanDef] = &[
    TitanDef {
        beast_id: "ancient_titan",
        name: "Ancient Titan",
        min_group_size: 4,
        phases: &["Stone Awakening", "Shattering Slam", "Collapse"],
        hazard: "Falling rubble rings mark each impact zone before a slam. Leave the red ring.",
        hazard_kind: "rubble_rings",
        telegraph_secs: 2.5,
    },
    TitanDef {
        beast_id: "emberheart_titan",
        name: "Emberheart Titan",
        min_group_size: 4,
        phases: &["Heart Ignition", "Vent Cross", "Molten Last Stand"],
        hazard: "Lava vents open in a cross pattern and pulse fire. Stand in the safe corners.",
        hazard_kind: "lava_vents",
        telegraph_secs: 2.0,
    },
];

pub fn titan_for(beast_id: &str) -> Option<&'static TitanDef> {
    let beast_id = match beast_id {
        "titan" => "ancient_titan",
        other => other,
    };
    TITANS.iter().find(|t| t.beast_id == beast_id)
}

/// Every mythic mob that must own a distinct drop table.
pub const MYTHIC_MOB_DROPS: &[(&str, &str)] = &[
    ("drake", "common.loot_tables.creature.overworld.drake"),
    ("wyrm", "common.loot_tables.creature.overworld.wyrm"),
    ("elder_dragon", "common.loot_tables.creature.overworld.elder_dragon"),
    ("bridge_troll", "common.loot_tables.creature.overworld.bridge_troll"),
    ("griffin", "common.loot_tables.creature.overworld.griffin"),
    ("swamp_hydra", "common.loot_tables.creature.overworld.swamp_hydra"),
    ("ember_phoenix", "common.loot_tables.creature.overworld.ember_phoenix"),
    ("ancient_titan", "common.loot_tables.creature.overworld.ancient_titan"),
    ("meridian_leviathan", "common.loot_tables.bosses.meridian_leviathan"),
    ("ashen_colossus", "common.loot_tables.creature.overworld.ashen_colossus"),
    ("starfall_herald", "common.loot_tables.creature.overworld.starfall_herald"),
    ("emberheart_titan", "common.loot_tables.bosses.emberheart_titan"),
    ("regrowth_hydra", "common.loot_tables.creature.overworld.regrowth_hydra"),
    ("ashborn_phoenix", "common.loot_tables.creature.overworld.ashborn_phoenix"),
];

pub const CROP_IDS: &[&str] = &["beet", "cabbage", "carrot", "onion", "potato", "pumpkin", "tomato", "wheat"];

pub const BREAKABLE_BLOCK_IDS: &[&str] = &[
    "alchemist", "bakery", "barracks", "bathhouse", "drama_stage", "earth", "enchanter", "farm_plot",
    "festival_grounds", "fishing_dock", "gate", "general_store", "grain_farm", "grass",
    "healers_clinic", "ice", "inn", "kingdom_banner", "library", "locker", "magic_shop",
    "market_square", "mine", "orchard", "quarry", "sand", "sawmill", "school", "seamforge",
    "small_crate", "smithy", "snow", "stone", "storehouse_upgrade", "tailor", "tavern",
    "town_hall", "vault", "wall_segment", "warehouse", "well", "windmill", "wood",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropOwnerKind {
    MythicMob,
    Crop,
    BreakableBlock,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropOwner {
    pub kind: DropOwnerKind,
    pub owner: &'static str,
    pub item_id: String,
    pub loot_table: String,
}

pub fn drop_table_for_mob(beast_id: &str) -> Option<&'static str> {
    let beast_id = match beast_id {
        "leviathan" => "meridian_leviathan",
        "hydra" => "regrowth_hydra",
        "phoenix" => "ashborn_phoenix",
        other => other,
    };
    MYTHIC_MOB_DROPS
        .iter()
        .find(|(id, _)| *id == beast_id)
        .map(|(_, table)| *table)
}

pub fn all_drop_table_owners() -> Vec<DropOwner> {
    let mut owners = Vec::new();
    for (id, table) in MYTHIC_MOB_DROPS {
        owners.push(DropOwner {
            kind: DropOwnerKind::MythicMob,
            owner: id,
            item_id: format!("mythic:{id}"),
            loot_table: (*table).to_owned(),
        });
    }
    for crop in CROP_IDS {
        owners.push(DropOwner {
            kind: DropOwnerKind::Crop,
            owner: crop,
            item_id: format!("common.items.overworld_library.crop_{crop}_ripe"),
            loot_table: format!("common.loot_tables.crops.{crop}"),
        });
    }
    for block in BREAKABLE_BLOCK_IDS {
        owners.push(DropOwner {
            kind: DropOwnerKind::BreakableBlock,
            owner: block,
            item_id: format!("common.items.blocks.{block}"),
            loot_table: format!("common.loot_tables.blocks.{block}"),
        });
    }
    owners
}

/// Checks that the static territory and gear lists cover every open-world
/// beast row, including the leviathan.
pub fn coverage_errors() -> Vec<String> {
    let mut errors = Vec::new();
    for beast in MYTHIC_BEASTS.iter().chain(std::iter::once(&MERIDIAN_LEVIATHAN)) {
        if territory_for(beast.id).is_none() {
            errors.push(format!("{}: no territory", beast.id));
        }
        let pieces = gear_pieces_for(beast.id);
        for slot in [GearSlot::Weapon, GearSlot::Armor, GearSlot::Trinket] {
            if !pieces.iter().any(|p| p.slot == slot) {
                errors.push(format!("{}: no {:?} set piece", beast.id, slot));
            }
        }
        if set_bonus_for(beast.id).is_none() {
            errors.push(format!("{}: no set bonus", beast.id));
        }
    }
    errors
}
