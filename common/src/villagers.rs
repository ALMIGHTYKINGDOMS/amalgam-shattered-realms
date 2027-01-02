//! The people of overworld places: rosters, jobs, homes, day schedules, voice
//! lines, local trade goods and guard target choice.
//!
//! The server turns each planned villager into a real NPC entity when a player
//! comes near. The plan is deterministic from the place, so a saved roster and
//! a freshly generated world agree.

use crate::trade::{Good, SitePrices};
use hashbrown::HashMap;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use vek::{Vec2, Vec3};

/// How many villager jobs exist and the order used to fill a settlement.
pub const VILLAGER_JOBS: [VillagerJob; 12] = [
    VillagerJob::Farmer,
    VillagerJob::Blacksmith,
    VillagerJob::Guard,
    VillagerJob::Merchant,
    VillagerJob::Innkeeper,
    VillagerJob::Baker,
    VillagerJob::Butcher,
    VillagerJob::Woodcutter,
    VillagerJob::Miner,
    VillagerJob::TownCrier,
    VillagerJob::Priest,
    VillagerJob::Fisherman,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VillagerJob {
    Farmer,
    Blacksmith,
    Baker,
    Butcher,
    Fisherman,
    Miner,
    Woodcutter,
    Guard,
    Merchant,
    Innkeeper,
    Priest,
    TownCrier,
    /// Tends the hearths, lamps and ovens of Hearthwake Reach.
    Hearthkeeper,
    /// The ruler of Hearthwake Capital. Only the capital roster has one.
    Ruler,
}

impl VillagerJob {
    pub const ALL: [Self; 12] = VILLAGER_JOBS;

    pub fn id(self) -> &'static str {
        match self {
            Self::Farmer => "farmer",
            Self::Blacksmith => "blacksmith",
            Self::Baker => "baker",
            Self::Butcher => "butcher",
            Self::Fisherman => "fisherman",
            Self::Miner => "miner",
            Self::Woodcutter => "woodcutter",
            Self::Guard => "guard",
            Self::Merchant => "merchant",
            Self::Innkeeper => "innkeeper",
            Self::Priest => "priest",
            Self::TownCrier => "town_crier",
            Self::Hearthkeeper => "hearthkeeper",
            Self::Ruler => "ruler",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Farmer => "Farmer",
            Self::Blacksmith => "Blacksmith",
            Self::Baker => "Baker",
            Self::Butcher => "Butcher",
            Self::Fisherman => "Fisherman",
            Self::Miner => "Miner",
            Self::Woodcutter => "Woodcutter",
            Self::Guard => "Guard",
            Self::Merchant => "Merchant",
            Self::Innkeeper => "Innkeeper",
            Self::Priest => "Priest",
            Self::TownCrier => "Town Crier",
            Self::Hearthkeeper => "Hearthkeeper",
            Self::Ruler => "Ruler",
        }
    }

    /// Job family used for the realm job list: gathering, crafting, town and
    /// trade services, or defence.
    pub fn category(self) -> JobCategory {
        match self {
            Self::Farmer | Self::Butcher | Self::Fisherman | Self::Miner
            | Self::Woodcutter => JobCategory::Gathering,
            Self::Blacksmith | Self::Baker => JobCategory::Crafting,
            Self::Innkeeper | Self::Priest | Self::TownCrier
            | Self::Hearthkeeper => JobCategory::TownService,
            Self::Merchant => JobCategory::Trade,
            Self::Guard | Self::Ruler => JobCategory::Defence,
        }
    }

    /// How far a worker walks around their work spot while on shift.
    pub fn work_loop_radius(self) -> f32 {
        match self {
            Self::Guard => 9.0,
            Self::Farmer | Self::Woodcutter | Self::Miner | Self::Fisherman => 3.6,
            Self::Blacksmith | Self::Baker | Self::Butcher | Self::Innkeeper
            | Self::Merchant | Self::Priest | Self::Hearthkeeper => 1.4,
            Self::TownCrier => 2.2,
            Self::Ruler => 1.0,
        }
    }

    /// Coins one work day puts into the Hearthwake realm economy.
    pub fn realm_wage(self) -> u64 {
        match self {
            Self::Farmer | Self::Woodcutter | Self::Fisherman | Self::Miner => 5,
            Self::Blacksmith | Self::Baker | Self::Butcher => 7,
            Self::Merchant | Self::Innkeeper => 8,
            Self::Guard => 6,
            Self::Priest | Self::Hearthkeeper => 4,
            Self::TownCrier => 3,
            Self::Ruler => 10,
        }
    }

    /// True when this worker buys cooked meals for a tavern or hearth kitchen.
    pub fn buys_cooked_meals(self) -> bool {
        matches!(self, Self::Innkeeper | Self::Baker | Self::Hearthkeeper)
    }

    /// Existing NPC loadout asset that gives this job its working clothes.
    pub fn loadout_asset(self) -> &'static str {
        match self {
            Self::Farmer | Self::Woodcutter => "common.loadout.village.farmer",
            Self::Blacksmith => "common.loadout.village.blacksmith",
            Self::Baker | Self::Innkeeper => "common.loadout.village.chef",
            Self::Butcher => "common.loadout.village.hunter",
            Self::Fisherman | Self::Miner => "common.loadout.village.mountaineer",
            Self::Guard => "common.loadout.village.guard",
            Self::Merchant => "common.loadout.village.merchant",
            Self::Priest => "common.loadout.village.alchemist",
            Self::TownCrier => "common.loadout.village.villager",
            Self::Hearthkeeper => "common.loadout.village.farmer",
            Self::Ruler => "common.loadout.village.guard",
        }
    }

    /// Loadout asset for this job. Hearthwake Reach jobs use their own realm
    /// loadouts with Hearthwake Reach armour, never an overworld villager copy.
    pub fn loadout_asset_for(self, realm: RealmStyle) -> &'static str {
        if realm != RealmStyle::Hearthwake {
            return self.loadout_asset();
        }
        match self {
            Self::Farmer | Self::Woodcutter => "common.loadout.hearthwake.farmer",
            Self::Blacksmith => "common.loadout.hearthwake.blacksmith",
            Self::Baker | Self::Innkeeper => "common.loadout.hearthwake.innkeeper",
            Self::Butcher => "common.loadout.hearthwake.butcher",
            Self::Fisherman => "common.loadout.hearthwake.fisher",
            Self::Miner => "common.loadout.hearthwake.miner",
            Self::Guard => "common.loadout.hearthwake.guard",
            Self::Merchant => "common.loadout.hearthwake.merchant",
            Self::Priest => "common.loadout.hearthwake.priest",
            Self::TownCrier => "common.loadout.hearthwake.crier",
            Self::Hearthkeeper => "common.loadout.hearthwake.hearthkeeper",
            Self::Ruler => "common.loadout.hearthwake.steward",
        }
    }

    /// What the villager says when the player talks to them.
    pub fn voice_line(self) -> &'static str {
        match self {
            Self::Farmer => "The crops are coming in well this season.",
            Self::Blacksmith => "Mind the sparks. My iron is strong and fairly priced.",
            Self::Baker => "Fresh bread from the oven! Warm and filling.",
            Self::Butcher => "Good cuts today. No leaner meat in the realm.",
            Self::Fisherman => "The tide is kind. The catch is fresh.",
            Self::Miner => "I dug this ore out of the hills myself.",
            Self::Woodcutter => "Good timber, cut straight and dry.",
            Self::Guard => "Keep the peace and no trouble will find you here.",
            Self::Merchant => "Fair goods, fair coin. Take a look at my wares.",
            Self::Innkeeper => "Rest your feet. A bed and a hot meal are ready.",
            Self::Priest => "May the light keep you on the road.",
            Self::TownCrier => "Hear the news of the realm!",
            Self::Hearthkeeper => "I keep the hearth fires and street lamps burning warm.",
            Self::Ruler => "I am the Steward of Hearthwake Reach. Stand tall; the realm is counting on you.",
        }
    }

    /// Goods this job sells. Empty for guards and criers who do not trade.
    pub fn goods(self) -> &'static [TradeOffer] {
        match self {
            Self::Blacksmith => &[
                TradeOffer { item: "common.items.mineral.ingot.iron", stock: 24, price: 12 },
                TradeOffer { item: "common.items.weapons.sword.iron_sword", stock: 4, price: 48 },
                TradeOffer { item: "common.items.mineral.ore.iron", stock: 30, price: 6 },
                TradeOffer { item: "common.items.armor.mail.iron.chest", stock: 2, price: 90 },
            ],
            Self::Merchant => &[
                TradeOffer { item: "common.items.food.cheese", stock: 16, price: 5 },
                TradeOffer { item: "common.items.food.blue_cheese", stock: 8, price: 7 },
                TradeOffer { item: "common.items.log.wood", stock: 20, price: 4 },
                TradeOffer { item: "common.items.consumable.potion_minor", stock: 8, price: 14 },
                TradeOffer { item: "common.items.weapons.sword.iron_sword", stock: 3, price: 52 },
                TradeOffer { item: "common.items.armor.misc.chest.worker_green_0", stock: 4, price: 18 },
            ],
            Self::Baker => &[
                TradeOffer { item: "common.items.survival.hearthwake_reach.hearth_salt_bread", stock: 20, price: 5 },
                TradeOffer { item: "common.items.food.cheese", stock: 12, price: 5 },
                TradeOffer { item: "common.items.food.apple_stick", stock: 10, price: 4 },
            ],
            Self::Butcher => &[
                TradeOffer { item: "common.items.food.meat.beast_small_cooked", stock: 16, price: 8 },
                TradeOffer { item: "common.items.food.meat.beast_small_raw", stock: 10, price: 5 },
                TradeOffer { item: "common.items.food.meat.bird_cooked", stock: 12, price: 7 },
            ],
            Self::Fisherman => &[
                TradeOffer { item: "common.items.food.fish.blue_mackerel_cooked", stock: 14, price: 7 },
                TradeOffer { item: "common.items.food.fish.golden_carp_cooked", stock: 8, price: 10 },
                TradeOffer { item: "common.items.food.fish.river_perch_cooked", stock: 12, price: 6 },
            ],
            Self::Miner => &[
                TradeOffer { item: "common.items.mineral.ore.iron", stock: 24, price: 6 },
                TradeOffer { item: "common.items.mineral.ingot.iron", stock: 8, price: 13 },
            ],
            Self::Woodcutter => &[
                TradeOffer { item: "common.items.log.wood", stock: 30, price: 4 },
                TradeOffer { item: "common.items.log.hardwood", stock: 12, price: 8 },
            ],
            Self::Farmer => &[
                TradeOffer { item: "common.items.food.carrot", stock: 20, price: 3 },
                TradeOffer { item: "common.items.food.tomato", stock: 16, price: 3 },
                TradeOffer { item: "common.items.food.lettuce", stock: 16, price: 3 },
            ],
            Self::Innkeeper => &[
                TradeOffer { item: "common.items.food.plainsalad", stock: 10, price: 9 },
                TradeOffer { item: "common.items.food.sunflower_icetea", stock: 12, price: 6 },
                TradeOffer { item: "common.items.food.apple_mushroom_curry", stock: 6, price: 12 },
            ],
            Self::Priest => &[
                TradeOffer { item: "common.items.consumable.potion_minor", stock: 6, price: 12 },
                TradeOffer { item: "common.items.consumable.potion_med", stock: 2, price: 28 },
            ],
            Self::Hearthkeeper => &[
                TradeOffer { item: "common.items.survival.hearthwake_reach.hearthwake_long_ale", stock: 12, price: 7 },
                TradeOffer { item: "common.items.survival.hearthwake_reach.hearth_salt_bread", stock: 16, price: 5 },
            ],
            Self::Guard | Self::TownCrier | Self::Ruler => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JobCategory {
    Gathering,
    Crafting,
    TownService,
    Trade,
    Defence,
}

impl JobCategory {
    pub const ALL: [Self; 5] = [
        Self::Gathering,
        Self::Crafting,
        Self::TownService,
        Self::Trade,
        Self::Defence,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Gathering => "gathering",
            Self::Crafting => "crafting",
            Self::TownService => "town service",
            Self::Trade => "trade",
            Self::Defence => "defence",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TradeOffer {
    pub item: &'static str,
    pub stock: u32,
    /// Base price in coins before the local trade multiplier.
    pub price: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaceKind {
    Village,
    Town,
    City,
    Capital,
    Farmstead,
    Shrine,
    Watchtower,
    Dock,
    Other,
}

impl PlaceKind {
    pub fn is_settlement(self) -> bool {
        matches!(self, Self::Village | Self::Town | Self::City | Self::Capital)
    }
}

/// Clothes palette for the realm that holds the place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RealmStyle {
    Greenwood,
    Amber,
    Redstone,
    Violet,
    Goldplain,
    Frost,
    /// Hearthwake Reach folk wear Hearthwake Reach armour.
    Hearthwake,
}

impl RealmStyle {
    pub const ALL: [Self; 6] = [
        Self::Greenwood,
        Self::Amber,
        Self::Redstone,
        Self::Violet,
        Self::Goldplain,
        Self::Frost,
    ];

    pub fn from_seed(seed: u32) -> Self {
        Self::ALL[(mix(seed, 0x51f1_7e5d) as usize) % Self::ALL.len()]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Greenwood => "Greenwood",
            Self::Amber => "Amber Marches",
            Self::Redstone => "Redstone",
            Self::Violet => "Violet Coast",
            Self::Goldplain => "Goldplain",
            Self::Frost => "Frostmere",
            Self::Hearthwake => "Hearthwake",
        }
    }

    /// Realm-coloured civilian shirt from the existing clothing assets.
    pub fn shirt_asset(self) -> &'static str {
        match self {
            Self::Greenwood => "common.items.armor.misc.chest.worker_green_0",
            Self::Amber => "common.items.armor.misc.chest.worker_orange_0",
            Self::Redstone => "common.items.armor.misc.chest.worker_red_0",
            Self::Violet => "common.items.armor.misc.chest.worker_purple_0",
            Self::Goldplain => "common.items.armor.misc.chest.worker_yellow_0",
            Self::Frost => "common.items.armor.misc.chest.worker_blue_0",
            Self::Hearthwake => "common.items.realm.armor.hearthwake_reach_chest",
        }
    }

    /// Jobs that keep their work uniform instead of the realm shirt.
    pub fn keeps_uniform(job: VillagerJob) -> bool {
        matches!(
            job,
            VillagerJob::Guard
                | VillagerJob::Blacksmith
                | VillagerJob::Merchant
                | VillagerJob::Baker
                | VillagerJob::Butcher
                | VillagerJob::Innkeeper
                | VillagerJob::Priest
        )
    }
}

/// A fixed, named Hearthwake resident. Every settlement has its own named
/// shopkeepers and workers, including three master smiths in the capital forge
/// district.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HearthwakeNamedNpc {
    pub place: &'static str,
    pub job: VillagerJob,
    pub name: &'static str,
}

