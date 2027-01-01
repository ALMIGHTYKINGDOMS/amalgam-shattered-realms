//! Round 7 mythic rules: client art binding roster, the two new beasts, lair
//! interiors for the nine territories, placeable trophies and titan unlocks.
//!
//! All data here is static and testable headless. The server command layer and
//! the world lair painter read the same rows.

use crate::{
    mythic_beasts::{
        ASHBORN_PHOENIX, MYTHIC_BEASTS, MERIDIAN_LEVIATHAN, REGROWTH_HYDRA,
    },
    mythic_content::{TERRITORIES, TerritoryDef, territory_at, territory_for},
};
use vek::Vec3;

/// The 12 mythic beasts plus the 2 titans the client must draw with their own
/// model, texture, animation and calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientCreatureDef {
    pub id: &'static str,
    pub name: &'static str,
    pub sound_family: &'static str,
    pub winged: bool,
    pub titan: bool,
}

pub const MYTHIC_CLIENT_CREATURES: &[ClientCreatureDef] = &[
    ClientCreatureDef { id: "drake", name: "Drake", sound_family: "dragon", winged: false, titan: false },
    ClientCreatureDef { id: "wyrm", name: "Wyrm", sound_family: "wyrm", winged: true, titan: false },
    ClientCreatureDef { id: "elder_dragon", name: "Elder Dragon", sound_family: "elder_dragon", winged: true, titan: false },
    ClientCreatureDef { id: "bridge_troll", name: "Bridge Troll", sound_family: "troll", winged: false, titan: false },
    ClientCreatureDef { id: "griffin", name: "Griffin", sound_family: "griffin", winged: true, titan: false },
    ClientCreatureDef { id: "swamp_hydra", name: "Swamp Hydra", sound_family: "hydra", winged: false, titan: false },
    ClientCreatureDef { id: "ember_phoenix", name: "Ember Phoenix", sound_family: "phoenix", winged: true, titan: false },
    ClientCreatureDef { id: "meridian_leviathan", name: "Meridian Leviathan", sound_family: "leviathan", winged: false, titan: false },
    ClientCreatureDef { id: "ashen_colossus", name: "Ashen Colossus", sound_family: "ashen_colossus", winged: false, titan: false },
    ClientCreatureDef { id: "starfall_herald", name: "Starfall Herald", sound_family: "starfall_herald", winged: false, titan: false },
    ClientCreatureDef { id: "regrowth_hydra", name: "Regrowth Hydra", sound_family: "regrowth_hydra", winged: false, titan: false },
    ClientCreatureDef { id: "ashborn_phoenix", name: "Ashborn Phoenix", sound_family: "ashborn_phoenix", winged: true, titan: false },
    ClientCreatureDef { id: "ancient_titan", name: "Ancient Titan", sound_family: "titan", winged: false, titan: true },
    ClientCreatureDef { id: "emberheart_titan", name: "Emberheart Titan", sound_family: "emberheart_titan", winged: false, titan: true },
];

pub const MYTHIC_CLIENT_BEAST_COUNT: usize = 12;
pub const MYTHIC_CLIENT_TITAN_COUNT: usize = 2;

pub fn client_creature(id: &str) -> Option<&'static ClientCreatureDef> {
    let id = match id {
        "hydra" => "swamp_hydra",
        "phoenix" => "ember_phoenix",
        "leviathan" => "meridian_leviathan",
        "titan" => "ancient_titan",
        other => other,
    };
    MYTHIC_CLIENT_CREATURES.iter().find(|entry| entry.id == id)
}

// ---------------------------------------------------------------------------
// Round 7 beasts: regrowing hydra and ash-born phoenix
// ---------------------------------------------------------------------------

