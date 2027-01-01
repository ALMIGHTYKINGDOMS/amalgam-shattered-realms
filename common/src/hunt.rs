//! Player-facing hunting rules: named-beast contracts, tracking trails,
//! baiting, skinning with a real tool and trophy value.
//!
//! The rules are pure and live here so the server command handler and tests
//! share one source of truth. The server runtime owns the live targets, beasts
//! and carcasses.

use crate::{
    comp::inventory::item::tool::ToolKind,
    mythic_beasts::{mythic_beast, MythicBeastDef},
    mythic_round7::{
        PlacedTrophy, make_placed_trophy, titan_unlock, trophy_territory_for,
    },
};
use vek::Vec3;

pub const HUNT_BOARD_LEVEL: u16 = 1;
pub const TRAIL_POINT_COUNT: usize = 4;
pub const TRAIL_STEP: f32 = 12.0;
pub const TRAIL_REACH_RANGE: f32 = 7.0;
pub const BAIT_RANGE: f32 = 140.0;
pub const SKIN_RANGE: f32 = 10.0;
pub const BAIT_ITEM: &str = "common.items.food.meat.tough_raw";
pub const GUILD_COIN_ITEM: &str = "common.items.utility.coins";
pub const MASTER_HUNT_ID: &str = "master_hunt";
pub const MASTER_HUNT_REQUIRED_TROPHIES: usize = 3;

/// One part gained from skinning a named beast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HuntPartDef {
    pub item: &'static str,
    pub amount: u32,
}

/// A hunt-board contract.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HuntContractDef {
    /// Contract id used in `/hunt accept <id>`.
    pub id: &'static str,
    /// Contract title shown on the board.
    pub name: &'static str,
    /// The mythic beast row this contract targets.
    pub beast_id: &'static str,
    /// The trophy item awarded on a successful skin.
    pub trophy: &'static str,
    /// What the trophy is worth when shown or sold.
    pub trophy_worth: u32,
    /// Parts yielded by skinning.
    pub parts: &'static [HuntPartDef],
    /// Short hint for where to look.
    pub hint: &'static str,
    /// The right bait item for this beast.
    pub bait_item: &'static str,
    /// The right trap item to weaken this beast before the kill.
    pub trap_item: &'static str,
    /// Short story line told when the player finishes the hunt.
    pub story: &'static str,
}

macro_rules! part {
    ($item:literal, $amount:literal) => {
        HuntPartDef {
            item: $item,
            amount: $amount,
        }
    };
}