pub const HEARTHWAKE_NAMED_NPCS: &[HearthwakeNamedNpc] = &[
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Hearthkeeper, name: "Edda Hearthstone" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Blacksmith, name: "Haldor Ironbell" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Merchant, name: "Brina Emberly" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Baker, name: "Orla Kettle" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Innkeeper, name: "Pell Thatch" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Farmer, name: "Tomas Barley" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Butcher, name: "Greta Salt" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Fisherman, name: "Noll Tide" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Miner, name: "Borin Deep" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Woodcutter, name: "Hesk Ash" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Guard, name: "Rolf Watch" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::Priest, name: "Maren Wick" },
    HearthwakeNamedNpc { place: "village", job: VillagerJob::TownCrier, name: "Pip Crier" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Merchant, name: "Cael Ridge" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Innkeeper, name: "Mira Lantern" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Blacksmith, name: "Rurik Smoke" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Priest, name: "Sela Warmwell" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Guard, name: "Torval Oakhand" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Farmer, name: "Yara Fields" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Baker, name: "Tibor Oven" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Butcher, name: "Hilde Cut" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Fisherman, name: "Owen Reel" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Miner, name: "Dain Shale" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Woodcutter, name: "Frey Timber" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::TownCrier, name: "Lark Herald" },
    HearthwakeNamedNpc { place: "town", job: VillagerJob::Hearthkeeper, name: "Bryn Coal" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Ruler, name: "Steward of Hearthwake" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Blacksmith, name: "Dagna Cinder" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Blacksmith, name: "Varek Ashford" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Blacksmith, name: "Fenn Ironbell" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Merchant, name: "Wilda Emberly" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Innkeeper, name: "Galra Lantern" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Priest, name: "Jorun Wick" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Hearthkeeper, name: "Ilsa Hearthstone" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Baker, name: "Una Thatch" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Guard, name: "Lorne Cinder" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Farmer, name: "Alda Harvest" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Butcher, name: "Garrick Cleaver" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Fisherman, name: "Merek Net" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Miner, name: "Runa Vein" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::Woodcutter, name: "Osk Saw" },
    HearthwakeNamedNpc { place: "capital", job: VillagerJob::TownCrier, name: "Vesper Call" },
];

impl PlaceInfo {
    pub fn hearthwake_suffix(&self) -> &'static str {
        if self.id.ends_with("-village") { "village" }
        else if self.id.ends_with("-town") { "town" }
        else if self.id.ends_with("-capital") { "capital" }
        else { "" }
    }
}