/// A regrowth hydra starts with five heads. Each cut head regrows weaker; the
/// last head cannot regrow once its weaker echoes are gone.
pub const REGROWTH_HYDRA_MAX_HEADS: u8 = 5;
pub const REGROWTH_HYDRA_WEAKEN_FACTOR: f32 = 0.78;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegrowthHydraState {
    pub heads: u8,
    pub regrowths: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HydraCutOutcome {
    Regrew { heads: u8, regrowths: u32, damage_mult: f32 },
    Slain,
}

impl Default for RegrowthHydraState {
    fn default() -> Self {
        Self { heads: REGROWTH_HYDRA_MAX_HEADS, regrowths: 0 }
    }
}

impl RegrowthHydraState {
    /// Damage multiplier of the current heads. Each regrowth is weaker.
    pub fn damage_mult(&self) -> f32 { regrowth_hydra_damage_mult(self.regrowths) }

    /// Cut one head. While more than one head remains, the lost head regrows
    /// weaker. Cutting the last head slays the hydra and ends the fight.
    pub fn cut_head(&mut self) -> HydraCutOutcome {
        if self.heads <= 1 {
            self.heads = 0;
            return HydraCutOutcome::Slain;
        }
        self.heads -= 1;
        self.regrowths += 1;
        HydraCutOutcome::Regrew {
            heads: self.heads,
            regrowths: self.regrowths,
            damage_mult: self.damage_mult(),
        }
    }
}

/// Damage multiplier after this many regrowths. Clamped so a head is never
/// free of threat even after many cuts.
pub fn regrowth_hydra_damage_mult(regrowths: u32) -> f32 {
    REGROWTH_HYDRA_WEAKEN_FACTOR
        .powi(regrowths.min(12) as i32)
        .max(0.12)
}

/// True while a lost head can still regrow. The last head cannot.
pub fn regrowth_hydra_can_regrow(heads_remaining: u8) -> bool { heads_remaining > 1 }

/// An ash-born phoenix burns to ash on death and is reborn once per fight at
/// reduced health. The second death is final.
pub const ASHBORN_PHOENIX_REBIRTH_FRACTION: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PhoenixDeathOutcome {
    BurnedToAshAndReborn { health: f32, times_reborn: u32 },
    DeadForGood,
}

pub fn ashborn_phoenix_death(max_health: f32, times_reborn: u32, burned: bool) -> PhoenixDeathOutcome {
    if times_reborn == 0 && burned {
        PhoenixDeathOutcome::BurnedToAshAndReborn {
            health: (max_health * ASHBORN_PHOENIX_REBIRTH_FRACTION).max(1.0),
            times_reborn: 1,
        }
    } else {
        PhoenixDeathOutcome::DeadForGood
    }
}

/// Every death of an ash-born phoenix burns it to ash, including the final one.
pub fn ashborn_phoenix_burns_to_ash(_burned: bool) -> bool { true }

// ---------------------------------------------------------------------------
// Lair interiors: one per territory, with own hazard, altar and trophy plinth
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LairInteriorDef {
    pub beast_id: &'static str,
    pub name: &'static str,
    pub hazard_kind: &'static str,
    pub hazard_text: &'static str,
    pub hazard_damage: f32,
    pub altar: &'static str,
    pub plinth: &'static str,
    pub altar_offset: [i32; 2],
    pub plinth_offset: [i32; 2],
    pub entrance_side: &'static str,
    pub interior_radius: i32,
}

macro_rules! lair {
    ($beast:literal, $name:literal, $hazard_kind:literal, $hazard:literal, $damage:expr, $altar:literal, $plinth:literal, $altar_off:expr, $plinth_off:expr) => {
        LairInteriorDef {
            beast_id: $beast,
            name: $name,
            hazard_kind: $hazard_kind,
            hazard_text: $hazard,
            hazard_damage: $damage,
            altar: $altar,
            plinth: $plinth,
            altar_offset: $altar_off,
            plinth_offset: $plinth_off,
            entrance_side: "east",
            interior_radius: 10,
        }
    };
}

pub const LAIR_INTERIORS: &[LairInteriorDef] = &[
    lair!("drake", "Emberfall Mire Lair", "burning_vent", "Hot vents spit fire in a cross pattern. Step between the vents when they glow.", 6.0, "Drake Ember Altar", "Drake Trophy Plinth", [-4, 0], [4, 0]),
    lair!("wyrm", "Frostspine Heights Lair", "ice_floor", "Black ice slicks the floor and slows movement. Walk the pale stone ribs.", 4.0, "Wyrm Frost Altar", "Wyrm Trophy Plinth", [-4, 0], [4, 0]),
    lair!("elder_dragon", "Crown of Cinders Lair", "fire_breath", "Burning breath sweeps the room in a slow arc. Hide behind the stone columns.", 9.0, "Elder Dragon Hoard Altar", "Elder Trophy Plinth", [-5, 0], [5, 0]),
    lair!("bridge_troll", "Old Stonewater Hollow", "river_surge", "Cold river water surges through the floor grates and chills any who stand on them.", 3.0, "Bridge Toll Altar", "Bridge Troll Trophy Plinth", [-3, 1], [3, -1]),
    lair!("griffin", "Stormpeak Eyrie Lair", "wind_gust", "Strong gusts push toward the open entrance. Brace against the columns during a gust.", 2.0, "Sky Nest Altar", "Griffin Trophy Plinth", [-4, 0], [4, 0]),
    lair!("swamp_hydra", "Ssethra's Mire Den", "venom_pool", "Green venom pools bubble around the nest. Stand on the root islands to avoid the poison.", 5.0, "Ssethra Venom Altar", "Swamp Hydra Trophy Plinth", [-4, 1], [4, -1]),
    lair!("ember_phoenix", "Cinder Dunes Spire Lair", "fire_wall", "A wall of fire sweeps between the pillars. Stay in the ash lane behind the altar.", 7.0, "Phoenix Ember Altar", "Ember Phoenix Trophy Plinth", [-4, 0], [4, 0]),
    lair!("ancient_titan", "Titan's Sleeping Vale Lair", "falling_rubble", "Red rings mark where rubble will fall before each slam. Leave the ring.", 10.0, "Titan Standing Altar", "Ancient Titan Trophy Plinth", [-5, 0], [5, 0]),
    lair!("meridian_leviathan", "Sunken Meridian Trench Lair", "tide_well", "A tide well floods the lower floor with heavy surf. Climb to the high ledge.", 8.0, "Meridian Deep Altar", "Leviathan Trophy Plinth", [-5, 1], [5, -1]),
];

pub fn lair_for_beast(beast_id: &str) -> Option<&'static LairInteriorDef> {
    let beast_id = match beast_id {
        "hydra" => "swamp_hydra",
        "phoenix" => "ember_phoenix",
        "leviathan" => "meridian_leviathan",
        "titan" => "ancient_titan",
        "regrowth_hydra" => "swamp_hydra",
        "ashborn_phoenix" => "ember_phoenix",
        other => other,
    };
    LAIR_INTERIORS.iter().find(|l| l.beast_id == beast_id)
}

