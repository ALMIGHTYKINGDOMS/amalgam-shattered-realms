//! Living-world depth for the sea: fishing skill (rods, bait, levels and
//! legendary fish), village life (dialogue, daily prices, boat sale, chained
//! quests and a raid), sea dangers (whirlpools, fog banks with ghost lights,
//! sirens, reef collisions and a readable storm cycle), underwater caves and
//! buried treasure maps.

use crate::{
    fishing::FishRarity,
    ocean_fishing::{self, Catch, CatchContext, CatchEntry},
    ocean_villages::{self, CoastalJob},
    ocean_weather::SeaWeather,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use vek::{Vec2, Vec3};

// ---------------------------------------------------------------------------
// Fishing skill: rods, bait, levels and legendary fish
// ---------------------------------------------------------------------------

pub const MAX_FISHING_LEVEL: u32 = 10;
pub const XP_LEGENDARY: u32 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RodTier {
    Basic,
    Reinforced,
    Master,
    Legendary,
}

impl RodTier {
    pub const ALL: [Self; 4] = [Self::Basic, Self::Reinforced, Self::Master, Self::Legendary];

    pub const fn item_id(self) -> &'static str {
        match self {
            Self::Basic => "common.items.ocean.tools.rod_basic",
            Self::Reinforced => "common.items.ocean.tools.rod_reinforced",
            Self::Master => "common.items.ocean.tools.rod_master",
            Self::Legendary => "common.items.ocean.tools.rod_legendary",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Basic => "Basic Rod",
            Self::Reinforced => "Reinforced Rod",
            Self::Master => "Master Rod",
            Self::Legendary => "Legendary Rod",
        }
    }

    pub const fn level_req(self) -> u32 {
        match self {
            Self::Basic => 1,
            Self::Reinforced => 3,
            Self::Master => 5,
            Self::Legendary => 8,
        }
    }

    /// Multiplier for rare and epic catches.
    pub const fn rare_bonus(self) -> f32 {
        match self {
            Self::Basic => 1.0,
            Self::Reinforced => 1.3,
            Self::Master => 1.7,
            Self::Legendary => 2.2,
        }
    }

    /// Multiplier for legendary fish weights.
    pub const fn legendary_bonus(self) -> f32 {
        match self {
            Self::Basic => 0.0,
            Self::Reinforced => 0.6,
            Self::Master => 1.1,
            Self::Legendary => 1.7,
        }
    }

    pub fn from_item_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.item_id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaitKind {
    None,
    Worm,
    Glow,
    Storm,
}

impl BaitKind {
    pub const ALL: [Self; 3] = [Self::Worm, Self::Glow, Self::Storm];

    pub const fn item_id(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Worm => Some("common.items.ocean.bait.worm_bait"),
            Self::Glow => Some("common.items.ocean.bait.glow_bait"),
            Self::Storm => Some("common.items.ocean.bait.storm_bait"),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "No bait",
            Self::Worm => "Worm Bait",
            Self::Glow => "Glow Bait",
            Self::Storm => "Storm Bait",
        }
    }

    pub fn from_item_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.item_id() == Some(id))
    }

    /// Multiplier for a catch rarity.
    pub fn rarity_multiplier(self, rarity: FishRarity) -> f32 {
        match self {
            Self::None => 1.0,
            Self::Worm => match rarity {
                FishRarity::Common => 1.5,
                FishRarity::Uncommon => 1.15,
                FishRarity::Rare => 0.85,
                FishRarity::Epic => 0.6,
            },
            Self::Glow => match rarity {
                FishRarity::Common => 0.75,
                FishRarity::Uncommon => 1.1,
                FishRarity::Rare => 1.5,
                FishRarity::Epic => 1.35,
            },
            Self::Storm => match rarity {
                FishRarity::Common => 0.8,
                FishRarity::Uncommon => 1.0,
                FishRarity::Rare => 1.6,
                FishRarity::Epic => 1.8,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FishingSkill {
    pub level: u32,
    pub xp: u32,
}

impl Default for FishingSkill {
    fn default() -> Self { Self { level: 1, xp: 0 } }
}

impl FishingSkill {
    /// XP needed to go from `level` to `level + 1`.
    pub const fn xp_for_next(level: u32) -> u32 { 60 + level * 40 }

    pub fn title(&self) -> &'static str {
        match self.level {
            1..=2 => "Deckhand",
            3..=4 => "Line Fisher",
            5..=6 => "Tide Angler",
            7..=8 => "Deep Hook",
            _ => "Sea Legend",
        }
    }

    /// Add XP and return the number of levels gained.
    pub fn add_xp(&mut self, mut xp: u32) -> u32 {
        let mut gained = 0;
        while self.level < MAX_FISHING_LEVEL && xp > 0 {
            let need = Self::xp_for_next(self.level).saturating_sub(self.xp);
            if xp < need {
                self.xp += xp;
                break;
            }
            xp -= need;
            self.level += 1;
            self.xp = 0;
            gained += 1;
        }
        if self.level >= MAX_FISHING_LEVEL {
            self.level = MAX_FISHING_LEVEL;
            self.xp = 0;
        }
        gained
    }

    /// Rarity unlocked at this level: Common 1, Uncommon 2, Rare 4, Epic 7.
    pub fn rare_unlocked(&self, rarity: FishRarity) -> bool {
        let need = match rarity {
            FishRarity::Common => 1,
            FishRarity::Uncommon => 2,
            FishRarity::Rare => 4,
            FishRarity::Epic => 7,
        };
        self.level >= need
    }
}

pub fn catch_xp(catch: &Catch) -> u32 {
    if is_legendary_species(&catch.species) {
        return XP_LEGENDARY;
    }
    match catch.rarity {
        FishRarity::Common => 6,
        FishRarity::Uncommon => 14,
        FishRarity::Rare => 30,
        FishRarity::Epic => 65,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LegendaryFish {
    pub species: &'static str,
    pub name: &'static str,
    pub item_id: &'static str,
    pub zone: &'static str,
    pub min_depth: f32,
    pub level_req: u32,
    pub weather: Option<SeaWeather>,
    pub weight: f32,
}

pub const LEGENDARY_FISH: [LegendaryFish; 4] = [
    LegendaryFish {
        species: "ember_koi",
        name: "Ember Koi",
        item_id: "common.items.ocean.dive_finds.legendary_ember_koi",
        zone: "tropical_reef",
        min_depth: 4.0,
        level_req: 3,
        weather: Some(SeaWeather::Rain),
        weight: 1.4,
    },
    LegendaryFish {
        species: "frost_whale_fry",
        name: "Frost Whale Fry",
        item_id: "common.items.ocean.dive_finds.legendary_frost_whale_fry",
        zone: "polar",
        min_depth: 10.0,
        level_req: 5,
        weather: Some(SeaWeather::Fog),
        weight: 1.2,
    },
    LegendaryFish {
        species: "abyss_king",
        name: "Abyss King",
        item_id: "common.items.ocean.dive_finds.legendary_abyss_king",
        zone: "deep",
        min_depth: 30.0,
        level_req: 7,
        weather: Some(SeaWeather::Storm),
        weight: 1.0,
    },
    LegendaryFish {
        species: "tide_oracle",
        name: "Tide Oracle",
        item_id: "common.items.ocean.dive_finds.legendary_tide_oracle",
        zone: "temperate",
        min_depth: 6.0,
        level_req: 9,
        weather: Some(SeaWeather::Clear),
        weight: 0.9,
    },
];

pub fn is_legendary_species(species: &str) -> bool {
    LEGENDARY_FISH.iter().any(|l| l.species == species)
}

pub fn legendary_by_species(species: &str) -> Option<&'static LegendaryFish> {
    LEGENDARY_FISH.iter().find(|l| l.species == species)
}

/// Catch table with skill gating, rod and bait reads. The base
/// `ocean_fishing::catch_table` remains the level-1 table for old callers.
pub fn skill_catch_table(
    ctx: CatchContext,
    skill: FishingSkill,
    rod: RodTier,
    bait: BaitKind,
) -> Vec<CatchEntry> {
    let mut table = ocean_fishing::catch_table(ctx);
    for entry in &mut table {
        if !skill.rare_unlocked(entry.rarity) {
            entry.weight = 0.0;
            continue;
        }
        let rare = matches!(entry.rarity, FishRarity::Rare | FishRarity::Epic);
        if rare {
            entry.weight *= rod.rare_bonus();
        }
        entry.weight *= bait.rarity_multiplier(entry.rarity);
        if matches!(bait, BaitKind::Glow) && entry.deep_only {
            entry.weight *= 1.4;
        }
    }
    table.retain(|e| e.weight > 0.0);
    if rod.legendary_bonus() > 0.0 {
        for fish in LEGENDARY_FISH {
            if skill.level < fish.level_req
                || ctx.zone != fish.zone
                || ctx.depth < fish.min_depth
                || fish.weather.is_some_and(|w| w != ctx.weather)
            {
                continue;
            }
            let weather_b = match ctx.weather {
                SeaWeather::Storm => 1.6,
                SeaWeather::Rain => 1.2,
                SeaWeather::Fog => 1.2,
                SeaWeather::Clear => 0.9,
            };
            let bait_b = match bait {
                BaitKind::Storm => 1.7,
                BaitKind::Glow => 1.25,
                BaitKind::Worm => 0.8,
                BaitKind::None => 1.0,
            };
            table.push(CatchEntry {
                item_id: fish.item_id.to_owned(),
                species: fish.species.to_owned(),
                weight: fish.weight * rod.legendary_bonus() * weather_b * bait_b,
                rarity: FishRarity::Epic,
                deep_only: ctx.depth >= 22.0,
            });
        }
    }
    table
}

pub fn roll_skill_catch(
    ctx: CatchContext,
    skill: FishingSkill,
    rod: RodTier,
    bait: BaitKind,
    roll: f32,
) -> Option<CatchEntry> {
    let table = skill_catch_table(ctx, skill, rod, bait);
    let total = CatchEntry::total_weight(&table);
    if total <= 0.0 {
        return None;
    }
    let mut target = roll.clamp(0.0, 0.9999) * total;
    for entry in table {
        if target < entry.weight {
            return Some(entry);
        }
        target -= entry.weight;
    }
    None
}

/// True when the roll hits a legendary species (used for tests and feedback).
pub fn legendary_roll_unlocked(
    ctx: CatchContext,
    skill: FishingSkill,
    rod: RodTier,
    bait: BaitKind,
) -> bool {
    skill_catch_table(ctx, skill, rod, bait)
        .iter()
        .any(|e| is_legendary_species(&e.species))
}

// ---------------------------------------------------------------------------
// Fishing village life: dialogue, daily prices, boat sale, quests, raid
// ---------------------------------------------------------------------------

pub fn worker_dialogue(village_index: usize, job: CoastalJob, day: u32) -> String {
    let village = ocean_villages::villages()
        .get(village_index)
        .map(|v| v.name.as_str())
        .unwrap_or("the village");
    let lines: [&str; 3] = match job {
        CoastalJob::Fisher => [
            "The tide is turning. Cast deep when the wind drops.",
            "I hooked something huge last night. It bit through my line.",
            "Moon bait works better after dark, or so the old sailors say.",
        ],
        CoastalJob::NetMender => [
            "Bring me a torn net and I will mend it before the next squall.",
            "A strong net is worth more than a fast boat in a storm.",
            "Check your knots. The sea always tests them.",
        ],
        CoastalJob::Fishmonger => [
            "Prices change every day. Bring me the freshest catch.",
            "The market pays well for rare fish today.",
            "Cook your catch if you want to keep it. I buy raw fish only.",
        ],
        CoastalJob::Dockhand => [
            "Mind the mooring line when the tide rises.",
            "The village boat is for sale if you have the coin.",
            "A red sky means a storm is coming. Read the clouds.",
        ],
        CoastalJob::LighthouseKeeper => [
            "I keep the lamp lit for boats that lose their way.",
            "Fog hides the rocks, and strange lights dance in it.",
            "When the sky turns green-grey, get off the water.",
        ],
    };
    let idx = (day as usize + village_index + job as usize) % lines.len();
    format!("{} ({}) at {}: {}", job.label(), village, village, lines[idx])
}

/// Multiplier for a village's daily catch price (0.75 .. 1.50).
pub fn daily_price_multiplier(village_index: usize, item_id: &str, day: u32) -> f32 {
    let seed = hash_str(item_id)
        ^ (village_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (day as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let n = (seed >> 32) as u32 % 100;
    0.75 + n as f32 * 0.0075
}

pub fn daily_catch_price(village_index: usize, item_id: &str, day: u32) -> Option<u32> {
    let base = ocean_villages::buy_price_for_village(village_index, item_id)?;
    let mult = daily_price_multiplier(village_index, item_id, day);
    Some(((base as f32) * mult).round().max(1.0) as u32)
}

pub fn daily_price_report(village_index: usize, day: u32) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for def in crate::fishing::all_fish() {
        if def.water != crate::fishing::WaterKind::Sea {
            continue;
        }
        let item = crate::fishing::fish_item_id(&def.id, false);
        if let Some(price) = daily_catch_price(village_index, &item, day) {
            out.push((def.id.clone(), price));
        }
    }
    for fish in LEGENDARY_FISH {
        if let Some(price) = daily_catch_price(village_index, fish.item_id, day) {
            out.push((fish.species.to_owned(), price));
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out.truncate(5);
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoatOffer {
    pub village_index: usize,
    pub item_id: &'static str,
    pub price_coins: u32,
    pub day: u32,
}

pub const BOAT_ITEM_ID: &str = "common.items.ocean.boats.fishing_boat";
pub const COIN_ITEM_ID: &str = "common.items.utility.coins";

pub fn village_boat_offer(village_index: usize, day: u32) -> Option<BoatOffer> {
    if village_index >= ocean_villages::VILLAGE_COUNT {
        return None;
    }
    let base = 90 + (village_index as u32 % 3) * 15;
    let price = base + (day % 5) * 4;
    Some(BoatOffer {
        village_index,
        item_id: BOAT_ITEM_ID,
        price_coins: price,
        day,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestDef {
    pub id: &'static str,
    pub village_index: usize,
    pub title: &'static str,
    pub goal_item: &'static str,
    pub goal_count: u32,
    pub reward_coins: u32,
    pub reward_item: Option<(&'static str, u32)>,
}

pub const VILLAGE_QUESTS: [QuestDef; 3] = [
    QuestDef {
        id: "saltmere_first_haul",
        village_index: 0,
        title: "First Haul for Saltmere",
        goal_item: "common.items.food.fish.sea_sprat",
        goal_count: 2,
        reward_coins: 40,
        reward_item: Some(("common.items.ocean.bait.worm_bait", 2)),
    },
    QuestDef {
        id: "coralreach_reef_order",
        village_index: 1,
        title: "Reef Order for Coralreach",
        goal_item: "common.items.food.fish.coral_grouper",
        goal_count: 2,
        reward_coins: 70,
        reward_item: Some(("common.items.ocean.bait.glow_bait", 2)),
    },
    QuestDef {
        id: "frostquay_storm_contract",
        village_index: 2,
        title: "Storm Contract for Frostquay",
        goal_item: "common.items.food.fish.storm_marlin",
        goal_count: 1,
        reward_coins: 120,
        reward_item: Some(("common.items.ocean.tools.rod_reinforced", 1)),
    },
];

pub fn quest_def(stage: usize) -> Option<&'static QuestDef> { VILLAGE_QUESTS.get(stage) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestOutcome {
    /// Player still needs to deliver the goal items.
    InProgress { have: u32, need: u32 },
    /// Goal delivered; stage advanced. `finished` is true after the last quest.
    Completed { stage: usize, finished: bool, reward_coins: u32 },
}

pub fn turn_in_quest(
    stage: usize,
    item_count: impl Fn(&str) -> u32,
) -> Result<QuestOutcome, &'static str> {
    let Some(q) = quest_def(stage) else {
        return Err("all village quests are complete");
    };
    let have = item_count(q.goal_item);
    if have < q.goal_count {
        return Ok(QuestOutcome::InProgress { have, need: q.goal_count });
    }
    let next_stage = stage + 1;
    Ok(QuestOutcome::Completed {
        stage: next_stage,
        finished: next_stage >= VILLAGE_QUESTS.len(),
        reward_coins: q.reward_coins,
    })
}

/// One village is raided on odd days. Frostquay is the front-line village.
pub const RAID_VILLAGE_INDEX: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaidInfo {
    pub village_index: usize,
    pub day: u32,
    pub wave: u32,
    pub hits_needed: u32,
    pub reward_coins: u32,
}

pub fn raid_for_day(day: u32) -> Option<RaidInfo> {
    if day % 2 == 1 {
        Some(RaidInfo {
            village_index: RAID_VILLAGE_INDEX,
            day,
            wave: 1 + (day / 2) % 3,
            hits_needed: 3,
            reward_coins: 60 + (day / 2) as u32 % 4 * 20,
        })
    } else {
        None
    }
}

/// Apply one defensive action during a raid. Returns `(hits, defended)`.
pub fn defend_raid(raid: &RaidInfo, hits: u32) -> (u32, bool) {
    let next = hits.saturating_add(1);
    (next, next >= raid.hits_needed)
}

// ---------------------------------------------------------------------------
// Sea dangers: whirlpools, fog banks, ghost lights, sirens, reefs, storm cycle
// ---------------------------------------------------------------------------

fn hash_str(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn hash2(x: i32, y: i32, salt: u64) -> u64 {
    let mut h = (x as i64 as u64).wrapping_mul(0x9E3779B97F4A7C15)
        ^ (y as i64 as u64).wrapping_mul(0xC2B2AE3D27D4EB4F)
        ^ salt;
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58476D1CE4E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D049BB133111EB);
    h ^ (h >> 31)
}

pub const WHIRLPOOL_CELL: f32 = 240.0;
pub const WHIRLPOOL_RADIUS: f32 = 15.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whirlpool {
    pub center: Vec2<f32>,
    pub radius: f32,
    pub strength: f32,
}

/// Deterministic whirlpool for a sea area. About one in three cells has one.
pub fn whirlpool_at(pos: Vec2<f32>, time: f32) -> Option<Whirlpool> {
    let cx = (pos.x / WHIRLPOOL_CELL).floor() as i32;
    let cy = (pos.y / WHIRLPOOL_CELL).floor() as i32;
    let h = hash2(cx, cy, 0x77171_u64);
    if h % 3 != 0 {
        return None;
    }
    let ox = 0.25 + ((h >> 8) % 50) as f32 / 100.0;
    let oy = 0.25 + ((h >> 16) % 50) as f32 / 100.0;
    let drift = Vec2::new((time * 0.05).sin(), (time * 0.04).cos()) * 3.0;
    let center = Vec2::new(
        (cx as f32 + ox) * WHIRLPOOL_CELL,
        (cy as f32 + oy) * WHIRLPOOL_CELL,
    ) + drift;
    let radius = WHIRLPOOL_RADIUS + ((h >> 24) % 6) as f32;
    Some(Whirlpool { center, radius, strength: 1.0 })
}

/// Drag vector for a boat or swimmer inside a whirlpool. It pulls inward and
/// spins the target around the center.
pub fn whirlpool_drag(pos: Vec3<f32>, time: f32) -> Vec3<f32> {
    let p = Vec2::new(pos.x, pos.y);
    let Some(wp) = whirlpool_at(p, time) else {
        return Vec3::zero();
    };
    let rel = wp.center - p;
    let dist = rel.magnitude();
    if dist > wp.radius || dist < 0.1 {
        return Vec3::zero();
    }
    let t = 1.0 - dist / wp.radius;
    let inward = rel / dist;
    let tangent = Vec2::new(-inward.y, inward.x);
    let pull = inward * 4.5 * t + tangent * 3.5 * t;
    Vec3::new(pull.x, pull.y, 0.0) * wp.strength
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogBank {
    pub center: Vec2<f32>,
    pub radius: f32,
    pub density: f32,
}

pub const FOG_CELL: f32 = 190.0;
pub const FOG_RADIUS: f32 = 58.0;

/// Deterministic fog bank. About one in four cells is foggy.
pub fn fog_bank_at(pos: Vec2<f32>, time: f32) -> Option<FogBank> {
    let cx = (pos.x / FOG_CELL).floor() as i32;
    let cy = (pos.y / FOG_CELL).floor() as i32;
    let h = hash2(cx, cy, 0xF06001_u64);
    if h % 4 != 0 {
        return None;
    }
    let ox = 0.3 + ((h >> 8) % 40) as f32 / 100.0;
    let oy = 0.3 + ((h >> 16) % 40) as f32 / 100.0;
    let drift = Vec2::new((time * 0.03).sin(), (time * 0.025).cos()) * 8.0;
    let center = Vec2::new(
        (cx as f32 + ox) * FOG_CELL,
        (cy as f32 + oy) * FOG_CELL,
    ) + drift;
    let r = FOG_RADIUS + ((h >> 24) % 22) as f32;
    let dist = (pos - center).magnitude();
    if dist > r {
        return None;
    }
    Some(FogBank {
        center,
        radius: r,
        density: (1.0 - dist / r).clamp(0.0, 1.0),
    })
}

/// Ghost lights that dance inside a fog bank. They are visual-only lures but
/// give the crew a warning that the fog is unnatural.
pub fn ghost_lights(bank: &FogBank, time: f32) -> Vec<Vec3<f32>> {
    (0..3)
        .map(|i| {
            let a = time * 0.4 + i as f32 * 2.1;
            let r = bank.radius * (0.25 + 0.1 * i as f32);
            Vec3::new(
                bank.center.x + a.cos() * r,
                bank.center.y + a.sin() * r,
                (time * 0.5 + i as f32).sin() * 2.5 + 2.0,
            )
        })
        .collect()
}

/// Siren song lure near dangerous salt water. Returns the lure direction and
/// the strength `0..1`.
pub fn siren_lure(pos: Vec3<f32>, time: f32) -> Option<(Vec2<f32>, f32)> {
    let cx = (pos.x / 320.0).floor() as i32;
    let cy = (pos.y / 320.0).floor() as i32;
    let h = hash2(cx, cy, 0x51AE4_u64);
    if h % 5 != 0 {
        return None;
    }
    let center = Vec2::new(
        (cx as f32 + 0.5 + ((h >> 8) % 30) as f32 / 100.0) * 320.0,
        (cy as f32 + 0.5 + ((h >> 16) % 30) as f32 / 100.0) * 320.0,
    );
    let p = Vec2::new(pos.x, pos.y);
    let rel = p - center;
    let dist = rel.magnitude();
    if dist > 70.0 || dist < 1.0 {
        return None;
    }
    let strength = (1.0 - dist / 70.0).clamp(0.0, 1.0);
    let dir = Vec2::new(
        (time * 0.2 + cx as f32).sin(),
        (time * 0.2 + cy as f32).cos(),
    )
    .normalized();
    Some((dir, strength))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SirenResistState {
    pub resisted_for: f32,
    pub resisted: bool,
}

/// Tick siren resistance. While the player resists, the lure is cancelled;
/// holding resist for 4 seconds ends the song.
pub fn step_siren_resist(state: &mut SirenResistState, resisting: bool, dt: f32) -> bool {
    if resisting {
        state.resisted_for += dt.max(0.0);
        state.resisted = true;
    } else {
        state.resisted_for = (state.resisted_for - dt.max(0.0) * 0.5).max(0.0);
        state.resisted = false;
    }
    state.resisted_for >= 4.0
}

/// Lure velocity applied to a crew or boat for one step. Resisting cancels it.
pub fn apply_siren_lure(lure: Vec2<f32>, strength: f32, resisting: bool, dt: f32) -> Vec3<f32> {
    if resisting {
        return Vec3::zero();
    }
    Vec3::new(lure.x, lure.y, 0.0) * (strength * 5.0 * dt.max(0.0))
}

/// Hull damage for hitting a reef at `speed` blocks per second. Slow contact
/// is safe; fast contact hurts the hull.
pub fn reef_collision_damage(speed: f32) -> f32 {
    if speed <= 2.5 {
        0.0
    } else {
        ((speed - 2.5) * 9.0).min(45.0)
    }
}

pub const STORM_CYCLE_SECONDS: f32 = 480.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StormForecast {
    pub weather: SeaWeather,
    pub intensity: f32,
    pub seconds_left: f32,
    pub seconds_to_storm: Option<f32>,
    pub sky_hint: &'static str,
}

/// Deterministic storm cycle a sailor can read from the sky. The cycle is
/// Clear -> Fog -> Rain -> Storm -> Clear, each phase 120 seconds.
pub fn storm_forecast(time: f32) -> StormForecast {
    let t = time.rem_euclid(STORM_CYCLE_SECONDS);
    let phase_len = STORM_CYCLE_SECONDS / 4.0;
    let phase = (t / phase_len).floor() as u32 % 4;
    let left = phase_len - (t % phase_len);
    let (weather, intensity, sky_hint) = match phase {
        0 => (SeaWeather::Clear, 0.25, "Clear blue sky; calm sea ahead."),
        1 => (SeaWeather::Fog, 0.45, "Grey haze on the horizon; a fog bank is forming."),
        2 => (SeaWeather::Rain, 0.65, "Dark clouds and rain squalls; storm is close."),
        _ => (SeaWeather::Storm, 0.95, "Green-grey sky and whitecaps; storm is here."),
    };
    let seconds_to_storm = if phase == 3 {
        Some(0.0)
    } else {
        Some(left + (3 - phase) as f32 * phase_len)
    };
    StormForecast { weather, intensity, seconds_left: left, seconds_to_storm, sky_hint }
}

// ---------------------------------------------------------------------------
// Underwater caves and buried treasure maps
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CaveKind {
    SunkenGrotto,
    VolcanicTube,
    FrozenCavern,
}

impl CaveKind {
    pub const ALL: [Self; 3] = [Self::SunkenGrotto, Self::VolcanicTube, Self::FrozenCavern];

    pub const fn id(self) -> &'static str {
        match self {
            Self::SunkenGrotto => "sunken_grotto",
            Self::VolcanicTube => "volcanic_tube",
            Self::FrozenCavern => "frozen_cavern",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::SunkenGrotto => "Sunken Grotto",
            Self::VolcanicTube => "Volcanic Tube",
            Self::FrozenCavern => "Frozen Cavern",
        }
    }

    pub const fn min_depth(self) -> f32 {
        match self {
            Self::SunkenGrotto => 14.0,
            Self::VolcanicTube => 26.0,
            Self::FrozenCavern => 18.0,
        }
    }

    pub const fn zone(self) -> &'static str {
        match self {
            Self::SunkenGrotto => "tropical_reef",
            Self::VolcanicTube => "deep",
            Self::FrozenCavern => "polar",
        }
    }

    pub const fn life(self) -> &'static [&'static str] {
        match self {
            Self::SunkenGrotto => &["brain_coral", "tube_coral", "clown_reef_fish", "parrot_wrasse"],
            Self::VolcanicTube => &["vent_worm", "blind_fish", "abyss_stalker", "lantern_angler"],
            Self::FrozenCavern => &["ice_cod", "frost_capelin", "sea_urchin", "moon_jellyfish"],
        }
    }

    pub const fn ores(self) -> &'static [&'static str] {
        match self {
            Self::SunkenGrotto => &["common.items.ocean.blocks.abyssal_ore", "common.items.ocean.drops.crab_shell"],
            Self::VolcanicTube => &["common.items.ocean.blocks.abyssal_ore", "common.items.ocean.blocks.brine_crystal_ore"],
            Self::FrozenCavern => &["common.items.ocean.blocks.brine_crystal_ore", "common.items.ocean.drops.clam_pearl"],
        }
    }

    pub const fn loot_table(self) -> &'static str {
        match self {
            Self::SunkenGrotto => "common.loot_tables.ocean.caves.sunken_grotto",
            Self::VolcanicTube => "common.loot_tables.ocean.caves.volcanic_tube",
            Self::FrozenCavern => "common.loot_tables.ocean.caves.frozen_cavern",
        }
    }

    pub const fn blocks(self) -> &'static [&'static str] {
        match self {
            Self::SunkenGrotto => &["reef_rock", "brain_coral_block", "abyssal_ore"],
            Self::VolcanicTube => &["reef_rock", "abyssal_ore", "brine_crystal_ore"],
            Self::FrozenCavern => &["reef_rock", "brine_crystal_ore", "seagrass_clump"],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaveSite {
    pub kind: CaveKind,
    pub chunk: Vec2<i32>,
    pub center: Vec3<i32>,
    pub entrance: Vec3<i32>,
    pub chest_pos: Vec3<i32>,
    pub ore_veins: Vec<Vec3<i32>>,
    pub life_spawns: Vec<(&'static str, Vec3<i32>)>,
    pub radius: i32,
}

/// Deterministic cave site for a sea chunk and its depth/temperature.
pub fn cave_for_chunk(chunk: Vec2<i32>, depth: f32, temp: f32) -> Option<CaveKind> {
    let h = hash2(chunk.x, chunk.y, 0xCA7E_u64);
    if depth < 14.0 || h % 5 != 0 {
        return None;
    }
    if temp < -0.25 && depth >= CaveKind::FrozenCavern.min_depth() {
        Some(CaveKind::FrozenCavern)
    } else if depth >= CaveKind::VolcanicTube.min_depth() {
        Some(CaveKind::VolcanicTube)
    } else if depth >= CaveKind::SunkenGrotto.min_depth() && h % 2 == 0 {
        Some(CaveKind::SunkenGrotto)
    } else {
        None
    }
}

pub fn cave_site(kind: CaveKind, chunk: Vec2<i32>, floor_z: i32) -> CaveSite {
    let h = hash2(chunk.x, chunk.y, 0x51E_u64 ^ kind as u64);
    let center = Vec3::new(
        chunk.x * 32 + 16 + (h % 5) as i32 - 2,
        chunk.y * 32 + 16 + ((h >> 8) % 5) as i32 - 2,
        floor_z,
    );
    let entrance = center + Vec3::new(0, 0, 3);
    let chest_pos = center + Vec3::new(((h >> 16) % 7) as i32 - 3, ((h >> 24) % 7) as i32 - 3, 1);
    let ore_veins = (0..3)
        .map(|i| center + Vec3::new(((h >> (i * 7)) % 15) as i32 - 7, ((h >> (i * 11 + 3)) % 15) as i32 - 7, -2))
        .collect();
    let life_spawns = kind
        .life()
        .iter()
        .enumerate()
        .map(|(i, id)| {
            (
                *id,
                center
                    + Vec3::new(
                        ((h >> (i * 5 + 1)) % 17) as i32 - 8,
                        ((h >> (i * 9 + 2)) % 17) as i32 - 8,
                        1,
                    ),
            )
        })
        .collect();
    CaveSite { kind, chunk, center, entrance, chest_pos, ore_veins, life_spawns, radius: 12 }
}

/// Find the nearest cave chunk around a world position (search 5x5 chunks).
pub fn nearest_cave(pos: Vec3<f32>, depth: f32, temp: f32) -> Option<CaveSite> {
    let base = Vec2::new((pos.x / 32.0).floor() as i32, (pos.y / 32.0).floor() as i32);
    let mut best: Option<(f32, CaveSite)> = None;
    for dx in -2..=2 {
        for dy in -2..=2 {
            let chunk = base + Vec2::new(dx, dy);
            let Some(kind) = cave_for_chunk(chunk, depth, temp) else {
                continue;
            };
            let floor_z = pos.z.floor() as i32 - depth.max(1.0) as i32;
            let site = cave_site(kind, chunk, floor_z);
            let dist = Vec2::new(
                site.center.x as f32 - pos.x,
                site.center.y as f32 - pos.y,
            )
            .magnitude();
            if best.as_ref().is_none_or(|(bd, _)| dist < *bd) {
                best = Some((dist, site));
            }
        }
    }
    best.map(|(_, site)| site)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreasureSpot {
    pub seed: u64,
    pub origin: Vec3<i32>,
    pub offset: Vec3<i32>,
}

impl TreasureSpot {
    /// Build a buried treasure spot near an origin (within ~90 blocks).
    pub fn new(seed: u64, origin: Vec3<f32>) -> Self {
        let h = hash2((seed & 0xFFFF) as i32, (seed >> 16) as i32, 0x7EA5_u64);
        let dx = ((h % 160) as i32) - 80;
        let dy = (((h >> 16) % 160) as i32) - 80;
        Self {
            seed,
            origin: origin.map(|e| e.floor() as i32),
            offset: Vec3::new(dx, dy, 0),
        }
    }

    pub fn dig_pos(&self) -> Vec3<i32> { self.origin + self.offset }

    pub fn clue(&self) -> String {
        let dx = self.offset.x;
        let dy = self.offset.y;
        let ns = if dy >= 0 { "north" } else { "south" };
        let ew = if dx >= 0 { "east" } else { "west" };
        format!(
            "The map shows a dig spot {} blocks {}, {} blocks {} of here.",
            dy.abs(), ns, dx.abs(), ew
        )
    }
}

/// Loot from a buried treasure chest, deterministic per map seed.
pub fn treasure_loot(seed: u64) -> Vec<(&'static str, u32)> {
    let h = hash2((seed & 0xFFFF) as i32, (seed >> 16) as i32, 0x7007_u64);
    let mut loot = vec![
        ("common.items.utility.coins", 40 + (h % 60) as u32),
        ("common.items.ocean.dive_finds.ancient_coin", 1 + (h % 2) as u32),
    ];
    if h % 3 == 0 {
        loot.push(("common.items.ocean.tools.treasure_map", 1));
    }
    if h % 5 == 0 {
        loot.push(("common.items.ocean.dive_finds.siren_pearl", 1));
    }
    loot
}

pub fn content_errors() -> Vec<String> {
    let mut errors = Vec::new();
    // Skill items and legendary catches exist as assets.
    let repo = crate::ocean_life::repo_path;
    for id in RodTier::ALL
        .iter()
        .map(|r| r.item_id())
        .chain(BaitKind::ALL.iter().filter_map(|b| b.item_id()))
        .chain(["common.items.ocean.tools.treasure_map"])
        .chain(LEGENDARY_FISH.iter().map(|l| l.item_id))
    {
        let rel = id
            .strip_prefix("common.items.")
            .map(|p| format!("assets/common/items/{}.ron", p.replace('.', "/")));
        if rel.as_ref().is_some_and(|rel| !repo(rel).is_file()) {
            errors.push(format!("missing depth item asset: {id}"));
        }
    }
    for fish in LEGENDARY_FISH {
        if crate::ocean_life::life_def(fish.species).is_none() {
            errors.push(format!("legendary fish {} needs an ocean life entry", fish.species));
        }
    }
    // Quests reference real items.
    for q in VILLAGE_QUESTS {
        for id in [q.goal_item]
            .into_iter()
            .chain(q.reward_item.map(|(id, _)| id))
        {
            let rel = format!("assets/common/items/{}.ron", id.strip_prefix("common.items.").unwrap_or(id).replace('.', "/"));
            if !repo(&rel).is_file() {
                errors.push(format!("quest {} references missing item {}", q.id, id));
            }
        }
    }
    // Cave kinds have distinct life, ore, loot and blocks.
    let mut seen_life = HashSet::new();
    let mut seen_loot = HashSet::new();
    for kind in CaveKind::ALL {
        if !seen_loot.insert(kind.loot_table()) {
            errors.push(format!("cave {} reuses loot table", kind.id()));
        }
        let loot_rel = format!(
            "assets/common/loot_tables/{}.ron",
            kind.loot_table().strip_prefix("common.loot_tables.").unwrap_or(kind.loot_table()).replace('.', "/")
        );
        if !repo(&loot_rel).is_file() {
            errors.push(format!("cave {} loot table missing: {loot_rel}", kind.id()));
        }
        for id in kind.life() {
            if crate::ocean_life::life_def(id).is_none() {
                errors.push(format!("cave {} life id {id} missing", kind.id()));
            }
            if !seen_life.insert(*id) {
                errors.push(format!("cave life {id} is reused across caves"));
            }
        }
        for ore in kind.ores() {
            let rel = format!("assets/common/items/{}.ron", ore.strip_prefix("common.items.").unwrap_or(ore).replace('.', "/"));
            if !repo(&rel).is_file() {
                errors.push(format!("cave {} ore item missing: {ore}", kind.id()));
            }
        }
        for block in kind.blocks() {
            if crate::ocean::block_for_id(block).is_none() {
                errors.push(format!("cave {} block missing: {block}", kind.id()));
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocean_fishing::CatchContext;

    fn ctx(zone: &'static str, depth: f32, weather: SeaWeather) -> CatchContext {
        CatchContext { zone, depth, weather, weather_intensity: 0.7, tide: 0.0 }
    }

    #[test]
    fn rods_bait_and_levels_unlock_legendary_fish_into_trophy_record() {
        let mut skill = FishingSkill::default();
        assert!(!skill.rare_unlocked(FishRarity::Rare));
        // Level 1 + basic rod has no legendary fish.
        assert!(!legendary_roll_unlocked(
            ctx("tropical_reef", 6.0, SeaWeather::Rain),
            skill,
            RodTier::Basic,
            BaitKind::None,
        ));
        // A high level with a legendary rod and storm bait can roll legendaries.
        skill.level = 9;
        let c = ctx("deep", 34.0, SeaWeather::Storm);
        assert!(legendary_roll_unlocked(c, skill, RodTier::Legendary, BaitKind::Storm));
        let table = skill_catch_table(c, skill, RodTier::Legendary, BaitKind::Storm);
        assert!(table.iter().any(|e| e.species == "abyss_king"));
        assert!(table.iter().all(|e| skill.rare_unlocked(e.rarity)));
        // Bait changes the table weights.
        let worm = skill_catch_table(c, skill, RodTier::Legendary, BaitKind::Worm);
        let glow = skill_catch_table(c, skill, RodTier::Legendary, BaitKind::Glow);
        let w = |t: &[CatchEntry], s: &str| t.iter().find(|e| e.species == s).map(|e| e.weight).unwrap_or(0.0);
        assert!(w(&glow, "abyss_stalker") > w(&worm, "abyss_stalker"));
        // Legendary catches always go to the trophy book.
        let abyss = table.iter().find(|e| e.species == "abyss_king").expect("abyss king");
        let catch = ocean_fishing::make_catch(abyss, 0.2);
        assert!(catch.trophy);
        let mut book = ocean_fishing::TrophyBook::new();
        assert!(book.record(&catch));
        assert!(book.best("abyss_king").is_some());
        let mut gain = FishingSkill::default();
        let levels = gain.add_xp(catch_xp(&catch));
        assert!(gain.level > 1 || levels == 0);
        assert!(FishingSkill::default().add_xp(1000) >= 1);
        assert_eq!(FishingSkill { level: 10, xp: 0 }.level, MAX_FISHING_LEVEL);
    }

    #[test]
    fn village_life_has_dialogue_daily_prices_boat_offer_quests_and_raid() {
        for i in 0..ocean_villages::VILLAGE_COUNT {
            for job in CoastalJob::ALL {
                let a = worker_dialogue(i, job, 1);
                assert!(a.contains(job.label()));
                assert!(a.len() > 20);
            }
        }
        let item = "common.items.food.fish.sea_sprat";
        let p0 = daily_catch_price(0, item, 1).expect("price");
        let p1 = daily_price_multiplier(0, item, 1);
        let p2 = daily_price_multiplier(0, item, 2);
        assert_ne!(p1, p2, "daily price changes with the day");
        assert!(p0 >= 1);
        let report = daily_price_report(0, 1);
        assert!(!report.is_empty() && report.len() <= 5);
        let offer = village_boat_offer(0, 1).expect("boat offer");
        assert_eq!(offer.item_id, BOAT_ITEM_ID);
        assert!(offer.price_coins >= 90);
        assert!(village_boat_offer(99, 1).is_none());
        // Three chained quests with real goals and rewards.
        assert_eq!(VILLAGE_QUESTS.len(), 3);
        for (i, q) in VILLAGE_QUESTS.iter().enumerate() {
            assert_eq!(q.village_index, i);
            let none = turn_in_quest(i, |_| 0).unwrap();
            assert!(matches!(none, QuestOutcome::InProgress { .. }));
            let done = turn_in_quest(i, |_| 10).unwrap();
            assert!(matches!(done, QuestOutcome::Completed { stage, .. } if stage == i + 1));
        }
        assert!(turn_in_quest(3, |_| 10).is_err());
        // Raid on odd days at the same village, defended with three actions.
        assert!(raid_for_day(2).is_none());
        let raid = raid_for_day(1).expect("raid");
        assert_eq!(raid.village_index, RAID_VILLAGE_INDEX);
        let (hits, done) = defend_raid(&raid, 2);
        assert_eq!(hits, 3);
        assert!(done);
        assert!(content_errors().is_empty(), "depth content errors: {:#?}", content_errors());
    }

    #[test]
    fn sea_dangers_drag_lure_collide_and_forecast() {
        // Find a deterministic whirlpool and verify inward/tangent drag.
        let mut wp = None;
        'outer: for cx in 0..30 {
            for cy in 0..30 {
                let p = Vec2::new(cx as f32 * 80.0, cy as f32 * 80.0);
                if let Some(w) = whirlpool_at(p, 0.0) {
                    wp = Some(w);
                    break 'outer;
                }
            }
        }
        let wp = wp.expect("whirlpool");
        let edge = wp.center + Vec2::new(wp.radius * 0.5, 0.0);
        let drag = whirlpool_drag(Vec3::new(edge.x, edge.y, 1.0), 0.0);
        assert!(drag.x < 0.0, "whirlpool pulls inward");
        assert!(drag.y.abs() > 0.0, "whirlpool spins the target");
        assert_eq!(whirlpool_drag(Vec3::new(wp.center.x + 1000.0, wp.center.y + 1000.0, 1.0), 0.0), Vec3::zero());

        // Find a fog bank; ghost lights move over time.
        let mut fog = None;
        'fog: for cx in 0..30 {
            for cy in 0..30 {
                let p = Vec2::new(cx as f32 * 70.0, cy as f32 * 70.0);
                if let Some(b) = fog_bank_at(p, 0.0) {
                    fog = Some(b);
                    break 'fog;
                }
            }
        }
        let fog = fog.expect("fog bank");
        let lights_a = ghost_lights(&fog, 0.0);
        let lights_b = ghost_lights(&fog, 1.0);
        assert_eq!(lights_a.len(), 3);
        assert_ne!(lights_a, lights_b);

        // Siren lures when not resisted; resisting cancels the push.
        let mut siren = None;
        'siren: for cx in 0..40 {
            for cy in 0..40 {
                let p = Vec3::new(cx as f32 * 100.0, cy as f32 * 100.0, 0.0);
                if let Some((dir, strength)) = siren_lure(p, 0.0) {
                    siren = Some((dir, strength));
                    break 'siren;
                }
            }
        }
        let (dir, strength) = siren.expect("siren");
        assert_eq!(apply_siren_lure(dir, strength, true, 1.0), Vec3::zero());
        assert!(apply_siren_lure(dir, strength, false, 1.0).magnitude() > 0.0);
        let mut resist = SirenResistState::default();
        for _ in 0..10 {
            step_siren_resist(&mut resist, true, 0.5);
        }
        assert!(step_siren_resist(&mut resist, true, 0.1));

        // Reef collision hurts only above safe speed.
        assert_eq!(reef_collision_damage(1.0), 0.0);
        assert!(reef_collision_damage(6.0) > 0.0);
        assert!(reef_collision_damage(11.0) > 20.0);

        // Storm cycle is readable and repeats.
        let clear = storm_forecast(10.0);
        let storm = storm_forecast(400.0);
        assert_eq!(clear.weather, SeaWeather::Clear);
        assert_eq!(storm.weather, SeaWeather::Storm);
        assert!(clear.sky_hint.contains("Clear"));
        assert!(storm.sky_hint.contains("storm"));
        assert!(clear.seconds_to_storm.unwrap() > 300.0);
        assert_eq!(storm_forecast(10.0 + STORM_CYCLE_SECONDS), clear);
    }

    #[test]
    fn underwater_caves_have_own_life_ore_loot_and_treasure_maps_find_chest() {
        let mut kinds = HashSet::new();
        for kind in CaveKind::ALL {
            kinds.insert(kind.id());
            let site = cave_site(kind, Vec2::new(3, -4), 60);
            assert_eq!(site.life_spawns.len(), kind.life().len());
            assert_eq!(site.ore_veins.len(), 3);
            assert!(!kind.life().is_empty());
            assert!(!kind.ores().is_empty());
            assert_ne!(site.center, site.chest_pos);
            assert!(crate::ocean::block_for_id(kind.blocks()[0]).is_some());
        }
        assert_eq!(kinds.len(), 3);
        let spot = TreasureSpot::new(42, Vec3::new(100.0, 200.0, 64.0));
        assert_eq!(spot.dig_pos(), spot.origin + spot.offset);
        assert!(spot.offset.x.abs() <= 80 && spot.offset.y.abs() <= 80);
        assert!(spot.clue().contains("blocks"));
        let loot = treasure_loot(42);
        assert!(loot.iter().any(|(id, _)| *id == "common.items.utility.coins"));
        assert!(treasure_loot(42) == loot);
        // Find a cave chunk deterministically.
        let mut found = false;
        for cx in 0..40 {
            for cy in 0..40 {
                if let Some(kind) = cave_for_chunk(Vec2::new(cx, cy), 30.0, 0.1) {
                    found = true;
                    assert!(kind.min_depth() <= 30.0);
                }
            }
        }
        assert!(found, "deep chunks should produce underwater caves");
        assert!(content_errors().is_empty(), "depth content errors: {:#?}", content_errors());
    }
}