pub const HUNT_CONTRACTS: &[HuntContractDef] = &[
    HuntContractDef {
        id: "stormwing",
        name: "Stormwing, the High Nest Matriarch",
        beast_id: "griffin",
        trophy: "common.items.crafting_ing.animal_misc.griffin_feather",
        trophy_worth: 180,
        parts: &[
            part!("common.items.crafting_ing.animal_misc.griffin_feather", 3),
            part!("common.items.crafting_ing.animal_misc.griffin_talon", 2),
            part!("common.items.food.meat.bird_large_raw", 2),
        ],
        hint: "High mountain, tundra rock and desert rock ledges. Follow the screech.",
        bait_item: "common.items.food.meat.bird_raw",
        trap_item: "common.items.crafting_ing.leather.leather_strips",
        story: "Stormwing ruled the high nest for a hundred winters. When her last feather fell, the mountain winds grew quiet.",
    },
    HuntContractDef {
        id: "marshmother",
        name: "Marshmother Ssethra, the Many-Headed",
        beast_id: "swamp_hydra",
        trophy: "common.items.crafting_ing.animal_misc.hydra_heart",
        trophy_worth: 260,
        parts: &[
            part!("common.items.crafting_ing.animal_misc.hydra_venom", 2),
            part!("common.items.crafting_ing.animal_misc.hydra_scale", 2),
            part!("common.items.food.meat.tough_raw", 3),
        ],
        hint: "Swamp water and tropical river banks. Burn a cut neck or it regrows.",
        bait_item: "common.items.food.meat.tough_raw",
        trap_item: "common.items.crafting_ing.animal_misc.venom_sac",
        story: "Ssethra's three heads argued with the mire for ages. The swamp folk say each cut neck taught her a new grudge.",
    },
    HuntContractDef {
        id: "cinderplume",
        name: "Cinderplume, the Ash-Born",
        beast_id: "ember_phoenix",
        trophy: "common.items.crafting_ing.animal_misc.phoenix_ember",
        trophy_worth: 320,
        parts: &[
            part!("common.items.crafting_ing.animal_misc.phoenix_feather", 2),
            part!("common.items.crafting_ing.animal_misc.phoenix_ash", 2),
            part!("common.items.crafting_ing.animal_misc.ember", 2),
        ],
        hint: "Hot desert and volcanic land. It rises once from its own fire.",
        bait_item: "common.items.food.meat.beast_large_raw",
        trap_item: "common.items.crafting_ing.animal_misc.ember",
        story: "Cinderplume carried a fallen star in her breast. Each dawn she burned again, and each dawn she rose from the ash.",
    },
    HuntContractDef {
        id: "abyssal_maw",
        name: "The Abyssal Maw of the Meridian",
        beast_id: "meridian_leviathan",
        trophy: "common.items.boss_drops.realm_shard_tide",
        trophy_worth: 500,
        parts: &[
            part!("common.items.boss_drops.realm_shard_tide", 1),
            part!("common.items.mineral.gem.sapphire", 1),
            part!("common.items.crafting_ing.leather.thick_leather", 2),
        ],
        hint: "Open ocean and deep ocean. Bait draws it up from the deep.",
        bait_item: "common.items.food.meat.fish_raw",
        trap_item: "common.items.crafting_ing.leather.thick_leather",
        story: "Sailors mark the Meridian Deep by the absence of birds. The Abyssal Maw keeps that silence below the waves.",
    },
    HuntContractDef {
        id: "stonefather",
        name: "Stonefather, the Mountain That Walks",
        beast_id: "ancient_titan",
        trophy: "common.items.crafting_ing.animal_misc.titan_core",
        trophy_worth: 640,
        parts: &[
            part!("common.items.crafting_ing.animal_misc.titan_core", 1),
            part!("common.items.crafting_ing.animal_misc.titan_plate", 2),
            part!("common.items.mineral.ore.cobalt", 2),
        ],
        hint: "Mountains and high rock. It is neutral until you enter its land.",
        bait_item: "common.items.food.meat.beast_small_raw",
        trap_item: "common.items.mineral.ore.coal",
        story: "Stonefather slept when the mountains were young. The oldest maps are only drawings of his footprints.",
    },
];