const HW_FARMER_VILLAGE: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_glassbarley", stock: 18, price: 3 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_tideoats", stock: 16, price: 3 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_cliffcabbage", stock: 16, price: 3 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_glassbarley_seed", stock: 12, price: 2 },
];
const HW_FARMER_TOWN: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_saltbeet", stock: 18, price: 3 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_seaglass_pea", stock: 16, price: 4 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_hearth_wheat", stock: 16, price: 3 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_dune_millet_seed", stock: 10, price: 2 },
];
const HW_FARMER_CAPITAL: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_hearth_wheat", stock: 20, price: 3 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_kelp_kale", stock: 16, price: 4 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_breakwater_berry", stock: 16, price: 4 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_lantern_gourd_seed", stock: 10, price: 2 },
];
const HW_BLACKSMITH_VILLAGE: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm.bars.hearthwake_emberbark_iron_bar", stock: 10, price: 12 },
    TradeOffer { item: "common.items.realm.tools.hearthwake_pickaxe", stock: 2, price: 35 },
];
const HW_BLACKSMITH_TOWN: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm.bars.hearthwake_hearthstone_copper_bar", stock: 12, price: 12 },
    TradeOffer { item: "common.items.realm.bars.hearthwake_wildwood_coal_bar", stock: 10, price: 14 },
    TradeOffer { item: "common.items.realm.weapons.hearthwake_blade", stock: 2, price: 48 },
];
const HW_BLACKSMITH_CAPITAL: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm.bars.hearthwake_emberbark_iron_bar", stock: 16, price: 11 },
    TradeOffer { item: "common.items.realm.bars.hearthwake_greenfield_silver_bar", stock: 12, price: 16 },
    TradeOffer { item: "common.items.realm.bars.hearthwake_sunmeadow_gold_bar", stock: 10, price: 20 },
    TradeOffer { item: "common.items.realm.bars.hearthwake_meadow_ruby_bar", stock: 8, price: 26 },
    TradeOffer { item: "common.items.realm.weapons.hearthwake_maul", stock: 2, price: 64 },
];
const HW_BAKER: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_glassbarley_flatbread", stock: 12, price: 5 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_glassbarley_porridge", stock: 12, price: 6 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_tideoats_pie", stock: 8, price: 8 },
];
const HW_BUTCHER: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_saltbeet_stew", stock: 10, price: 8 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_breakwater_berry_porridge", stock: 10, price: 7 },
];
const HW_INNKEEPER: &[TradeOffer] = &[
    TradeOffer { item: "common.items.survival.hearthwake_reach.hearthwake_long_ale", stock: 14, price: 7 },
    TradeOffer { item: "common.items.survival.hearthwake_reach.hearth_salt_bread", stock: 16, price: 5 },
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_kelp_kale_stew", stock: 8, price: 9 },
];
const HW_MERCHANT: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_glassbarley_pie", stock: 8, price: 8 },
    TradeOffer { item: "common.items.realm.bars.hearthwake_hearthstone_copper_bar", stock: 10, price: 13 },
    TradeOffer { item: "common.items.realm_blocks.hearthwake_reach.hw_oak_block_raw", stock: 24, price: 4 },
];
const HW_MERCHANT_CAPITAL: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm_crops.hearthwake_reach.hw_glassbarley_pie", stock: 10, price: 8 },
    TradeOffer { item: "common.items.realm.bars.hearthwake_trailblazer_tin_bar", stock: 12, price: 15 },
    TradeOffer { item: "common.items.realm_blocks.hearthwake_reach.hw_coast_stone_block_smooth", stock: 24, price: 5 },
    TradeOffer { item: "common.items.realm.weapons.hearthwake_shortbow", stock: 2, price: 54 },
];
const HW_MINER: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm.ores.hearthwake_greenfield_silver", stock: 16, price: 8 },
    TradeOffer { item: "common.items.realm.ores.hearthwake_sunmeadow_gold", stock: 12, price: 10 },
];
const HW_MINER_CAPITAL: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm.ores.hearthwake_oakheart_lodestone", stock: 14, price: 12 },
    TradeOffer { item: "common.items.realm.ores.hearthwake_meadow_ruby", stock: 10, price: 18 },
    TradeOffer { item: "common.items.realm.ores.hearthwake_emberbark_iron", stock: 18, price: 6 },
];
const HW_WOODCUTTER: &[TradeOffer] = &[
    TradeOffer { item: "common.items.realm_blocks.hearthwake_reach.hw_oak_block_raw", stock: 32, price: 4 },
    TradeOffer { item: "common.items.realm_blocks.hearthwake_reach.hw_thatch_roof_raw", stock: 24, price: 4 },
];
const HW_PRIEST: &[TradeOffer] = &[
    TradeOffer { item: "common.items.consumable.potion_minor", stock: 6, price: 12 },
    TradeOffer { item: "common.items.consumable.potion_med", stock: 2, price: 28 },
];
const HW_FISHER: &[TradeOffer] = &[
    TradeOffer { item: "common.items.survival.hearthwake_reach.coastal_chowder", stock: 8, price: 9 },
    TradeOffer { item: "common.items.survival.hearthwake_reach.hearth_harvest_platter", stock: 6, price: 12 },
];

/// Realm-only shop stock for a Hearthwake worker. Village, town and capital
/// each sell different Hearthwake crops, dishes, ores, bars, blocks and tools.
pub fn hearthwake_goods(place_id: &str, job: VillagerJob) -> &'static [TradeOffer] {
    let place = if place_id.ends_with("-capital") {
        "capital"
    } else if place_id.ends_with("-town") {
        "town"
    } else {
        "village"
    };
    match job {
        VillagerJob::Farmer => match place {
            "capital" => HW_FARMER_CAPITAL,
            "town" => HW_FARMER_TOWN,
            _ => HW_FARMER_VILLAGE,
        },
        VillagerJob::Blacksmith => match place {
            "capital" => HW_BLACKSMITH_CAPITAL,
            "town" => HW_BLACKSMITH_TOWN,
            _ => HW_BLACKSMITH_VILLAGE,
        },
        VillagerJob::Baker | VillagerJob::Hearthkeeper => HW_BAKER,
        VillagerJob::Butcher => HW_BUTCHER,
        VillagerJob::Innkeeper => HW_INNKEEPER,
        VillagerJob::Merchant => {
            if place == "capital" { HW_MERCHANT_CAPITAL } else { HW_MERCHANT }
        }
        VillagerJob::Miner => {
            if place == "capital" { HW_MINER_CAPITAL } else { HW_MINER }
        }
        VillagerJob::Woodcutter | VillagerJob::TownCrier => HW_WOODCUTTER,
        VillagerJob::Priest => HW_PRIEST,
        VillagerJob::Fisherman => HW_FISHER,
        VillagerJob::Guard | VillagerJob::Ruler => &[],
    }
}

/// A sale of cooked realm meals to a Hearthwake tavern. Most of the price goes
/// to the farmer who grew the crops, and the rest stays with the tavern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MealSale {
    pub quantity: u32,
    pub price_each: u32,
    pub total: u32,
    pub farmer_paid: u32,
    pub tavern_keep: u32,
}

/// Shared Hearthwake realm economy. Named workers earn a daily wage from their
/// job and taverns buy cooked realm meals, so farming and cooking pay.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RealmEconomy {
    pub coins: u64,
    pub worker_payments: u64,
    pub workers_paid: u64,
    pub meal_purchases: u64,
    pub meal_spend: u64,
    pub farmer_paid: u64,
    pub tavern_keep: u64,
}

impl RealmEconomy {
    pub fn new() -> Self { Self::default() }

    /// Pay one working villager for one day and add the wage to the realm
    /// economy. Returns the coins paid.
    pub fn pay_wage(&mut self, job: VillagerJob, place_kind: PlaceKind) -> u64 {
        let mult = match place_kind {
            PlaceKind::Capital => 1.25,
            PlaceKind::Town | PlaceKind::City => 1.1,
            _ => 1.0,
        };
        let amount = ((job.realm_wage() as f64) * mult).round() as u64;
        self.coins = self.coins.saturating_add(amount);
        self.worker_payments = self.worker_payments.saturating_add(amount);
        self.workers_paid = self.workers_paid.saturating_add(1);
        amount
    }

    /// Buy cooked realm meals from a player at a tavern. Returns `None` when
    /// the item is not a generated realm dish.
    pub fn sell_cooked_meal(
        &mut self,
        item_id: &str,
        quantity: u32,
        place_kind: PlaceKind,
    ) -> Option<MealSale> {
        if quantity == 0 {
            return None;
        }
        let offer = crate::realm_blocks::tavern_buy_offer(item_id)?;
        let mult = match place_kind {
            PlaceKind::Capital => 1.15,
            PlaceKind::Town | PlaceKind::City => 1.05,
            _ => 1.0,
        };
        let price_each = ((offer.price as f64) * mult).round().max(1.0) as u32;
        let total = price_each.saturating_mul(quantity);
        let farmer_paid = (total * 3) / 4;
        let tavern_keep = total - farmer_paid;
        self.meal_purchases = self.meal_purchases.saturating_add(quantity as u64);
        self.meal_spend = self.meal_spend.saturating_add(total as u64);
        self.farmer_paid = self.farmer_paid.saturating_add(farmer_paid as u64);
        self.tavern_keep = self.tavern_keep.saturating_add(tavern_keep as u64);
        Some(MealSale {
            quantity,
            price_each,
            total,
            farmer_paid,
            tavern_keep,
        })
    }
}