pub fn lair_for_territory(territory: &TerritoryDef) -> Option<&'static LairInteriorDef> {
    lair_for_beast(territory.beast_id)
}

/// Tick hazard damage at a position inside a lair. A placed trophy on the
/// matching plinth halves the hazard damage for the owner inside that lair.
pub fn lair_hazard_damage(lair: &LairInteriorDef, inside_lair: bool, trophy_placed: bool) -> f32 {
    if !inside_lair {
        return 0.0;
    }
    if trophy_placed {
        lair.hazard_damage * 0.5
    } else {
        lair.hazard_damage
    }
}

// ---------------------------------------------------------------------------
// Placeable trophies: world buffs inside the matching territory and titan unlock
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedTrophy {
    pub beast_id: &'static str,
    pub territory_beast: &'static str,
    pub item: &'static str,
    pub pos: Vec3<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrophyBuffDef {
    pub beast_id: &'static str,
    pub territory: &'static str,
    pub buff_name: &'static str,
    pub damage_mult: f32,
    pub armour_bonus: f32,
    pub description: &'static str,
}

macro_rules! buff {
    ($beast:literal, $territory:literal, $name:literal, $dmg:expr, $armour:expr, $desc:literal) => {
        TrophyBuffDef {
            beast_id: $beast,
            territory: $territory,
            buff_name: $name,
            damage_mult: $dmg,
            armour_bonus: $armour,
            description: $desc,
        }
    };
}

pub const TROPHY_BUFFS: &[TrophyBuffDef] = &[
    buff!("drake", "Emberfall Mire", "Drake Ember Blessing", 1.04, 1.0, "Small fire edge inside Emberfall Mire."),
    buff!("wyrm", "Frostspine Heights", "Wyrm Frost Blessing", 1.04, 1.0, "Small frost edge inside Frostspine Heights."),
    buff!("elder_dragon", "Crown of Cinders", "Elder Hoard Blessing", 1.05, 1.5, "Small attack and guard edge inside Crown of Cinders."),
    buff!("bridge_troll", "Old Stonewater Bridge", "Bridge Warden Blessing", 1.03, 2.0, "Extra poise and guard inside Old Stonewater Bridge."),
    buff!("griffin", "Stormpeak Eyrie", "Stormwing Blessing", 1.04, 0.5, "Small wind edge inside Stormpeak Eyrie."),
    buff!("swamp_hydra", "Ssethra's Mire", "Mire Venom Blessing", 1.04, 1.0, "Small poison edge inside Ssethra's Mire."),
    buff!("ember_phoenix", "Cinder Dunes", "Ash-Born Blessing", 1.05, 0.5, "Small flame edge inside Cinder Dunes."),
    buff!("ancient_titan", "Titan's Sleeping Vale", "Titan Standing Blessing", 1.06, 2.0, "Extra attack and guard inside Titan's Sleeping Vale."),
    buff!("meridian_leviathan", "Meridian Deep", "Meridian Tide Blessing", 1.05, 1.5, "Small tide edge inside Meridian Deep."),
];

pub fn trophy_item_for(beast_id: &str) -> Option<&'static str> {
    Some(match beast_id {
        "drake" => "common.items.crafting_ing.hide.drake_scale",
        "wyrm" => "common.items.crafting_ing.hide.wyrm_scale",
        "elder_dragon" => "common.items.crafting_ing.hide.elder_dragon_scale",
        "bridge_troll" => "common.items.crafting_ing.animal_misc.troll_heart",
        "griffin" => "common.items.crafting_ing.animal_misc.griffin_feather",
        "swamp_hydra" | "hydra" => "common.items.crafting_ing.animal_misc.hydra_heart",
        "ember_phoenix" | "phoenix" => "common.items.crafting_ing.animal_misc.phoenix_ember",
        "ancient_titan" | "titan" => "common.items.crafting_ing.animal_misc.titan_core",
        "meridian_leviathan" | "leviathan" => "common.items.boss_drops.realm_shard_tide",
        "ashen_colossus" => "common.items.crafting_ing.animal_misc.crown_of_ash",
        "starfall_herald" => "common.items.crafting_ing.animal_misc.starfall_sigil",
        "regrowth_hydra" => "common.items.crafting_ing.animal_misc.regrowth_hydra_gall",
        "ashborn_phoenix" => "common.items.crafting_ing.animal_misc.ashborn_phoenix_plume",
        "emberheart_titan" => "common.items.boss_drops.realm_shard_inferno",
        _ => return None,
    })
}