/// Hunter's guild paid contracts. The guild pays a gold reward on skinning;
/// a small entry fee is taken when the contract is accepted.
pub const GUILD_CONTRACTS: &[HuntContractDef] = &[
    HuntContractDef {
        id: "guild_hydra",
        name: "Guild Bounty: The Regrowing Five",
        beast_id: "regrowth_hydra",
        trophy: "common.items.crafting_ing.animal_misc.regrowth_hydra_gall",
        trophy_worth: 420,
        parts: &[
            part!("common.items.crafting_ing.animal_misc.regrowth_hydra_gall", 2),
            part!("common.items.crafting_ing.animal_misc.regrowth_hydra_venom", 2),
        ],
        hint: "Deep swamp and tropical river banks. Cut the heads; each regrows weaker until the last.",
        bait_item: "common.items.food.meat.tough_raw",
        trap_item: "common.items.crafting_ing.animal_misc.venom_sac",
        story: "The guild paid well for the five-headed mire terror. Its last head was lighter than the first.",
    },
    HuntContractDef {
        id: "guild_phoenix",
        name: "Guild Bounty: The Second Burning",
        beast_id: "ashborn_phoenix",
        trophy: "common.items.crafting_ing.animal_misc.ashborn_phoenix_plume",
        trophy_worth: 480,
        parts: &[
            part!("common.items.crafting_ing.animal_misc.ashborn_phoenix_plume", 2),
            part!("common.items.crafting_ing.animal_misc.ashborn_phoenix_ash", 2),
        ],
        hint: "Hot desert and volcanic ash fields. It burns to ash and rises once per fight.",
        bait_item: "common.items.food.meat.beast_large_raw",
        trap_item: "common.items.crafting_ing.animal_misc.ember",
        story: "The second burning is the one that counts. The guild paid for the ash, not the first death.",
    },
    HuntContractDef {
        id: "guild_griffin",
        name: "Guild Bounty: Stormwing's Kin",
        beast_id: "griffin",
        trophy: "common.items.crafting_ing.animal_misc.griffin_feather",
        trophy_worth: 300,
        parts: &[
            part!("common.items.crafting_ing.animal_misc.griffin_feather", 3),
            part!("common.items.crafting_ing.animal_misc.griffin_talon", 2),
        ],
        hint: "Mountain and tundra rock ledges. Follow the screech and bring a sharp blade.",
        bait_item: "common.items.food.meat.bird_raw",
        trap_item: "common.items.crafting_ing.leather.leather_strips",
        story: "The guild's ledger is one feather heavier and one mountain quieter.",
    },
    HuntContractDef {
        id: "guild_wyrm",
        name: "Guild Bounty: Frostspine Scale",
        beast_id: "wyrm",
        trophy: "common.items.crafting_ing.hide.wyrm_scale",
        trophy_worth: 360,
        parts: &[
            part!("common.items.crafting_ing.hide.wyrm_scale", 2),
            part!("common.items.mineral.ore.cobalt", 2),
        ],
        hint: "Cold mountain and frozen peaks. Break its long frost breath with fire.",
        bait_item: "common.items.food.meat.beast_large_raw",
        trap_item: "common.items.mineral.ore.coal",
        story: "The frost scale went into the guild vault, and the mountain pass opened again.",
    },
    HuntContractDef {
        id: "guild_elder",
        name: "Guild Bounty: Crown of Cinders",
        beast_id: "elder_dragon",
        trophy: "common.items.crafting_ing.hide.elder_dragon_scale",
        trophy_worth: 560,
        parts: &[
            part!("common.items.crafting_ing.hide.elder_dragon_scale", 2),
            part!("common.items.mineral.ore.dragonfire", 1),
        ],
        hint: "Deep mountain and badlands lairs. Use the narrow entrance for cover.",
        bait_item: "common.items.food.meat.beast_large_raw",
        trap_item: "common.items.mineral.ore.dragonfire",
        story: "The elder dragon's hoard is lighter. The guild's vault is heavier.",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuildPayDef {
    pub contract_id: &'static str,
    pub fee_gold: u32,
    pub reward_gold: u32,
}

pub const GUILD_PAY: &[GuildPayDef] = &[
    GuildPayDef { contract_id: "guild_hydra", fee_gold: 25, reward_gold: 240 },
    GuildPayDef { contract_id: "guild_phoenix", fee_gold: 30, reward_gold: 280 },
    GuildPayDef { contract_id: "guild_griffin", fee_gold: 20, reward_gold: 180 },
    GuildPayDef { contract_id: "guild_wyrm", fee_gold: 25, reward_gold: 220 },
    GuildPayDef { contract_id: "guild_elder", fee_gold: 40, reward_gold: 340 },
];

pub fn guild_pay(contract_id: &str) -> Option<&'static GuildPayDef> {
    GUILD_PAY.iter().find(|p| p.contract_id == contract_id)
}

/// The master hunt opens only after the player has three different mythic
/// trophies in the trophy book. It targets the elder dragon for a master seal.
pub const MASTER_HUNT: HuntContractDef = HuntContractDef {
    id: MASTER_HUNT_ID,
    name: "The Grand Master Hunt",
    beast_id: "elder_dragon",
    trophy: "common.items.mythic.master_hunter_seal",
    trophy_worth: 1200,
    parts: &[
        part!("common.items.mythic.master_hunter_seal", 1),
        part!("common.items.crafting_ing.hide.elder_dragon_scale", 3),
        part!("common.items.mineral.ore.dragonfire", 1),
    ],
    hint: "Open only with three different mythic trophies. Follow the master trail to the elder dragon.",
    bait_item: "common.items.food.meat.beast_large_raw",
    trap_item: "common.items.mineral.ore.dragonfire",
    story: "Three trophies opened the guild's master board. The master hunter seal is the proof.",
};

pub fn hunt_contract(id: &str) -> Option<&'static HuntContractDef> {
    let id = id.to_ascii_lowercase();
    HUNT_CONTRACTS
        .iter()
        .chain(GUILD_CONTRACTS.iter())
        .chain(std::iter::once(&MASTER_HUNT))
        .find(|c| c.id == id)
}

