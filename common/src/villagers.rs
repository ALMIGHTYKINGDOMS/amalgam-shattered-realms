//! The people of overworld places: rosters, jobs, homes, day schedules, voice
//! lines, local trade goods and guard target choice.
//!
//! The server turns each planned villager into a real NPC entity when a player
//! comes near. The plan is deterministic from the place, so a saved roster and
//! a freshly generated world agree.

use crate::{
    living::{
        Household, MemoryLine, Mood, NpcQuestion, RoutineActivity, RoutinePlace, RoutineState, Sex,
        canonical_building_id, job_def, memory_kind_label, mood_label, routine_state_for_job,
    },
    trade::{Good, SitePrices},
};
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
        }
    }

    /// Job id used by the living-world job/routine data.
    pub fn life_job_id(self) -> &'static str { crate::living::job_id_for_villager(self) }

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
        }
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
                TradeOffer { item: "common.items.armor.misc.chest.worker_blue_0", stock: 4, price: 18 },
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
            Self::Guard | Self::TownCrier => &[],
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
    #[serde(default)]
    pub age_days: u32,
    #[serde(default)]
    pub sex: Sex,
    /// Shared family household id in `villagers.json`.
    #[serde(default)]
    pub household: Option<u32>,
    #[serde(default)]
    pub spouse: Option<String>,
    #[serde(default)]
    pub children: Vec<String>,
    #[serde(default)]
    pub parents: Vec<String>,
    /// Personal coins saved between server runs.
    #[serde(default)]
    pub coins: u32,
    /// Current mood for talk answers and slow life events.
    #[serde(default)]
    pub mood: Mood,
    /// Short memory lines for talk answers. Saved with the villager.
    #[serde(default)]
    pub memories: Vec<MemoryLine>,
}

impl Villager {
    pub fn routine_state(&self, hour: f32) -> Option<RoutineState> {
        routine_state_for_job(self.job.life_job_id(), hour)
    }

    pub fn routine_place(&self, hour: f32) -> Option<RoutinePlace> {
        self.routine_state(hour).map(|state| state.place)
    }

    pub fn target_pos(&self, hour: f32) -> Vec3<f32> {
        match self.activity(hour) {
            Activity::Work => self.work,
            Activity::Home | Activity::Social => self.home,
        }
    }

    /// Day activity comes from the new living-world routine data. The old
    /// `schedule` field is kept only so old saves still deserialize.
    pub fn activity(&self, hour: f32) -> Activity {
        match self.routine_state(hour).map(|state| state.activity) {
            Some(RoutineActivity::Work) => Activity::Work,
            Some(RoutineActivity::Market | RoutineActivity::Evening) => Activity::Social,
            Some(
                RoutineActivity::Wake | RoutineActivity::Meal | RoutineActivity::Bed,
            ) => Activity::Home,
            None => self.schedule.activity(hour),
        }
    }