/// The territory a placed trophy belongs to. New beasts stand in their closest
/// parent territory; the two titans have their own territories.
pub fn trophy_territory_for(beast_id: &str) -> Option<&'static str> {
    Some(match beast_id {
        "hydra" | "swamp_hydra" | "regrowth_hydra" => "swamp_hydra",
        "phoenix" | "ember_phoenix" | "ashborn_phoenix" => "ember_phoenix",
        "leviathan" | "meridian_leviathan" => "meridian_leviathan",
        "titan" | "ancient_titan" => "ancient_titan",
        "drake" => "drake",
        "wyrm" => "wyrm",
        "elder_dragon" => "elder_dragon",
        "bridge_troll" => "bridge_troll",
        "griffin" => "griffin",
        "emberheart_titan" => "ancient_titan",
        "ashen_colossus" => "elder_dragon",
        "starfall_herald" => "meridian_leviathan",
        _ => return None,
    })
}

pub fn make_placed_trophy(beast_id: &str, pos: Vec3<f32>) -> Option<PlacedTrophy> {
    let canonical: &'static str = match beast_id {
        "hydra" | "swamp_hydra" => "swamp_hydra",
        "phoenix" | "ember_phoenix" => "ember_phoenix",
        "leviathan" | "meridian_leviathan" => "meridian_leviathan",
        "titan" | "ancient_titan" => "ancient_titan",
        "drake" => "drake",
        "wyrm" => "wyrm",
        "elder_dragon" => "elder_dragon",
        "bridge_troll" => "bridge_troll",
        "griffin" => "griffin",
        "ashen_colossus" => "ashen_colossus",
        "starfall_herald" => "starfall_herald",
        "regrowth_hydra" => "regrowth_hydra",
        "ashborn_phoenix" => "ashborn_phoenix",
        "emberheart_titan" => "emberheart_titan",
        _ => return None,
    };
    Some(PlacedTrophy {
        beast_id: canonical,
        territory_beast: trophy_territory_for(beast_id)?,
        item: trophy_item_for(beast_id)?,
        pos,
    })
}