pub fn hunt_contract_for_beast(beast_id: &str) -> Option<&'static HuntContractDef> {
    let beast_id = match beast_id {
        "hydra" => "swamp_hydra",
        "phoenix" => "ember_phoenix",
        "titan" => "ancient_titan",
        "leviathan" => "meridian_leviathan",
        other => other,
    };
    HUNT_CONTRACTS.iter().find(|c| c.beast_id == beast_id)
}

pub fn contract_beast(contract: &HuntContractDef) -> Option<&'static MythicBeastDef> {
    mythic_beast(contract.beast_id)
}

/// A real skinning tool: a dagger, knife, dirk or sickle. Bare hands and
/// unrelated tools such as a pick or a bow do not work.
pub fn is_skinning_tool(item_id: Option<&str>, kind: Option<ToolKind>) -> bool {
    if kind == Some(ToolKind::Dagger) {
        return true;
    }
    let Some(id) = item_id else {
        return false;
    };
    let id = id.to_ascii_lowercase();
    id.contains("dagger")
        || id.contains("knife")
        || id.contains("dirk")
        || id.contains("sickle")
        || id.contains("skinner")
}

/// Deterministic trail from an origin in a direction. The points are spaced
/// along the heading with a slight alternating side-step so they read as a
/// trail, not a straight line to a marker.
pub fn trail_points(origin: Vec3<f32>, direction: Vec3<f32>) -> Vec<Vec3<f32>> {
    let dir = direction
        .try_normalized()
        .unwrap_or_else(|| Vec3::unit_x());
    let side = Vec3::new(-dir.y, dir.x, 0.0);
    (0..TRAIL_POINT_COUNT)
        .map(|i| {
            let step = (i + 1) as f32;
            let sway = if i % 2 == 0 { 2.5 } else { -2.5 };
            origin + dir * (TRAIL_STEP * step) + side * sway
        })
        .collect()
}