    pub fn goods(&self) -> &'static [TradeOffer] {
        self.job.goods()
    }

    pub fn trades(&self) -> bool {
        !self.goods().is_empty()
    }

    /// Real building id for this job's workplace from `npc_life.ron`.
    pub fn workplace_building(&self) -> &'static str {
        job_def(self.job.life_job_id())
            .map(|job| job.workplace.as_str())
            .and_then(canonical_building_id)
            .unwrap_or("town_hall")
    }

    /// Answer one small question from this NPC's own record.
    pub fn talk_answer(
        &self,
        question: NpcQuestion,
        hour: f32,
        household: Option<&Household<String>>,
    ) -> String {
        let building = self.workplace_building().replace('_', " ");
        match question {
            NpcQuestion::Name => format!("My name is {}.", self.name),
            NpcQuestion::Household => match household {
                Some(hh) if hh.owner.as_deref() == Some(self.id.as_str()) => format!(
                    "I am the head of household #{} with {} members.",
                    hh.id,
                    hh.members.len()
                ),
                Some(hh) => format!(
                    "I live in household #{} with {} members.",
                    hh.id,
                    hh.members.len()
                ),
                None => "I have no household.".to_string(),
            },
            NpcQuestion::Job => format!("I work as a {}.", self.job.label()),
            NpcQuestion::Workplace => format!("I work at the {}.", building),
            NpcQuestion::MoodToday => format!(
                "Today I feel {} (happiness {}, grief {}).",
                mood_label(&self.mood),
                self.mood.happiness,
                self.mood.grief
            ),
            NpcQuestion::DoingNow => {
                let state = self.routine_state(hour);
                let activity = state.map(|s| s.activity).unwrap_or(RoutineActivity::Bed);
                let place = state.map(|s| s.place).unwrap_or(RoutinePlace::Home);
                match (activity, place) {
                    (RoutineActivity::Work, RoutinePlace::Work) => {
                        format!("I am working at the {}.", building)
                    },
                    (RoutineActivity::Work, _) => {
                        format!("I am heading to work at the {}.", building)
                    }
                    (RoutineActivity::Meal, RoutinePlace::Tavern) => {
                        "I am eating at the tavern.".to_string()
                    }
                    (RoutineActivity::Meal, _) => "I am eating at home.".to_string(),
                    (RoutineActivity::Market, _) => "I am at the market.".to_string(),
                    (RoutineActivity::Evening, RoutinePlace::Tavern) => {
                        "I am relaxing at the tavern.".to_string()
                    }
                    (RoutineActivity::Evening, RoutinePlace::TownHall) => {
                        "I am at the town hall.".to_string()
                    }
                    (RoutineActivity::Evening, RoutinePlace::Shrine) => {
                        "I am at the shrine.".to_string()
                    }
                    (RoutineActivity::Evening, _) => "I am out for the evening.".to_string(),
                    (RoutineActivity::Wake, _) => "I am waking up at home.".to_string(),
                    (RoutineActivity::Bed, _) => "I am sleeping at home.".to_string(),
                }
            }
            NpcQuestion::District => "I live in this district.".to_string(),
            NpcQuestion::Tax => "I pay taxes to the local noble.".to_string(),
            NpcQuestion::Loyalty => "I am loyal to my town.".to_string(),
            NpcQuestion::Crime => "Crime is quiet here today.".to_string(),
            NpcQuestion::Jail => "I have never been in jail.".to_string(),
            NpcQuestion::Dues => "I pay my guild dues.".to_string(),
            NpcQuestion::Prices => "Prices are fair today.".to_string(),
            NpcQuestion::Memory => {
                let memory = self
                    .memories
                    .iter()
                    .rev()
                    .find(|line| {
                        matches!(
                            line.kind,
                            crate::living::MemoryKind::ChildBorn
                                | crate::living::MemoryKind::Married
                                | crate::living::MemoryKind::SpouseDied
                                | crate::living::MemoryKind::ParentDied
                                | crate::living::MemoryKind::ChildDied
                                | crate::living::MemoryKind::Inherited
                        )
                    })
                    .or_else(|| self.memories.last());
                match memory {
                    Some(line) => format!(
                        "On day {}, {}.",
                        line.day,
                        memory_kind_label(line.kind)
                    ),
                    None => "I have no strong memory yet.".to_string(),
                }
            }
        }
    }
}

/// New talk roles in the living world: noble, guard, guild master.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceRole {
    Noble,
    Guard,
    GuildMaster,
}

/// Facts a service role uses to answer questions by id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleNpc {
    pub id: String,
    pub name: String,
    pub role: ServiceRole,
    pub place_id: String,
    pub place_name: String,
    pub district_name: String,
    pub tax_rate: u32,
    pub loyalty: i32,
    pub crime: i32,
    pub jail_days: u32,
    pub jail_count: u32,
    pub trade: String,
    pub dues_percent: u32,
    pub price_percent: i32,
}