/// The three Hearthwake Reach settlements as villager places. `base_z` gives
/// the ground height for a settlement centre.
pub fn hearthwake_place_infos<F: Fn(Vec2<i32>) -> i32>(base_z: F) -> Vec<PlaceInfo> {
    use crate::realm_hearthwake::world::{HEARTHWAKE_PLACES, HEARTHWAKE_REALM_ID, HearthPlaceKind};
    HEARTHWAKE_PLACES
        .iter()
        .map(|place| {
            let kind = match place.kind {
                HearthPlaceKind::Village => PlaceKind::Village,
                HearthPlaceKind::Town => PlaceKind::Town,
                HearthPlaceKind::Capital => PlaceKind::Capital,
            };
            let layout = match place.kind {
                HearthPlaceKind::Village => 0,
                HearthPlaceKind::Town => 1,
                HearthPlaceKind::Capital => 2,
            };
            let center = Vec2::new(place.center[0], place.center[1]);
            PlaceInfo {
                id: format!("{HEARTHWAKE_REALM_ID}-{}", place.kind.id()),
                name: place.name.to_owned(),
                kind,
                center,
                base_z: base_z(center),
                radius: place.radius,
                layout,
                facing: Vec2::new(1, 0),
                realm: RealmStyle::Hearthwake,
                buildings: Vec::new(),
            }
        })
        .collect()
}

/// A planned place from the world generator, reduced to what the people need.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceInfo {
    pub id: String,
    pub name: String,
    pub kind: PlaceKind,
    pub center: Vec2<i32>,
    pub base_z: i32,
    pub radius: i32,
    pub layout: u8,
    pub facing: Vec2<i32>,
    pub realm: RealmStyle,
    /// Building markers and their beds, stock spots and work spots.
    #[serde(default)]
    pub buildings: Vec<crate::building_use::BuildingUse>,
}

impl PlaceInfo {
    pub fn voxel(&self, offset: Vec2<i32>) -> Vec3<f32> {
        Vec3::new(
            (self.center.x + offset.x) as f32 + 0.5,
            (self.center.y + offset.y) as f32 + 0.5,
            self.base_z as f32,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DaySchedule {
    pub wake_hour: u8,
    pub work_start: u8,
    pub work_end: u8,
    pub dusk_hour: u8,
    pub sleep_hour: u8,
}

impl Default for DaySchedule {
    fn default() -> Self {
        Self {
            wake_hour: 6,
            work_start: 7,
            work_end: 18,
            dusk_hour: 19,
            sleep_hour: 21,
        }
    }
}

/// Where a villager should be at an hour of the day (0.0..24.0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Home,
    Work,
    Social,
}

impl DaySchedule {
    pub fn activity(self, hour: f32) -> Activity {
        let hour = hour.rem_euclid(24.0);
        if hour >= self.work_start as f32 && hour < self.work_end as f32 {
            Activity::Work
        } else if hour >= self.work_end as f32 && hour < self.sleep_hour as f32 {
            Activity::Social
        } else {
            Activity::Home
        }
    }

    pub fn is_working(self, hour: f32) -> bool {
        self.activity(hour) == Activity::Work
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Villager {
    pub id: String,
    pub place_id: String,
    pub place_name: String,
    pub name: String,
    pub job: VillagerJob,
    pub home: Vec3<f32>,
    pub work: Vec3<f32>,
    pub schedule: DaySchedule,
    pub voice: String,
    pub realm: RealmStyle,
    pub alive: bool,
    /// Last world position when the villager was near a player, saved to disk.
    #[serde(default)]
    pub last_pos: Option<Vec3<f32>>,
    /// Shop stock multiplier taken from the shop's stock spot count.
    #[serde(default = "default_stock_multiplier")]
    pub stock_multiplier: u32,
}

fn default_stock_multiplier() -> u32 { 1 }

impl Villager {
    pub fn target_pos(&self, hour: f32) -> Vec3<f32> {
        match self.schedule.activity(hour) {
            Activity::Work => self.work,
            Activity::Home | Activity::Social => self.home,
        }
    }

    pub fn activity(&self, hour: f32) -> Activity {
        self.schedule.activity(hour)
    }

    pub fn goods(&self) -> &'static [TradeOffer] {
        if self.realm == RealmStyle::Hearthwake {
            hearthwake_goods(&self.place_id, self.job)
        } else {
            self.job.goods()
        }
    }

    pub fn trades(&self) -> bool {
        !self.goods().is_empty()
    }

    pub fn is_ruler(&self) -> bool { self.job == VillagerJob::Ruler }
}

const FIRST_NAMES: &[&str] = &[
    "Ada", "Bran", "Cora", "Dain", "Eda", "Fenn", "Gwen", "Hale", "Iris", "Jory", "Kael",
    "Lina", "Milo", "Nell", "Orin", "Pia", "Quill", "Rhea", "Soren", "Tess", "Ulla", "Vane",
    "Wren", "Yor", "Zara", "Bram", "Cato", "Della", "Ewan", "Faye",
];
const LAST_NAMES: &[&str] = &[
    "Ashdown", "Brook", "Carter", "Dunmore", "Elder", "Fletcher", "Grove", "Harrow", "Ivy",
    "Jarvis", "Keeper", "Lark", "Mason", "North", "Orchard", "Pike", "Quarry", "Reed",
    "Smith", "Thorn", "Under", "Vale", "Ward", "Yew", "Frost", "Stone", "Rook", "Bell",
];

/// Hearthwake Reach names use hearth, ember and old-march roots, not the
/// overworld name pools.
const HEARTHWAKE_FIRST_NAMES: &[&str] = &[
    "Alda", "Aldric", "Borin", "Brina", "Bryn", "Cael", "Dagna", "Dain", "Edda", "Fenn", "Frey", "Galra",
    "Garrick", "Greta", "Haldor", "Hesk", "Hilde", "Ilsa", "Jorun", "Kaela", "Lark", "Lorne", "Maren",
    "Merek", "Mira", "Noll", "Nolan", "Orla", "Osk", "Owen", "Pell", "Pip", "Quenna", "Rolf",
    "Runa", "Rurik", "Sela", "Tibor", "Tomas", "Torval", "Una", "Varek", "Vesper", "Wilda", "Yara",
    "Yrsa",
];
const HEARTHWAKE_LAST_NAMES: &[&str] = &[
    "Ashford", "Bellow", "Cinder", "Dunhollow", "Emberly", "Firth", "Glimmer", "Hearthstone",
    "Ironbell", "Kettle", "Lantern", "Moss", "Oakhand", "Pine", "Ridge", "Smoke", "Thatch",
    "Vale", "Wick", "Warmwell",
];

/// Short realm dialogue for a Hearthwake worker. Every job has its own line.
fn hearthwake_voice_line(job: VillagerJob, place_name: &str) -> String {
    let line = match job {
        VillagerJob::Farmer => "The terraces are coming in warm and full. Hearthwake soil feeds us all.",
        VillagerJob::Blacksmith => "Hear that ring? Every blade I forge is quenched in Hearthwake embers.",
        VillagerJob::Baker => "Fresh salt bread from the hearth oven. Sit, eat, and warm your hands.",
        VillagerJob::Butcher => "Good smoky cuts today, dried over the old hearth smoke.",
        VillagerJob::Fisherman => "The tide glass runs clear past the cliffs. My net is full.",
        VillagerJob::Miner => "I cut copper and hearthstone from the hills. Want to see the ore?",
        VillagerJob::Woodcutter => "Emberbark timber burns slow and sweet. Best wood in the Reach.",
        VillagerJob::Guard => "Rest easy. The Lantern Watch keeps the gate and the hearths safe.",
        VillagerJob::Merchant => "Hearthwake cloth, smoked food, warm iron. Fair coin for realm goods.",
        VillagerJob::Innkeeper => "Come in from the ash wind. There is a fire, a bed and long ale waiting.",
        VillagerJob::Priest => "May the First Flame keep your hearth bright and your road warm.",
        VillagerJob::TownCrier => "Hear the news of the Reach! The Steward keeps the gate, and the Lantern Watch stands ready.",
        VillagerJob::Hearthkeeper => "I walk the streets at dusk and wake every lamp and hearth in the city.",
        VillagerJob::Ruler => "I am the Steward of Hearthwake Reach. Stand tall; the realm is counting on you.",
    };
    format!("{} ({}.)", line, place_name)
}

fn mix(mut x: u32, tag: u32) -> u32 {
    x ^= tag.wrapping_mul(0x9e37_79b9);
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

fn place_seed(info: &PlaceInfo) -> u32 {
    (info.center.x as u32).wrapping_mul(73_856_093)
        ^ (info.center.y as u32).wrapping_mul(19_349_663)
        ^ (info.layout as u32).wrapping_mul(0x45d9_f3b)
        ^ info.name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32))
}

/// How many people live at a place.
pub fn resident_count(info: &PlaceInfo) -> usize {
    let layout = info.layout % 3;
    match info.kind {
        PlaceKind::Village if info.realm == RealmStyle::Hearthwake => 13 + layout as usize,
        PlaceKind::Village => 12 + layout as usize,
        PlaceKind::Town => 24 + layout as usize * 4,
        PlaceKind::City => 64 + layout as usize * 8,
        PlaceKind::Capital => 112,
        PlaceKind::Farmstead => 4,
        PlaceKind::Dock => 3,
        PlaceKind::Shrine => 2,
        PlaceKind::Watchtower => 2,
        PlaceKind::Other => 0,
    }
}

fn village_layout(layout: u8) -> (Vec2<i32>, Vec2<i32>, Vec2<i32>) {
    match layout % 3 {
        0 => (Vec2::new(5, 4), Vec2::new(-10, -10), Vec2::new(10, -10)),
        1 => (Vec2::new(-5, 4), Vec2::new(11, -9), Vec2::new(-11, -9)),
        _ => (Vec2::new(5, 0), Vec2::new(-11, 0), Vec2::new(12, 0)),
    }
}

fn village_slots(layout: u8) -> &'static [(i32, i32)] {
    match layout % 3 {
        0 => &[
            (-17, -13), (17, -13), (-17, 13), (17, 13), (-8, -20), (8, -20), (-9, 21),
            (9, 21), (-24, 0), (24, 0), (-22, -20), (22, -20), (-22, 20), (22, 20),
        ],
        1 => &[
            (-17, -12), (17, -12), (-17, 13), (17, 13), (-6, -20), (8, -21), (-20, 21),
            (20, 21), (-24, 2), (24, 2), (-9, 22), (9, 22), (-22, -20), (22, -20),
        ],
        _ => &[
            (-19, -13), (19, -13), (-19, 13), (19, 13), (-6, -21), (6, -21), (-19, 22),
            (19, 22), (-24, -2), (24, -2), (-8, 22), (8, 22), (-22, -20), (22, -20),
        ],
    }
}

fn town_slots() -> &'static [(i32, i32)] {
    &[
        (-40, -40), (-27, -40), (-14, -40), (14, -40), (27, -40), (40, -40), (-40, -27),
        (-14, -27), (14, -27), (40, -27), (-40, -14), (-27, -14), (-14, -14), (14, -14),
        (27, -14), (40, -14), (-40, 14), (-27, 14), (-14, 14), (14, 14), (27, 14),
        (40, 14), (-40, 27), (-14, 27), (14, 27), (40, 27), (-40, 40), (-27, 40),
        (-14, 40), (14, 40), (27, 40), (40, 40),
    ]
}