/// Compass word for the direction from the player to a trail point.
pub fn compass_bearing(from: Vec3<f32>, to: Vec3<f32>) -> &'static str {
    let delta = to - from;
    if delta.x.abs() >= delta.y.abs() {
        if delta.x >= 0.0 { "east" } else { "west" }
    } else if delta.y >= 0.0 {
        "north"
    } else {
        "south"
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TrailProgress {
    NoContract,
    AlreadyLocated,
    /// Reached a trail point. When `is_last` is true the beast is located.
    Reached {
        point_index: usize,
        point: Vec3<f32>,
        is_last: bool,
    },
    /// Not at the next trail point yet. Follow the bearing.
    Hint {
        point_index: usize,
        point: Vec3<f32>,
        distance: f32,
        bearing: &'static str,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackResult {
    pub progress: TrailProgress,
    pub target_point: Option<Vec3<f32>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrophyRecord {
    pub contract_id: &'static str,
    pub name: &'static str,
    pub item: &'static str,
    pub count: u32,
    pub worth: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkinResult {
    pub contract_id: &'static str,
    pub name: &'static str,
    pub parts: Vec<(&'static str, u32)>,
    pub trophy: TrophyRecord,
    pub total_worth: u32,
    pub story: &'static str,
    pub gold_reward: u32,
    pub master: bool,
}

/// Per-player hunt state. The server holds one for each player with a contract.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HuntState {
    pub contract_id: Option<&'static str>,
    pub trail: Vec<Vec3<f32>>,
    pub trail_index: usize,
    pub located: bool,
    pub baited_at: Option<Vec3<f32>>,
    pub trap_set_at: Option<Vec3<f32>>,
    pub weakened: bool,
    pub trophies: Vec<TrophyRecord>,
    pub placed_trophies: Vec<PlacedTrophy>,
    pub titan_unlocked: bool,
    pub guild_completed: Vec<&'static str>,
    pub master_completed: bool,
}

impl HuntState {
    pub fn contract(&self) -> Option<&'static HuntContractDef> {
        self.contract_id.and_then(hunt_contract)
    }

    /// Number of different mythic trophies in the book.
    pub fn trophy_kinds(&self) -> usize {
        self.trophies.iter().filter(|t| t.count > 0).count()
    }

    /// The master hunt needs three different mythic trophies to open.
    pub fn master_hunt_open(&self) -> bool {
        self.trophy_kinds() >= MASTER_HUNT_REQUIRED_TROPHIES
    }

    pub fn is_guild_contract(&self) -> bool {
        self.contract_id
            .is_some_and(|id| GUILD_CONTRACTS.iter().any(|c| c.id == id))
    }

    pub fn is_master_contract(&self) -> bool {
        self.contract_id == Some(MASTER_HUNT_ID)
    }

    /// Accept a contract and lay out a fresh trail from the player's position.
    pub fn accept(
        &mut self,
        contract_id: &str,
        origin: Vec3<f32>,
        direction: Vec3<f32>,
    ) -> Result<&'static HuntContractDef, String> {
        let contract = hunt_contract(contract_id)
            .ok_or_else(|| format!("Unknown hunt contract '{contract_id}'. Use /hunt board."))?;
        if contract.id == MASTER_HUNT_ID && !self.master_hunt_open() {
            return Err(format!(
                "The master hunt needs {} different mythic trophies. You have {}.",
                MASTER_HUNT_REQUIRED_TROPHIES,
                self.trophy_kinds()
            ));
        }
        if contract_beast(contract).is_none() {
            return Err(format!(
                "Contract '{}' has no beast row.",
                contract.id
            ));
        }
        self.contract_id = Some(contract.id);
        self.trail = trail_points(origin, direction);
        self.trail_index = 0;
        self.located = false;
        self.baited_at = None;
        self.trap_set_at = None;
        self.weakened = false;
        Ok(contract)
    }

    /// Advance tracking when the player stands near the next trail point. When
    /// the last point is reached the beast is located at that point.
    pub fn track(&mut self, player_pos: Vec3<f32>) -> TrackResult {
        let Some(_contract) = self.contract() else {
            return TrackResult {
                progress: TrailProgress::NoContract,
                target_point: None,
            };
        };
        if self.located || self.trail_index >= self.trail.len() {
            self.located = true;
            return TrackResult {
                progress: TrailProgress::AlreadyLocated,
                target_point: self.trail.last().copied(),
            };
        }
        let point = self.trail[self.trail_index];
        let distance = player_pos.distance(point);
        if distance <= TRAIL_REACH_RANGE {
            let index = self.trail_index;
            self.trail_index += 1;
            let is_last = self.trail_index >= self.trail.len();
            if is_last {
                self.located = true;
            }
            let target = if is_last {
                Some(point)
            } else {
                self.trail.get(self.trail_index).copied()
            };
            TrackResult {
                progress: TrailProgress::Reached {
                    point_index: index,
                    point,
                    is_last,
                },
                target_point: target,
            }
        } else {
            TrackResult {
                progress: TrailProgress::Hint {
                    point_index: self.trail_index,
                    point,
                    distance,
                    bearing: compass_bearing(player_pos, point),
                },
                target_point: Some(point),
            }
        }
    }

    /// Bait the located beast to the player's spot. Consumes one bait item.
    pub fn bait(
        &mut self,
        player_pos: Vec3<f32>,
        has_bait: bool,
        beast_distance: Option<f32>,
    ) -> Result<Vec3<f32>, String> {
        let contract = self
            .contract()
            .ok_or_else(|| "Take a contract from /hunt board first.".to_string())?;
        if !self.located {
            return Err("Follow the trail first: /hunt track until you locate the beast.".to_string());
        }
        if !has_bait {
            return Err(format!(
                "You need bait ({BAIT_ITEM}) in your inventory to draw {} in.",
                contract.name
            ));
        }
        if let Some(distance) = beast_distance
            && distance > BAIT_RANGE
        {
            return Err(format!(
                "{} is too far away ({:.0}m) to smell the bait.",
                contract.name, distance
            ));
        }
        self.baited_at = Some(player_pos);
        self.trap_set_at = None;
        self.weakened = false;
        Ok(player_pos)
    }

    /// Set the right trap at the baited spot. With bait down and the right
    /// trap in the pack, the beast is weakened and can be finished.
    pub fn set_trap(&mut self, player_pos: Vec3<f32>, has_trap: bool) -> Result<(), String> {
        let contract = self
            .contract()
            .ok_or_else(|| "Take a contract from /hunt board first.".to_string())?;
        if !self.located {
            return Err("Follow the trail first: /hunt track until you locate the beast.".to_string());
        }
        if self.baited_at.is_none() {
            return Err(format!("Put out the right bait ({}) before setting the trap.", contract.bait_item));
        }
        if !has_trap {
            return Err(format!(
                "You need the right trap ({}) in your inventory to weaken {}.",
                contract.trap_item, contract.name
            ));
        }
        self.trap_set_at = Some(player_pos);
        self.weakened = true;
        Ok(())
    }

    /// Skin a slain contract beast within reach with a suitable tool.
    pub fn skin(
        &mut self,
        has_tool: bool,
        beast_id: &str,
        beast_pos: Vec3<f32>,
        player_pos: Vec3<f32>,
    ) -> Result<SkinResult, String> {
        let contract = self
            .contract()
            .ok_or_else(|| "Take a contract from /hunt board first.".to_string())?;
        if !self.located {
            return Err("Locate the beast before you can skin it.".to_string());
        }
        if contract.beast_id != beast_id {
            return Err(format!(
                "That carcass is not your contract target ({}).",
                contract.name
            ));
        }
        if !has_tool {
            return Err(
                "You need a real skinning tool (dagger, knife, dirk or sickle) in your active hands."
                    .to_string(),
            );
        }
        if !self.weakened {
            return Err(format!(
                "{} is still too strong. Put out {} and set a {} trap first.",
                contract.name, contract.bait_item, contract.trap_item
            ));
        }
        let distance = beast_pos.distance(player_pos);
        if distance > SKIN_RANGE {
            return Err(format!(
                "Move closer to the carcass ({:.0}m away, need within {:.0}m).",
                distance, SKIN_RANGE
            ));
        }
        let parts = contract
            .parts
            .iter()
            .map(|p| (p.item, p.amount))
            .collect::<Vec<_>>();
        let trophy = TrophyRecord {
            contract_id: contract.id,
            name: contract.name,
            item: contract.trophy,
            count: 1,
            worth: contract.trophy_worth,
        };
        if let Some(existing) = self
            .trophies
            .iter_mut()
            .find(|t| t.contract_id == contract.id)
        {
            existing.count += 1;
        } else {
            self.trophies.push(trophy.clone());
        }
        let total_worth = parts
            .iter()
            .map(|(item, amount)| part_worth(item).saturating_mul(*amount))
            .sum::<u32>()
            + trophy.worth;
        let gold_reward = guild_pay(contract.id).map_or(0, |p| p.reward_gold);
        let master = contract.id == MASTER_HUNT_ID;
        if master {
            self.master_completed = true;
        }
        if guild_pay(contract.id).is_some() && !self.guild_completed.contains(&contract.id) {
            self.guild_completed.push(contract.id);
        }
        Ok(SkinResult {
            contract_id: contract.id,
            name: contract.name,
            parts,
            trophy,
            total_worth,
            story: contract.story,
            gold_reward,
            master,
        })
    }

    /// Place a trophy at the player's position. Requires the matching trophy.
    /// When both titan trophies are placed the titan unlock becomes active.
    pub fn place_trophy(
        &mut self,
        beast_id: &str,
        pos: Vec3<f32>,
        has_trophy: bool,
    ) -> Result<PlacedTrophy, String> {
        let placed = make_placed_trophy(beast_id, pos)
            .ok_or_else(|| format!("No trophy or territory for '{beast_id}'."))?;
        if !has_trophy {
            return Err(format!(
                "You have no {} trophy to place. Skin the beast first.",
                trophy_territory_for(beast_id).unwrap_or(beast_id)
            ));
        }
        if !self.placed_trophies.iter().any(|p| p.beast_id == placed.beast_id) {
            self.placed_trophies.push(placed);
        }
        if titan_unlock(&self.placed_trophies).is_some() {
            self.titan_unlocked = true;
        }
        Ok(placed)
    }

    pub fn trophy_worth(&self) -> u32 {
        self.trophies.iter().map(|t| t.worth * t.count).sum()
    }
}

/// Rough displayed worth of a skinned part.
pub fn part_worth(item: &str) -> u32 {
    match item {
        "common.items.food.meat.tough_raw" | "common.items.food.meat.bird_large_raw" => 12,
        "common.items.crafting_ing.leather.thick_leather" => 30,
        "common.items.mineral.ore.cobalt" => 35,
        "common.items.crafting_ing.animal_misc.griffin_feather" => 45,
        "common.items.crafting_ing.animal_misc.griffin_talon" => 50,
        "common.items.crafting_ing.animal_misc.phoenix_feather" => 60,
        "common.items.crafting_ing.animal_misc.phoenix_ash" => 70,
        "common.items.crafting_ing.animal_misc.ember" => 55,
        "common.items.crafting_ing.animal_misc.hydra_venom" => 75,
        "common.items.crafting_ing.animal_misc.hydra_scale" => 85,
        "common.items.crafting_ing.animal_misc.titan_plate" => 110,
        "common.items.crafting_ing.animal_misc.titan_core" => 150,
        "common.items.crafting_ing.animal_misc.hydra_heart" => 200,
        "common.items.crafting_ing.animal_misc.phoenix_ember" => 220,
        "common.items.boss_drops.realm_shard_tide" => 400,
        "common.items.mineral.gem.sapphire" => 90,
        "common.items.crafting_ing.animal_misc.regrowth_hydra_gall" => 180,
        "common.items.crafting_ing.animal_misc.regrowth_hydra_venom" => 120,
        "common.items.crafting_ing.animal_misc.ashborn_phoenix_plume" => 210,
        "common.items.crafting_ing.animal_misc.ashborn_phoenix_ash" => 150,
        "common.items.crafting_ing.hide.wyrm_scale" => 130,
        "common.items.crafting_ing.hide.elder_dragon_scale" => 240,
        "common.items.mineral.ore.dragonfire" => 300,
        "common.items.mythic.master_hunter_seal" => 900,
        _ => 10,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contracts_target_named_mythic_beasts_with_real_tools_parts_and_worth() {
        assert_eq!(HUNT_CONTRACTS.len(), 5);
        for c in HUNT_CONTRACTS {
            assert!(contract_beast(c).is_some(), "{} lacks beast row", c.id);
            assert!(c.trophy_worth > 0);
            assert!(!c.parts.is_empty());
            assert!(!c.bait_item.is_empty());
            assert!(!c.trap_item.is_empty());
            assert!(!c.story.is_empty());
        }
        assert!(is_skinning_tool(
            Some("common.items.weapons.dagger.starter_dagger"),
            Some(ToolKind::Dagger)
        ));
        assert!(is_skinning_tool(
            Some("common.items.weapons.dagger.realm_knife"),
            Some(ToolKind::Dagger)
        ));
        assert!(!is_skinning_tool(
            Some("common.items.tool.pickaxe.steel"),
            Some(ToolKind::Pick)
        ));
        assert!(!is_skinning_tool(None, None));
        assert!(!is_skinning_tool(Some("common.items.weapons.sword.iron"), Some(ToolKind::Sword)));
    }

    #[test]
    fn hunt_flow_tracks_trail_baits_skins_and_shows_trophy_worth() {
        let mut state = HuntState::default();
        let origin = Vec3::new(0.0, 0.0, 10.0);
        let contract = state.accept("stormwing", origin, Vec3::unit_x()).unwrap();
        assert_eq!(contract.beast_id, "griffin");
        assert_eq!(state.trail.len(), TRAIL_POINT_COUNT);
        assert_eq!(
            state.track(origin).progress,
            TrailProgress::Hint {
                point_index: 0,
                point: state.trail[0],
                distance: origin.distance(state.trail[0]),
                bearing: compass_bearing(origin, state.trail[0]),
            }
        );
        // Bait needs a located beast.
        assert!(state.bait(origin, true, None).is_err());
        for i in 0..TRAIL_POINT_COUNT {
            let point = state.trail[i];
            let result = state.track(point);
            match result.progress {
                TrailProgress::Reached {
                    point_index,
                    is_last,
                    ..
                } => {
                    assert_eq!(point_index, i);
                    assert_eq!(is_last, i + 1 == TRAIL_POINT_COUNT);
                }
                other => panic!("unexpected progress {other:?}"),
            }
        }
        assert!(state.located);
        assert_eq!(state.track(origin).progress, TrailProgress::AlreadyLocated);

        let spot = Vec3::new(50.0, 4.0, 10.0);
        assert!(state.bait(spot, false, Some(5.0)).is_err());
        assert!(state.bait(spot, true, Some(BAIT_RANGE + 10.0)).is_err());
        assert_eq!(state.bait(spot, true, Some(20.0)).unwrap(), spot);
        assert_eq!(state.baited_at, Some(spot));

        let last = *state.trail.last().unwrap();
        assert!(state.skin(true, "griffin", last, last).is_err());
        assert!(state.set_trap(last, false).is_err());
        assert!(state.set_trap(last, true).is_ok());
        assert!(state.weakened);
        assert!(state.skin(false, "griffin", last, last).is_err());
        assert!(state.skin(true, "swamp_hydra", last, last).is_err());
        assert!(state
            .skin(true, "griffin", last, last + Vec3::new(SKIN_RANGE + 1.0, 0.0, 0.0))
            .is_err());
        let skin = state.skin(true, "griffin", last, last).unwrap();
        assert!(!skin.story.is_empty());
        assert_eq!(skin.contract_id, "stormwing");
        assert!(skin.total_worth >= skin.trophy.worth);
        assert_eq!(skin.trophy.item, "common.items.crafting_ing.animal_misc.griffin_feather");
        assert!(skin.parts.iter().any(|(item, _)| *item == skin.trophy.item));
        assert_eq!(state.trophies.len(), 1);
        assert_eq!(state.trophy_worth(), contract.trophy_worth);
        assert_eq!(skin.total_worth, 439);
    }
}