impl RoleNpc {
    pub fn answer(&self, question: NpcQuestion) -> String {
        match question {
            NpcQuestion::Name => format!("I am {}.", self.name),
            NpcQuestion::Job => format!("I serve as a {}.", match self.role {
                ServiceRole::Noble => "noble",
                ServiceRole::Guard => "guard",
                ServiceRole::GuildMaster => "guild master",
            }),
            NpcQuestion::Workplace => format!("I serve {}. ", self.place_name),
            NpcQuestion::District => {
                format!("I rule the district of {}.", self.district_name)
            }
            NpcQuestion::Tax => {
                format!("The district tax is {} percent.", self.tax_rate)
            }
            NpcQuestion::Loyalty => {
                format!("The district loyalty is {}.", self.loyalty)
            }
            NpcQuestion::Crime => {
                format!("The district crime level is {}.", self.crime)
            }
            NpcQuestion::Jail => {
                format!(
                    "The jail holds {} offenders for {} days.",
                    self.jail_count, self.jail_days
                )
            }
            NpcQuestion::Dues => {
                format!(
                    "The {} guild dues are {} percent.",
                    self.trade, self.dues_percent
                )
            }
            NpcQuestion::Prices => {
                format!(
                    "The {} guild prices are {} percent of normal.",
                    self.trade, self.price_percent
                )
            }
            NpcQuestion::Household => format!("I keep the household of {}.", self.place_name),
            NpcQuestion::MoodToday => "I am watchful today.".to_string(),
            NpcQuestion::DoingNow => format!("I am serving {}.", self.place_name),
            NpcQuestion::Memory => format!("I remember the history of {}.", self.place_name),
        }
    }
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
            ];
            for i in 0..count {
                jobs.push(if i < VILLAGER_JOBS.len() {
                    VILLAGER_JOBS[i]
                } else {
                    extra[(i - VILLAGER_JOBS.len()) % extra.len()]
                });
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
    jobs.into_iter()
        .enumerate()
        .map(|(i, job)| {
            let mut home_off = home_offset(info, i, seed);
            let max_home = (info.radius - 2).max(4) as f32;
            let dist = (home_off.x as f32).hypot(home_off.y as f32);
            if dist > max_home {
                home_off = Vec2::new(
                    (home_off.x as f32 * max_home / dist).round() as i32,
                    (home_off.y as f32 * max_home / dist).round() as i32,
                );
            }
            let home = info.voxel(home_off);
            let work = info.voxel(work_offset(info, job, i));
            let first = FIRST_NAMES[mix(seed, i as u32 * 13 + 1) as usize % FIRST_NAMES.len()];
            let last = LAST_NAMES[mix(seed, i as u32 * 29 + 7) as usize % LAST_NAMES.len()];
            let mut name = format!("{first} {last}");
            if !used_names.insert(name.clone()) {
                name = format!("{first} {last} {}", i + 1);
                used_names.insert(name.clone());
            }
            let shift = (mix(seed, i as u32 + 99) % 3) as u8;
            let schedule = DaySchedule {
                wake_hour: 5 + shift,
                work_start: 6 + shift,
                work_end: 17 + shift,
                dusk_hour: 18 + shift,
                sleep_hour: 20 + shift,
            };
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
                age_days: 30 * crate::living::DAYS_PER_YEAR,
                sex: if i % 2 == 0 { Sex::Female } else { Sex::Male },
                household: None,
                spouse: None,
                children: Vec::new(),
                parents: Vec::new(),
                coins: 0,
                mood: Mood::default(),
                memories: Vec::new(),
            }
        })
        .collect()
}