fn ring_slot(index: usize, radius: f32, phase: u32) -> Vec2<i32> {
    let angle = (index as f32) * 2.399_963 + (phase % 360) as f32 * 0.017_453_3;
    let ring = radius * (0.55 + 0.45 * ((index as f32 * 0.713 + 0.17) % 1.0));
    Vec2::new(
        (angle.cos() * ring).round() as i32,
        (angle.sin() * ring).round() as i32,
    )
}

fn home_offset(info: &PlaceInfo, index: usize, seed: u32) -> Vec2<i32> {
    match info.kind {
        PlaceKind::Village => {
            let slots = village_slots(info.layout);
            let (dx, dy) = slots[index % slots.len()];
            Vec2::new(dx, dy)
        },
        PlaceKind::Town => {
            let slots = town_slots();
            let (dx, dy) = slots[(index * 7 + 3) % slots.len()];
            Vec2::new(dx, dy)
        },
        PlaceKind::City => ring_slot(index, (info.radius - 14).max(16) as f32, seed),
        PlaceKind::Capital => ring_slot(index, (info.radius - 10).max(16) as f32, seed),
        PlaceKind::Farmstead => match index % 4 {
            0 => Vec2::new(-11, -8),
            1 => Vec2::new(11, -8),
            2 => Vec2::new(-11, -2),
            _ => Vec2::new(11, -2),
        },
        PlaceKind::Dock => {
            let dir = if info.facing == Vec2::zero() { Vec2::new(1, 0) } else { info.facing };
            let back = Vec2::new(0, 0) - dir * 6;
            back + Vec2::new(-2 + (index as i32 % 5), -5)
        },
        PlaceKind::Shrine | PlaceKind::Watchtower | PlaceKind::Other => {
            Vec2::new((index as i32 % 3) - 1, -3)
        },
    }
}

/// Where a job does its work inside the place.
pub fn work_offset(info: &PlaceInfo, job: VillagerJob, index: usize) -> Vec2<i32> {
    if info.realm == RealmStyle::Hearthwake {
        // Hearthwake settlements are compact: keep every work spot inside the
        // cleared settlement pad.
        let r = info.radius.max(8);
        let q = |num: i32, den: i32| (r * num) / den;
        if info.kind == PlaceKind::Capital {
            // Capital work spots sit at the real shops: great hall, market,
            // temple, tavern, forge district and farms.
            return match job {
                VillagerJob::Farmer => Vec2::new(0, -8),
                VillagerJob::Blacksmith => match index % 3 {
                    0 => Vec2::new(-10, 5),
                    1 => Vec2::new(-12, 10),
                    _ => Vec2::new(10, 11),
                },
                VillagerJob::Baker => Vec2::new(-3, 2),
                VillagerJob::Butcher => Vec2::new(3, 2),
                VillagerJob::Fisherman => Vec2::new(5, 12),
                VillagerJob::Miner => Vec2::new(-13, 12),
                VillagerJob::Woodcutter => Vec2::new(13, 9),
                VillagerJob::Guard => Vec2::new(-3, 15),
                VillagerJob::Merchant => Vec2::new(3, 2),
                VillagerJob::Innkeeper => Vec2::new(-10, -3),
                VillagerJob::Priest => Vec2::new(10, 5),
                VillagerJob::TownCrier => Vec2::new(0, 3),
                VillagerJob::Hearthkeeper => Vec2::new(-5, 12),
                VillagerJob::Ruler => Vec2::new(0, -11),
            };
        }
        return match job {
            VillagerJob::Farmer => Vec2::new(0, -q(2, 3)),
            VillagerJob::Blacksmith => if info.kind == PlaceKind::Village { Vec2::new(0, 5) } else { Vec2::new(0, 5) },
            VillagerJob::Baker => Vec2::new(-q(1, 2), -q(1, 2)),
            VillagerJob::Butcher => Vec2::new(q(1, 2), q(1, 2)),
            VillagerJob::Fisherman => Vec2::new(q(1, 4), q(1, 4)),
            VillagerJob::Miner => Vec2::new(-q(3, 4), 0),
            VillagerJob::Woodcutter => Vec2::new(q(3, 4), 0),
            VillagerJob::Guard => Vec2::new(0, q(2, 5)),
            VillagerJob::Merchant => if info.kind == PlaceKind::Town { Vec2::new(-6, 0) } else { Vec2::new(5, 0) },
            VillagerJob::Innkeeper => Vec2::new(q(1, 4), 0),
            VillagerJob::Priest => Vec2::new(0, -q(1, 4)),
            VillagerJob::TownCrier => Vec2::new(0, q(1, 8) + (index as i32 % 2)),
            VillagerJob::Hearthkeeper => Vec2::new(-q(1, 4), q(1, 4)),
            VillagerJob::Ruler => Vec2::new(0, 0),
        };
    }
    let layout = info.layout % 3;
    let (well, farm, storage) = village_layout(layout);
    let dir = if info.facing == Vec2::zero() { Vec2::new(1, 0) } else { info.facing };
    match info.kind {
        PlaceKind::Village => match job {
            VillagerJob::Farmer => farm,
            VillagerJob::Blacksmith => storage + Vec2::new(0, 4),
            VillagerJob::Baker => storage + Vec2::new(-3, 4),
            VillagerJob::Butcher => storage + Vec2::new(3, 4),
            VillagerJob::Fisherman => well + Vec2::new(3, 2),
            VillagerJob::Miner => Vec2::new((info.radius - 4) * if index % 2 == 0 { 1 } else { -1 }, 0),
            VillagerJob::Woodcutter => Vec2::new(0, -(info.radius - 5)),
            VillagerJob::Guard => Vec2::new(0, 0),
            VillagerJob::Merchant => well + Vec2::new(-4, 0),
            VillagerJob::Innkeeper => well + Vec2::new(-3, 3),
            VillagerJob::Priest => well + Vec2::new(3, -2),
            VillagerJob::TownCrier => Vec2::new(2, 2),
            VillagerJob::Hearthkeeper => Vec2::new(4, 4),
            VillagerJob::Ruler => Vec2::new(0, 0),
        },
        PlaceKind::Town => match job {
            VillagerJob::Farmer => Vec2::new(-40, 40),
            VillagerJob::Blacksmith => Vec2::new(27, -27),
            VillagerJob::Baker => Vec2::new(-27, 27),
            VillagerJob::Butcher => Vec2::new(24, 24),
            VillagerJob::Fisherman => Vec2::new(0, 62),
            VillagerJob::Miner => Vec2::new(-62, 0),
            VillagerJob::Woodcutter => Vec2::new(0, -62),
            VillagerJob::Guard => Vec2::new(0, 12),
            VillagerJob::Merchant => Vec2::new(-6, -6),
            VillagerJob::Innkeeper => Vec2::new(27, 27),
            VillagerJob::Priest => Vec2::new(-27, -27),
            VillagerJob::TownCrier => Vec2::new(0, -4),
            VillagerJob::Hearthkeeper => Vec2::new(6, 4),
            VillagerJob::Ruler => Vec2::new(0, -4),
        },
        PlaceKind::City | PlaceKind::Capital => match job {
            VillagerJob::Farmer => Vec2::new(-30, 30),
            VillagerJob::Blacksmith => Vec2::new(46, -46),
            VillagerJob::Baker => Vec2::new(-8, -8),
            VillagerJob::Butcher => Vec2::new(8, -8),
            VillagerJob::Fisherman => Vec2::new(0, info.radius - 12),
            VillagerJob::Miner => Vec2::new(-(info.radius - 10), 0),
            VillagerJob::Woodcutter => Vec2::new(info.radius - 10, 0),
            VillagerJob::Guard => {
                Vec2::new(0, (if info.kind == PlaceKind::Capital { 62 } else { 54 }) + (index as i32 % 5) * 3 - 6)
            },
            VillagerJob::Merchant => Vec2::new(-12, -12),
            VillagerJob::Innkeeper => Vec2::new(12, 12),
            VillagerJob::Priest => Vec2::new(-46, -46),
            VillagerJob::TownCrier => Vec2::new(0, -6),
            VillagerJob::Hearthkeeper => Vec2::new(-6, 6),
            VillagerJob::Ruler => Vec2::new(0, -10),
        },
        PlaceKind::Farmstead => match job {
            VillagerJob::Farmer => Vec2::new(0, 9),
            _ => Vec2::new(-11, -8),
        },
        PlaceKind::Dock => match job {
            VillagerJob::Fisherman => dir * 22,
            _ => Vec2::new(0, 0) - dir * 6 + Vec2::new(0, -5),
        },
        PlaceKind::Shrine => match job {
            VillagerJob::Priest => Vec2::new(0, 2),
            _ => Vec2::new(0, -3),
        },
        PlaceKind::Watchtower => match job {
            VillagerJob::Guard => Vec2::new(0, 0),
            _ => Vec2::new(0, -4),
        },
        PlaceKind::Other => Vec2::new(0, 0),
    }
}