/// The small buff a player gets inside a territory when their placed trophy
/// stands in that territory.
pub fn trophy_buff_for(placed: &[PlacedTrophy], pos: Vec3<f32>) -> Option<&'static TrophyBuffDef> {
    let territory = territory_at(pos)?;
    let placed_here = placed.iter().any(|p| p.territory_beast == territory.beast_id);
    if !placed_here {
        return None;
    }
    TROPHY_BUFFS.iter().find(|b| b.beast_id == territory.beast_id)
}

pub const TITAN_TROPHY_BEASTS: &[&str] = &["ancient_titan", "emberheart_titan"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitanUnlockDef {
    pub item: &'static str,
    pub effect: &'static str,
    pub damage_mult: f32,
    pub armour_bonus: f32,
}

/// Placing both titan trophies unlocks a real charm and a permanent hunter
/// bonus. Returns None until both titan trophies are placed.
pub fn titan_unlock(placed: &[PlacedTrophy]) -> Option<TitanUnlockDef> {
    let has_ancient = placed.iter().any(|p| p.beast_id == "ancient_titan");
    let has_emberheart = placed.iter().any(|p| p.beast_id == "emberheart_titan");
    if has_ancient && has_emberheart {
        Some(TitanUnlockDef {
            item: "common.items.mythic.titanbound_seal",
            effect: "Titanbound: permanent +5% damage and +3 guard; the seal opens the hunter's master board.",
            damage_mult: 1.05,
            armour_bonus: 3.0,
        })
    } else {
        None
    }
}

/// All open-world beasts plus the two new Round 7 beasts and the two titans.
pub fn all_round7_beasts() -> Vec<&'static str> {
    let mut ids = Vec::new();
    for beast in MYTHIC_BEASTS.iter().chain([&MERIDIAN_LEVIATHAN, &REGROWTH_HYDRA, &ASHBORN_PHOENIX]) {
        ids.push(beast.id);
    }
    ids
}

/// Every territory gets exactly one lair and every client creature has a
/// registry row. Returns a list of problems instead of panicking.
pub fn coverage_errors() -> Vec<String> {
    let mut errors = Vec::new();
    for t in TERRITORIES {
        if let Some(lair) = lair_for_beast(t.beast_id) {
            if lair.hazard_kind.is_empty() || lair.altar.is_empty() || lair.plinth.is_empty() {
                errors.push(format!("{} lair lacks hazard, altar or plinth", t.beast_id));
            }
        } else {
            errors.push(format!("{} territory lacks a lair interior", t.beast_id));
        }
    }
    for def in MYTHIC_CLIENT_CREATURES {
        if crate::overworld_art::resolve_mob_art(def.id).is_none() {
            errors.push(format!("{} has no mob art manifest entry", def.id));
        }
    }
    let _: Option<&TerritoryDef> = territory_for("drake");
    errors
}