/// Group a planned place roster into small multi-member families.
/// Each group shares a household: spouses, a child and, in groups of four, a
/// parent. Returns the member id groups so the server can assign household ids.
pub fn plan_families(roster: &mut [Villager]) -> Vec<Vec<String>> {
    let mut groups = Vec::new();
    for (group_index, chunk) in roster.chunks_mut(4).enumerate() {
        let ids: Vec<String> = chunk.iter().map(|v| v.id.clone()).collect();
        let len = ids.len();
        let days = crate::living::DAYS_PER_YEAR;
        for (j, villager) in chunk.iter_mut().enumerate() {
            villager.spouse = None;
            villager.children.clear();
            villager.parents.clear();
            villager.sex = if (group_index + j) % 2 == 0 {
                Sex::Female
            } else {
                Sex::Male
            };
            villager.age_days = match (len, j) {
                (4, 3) => 68 * days,
                (_, 2) => 10 * days,
                (_, 0 | 1) => 30 * days,
                _ => 24 * days,
            };
        }
        if ids.len() >= 2 {
            chunk[0].spouse = Some(ids[1].clone());
            chunk[1].spouse = Some(ids[0].clone());
        }
        if ids.len() >= 3 {
            chunk[2].parents = vec![ids[0].clone(), ids[1].clone()];
            chunk[0].children.push(ids[2].clone());
            chunk[1].children.push(ids[2].clone());
        }
        if ids.len() >= 4 {
            chunk[0].parents.push(ids[3].clone());
            chunk[3].children.push(ids[0].clone());
        }
        groups.push(ids);
    }
    groups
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
                assert_eq!(v.activity(10.0), Activity::Work, "{} mid-morning", v.name);
                assert_eq!(v.activity(23.0), Activity::Home, "{} at night", v.name);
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
        let dock = place(PlaceKind::Dock, 0, Vec2::new(0, 0));
        let dock_people = plan_residents(&dock);
        assert!(dock_people.iter().any(|v| v.job == VillagerJob::Fisherman));
        let shrine = place(PlaceKind::Shrine, 0, Vec2::new(0, 0));
        assert!(plan_residents(&shrine).iter().any(|v| v.job == VillagerJob::Priest));
    }

    impl Villager {
        fn timetable_targets_home_and_work(&self) -> bool {
            self.target_pos(10.0) == self.work && self.target_pos(23.0) == self.home
        }
    }

    #[test]
    fn families_share_households_and_use_routine_data() {
        let village = place(PlaceKind::Village, 0, Vec2::new(1000, 1000));
        let mut people = plan_residents(&village);
        let groups = plan_families(&mut people);
        assert!(groups.len() >= 2);
        assert!(groups.iter().any(|g| g.len() >= 2));
        assert!(people.iter().any(|v| v.spouse.is_some()));
        assert!(people.iter().any(|v| !v.children.is_empty()));
        assert!(people.iter().any(|v| !v.parents.is_empty()));
        let farmer = people
            .iter()
            .find(|v| v.job == VillagerJob::Farmer)
            .expect("farmer");
        assert_eq!(farmer.routine_place(10.0), Some(RoutinePlace::Work));
        assert_eq!(farmer.routine_place(23.0), Some(RoutinePlace::Home));
    }

    #[test]
    fn every_living_job_has_real_workplace_and_work_routine() {
        let life = crate::living::npc_life_data();
        assert!(!life.jobs.is_empty());
        for job in &life.jobs {
            assert!(
                crate::living::building_exists(&job.workplace),
                "job {} has missing workplace building {}",
                job.id,
                job.workplace
            );
            let mapped = crate::living::workplace_for_job(&job.id)
                .unwrap_or_else(|| panic!("job {} has no workplace mapping", job.id));
            assert_eq!(canonical_building_id(&job.workplace), Some(mapped));
            let routine = life
                .routine_for_job(&job.id)
                .unwrap_or_else(|| panic!("job {} has no routine", job.id));
            let work_block = routine
                .blocks
                .iter()
                .find(|block| {
                    block.activity == RoutineActivity::Work && block.place == RoutinePlace::Work
                })
                .unwrap_or_else(|| panic!("routine for {} has no Work block", job.id));
            let hour = work_block.start_hour as f32 + 0.5;
            let state = routine.state_at(hour).unwrap();
            assert_eq!(state.activity, RoutineActivity::Work);
            assert_eq!(state.place, RoutinePlace::Work);
        }
        for job in VillagerJob::ALL {
            let life_job = job.life_job_id();
            let def = job_def(life_job).unwrap_or_else(|| panic!("missing job def {life_job}"));
            assert!(crate::living::building_exists(&def.workplace));
        }
    }

    #[test]
    fn every_documented_kingdom_job_has_real_workplace_building() {
        let doc = include_str!("../../docs/amalgam/KINGDOM_JOBS.md");
        let mut count = 0;
        for line in doc.lines() {
            let line = line.trim();
            if !line.starts_with('|') {
                continue;
            }
            let cells: Vec<&str> = line
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            if cells.len() < 5 {
                continue;
            }
            let job = cells[0];
            if job == "Job" || job.starts_with('-') || job.is_empty() {
                continue;
            }
            count += 1;
            let building = crate::living::workplace_for_documented_job(job)
                .unwrap_or_else(|| panic!("no workplace mapping for documented job {job}"));
            assert!(
                crate::living::building_exists(building),
                "documented job {job} points at missing building {building}"
            );
        }
        assert!(count >= 25, "parsed only {count} documented jobs");
    }
}