fn job_roster(info: &PlaceInfo, count: usize) -> Vec<VillagerJob> {
    let mut jobs = Vec::with_capacity(count);
    match info.kind {
        PlaceKind::Farmstead => {
            jobs.extend(std::iter::repeat_n(VillagerJob::Farmer, count));
        },
        PlaceKind::Dock => {
            jobs.extend([
                VillagerJob::Fisherman,
                VillagerJob::Fisherman,
                VillagerJob::Merchant,
            ]);
        },
        PlaceKind::Shrine => {
            jobs.extend([VillagerJob::Priest, VillagerJob::Priest]);
        },
        PlaceKind::Watchtower => {
            jobs.extend([VillagerJob::Guard, VillagerJob::Guard]);
        },
        PlaceKind::Other => {},
        _ => {
            let extra = [
                VillagerJob::Farmer,
                VillagerJob::Guard,
                VillagerJob::Merchant,
                VillagerJob::Baker,
                VillagerJob::Woodcutter,
                VillagerJob::Miner,
                VillagerJob::Fisherman,
                VillagerJob::Butcher,
                VillagerJob::Innkeeper,
                VillagerJob::TownCrier,
                VillagerJob::Priest,
                VillagerJob::Blacksmith,
                VillagerJob::Hearthkeeper,
            ];
            for i in 0..count {
                jobs.push(if i < VILLAGER_JOBS.len() {
                    VILLAGER_JOBS[i]
                } else if info.realm == RealmStyle::Hearthwake && i == VILLAGER_JOBS.len() {
                    VillagerJob::Hearthkeeper
                } else {
                    extra[(i - VILLAGER_JOBS.len()) % extra.len()]
                });
            }
            if info.kind == PlaceKind::Capital {
                if let Some(first) = jobs.first_mut() {
                    *first = VillagerJob::Ruler;
                }
            }
        },
    }
    jobs.truncate(count);
    jobs
}

/// Plan all people who live at a place.
pub fn plan_residents(info: &PlaceInfo) -> Vec<Villager> {
    let count = resident_count(info);
    let seed = place_seed(info);
    let jobs = job_roster(info, count);
    let realm = info.realm;
    let mut used_names = std::collections::HashSet::new();
    let mut named_names: Vec<Option<&'static str>> = vec![None; count];
    if realm == RealmStyle::Hearthwake {
        let suffix = info.hearthwake_suffix();
        let mut named_left: Vec<&HearthwakeNamedNpc> = HEARTHWAKE_NAMED_NPCS
            .iter()
            .filter(|npc| npc.place == suffix && npc.job != VillagerJob::Ruler)
            .collect();
        for (i, &job) in jobs.iter().enumerate() {
            if let Some(pos) = named_left.iter().position(|npc| npc.job == job) {
                named_names[i] = Some(named_left.remove(pos).name);
            }
        }
    }
    for name in named_names.iter().flatten() {
        used_names.insert((*name).to_owned());
    }
    jobs.into_iter()
        .enumerate()
        .map(move |(i, job)| {
            let mut home_off = home_offset(info, i, seed);
            let max_home = (info.radius - 2).max(4) as f32;
            let dist = (home_off.x as f32).hypot(home_off.y as f32);
            if dist > max_home {
                home_off = Vec2::new(
                    (home_off.x as f32 * max_home / dist).round() as i32,
                    (home_off.y as f32 * max_home / dist).round() as i32,
                );
            }
            let job_key = format!("{job:?}");
            // Use building markers when present: home is a bed spot and work
            // is the matching shop counter, smithy forge, tavern bar, etc.
            let home = crate::building_use::home_for(&info.buildings, i)
                .unwrap_or_else(|| info.voxel(home_off));
            let work_off = work_offset(info, job, i);
            let mut work = crate::building_use::work_for(&info.buildings, &job_key, i)
                .unwrap_or_else(|| info.voxel(work_off));
            if work == home {
                let alt = work_off + Vec2::new(1, 1);
                work = info.voxel(alt);
                if work == home {
                    work = info.voxel(work_off + Vec2::new(-1, 1));
                }
            }
            let stock_multiplier =
                crate::building_use::stock_multiplier(&info.buildings, &job_key, i);
            let (first_pool, last_pool) = if realm == RealmStyle::Hearthwake {
                (HEARTHWAKE_FIRST_NAMES, HEARTHWAKE_LAST_NAMES)
            } else {
                (FIRST_NAMES, LAST_NAMES)
            };
            let first = first_pool[mix(seed, i as u32 * 13 + 1) as usize % first_pool.len()];
            let last = last_pool[mix(seed, i as u32 * 29 + 7) as usize % last_pool.len()];
            let mut name = if let Some(named) = named_names[i] {
                named.to_owned()
            } else {
                let mut generated = format!("{first} {last}");
                if !used_names.insert(generated.clone()) {
                    generated = format!("{first} {last} {}", i + 1);
                    used_names.insert(generated.clone());
                }
                generated
            };
            if job == VillagerJob::Ruler {
                name = "Steward of Hearthwake".to_owned();
            }
            let shift = (mix(seed, i as u32 + 99) % 3) as u8;
            let schedule = DaySchedule {
                wake_hour: 5 + shift,
                work_start: 6 + shift,
                work_end: 17 + shift,
                dusk_hour: 18 + shift,
                sleep_hour: 20 + shift,
            };
            let voice = if realm == RealmStyle::Hearthwake {
                hearthwake_voice_line(job, &info.name)
            } else {
                let mut voice = format!("{} {}", job.voice_line(), format!("Welcome to {}.", info.name));
                if job == VillagerJob::TownCrier {
                    voice = format!(
                        "Hear the news of {}! Quests, markets and guard reports are posted near the square.",
                        info.name
                    );
                }
                if realm.label() != "Greenwood" && !RealmStyle::keeps_uniform(job) {
                    voice.push_str(&format!(" Fine {} cloth, made here.", realm.label()));
                }
                voice
            };
            Villager {
                id: format!("{}#{i:03}", info.id),
                place_id: info.id.clone(),
                place_name: info.name.clone(),
                name,
                job,
                home,
                work,
                schedule,
                voice,
                realm,
                alive: true,
                last_pos: None,
                stock_multiplier,
            }
        })
        .collect()
}

/// Pick the nearest hostile within range of a guard.
pub fn nearest_hostile<T: Copy>(
    guard_pos: Vec3<f32>,
    hostiles: impl IntoIterator<Item = (T, Vec3<f32>)>,
    range: f32,
) -> Option<T> {
    let range_sq = range * range;
    hostiles
        .into_iter()
        .filter_map(|(id, pos)| {
            let d = guard_pos.distance_squared(pos);
            (d <= range_sq).then_some((id, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Local trade multiplier for a place. 1.0 is the base price.
pub fn local_trade_multiplier(info: &PlaceInfo) -> f32 {
    let seed = place_seed(info);
    let kind_bias = match info.kind {
        PlaceKind::Capital => -0.10,
        PlaceKind::City => -0.05,
        PlaceKind::Town => 0.0,
        PlaceKind::Village => 0.04,
        PlaceKind::Dock => 0.02,
        PlaceKind::Farmstead => -0.08,
        _ => 0.05,
    };
    let wave = ((mix(seed, 0x7a11) % 1000) as f32 / 1000.0 - 0.5) * 0.24;
    (1.0 + kind_bias + wave).clamp(0.75, 1.3)
}

pub fn local_price(info: &PlaceInfo, offer: TradeOffer) -> u32 {
    ((offer.price as f32) * local_trade_multiplier(info)).round().max(1.0) as u32
}

pub fn price_for(info: &PlaceInfo, job: VillagerJob, item: &str) -> Option<u32> {
    job.goods()
        .iter()
        .find(|offer| offer.item == item)
        .map(|offer| local_price(info, *offer))
}

/// Prices used by the existing trade window. The local multiplier shifts every
/// good together so nearby towns can differ while trades stay balanced.
pub fn site_prices(info: &PlaceInfo) -> SitePrices {
    let mult = local_trade_multiplier(info);
    let mut values = HashMap::new();
    for good in Good::iter() {
        let base = match good {
            Good::Coin => 1.0,
            Good::Food => 0.75,
            Good::Flour => 0.6,
            Good::Meat => 0.8,
            Good::Ingredients => 0.55,
            Good::Wood => 0.45,
            Good::Stone => 0.45,
            Good::Tools => 1.35,
            Good::Armor => 1.7,
            Good::Potions => 1.1,
            Good::Recipe => 1.4,
            Good::Transportation => 1.0,
            Good::RoadSecurity => 0.6,
            Good::Territory(_) | Good::Terrain(_) => 0.3,
        };
        values.insert(good, base * mult);
    }
    SitePrices { values }
}

pub fn hour_from_time_of_day(seconds: f64) -> f32 {
    (seconds.rem_euclid(86_400.0) / 3600.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(kind: PlaceKind, layout: u8, center: Vec2<i32>) -> PlaceInfo {
        PlaceInfo {
            id: format!("test-{kind:?}-{layout}"),
            name: "Testholm".to_string(),
            kind,
            center,
            base_z: 40,
            radius: match kind {
                PlaceKind::Village => 28,
                PlaceKind::Town => 66,
                PlaceKind::City => 88,
                PlaceKind::Capital => 96,
                _ => 22,
            },
            layout,
            facing: Vec2::new(1, 0),
            realm: RealmStyle::from_seed(layout as u32),
            buildings: Vec::new(),
        }
    }

    #[test]
    fn village_and_town_spawn_people_with_jobs_and_homes() {
        let village = place(PlaceKind::Village, 0, Vec2::new(1000, 1000));
        let town = place(PlaceKind::Town, 1, Vec2::new(5000, 5000));
        let village_people = plan_residents(&village);
        let town_people = plan_residents(&town);
        assert!(
            (6..=14).contains(&village_people.len()),
            "village count {} out of range",
            village_people.len()
        );
        assert!(
            (20..=40).contains(&town_people.len()),
            "town count {} out of range",
            town_people.len()
        );
        for (world, people) in [(&village, &village_people), (&town, &town_people)] {
            let mut names = std::collections::HashSet::new();
            for v in people {
                assert!(names.insert(v.name.clone()), "duplicate name {}", v.name);
                assert!(!v.name.is_empty());
                assert_eq!(v.place_id, world.id);
                assert!(
                    v.home.x.is_finite() && v.home.y.is_finite() && v.home.z.is_finite(),
                    "{} has no finite home",
                    v.name
                );
                assert!(
                    v.work.x.is_finite() && v.work.y.is_finite() && v.work.z.is_finite(),
                    "{} has no finite work spot",
                    v.name
                );
                let h = Vec2::new(v.home.x, v.home.y);
                let c = Vec2::new(world.center.x as f32, world.center.y as f32);
                assert!(
                    (h - c).magnitude() <= world.radius as f32 + 1.0,
                    "{} lives outside the place",
                    v.name
                );
                assert_eq!(v.schedule.activity(12.0), Activity::Work, "{} at noon", v.name);
                assert_eq!(v.schedule.activity(23.0), Activity::Home, "{} at night", v.name);
                assert!(v.timetable_targets_home_and_work());
                assert!(!v.voice.is_empty());
                assert!(v.home != v.work, "{} works at home", v.name);
                assert!(!v.job.label().is_empty());
            }
        }
        assert_eq!(village_people.len(), resident_count(&village));
        assert_eq!(town_people.len(), resident_count(&town));
    }

    #[test]
    fn smith_sells_iron_goods_at_local_prices() {
        let village = place(PlaceKind::Village, 2, Vec2::new(9000, 9000));
        let people = plan_residents(&village);
        let smith = people
            .iter()
            .find(|v| v.job == VillagerJob::Blacksmith)
            .expect("a village should have a blacksmith");
        let goods = smith.goods();
        assert!(goods.iter().any(|g| g.item == "common.items.weapons.sword.iron_sword"));
        assert!(goods.iter().any(|g| g.item == "common.items.mineral.ingot.iron"));
        assert!(goods.iter().any(|g| g.item == "common.items.mineral.ore.iron"));
        assert!(smith.trades());
        let price = price_for(&village, VillagerJob::Blacksmith, "common.items.weapons.sword.iron_sword")
            .expect("iron sword must have a price");
        assert!(price > 0);
        let prices = site_prices(&village);
        assert!(prices.values.get(&Good::Coin).copied().unwrap_or(0.0) > 0.0);
        let merchant = people
            .iter()
            .find(|v| v.job == VillagerJob::Merchant)
            .expect("a village should have a merchant");
        assert!(merchant.trades());
        assert!(merchant.goods().iter().any(|g| g.item.contains("cheese")));
    }

    #[test]
    fn hearthwake_places_have_jobs_homes_and_realm_clothes() {
        let infos = hearthwake_place_infos(|_| 70);
        assert_eq!(infos.len(), 3);
        assert_eq!(
            crate::realm_hearthwake::world::HEARTHWAKE_PLACES
                .iter()
                .filter(|p| p.kind == crate::realm_hearthwake::world::HearthPlaceKind::Capital)
                .count(),
            1,
            "Hearthwake has exactly one capital"
        );
        let capital = infos
            .iter()
            .find(|info| info.kind == PlaceKind::Capital)
            .expect("hearthwake capital");
        assert!(plan_residents(capital).len() >= 100);
        let shirt = RealmStyle::Hearthwake.shirt_asset();
        assert!(crate::comp::Item::new_from_asset(shirt).is_ok());
        for info in &infos {
            assert_eq!(info.realm, RealmStyle::Hearthwake);
            let people = plan_residents(info);
            assert!(people.len() >= 12);
            let mut jobs = std::collections::HashSet::new();
            for person in &people {
                assert_eq!(person.realm, RealmStyle::Hearthwake);
                assert_eq!(person.place_name, info.name);
                jobs.insert(person.job);
                let home = Vec2::new(person.home.x, person.home.y);
                let center = Vec2::new(info.center.x as f32, info.center.y as f32);
                assert!((home - center).magnitude() <= info.radius as f32 + 1.0);
                let work = Vec2::new(person.work.x, person.work.y);
                assert!((work - center).magnitude() <= info.radius as f32 + 1.0);
                assert_ne!(person.home, person.work);
                assert!(!person.voice.is_empty());
                assert!(
                    !person.voice.contains("Welcome to"),
                    "Hearthwake voice must use realm dialogue, got {}",
                    person.voice
                );
                let loadout = person.job.loadout_asset_for(RealmStyle::Hearthwake);
                assert!(
                    loadout.starts_with("common.loadout.hearthwake."),
                    "Hearthwake job {:?} uses overworld loadout {loadout}",
                    person.job
                );
                let rel = loadout
                    .trim_start_matches("common.loadout.")
                    .replace('.', "/")
                    + ".ron";
                let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../assets/common/loadout")
                    .join(rel);
                assert!(path.is_file(), "missing Hearthwake loadout {}", path.display());
                if !person.is_ruler() {
                    let first = person.name.split(' ').next().unwrap_or("");
                    assert!(
                        HEARTHWAKE_FIRST_NAMES.contains(&first),
                        "Hearthwake name uses overworld pool: {}",
                        person.name
                    );
                }
            }
            assert!(jobs.contains(&VillagerJob::Hearthkeeper));
            assert!(jobs.contains(&VillagerJob::Farmer));
            assert!(jobs.contains(&VillagerJob::Blacksmith));
            assert!(jobs.contains(&VillagerJob::Merchant));
            assert!(jobs.contains(&VillagerJob::Guard));
        }
        let capital_people = plan_residents(capital);
        assert!(capital_people.iter().any(|p| p.job == VillagerJob::TownCrier));
        assert!(capital_people.iter().any(|p| p.job == VillagerJob::Priest));
        let rulers: Vec<_> = capital_people.iter().filter(|p| p.is_ruler()).collect();
        assert_eq!(rulers.len(), 1, "capital has one ruler");
        assert_eq!(rulers[0].name, crate::hearthwake_story::CAPITAL_RULER_TITLE);
    }

    #[test]
    fn hearthwake_named_npcs_and_realm_only_shops() {
        use crate::realm_hearthwake::world::{HEARTHWAKE_PLACES, HearthPlaceKind};
        let infos = hearthwake_place_infos(|_| 40);
        assert_eq!(infos.len(), HEARTHWAKE_PLACES.len());
        let expected_suffixes = ["-village", "-town", "-capital"];
        for (info, suffix) in infos.iter().zip(expected_suffixes) {
            assert!(info.id.ends_with(suffix), "{}", info.id);
            let people = plan_residents(info);
            let names: Vec<&str> = people.iter().map(|p| p.name.as_str()).collect();
            for named in HEARTHWAKE_NAMED_NPCS.iter().filter(|n| info.id.ends_with(&format!("-{}", n.place))) {
                assert!(names.contains(&named.name), "{} missing from {}", named.name, info.id);
            }
            // Every Hearthwake shop sells Hearthwake realm goods, never overworld stock.
            for person in &people {
                for offer in person.goods() {
                    assert!(
                        offer.item.starts_with("common.items.realm")
                            || offer.item.starts_with("common.items.survival.hearthwake_reach")
                            || offer.item.starts_with("common.items.consumable.potion"),
                        "{} sold overworld good {}",
                        person.name,
                        offer.item
                    );
                }
            }
        }
        let capital = infos.iter().find(|i| i.id.ends_with("-capital")).unwrap();
        let smiths: Vec<_> = plan_residents(capital)
            .into_iter()
            .filter(|p| p.job == VillagerJob::Blacksmith)
            .collect();
        assert!(smiths.len() >= 3, "capital forge district has three smiths");
        for name in ["Dagna Cinder", "Varek Ashford", "Fenn Ironbell"] {
            assert!(smiths.iter().any(|s| s.name == name), "missing forge smith {name}");
        }
        let village = infos.iter().find(|i| i.id.ends_with("-village")).unwrap();
        let town = infos.iter().find(|i| i.id.ends_with("-town")).unwrap();
        let village_farmer = plan_residents(village)
            .into_iter()
            .find(|p| p.job == VillagerJob::Farmer)
            .unwrap();
        let town_farmer = plan_residents(town)
            .into_iter()
            .find(|p| p.job == VillagerJob::Farmer)
            .unwrap();
        assert_ne!(village_farmer.goods(), town_farmer.goods(), "village and town stock differ");
        assert!(!village_farmer.goods().is_empty());
        let _ = HearthPlaceKind::Capital;
    }

    #[test]
    fn guard_targets_nearest_nearby_hostile() {
        let guard_pos = Vec3::new(0.0, 0.0, 40.0);
        let hostiles = [
            (10u64, Vec3::new(30.0, 0.0, 40.0)),
            (11, Vec3::new(8.0, 0.0, 40.0)),
            (12, Vec3::new(4.0, 0.0, 40.0)),
        ];
        assert_eq!(nearest_hostile(guard_pos, hostiles, 20.0), Some(12));
        assert_eq!(nearest_hostile(guard_pos, hostiles, 3.0), None);
        let far = [(99u64, Vec3::new(500.0, 0.0, 40.0))];
        assert_eq!(nearest_hostile(guard_pos, far, 20.0), None);
    }

    #[test]
    fn capital_and_city_have_large_populations() {
        let city = place(PlaceKind::City, 0, Vec2::new(0, 0));
        let capital = place(PlaceKind::Capital, 0, Vec2::new(0, 0));
        assert!(plan_residents(&city).len() >= 60);
        assert!(plan_residents(&capital).len() >= 100);
        let capital_people = plan_residents(&capital);
        assert!(capital_people.iter().any(|v| v.job == VillagerJob::TownCrier));
        assert!(capital_people.iter().any(|v| v.job == VillagerJob::Priest));
        assert_eq!(capital_people.iter().filter(|v| v.is_ruler()).count(), 1);
        let dock = place(PlaceKind::Dock, 0, Vec2::new(0, 0));
        let dock_people = plan_residents(&dock);
        assert!(dock_people.iter().any(|v| v.job == VillagerJob::Fisherman));
        let shrine = place(PlaceKind::Shrine, 0, Vec2::new(0, 0));
        assert!(plan_residents(&shrine).iter().any(|v| v.job == VillagerJob::Priest));
    }

    impl Villager {
        fn timetable_targets_home_and_work(&self) -> bool {
            self.target_pos(12.0) == self.work && self.target_pos(23.0) == self.home
        }
    }

    #[test]
    fn hearthwake_every_settlement_has_named_workers_for_every_job() {
        let infos = hearthwake_place_infos(|_| 40);
        for info in &infos {
            let people = plan_residents(info);
            let suffixes = info.hearthwake_suffix();
            for job in VillagerJob::ALL {
                assert!(
                    people.iter().any(|p| p.job == job),
                    "{} has no {:?}",
                    info.name,
                    job
                );
                let has_named = HEARTHWAKE_NAMED_NPCS.iter().any(|npc| {
                    npc.place == suffixes
                        && npc.job == job
                        && people.iter().any(|p| p.name == npc.name)
                });
                assert!(has_named, "{} has no named {:?}", info.name, job);
            }
            if info.kind == PlaceKind::Capital {
                assert!(people.iter().any(|p| p.is_ruler()));
            } else {
                assert!(!people.iter().any(|p| p.is_ruler()));
            }
            // Every job category is present in the settlement.
            for category in JobCategory::ALL {
                assert!(
                    people.iter().any(|p| p.job.category() == category),
                    "{} has no {} worker",
                    info.name,
                    category.label()
                );
            }
            for person in &people {
                if person.realm == RealmStyle::Hearthwake {
                    assert!(person.job.realm_wage() > 0);
                    assert!(person.job.work_loop_radius() > 0.0);
                }
            }
        }
    }

    #[test]
    fn hearthwake_realm_economy_pays_wages_and_buys_cooked_meals() {
        let mut economy = RealmEconomy::new();
        let wage = economy.pay_wage(VillagerJob::Blacksmith, PlaceKind::Capital);
        assert!(wage >= VillagerJob::Blacksmith.realm_wage());
        assert_eq!(economy.coins, wage);
        assert_eq!(economy.worker_payments, wage);
        assert_eq!(economy.workers_paid, 1);

        let dish = "common.items.realm_crops.hearthwake_reach.hw_glassbarley_porridge";
        let sale = economy
            .sell_cooked_meal(dish, 10, PlaceKind::Town)
            .expect("realm dish has tavern offer");
        assert_eq!(sale.quantity, 10);
        assert!(sale.price_each >= 10);
        assert_eq!(sale.total, sale.price_each * 10);
        assert_eq!(sale.farmer_paid + sale.tavern_keep, sale.total);
        assert!(sale.farmer_paid > sale.tavern_keep, "farmer gets most of the meal price");
        assert_eq!(economy.meal_purchases, 10);
        assert_eq!(economy.meal_spend, sale.total as u64);
        assert_eq!(economy.farmer_paid, sale.farmer_paid as u64);
        assert!(economy.sell_cooked_meal("common.items.food.cheese", 1, PlaceKind::Town).is_none());
        assert!(economy.sell_cooked_meal(dish, 0, PlaceKind::Town).is_none());
        assert!(VillagerJob::Innkeeper.buys_cooked_meals());
        assert!(VillagerJob::Baker.buys_cooked_meals());
        assert!(VillagerJob::Hearthkeeper.buys_cooked_meals());
        assert!(!VillagerJob::Guard.buys_cooked_meals());
    }
    #[test]
    fn building_markers_drive_bed_work_and_shop_stock() {
        use crate::building_use::BuildingUse;
        let mut info = place(PlaceKind::Town, 1, Vec2::new(0, 0));
        let b = |id: &str, kind: &str, home: Option<&str>, shop: Option<&str>, sleep: Vec<[i32; 3]>, stock: Vec<[i32; 3]>, work: Vec<[i32; 3]>| BuildingUse {
            building_id: id.to_string(),
            kind: kind.to_string(),
            home_id: home.map(str::to_string),
            shop_id: shop.map(str::to_string),
            household: None,
            sleep_spots: sleep,
            stock_spots: stock,
            work_spots: work,
        };
        info.buildings = vec![
            b("home-00", "Cottage", Some("home-00"), None, vec![[4, 4, 40]], vec![], vec![]),
            b("shop-00", "Shop", None, Some("shop-00"), vec![], vec![[10, 10, 40], [9, 10, 40]], vec![[10, 10, 40]]),
            b("smithy-00", "Smithy", None, None, vec![], vec![], vec![[20, 20, 40]]),
            b("tavern-00", "Tavern", None, None, vec![], vec![[30, 30, 40]], vec![[30, 30, 40]]),
        ];
        let people = plan_residents(&info);
        assert!(!people.is_empty());
        let mut saw_merchant = false;
        let mut saw_smith = false;
        let mut saw_innkeeper = false;
        for v in &people {
            // Every villager sleeps in the cottage bed at night.
            assert_eq!(v.home, Vec3::new(4.5, 4.5, 40.0));
            assert_eq!(v.activity(23.0), Activity::Home);
            assert_eq!(v.target_pos(23.0), v.home);
            assert_eq!(v.activity(12.0), Activity::Work);
            assert_eq!(v.target_pos(12.0), v.work);
            match v.job {
                VillagerJob::Merchant => {
                    saw_merchant = true;
                    assert_eq!(v.work, Vec3::new(11.5, 10.5, 40.0));
                    assert_eq!(v.stock_multiplier, 2);
                }
                VillagerJob::Blacksmith => {
                    saw_smith = true;
                    assert_eq!(v.work, Vec3::new(21.5, 20.5, 40.0));
                }
                VillagerJob::Innkeeper => {
                    saw_innkeeper = true;
                    assert_eq!(v.work, Vec3::new(31.5, 30.5, 40.0));
                }
                _ => {}
            }
        }
        assert!(saw_merchant || saw_smith || saw_innkeeper, "town has no shop/smith/tavern worker");
    }

}
