//! Noble ranks, traits, districts, and district map data for player kingdoms.
//!
//! All fields are serializable with serde defaults so older kingdom saves
//! load and then get their districts created by `Kingdom::ensure_districts`.

use crate::terrain::Block;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vek::{Rgb, Vec3};

/// A district with loyalty at or below this value defects or rebels.
pub const DISTRICT_REBEL_LOYALTY: i32 = 15;
/// Default noble rent share of a district's tax income, in percent.
pub const NOBLE_RENT_BASE_PERCENT: u32 = 25;
/// Maximum district tax rate in percent.
pub const MAX_DISTRICT_TAX_RATE: u32 = 50;
/// Default district tax rate in percent.
pub const DEFAULT_DISTRICT_TAX_RATE: u32 = 10;
/// Maximum length of a granted noble title.
pub const MAX_NOBLE_TITLE_LEN: usize = 48;
/// Coins a noble pays for one festival day.
pub const FESTIVAL_COST_COINS: u64 = 30;
/// Market price and sales bonus during an active festival, in percent.
pub const FESTIVAL_MARKET_BONUS_PERCENT: u32 = 25;
/// Daily upkeep coins for one noble household retinue.
pub const RETINUE_UPKEEP_PER_DAY: u64 = 1;
/// Sales bonus from festival market stalls while a festival runs, in percent.
pub const FESTIVAL_STALL_BONUS_PERCENT: u32 = 10;
/// Hour villagers gather at the square on a festival day.
pub const FESTIVAL_GATHER_HOUR: f32 = 10.0;
/// Hour villagers leave the square after a festival day.
pub const FESTIVAL_LEAVE_HOUR: f32 = 18.0;
/// Days with no reported crime before a corrupt noble recovers.
pub const CORRUPT_RECOVERY_DAYS: u64 = 7;
/// Days a district feud lasts before it ends on its own.
pub const FEUD_DURATION_DAYS: u64 = 14;
/// Coins the crown pays for a peace payment that ends a feud.
pub const FEUD_PEACE_COST_COINS: u64 = 40;
/// Production percent in a district that is in an active feud.
pub const FEUD_PRODUCTION_PERCENT: u32 = 80;

fn default_tax_rate() -> u32 { DEFAULT_DISTRICT_TAX_RATE }
fn default_loyalty() -> i32 { 55 }
fn default_happiness() -> i32 { 50 }

/// Noble rank from lowest court office up to ruler.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NobleRank {
    CourtAdvisor,
    GuildMaster,
    Bailiff,
    TaxCollector,
    Steward,
    Baron,
    Earl,
    Duke,
    Ruler,
}

impl NobleRank {
    pub const ALL: [NobleRank; 9] = [
        NobleRank::CourtAdvisor,
        NobleRank::GuildMaster,
        NobleRank::Bailiff,
        NobleRank::TaxCollector,
        NobleRank::Steward,
        NobleRank::Baron,
        NobleRank::Earl,
        NobleRank::Duke,
        NobleRank::Ruler,
    ];

    pub fn key(self) -> &'static str {
        match self {
            NobleRank::CourtAdvisor => "court-advisor",
            NobleRank::GuildMaster => "guild-master",
            NobleRank::Bailiff => "bailiff",
            NobleRank::TaxCollector => "tax-collector",
            NobleRank::Steward => "steward",
            NobleRank::Baron => "baron",
            NobleRank::Earl => "earl",
            NobleRank::Duke => "duke",
            NobleRank::Ruler => "ruler",
        }
    }

    /// Next higher rank for promotion. Dukes and rulers cannot be promoted.
    pub fn promote(self) -> Option<NobleRank> {
        match self {
            NobleRank::CourtAdvisor => Some(NobleRank::GuildMaster),
            NobleRank::GuildMaster => Some(NobleRank::Bailiff),
            NobleRank::Bailiff => Some(NobleRank::TaxCollector),
            NobleRank::TaxCollector => Some(NobleRank::Steward),
            NobleRank::Steward => Some(NobleRank::Baron),
            NobleRank::Baron => Some(NobleRank::Earl),
            NobleRank::Earl => Some(NobleRank::Duke),
            NobleRank::Duke | NobleRank::Ruler => None,
        }
    }

    /// Next lower rank for demotion. Court advisors and rulers cannot be demoted.
    pub fn demote(self) -> Option<NobleRank> {
        match self {
            NobleRank::Ruler => None,
            NobleRank::CourtAdvisor => None,
            NobleRank::GuildMaster => Some(NobleRank::CourtAdvisor),
            NobleRank::Bailiff => Some(NobleRank::GuildMaster),
            NobleRank::TaxCollector => Some(NobleRank::Bailiff),
            NobleRank::Steward => Some(NobleRank::TaxCollector),
            NobleRank::Baron => Some(NobleRank::Steward),
            NobleRank::Earl => Some(NobleRank::Baron),
            NobleRank::Duke => Some(NobleRank::Earl),
        }
    }
}

/// Traits of a noble. Each trait changes district numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NobleTraits {
    #[serde(default)]
    pub greedy: bool,
    #[serde(default)]
    pub just: bool,
    #[serde(default)]
    pub competent: bool,
    #[serde(default)]
    pub corrupt: bool,
}

impl NobleTraits {
    /// Deterministic traits for a newly appointed noble or default district lord.
    pub fn from_seed(seed: u64) -> Self {
        let mut bits = seed ^ 0x9E37_79B9_7F4A_7C15;
        bits = bits.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let roll = |shift: u32| ((bits >> shift) & 0xFF) < 0x66;
        let greedy = roll(0);
        let just = roll(8);
        let competent = roll(16);
        let corrupt = roll(24) && !just;
        Self {
            greedy,
            just,
            competent,
            corrupt,
        }
    }

    pub fn modifiers(self) -> NobleModifiers {
        let mut production_percent = 0i32;
        let mut tax_income_percent = 0i32;
        let mut happiness_delta = 0i32;
        let mut loyalty_delta = 0i32;
        let mut crime_delta = 0i32;
        let mut rent_percent = NOBLE_RENT_BASE_PERCENT as i32;
        if self.greedy {
            rent_percent += 15;
            happiness_delta -= 12;
            loyalty_delta -= 8;
            crime_delta += 5;
        }
        if self.just {
            rent_percent -= 5;
            happiness_delta += 12;
            loyalty_delta += 12;
            crime_delta -= 8;
        }
        if self.competent {
            production_percent += 20;
            tax_income_percent += 15;
            loyalty_delta += 4;
        }
        if self.corrupt {
            rent_percent += 10;
            production_percent -= 10;
            tax_income_percent -= 15;
            happiness_delta -= 10;
            loyalty_delta -= 15;
            crime_delta += 15;
        }
        NobleModifiers {
            production_percent,
            tax_income_percent,
            happiness_delta,
            loyalty_delta,
            crime_delta,
            noble_share_percent: rent_percent.clamp(0, 80) as u32,
        }
    }
}

/// Numbers produced by noble traits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NobleModifiers {
    pub production_percent: i32,
    pub tax_income_percent: i32,
    pub happiness_delta: i32,
    pub loyalty_delta: i32,
    pub crime_delta: i32,
    pub noble_share_percent: u32,
}

impl Default for NobleModifiers {
    fn default() -> Self {
        NobleTraits::default().modifiers()
    }
}

/// Small household kept by a noble and paid from the rent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Retinue {
    #[serde(default = "default_retinue_guards")]
    pub guards: u32,
    #[serde(default = "default_retinue_one")]
    pub stewards: u32,
    #[serde(default = "default_retinue_one")]
    pub tax_collectors: u32,
    /// Days the retinue could not be paid.
    #[serde(default)]
    pub unpaid_days: u32,
    /// Resentment toward the ruler from unpaid upkeep.
    #[serde(default)]
    pub resentment: u32,
}

fn default_retinue_guards() -> u32 { 2 }
fn default_retinue_one() -> u32 { 1 }

impl Default for Retinue {
    fn default() -> Self {
        Self {
            guards: default_retinue_guards(),
            stewards: default_retinue_one(),
            tax_collectors: default_retinue_one(),
            unpaid_days: 0,
            resentment: 0,
        }
    }
}

impl Retinue {
    pub fn size(&self) -> u32 {
        self.guards
            .saturating_add(self.stewards)
            .saturating_add(self.tax_collectors)
    }

    pub fn upkeep_coins(&self) -> u64 {
        if self.size() == 0 {
            0
        } else {
            RETINUE_UPKEEP_PER_DAY
        }
    }
}

/// A noble who owns a district.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Noble {
    #[serde(default)]
    pub id: Uuid,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_noble_rank")]
    pub rank: NobleRank,
    #[serde(default)]
    pub district_id: u32,
    #[serde(default)]
    pub traits: NobleTraits,
    #[serde(default)]
    pub title: String,
    /// Coins held by the noble. Part of kingdom coin conservation.
    #[serde(default)]
    pub coins: u64,
    /// Small household of guards, steward and tax collector.
    #[serde(default)]
    pub retinue: Retinue,
    /// Day of the last reported crime in this noble's district.
    #[serde(default)]
    pub last_crime_day: Option<u64>,
    /// Days without a crime while the noble is corrupt.
    #[serde(default)]
    pub corrupt_calm_days: u32,
}

fn default_noble_rank() -> NobleRank { NobleRank::CourtAdvisor }

impl Noble {
    pub fn new(id: Uuid, name: String, rank: NobleRank, district_id: u32) -> Self {
        let seed = (id.as_u128() as u64) ^ ((id.as_u128() >> 64) as u64) ^ u64::from(district_id);
        Self {
            id,
            name,
            rank,
            district_id,
            traits: NobleTraits::from_seed(seed),
            title: String::new(),
            coins: 0,
            retinue: Retinue::default(),
            last_crime_day: None,
            corrupt_calm_days: 0,
        }
    }

    pub fn modifiers(&self) -> NobleModifiers { self.traits.modifiers() }

    /// Record a crime in this noble's district. Calm days reset to zero.
    pub fn note_crime(&mut self, day: u64) {
        self.last_crime_day = Some(day);
        self.corrupt_calm_days = 0;
    }

    /// Advance corruption recovery one day. A corrupt noble recovers after
    /// seven days with no reported crime. Returns true on the day it clears.
    pub fn advance_corruption_day(&mut self, day: u64) -> bool {
        if !self.traits.corrupt {
            self.corrupt_calm_days = 0;
            return false;
        }
        if self.last_crime_day.is_some_and(|last| last >= day) {
            self.corrupt_calm_days = 0;
            return false;
        }
        self.corrupt_calm_days = self.corrupt_calm_days.saturating_add(1);
        if self.corrupt_calm_days >= CORRUPT_RECOVERY_DAYS as u32 {
            self.traits.corrupt = false;
            self.corrupt_calm_days = 0;
            true
        } else {
            false
        }
    }

    /// True when the noble is corrupt today.
    pub fn is_corrupt(&self) -> bool { self.traits.corrupt }
}

/// Guild trade type. One guild exists per trade and kingdom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GuildTrade {
    Smiths,
    Farmers,
    Merchants,
}

impl GuildTrade {
    pub const ALL: [GuildTrade; 3] = [GuildTrade::Smiths, GuildTrade::Farmers, GuildTrade::Merchants];

    pub fn key(self) -> &'static str {
        match self {
            GuildTrade::Smiths => "smiths",
            GuildTrade::Farmers => "farmers",
            GuildTrade::Merchants => "merchants",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GuildTrade::Smiths => "Smiths Guild",
            GuildTrade::Farmers => "Farmers Guild",
            GuildTrade::Merchants => "Merchants Guild",
        }
    }
}

/// One guild with a guild master, dues and a price effect in its trade.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guild {
    #[serde(default)]
    pub id: Uuid,
    #[serde(default = "default_guild_trade")]
    pub trade: GuildTrade,
    #[serde(default)]
    pub district_id: u32,
    #[serde(default)]
    pub master_id: Uuid,
    #[serde(default)]
    pub master_name: String,
    #[serde(default = "default_guild_dues")]
    pub dues_percent: u32,
    #[serde(default)]
    pub dues_collected: u64,
    /// Price change in this trade in percent. Negative means lower prices.
    #[serde(default = "default_guild_price_effect")]
    pub price_effect_percent: i32,
}

fn default_guild_trade() -> GuildTrade { GuildTrade::Smiths }
fn default_guild_dues() -> u32 { 5 }
fn default_guild_price_effect() -> i32 { -5 }

impl Guild {
    pub fn new(id: Uuid, trade: GuildTrade, district_id: u32) -> Self {
        let seed = (id.as_u128() as u64) ^ u64::from(district_id) ^ (trade as u64);
        let master_id = Uuid::from_u128((id.as_u128() ^ u128::from(seed) ^ 0x600D_5EED).max(1));
        Self {
            id,
            trade,
            district_id,
            master_id,
            master_name: format!("Guild Master of {}", trade.label()),
            dues_percent: default_guild_dues(),
            dues_collected: 0,
            price_effect_percent: default_guild_price_effect(),
        }
    }

    /// Price multiplier percent for this trade (100 is normal).
    pub fn price_percent(&self) -> i32 { (100 + self.price_effect_percent).clamp(1, 200) }

    /// Collect guild dues from district production and update the price effect.
    pub fn advance_day(&mut self, district_production: u64) {
        let rate = u64::from(self.dues_percent.min(50));
        let mut dues = district_production.saturating_mul(rate) / 100;
        if dues == 0 && district_production > 0 && rate > 0 {
            dues = 1;
        }
        self.dues_collected = self.dues_collected.saturating_add(dues);
        self.price_effect_percent = -(self.dues_percent.min(20) as i32);
    }
}

impl Default for GuildTrade {
    fn default() -> Self { GuildTrade::Smiths }
}

/// Client-safe guild data for the map and kingdom page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuildView {
    pub id: Uuid,
    pub trade: GuildTrade,
    pub district_id: u32,
    pub master_name: String,
    pub dues_percent: u32,
    pub dues_collected: u64,
    pub price_effect_percent: i32,
}

impl Guild {
    pub fn view(&self) -> GuildView {
        GuildView {
            id: self.id,
            trade: self.trade,
            district_id: self.district_id,
            master_name: self.master_name.clone(),
            dues_percent: self.dues_percent,
            dues_collected: self.dues_collected,
            price_effect_percent: self.price_effect_percent,
        }
    }
}

/// A noble-paid festival day on the kingdom calendar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FestivalDay {
    #[serde(default)]
    pub day: u64,
    #[serde(default)]
    pub district_id: u32,
    #[serde(default)]
    pub noble_id: Uuid,
    #[serde(default)]
    pub cost_coins: u64,
    #[serde(default)]
    pub decorations: bool,
    #[serde(default)]
    pub market_bonus_percent: u32,
    /// Stall trade bonus while the festival runs, in percent.
    #[serde(default)]
    pub stall_bonus_percent: u32,
    /// Music source position at the festival square.
    #[serde(default)]
    pub music_pos: Option<Vec3<i32>>,
}

/// Client-safe festival data for the map and kingdom page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FestivalView {
    pub day: u64,
    pub district_id: u32,
    pub district_name: String,
    pub noble_name: String,
    pub cost_coins: u64,
    pub decorations: bool,
    pub market_bonus_percent: u32,
    #[serde(default)]
    pub stall_bonus_percent: u32,
    #[serde(default)]
    pub music_pos: Option<Vec3<i32>>,
}

/// A declared feud between two districts of one kingdom. Guards stop trading
/// and caravans between the two districts stop until peace, a festival in
/// either district, or the end day after fourteen days.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistrictFeud {
    #[serde(default)]
    pub id: Uuid,
    #[serde(default)]
    pub district_a: u32,
    #[serde(default)]
    pub district_b: u32,
    #[serde(default)]
    pub started_day: u64,
    #[serde(default)]
    pub ends_day: u64,
}

impl DistrictFeud {
    pub fn new(id: Uuid, district_a: u32, district_b: u32, day: u64) -> Self {
        Self {
            id,
            district_a,
            district_b,
            started_day: day,
            ends_day: day.saturating_add(FEUD_DURATION_DAYS),
        }
    }

    /// Last day the feud is active (exclusive end day).
    pub fn effective_end_day(&self) -> u64 {
        self.ends_day
            .max(self.started_day.saturating_add(FEUD_DURATION_DAYS))
    }

    /// True while the feud is still running on `day`.
    pub fn active(&self, day: u64) -> bool { day < self.effective_end_day() }

    pub fn involves(&self, district_id: u32) -> bool {
        self.district_a == district_id || self.district_b == district_id
    }

    pub fn between(&self, a: u32, b: u32) -> bool {
        (self.district_a == a && self.district_b == b)
            || (self.district_a == b && self.district_b == a)
    }
}

/// Crimes a district guard can respond to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrimeKind {
    Theft,
    Assault,
}

impl CrimeKind {
    pub fn key(self) -> &'static str {
        match self {
            CrimeKind::Theft => "theft",
            CrimeKind::Assault => "assault",
        }
    }

    pub fn base_jail_days(self) -> u32 {
        match self {
            CrimeKind::Theft => 2,
            CrimeKind::Assault => 4,
        }
    }

    pub fn base_fine(self) -> u64 {
        match self {
            CrimeKind::Theft => 15,
            CrimeKind::Assault => 30,
        }
    }

    pub fn crime_raise(self) -> i32 {
        match self {
            CrimeKind::Theft => 8,
            CrimeKind::Assault => 14,
        }
    }
}

/// Court decision for a jailed offender.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CourtDecision {
    Fine,
    Release,
}

/// One offender held in a district jail.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JailTerm {
    #[serde(default)]
    pub id: Uuid,
    #[serde(default)]
    pub offender_name: String,
    #[serde(default)]
    pub district_id: u32,
    #[serde(default = "default_crime_kind")]
    pub crime: CrimeKind,
    #[serde(default)]
    pub days_remaining: u32,
    #[serde(default)]
    pub fine_coins: u64,
    #[serde(default = "default_offender_purse")]
    pub offender_purse: u64,
    #[serde(default)]
    pub paid_fine: u64,
    /// World position where the offender was seen.
    #[serde(default)]
    pub offender_pos: Option<Vec3<i32>>,
    /// Reachable jail cell position for the guard to walk to.
    #[serde(default)]
    pub jail_pos: Option<Vec3<i32>>,
    /// Player offender UUID when a player committed the crime.
    #[serde(default)]
    pub offender_uuid: Option<Uuid>,
}

fn default_crime_kind() -> CrimeKind { CrimeKind::Theft }
fn default_offender_purse() -> u64 { 40 }

/// Result of a crime report and guard response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrimeReport {
    pub district_id: u32,
    pub kind: CrimeKind,
    pub crime_after: i32,
    pub guard_responded: bool,
    pub guards_sent: u32,
    pub jail_id: Option<Uuid>,
    pub jail_days: u32,
}

/// Result of a noble court decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourtReport {
    pub jail_id: Uuid,
    pub decision: CourtDecision,
    pub released: bool,
    pub days_remaining: u32,
    pub fine_paid: u64,
}

/// Work priority set by the district noble.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkPriority {
    #[default]
    Balanced,
    Food,
    Industry,
    Trade,
    Defense,
}

impl WorkPriority {
    pub const ALL: [WorkPriority; 5] = [
        WorkPriority::Balanced,
        WorkPriority::Food,
        WorkPriority::Industry,
        WorkPriority::Trade,
        WorkPriority::Defense,
    ];

    pub fn key(self) -> &'static str {
        match self {
            WorkPriority::Balanced => "balanced",
            WorkPriority::Food => "food",
            WorkPriority::Industry => "industry",
            WorkPriority::Trade => "trade",
            WorkPriority::Defense => "defense",
        }
    }

    pub fn production_percent(self) -> i32 {
        match self {
            WorkPriority::Balanced => 0,
            WorkPriority::Food => 10,
            WorkPriority::Industry => 25,
            WorkPriority::Trade => 10,
            WorkPriority::Defense => -10,
        }
    }

    pub fn happiness_delta(self) -> i32 {
        match self {
            WorkPriority::Balanced => 0,
            WorkPriority::Food => 5,
            WorkPriority::Industry => -5,
            WorkPriority::Trade => 2,
            WorkPriority::Defense => -2,
        }
    }

    pub fn loyalty_delta(self) -> i32 {
        match self {
            WorkPriority::Balanced => 0,
            WorkPriority::Food => 3,
            WorkPriority::Industry => -2,
            WorkPriority::Trade => 2,
            WorkPriority::Defense => 6,
        }
    }

    pub fn crime_delta(self) -> i32 {
        match self {
            WorkPriority::Balanced => 0,
            WorkPriority::Food => -2,
            WorkPriority::Industry => 2,
            WorkPriority::Trade => 3,
            WorkPriority::Defense => -4,
        }
    }
}

/// A district of a kingdom: land, people, buildings, and its noble.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct District {
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub center: Vec3<i32>,
    #[serde(default)]
    pub radius: i32,
    /// Noble id that owns this district.
    #[serde(default)]
    pub owner: Option<Uuid>,
    #[serde(default = "default_tax_rate")]
    pub tax_rate: u32,
    #[serde(default)]
    pub work_priority: WorkPriority,
    #[serde(default)]
    pub population: u32,
    #[serde(default)]
    pub production: u64,
    #[serde(default = "default_happiness")]
    pub happiness: i32,
    #[serde(default = "default_loyalty")]
    pub loyalty: i32,
    #[serde(default)]
    pub crime: i32,
    #[serde(default)]
    pub tax_income: u64,
    #[serde(default)]
    pub buildings: Vec<String>,
    #[serde(default)]
    pub rebelling: bool,
    #[serde(default)]
    pub last_update_day: u64,
    /// Noble castle or manor position inside the district.
    #[serde(default)]
    pub castle_pos: Option<Vec3<i32>>,
    /// Hunger days in this district; raises crime.
    #[serde(default)]
    pub hunger: u32,
    /// Unpaid wage days in this district; raises crime.
    #[serde(default)]
    pub unpaid_wages: u32,
    /// True after the noble's castle blocks were queued and saved.
    #[serde(default)]
    pub castle_built: bool,
}

/// Income produced by one district day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DistrictDayIncome {
    pub tax_income: u64,
    pub noble_share: u64,
    pub ruler_share: u64,
}

impl District {
    pub fn new(id: u32, name: String, center: Vec3<i32>, radius: i32) -> Self {
        Self {
            id,
            name,
            center,
            radius,
            owner: None,
            tax_rate: DEFAULT_DISTRICT_TAX_RATE,
            work_priority: WorkPriority::Balanced,
            population: 0,
            production: 0,
            happiness: default_happiness(),
            loyalty: default_loyalty(),
            crime: 0,
            tax_income: 0,
            buildings: Vec::new(),
            rebelling: false,
            last_update_day: 0,
            castle_pos: Some(castle_position(center, radius)),
            hunger: 0,
            unpaid_wages: 0,
            castle_built: false,
        }
    }

    /// Raise crime when a theft or assault is reported.
    pub fn record_crime_event(&mut self, kind: CrimeKind) -> i32 {
        self.crime = (self.crime + kind.crime_raise()).clamp(0, 100);
        self.crime
    }

    /// True when real causes (hunger, unpaid wages, high tax, corrupt noble)
    /// should raise crime this day.
    pub fn crime_causes(&self, noble: Option<&Noble>) -> i32 {
        let corrupt = noble.is_some_and(|noble| noble.traits.corrupt);
        let high_tax = (self.tax_rate.min(MAX_DISTRICT_TAX_RATE) as i32 - 15).max(0);
        (self.hunger as i32).saturating_mul(2)
            .saturating_add(self.unpaid_wages as i32)
            .saturating_add(high_tax)
            .saturating_add(if corrupt { 12 } else { 0 })
    }

    /// Advance this district one day. Updates population-driven production,
    /// happiness, loyalty, crime and tax income. Coins are transferred by the
    /// kingdom using `DistrictDayIncome`; this function creates no coins.
    pub fn advance_day(&mut self, noble: Option<&Noble>, day: u64) -> DistrictDayIncome {
        self.advance_day_with_feud(noble, day, false)
    }

    /// Advance one day with a production penalty while the district is in a feud.
    pub fn advance_day_with_feud(
        &mut self,
        noble: Option<&Noble>,
        day: u64,
        in_feud: bool,
    ) -> DistrictDayIncome {
        if day <= self.last_update_day {
            let (income, modifier) = self.last_income(noble);
            let _ = (income, modifier);
            return income;
        }
        self.last_update_day = day;
        let mods = noble.map(Noble::modifiers).unwrap_or_default();
        let priority = self.work_priority;
        let base_production = u64::from(self.population)
            .saturating_mul(3)
            .saturating_add((self.buildings.len() as u64).saturating_mul(2));
        let prod_percent = (100 + mods.production_percent + priority.production_percent()).max(0);
        self.production = base_production.saturating_mul(prod_percent as u64) / 100;
        if in_feud {
            self.production = self
                .production
                .saturating_mul(u64::from(FEUD_PRODUCTION_PERCENT))
                / 100;
        }

        let tax_rate = self.tax_rate.min(MAX_DISTRICT_TAX_RATE);
        let tax_percent = (100 + mods.tax_income_percent).max(0) as u64;
        self.tax_income = (self.production.saturating_mul(u64::from(tax_rate)) / 100)
            .saturating_mul(tax_percent)
            / 100;
        let noble_share = if noble.is_some() {
            self.tax_income.saturating_mul(u64::from(mods.noble_share_percent)) / 100
        } else {
            0
        };
        let ruler_share = self.tax_income.saturating_sub(noble_share);

        let over_tax = (tax_rate as i32 - 15).max(0);
        let building_happiness = (self.buildings.len() as i32).saturating_mul(2);
        let target_happiness = (50
            + mods.happiness_delta
            + priority.happiness_delta()
            + building_happiness
            - over_tax)
            .clamp(0, 100);
        self.happiness = target_happiness;

        let target_loyalty = (50
            + mods.loyalty_delta
            + priority.loyalty_delta()
            + building_happiness
            - over_tax
            - self.crime / 4
            - noble.map_or(0, |noble| noble.retinue.resentment as i32 / 5))
            .clamp(0, 100);
        self.loyalty = approach(self.loyalty, target_loyalty, 4).clamp(0, 100);

        let target_crime = (8
            + mods.crime_delta
            + priority.crime_delta()
            + over_tax / 2
            + self.crime_causes(noble)
            - building_happiness / 2
            - if self.loyalty > 70 { 3 } else { 0 })
        .clamp(0, 100);
        self.crime = approach(self.crime, target_crime, 4).clamp(0, 100);

        DistrictDayIncome {
            tax_income: self.tax_income,
            noble_share,
            ruler_share,
        }
    }

    fn last_income(&self, noble: Option<&Noble>) -> (DistrictDayIncome, ()) {
        let mods = noble.map(Noble::modifiers).unwrap_or_default();
        let noble_share = if noble.is_some() {
            self.tax_income
                .saturating_mul(u64::from(mods.noble_share_percent))
                / 100
        } else {
            0
        };
        return (
            DistrictDayIncome {
                tax_income: self.tax_income,
                noble_share,
                ruler_share: self.tax_income.saturating_sub(noble_share),
            },
            (),
        );
    }

    pub fn should_rebel(&self) -> bool { self.loyalty <= DISTRICT_REBEL_LOYALTY }

    pub fn map_view(
        &self,
        kingdom_id: Uuid,
        kingdom_name: &str,
        noble: Option<&Noble>,
        guild_master: &str,
        active_festival: Option<FestivalView>,
    ) -> DistrictMapView {
        DistrictMapView {
            kingdom_id,
            kingdom_name: kingdom_name.to_string(),
            district_id: self.id,
            name: self.name.clone(),
            owner: self.owner.or_else(|| noble.map(|noble| noble.id)),
            owner_name: noble.map(|noble| noble.name.clone()).unwrap_or_default(),
            noble_rank: noble.map(|noble| noble.rank),
            noble_title: noble.map(|noble| noble.title.clone()).unwrap_or_default(),
            center: self.center,
            radius: self.radius,
            tax_rate: self.tax_rate,
            work_priority: self.work_priority,
            loyalty: self.loyalty,
            population: self.population,
            production: self.production,
            happiness: self.happiness,
            crime: self.crime,
            tax_income: self.tax_income,
            buildings: self.buildings.clone(),
            rebelling: self.rebelling,
            retinue_size: noble.map_or(0, |noble| noble.retinue.size()),
            castle_pos: self.castle_pos.or_else(|| Some(castle_position(self.center, self.radius))),
            guild_master: guild_master.to_string(),
            active_festival,
            noble_corrupt: noble.is_some_and(|noble| noble.traits.corrupt),
            in_feud: false,
        }
    }
}

/// Client-safe map screen data for one district.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistrictMapView {
    pub kingdom_id: Uuid,
    pub kingdom_name: String,
    pub district_id: u32,
    pub name: String,
    pub owner: Option<Uuid>,
    pub owner_name: String,
    pub noble_rank: Option<NobleRank>,
    pub noble_title: String,
    pub center: Vec3<i32>,
    pub radius: i32,
    pub tax_rate: u32,
    pub work_priority: WorkPriority,
    pub loyalty: i32,
    pub population: u32,
    pub production: u64,
    pub happiness: i32,
    pub crime: i32,
    pub tax_income: u64,
    pub buildings: Vec<String>,
    pub rebelling: bool,
    /// Size of the noble's household retinue.
    #[serde(default)]
    pub retinue_size: u32,
    /// Position of the district castle or manor.
    #[serde(default)]
    pub castle_pos: Option<Vec3<i32>>,
    /// Name of the guild master tied to this district.
    #[serde(default)]
    pub guild_master: String,
    /// Active festival on this district today, if any.
    #[serde(default)]
    pub active_festival: Option<FestivalView>,
    /// Shows a visible corrupt sign on the Kingdom page.
    #[serde(default)]
    pub noble_corrupt: bool,
    /// True while this district is in an active feud.
    #[serde(default)]
    pub in_feud: bool,
}

/// Castle or manor position for a district inside its bounds.
pub fn castle_position(center: Vec3<i32>, radius: i32) -> Vec3<i32> {
    let offset = (radius / 2).clamp(4, 24);
    Vec3::new(center.x + offset, center.y, center.z)
}

/// Reachable jail cell position next to the district castle.
pub fn jail_position(center: Vec3<i32>, radius: i32) -> Vec3<i32> {
    let castle = castle_position(center, radius);
    Vec3::new(castle.x + 7, castle.y, castle.z)
}

/// Real voxel castle/manor: hollow 9x9 dressed-stone shell, doorway on the
/// south wall with an iron portcullis above it, corner towers, battlements and
/// arrow slits. It is walkable in and out.
pub fn castle_blocks(base: Vec3<i32>) -> Vec<(Vec3<i32>, Block)> {
    use crate::nobility_art::{
        FESTIVAL_BANNER_CLOTH, FESTIVAL_POST, NOBLE_ARROW_SLIT, NOBLE_BATTLEMENT,
        NOBLE_CASTLE_STONE, NOBLE_DRESSED_STONE, NOBLE_GATE_METAL, NOBLE_TOWER_STONE,
    };
    let mut out = Vec::new();
    let floor_z = base.z;
    let wall = NOBLE_CASTLE_STONE.block();
    let floor = NOBLE_DRESSED_STONE.block();
    let tower = NOBLE_TOWER_STONE.block();
    let battlement = NOBLE_BATTLEMENT.block();
    let slit = NOBLE_ARROW_SLIT.block();
    let gate = NOBLE_GATE_METAL.block();
    let post = FESTIVAL_POST.block();
    let banner = FESTIVAL_BANNER_CLOTH.block();
    for x in -4i32..=4 {
        for y in -4i32..=4 {
            let edge = x.abs() == 4 || y.abs() == 4;
            out.push((Vec3::new(base.x + x, base.y + y, floor_z - 1), if edge { wall } else { floor }));
            if edge {
                let door = y == -4 && x == 0;
                if door {
                    // Portcullis above the two-block-high open doorway.
                    out.push((Vec3::new(base.x + x, base.y + y, floor_z + 3), gate));
                    out.push((Vec3::new(base.x + x, base.y + y, floor_z + 4), gate));
                } else {
                    for z in 0..=4 {
                        let arrow_slit = z == 2
                            && ((y == 4 && (x == -2 || x == 2))
                                || (x.abs() == 4 && (y == -2 || y == 2)));
                        out.push((
                            Vec3::new(base.x + x, base.y + y, floor_z + z),
                            if arrow_slit { slit } else { wall },
                        ));
                    }
                }
                // Battlements along the wall top.
                if (x + y).abs() % 2 == 0 {
                    out.push((Vec3::new(base.x + x, base.y + y, floor_z + 5), battlement));
                }
            }
        }
    }
    for (cx, cy) in [(-4i32, -4i32), (4, -4), (-4, 4), (4, 4)] {
        for z in 0..=6 {
            out.push((Vec3::new(base.x + cx, base.y + cy, floor_z + z), tower));
        }
        out.push((Vec3::new(base.x + cx, base.y + cy, floor_z + 7), battlement));
    }
    // Banner posts before the door leave the entrance open.
    for dx in [-2i32, 2] {
        for z in 0..=3 {
            out.push((Vec3::new(base.x + dx, base.y - 5, floor_z + z), post));
        }
        out.push((Vec3::new(base.x + dx, base.y - 5, floor_z + 4), banner));
    }
    out
}

/// Real voxel jail cell beside the castle: damp flagstone floor, dark stone
/// walls, an open north door facing the castle and an iron barred window.
pub fn jail_blocks(base: Vec3<i32>) -> Vec<(Vec3<i32>, Block)> {
    use crate::nobility_art::{NOBLE_GATE_METAL, NOBLE_JAIL_BARS, NOBLE_JAIL_FLOOR, NOBLE_JAIL_WALL};
    let mut out = Vec::new();
    let floor_z = base.z;
    let wall = NOBLE_JAIL_WALL.block();
    let floor = NOBLE_JAIL_FLOOR.block();
    let bars = NOBLE_JAIL_BARS.block();
    let gate = NOBLE_GATE_METAL.block();
    for x in -2i32..=2 {
        for y in -2i32..=2 {
            let edge = x.abs() == 2 || y.abs() == 2;
            out.push((Vec3::new(base.x + x, base.y + y, floor_z - 1), floor));
            if edge {
                let door = y == -2 && x == 0;
                if door {
                    continue;
                }
                let window = y == 2 && x == 0;
                if window {
                    for z in 0..=2 {
                        out.push((Vec3::new(base.x + x, base.y + y, floor_z + z), bars));
                    }
                    out.push((Vec3::new(base.x + x, base.y + y, floor_z + 3), gate));
                    continue;
                }
                for z in 0..=2 {
                    out.push((Vec3::new(base.x + x, base.y + y, floor_z + z), wall));
                }
            }
        }
    }
    // Iron lintel above the open doorway.
    out.push((Vec3::new(base.x, base.y - 2, floor_z + 3), gate));
    out
}

/// Festival decoration blocks around the town square: ribboned posts, heraldic
/// banners, bunting and roofed market stalls. The center stays open so
/// villagers can walk in and gather.
pub fn festival_blocks(center: Vec3<i32>) -> Vec<(Vec3<i32>, Block)> {
    use crate::nobility_art::{
        FESTIVAL_BANNER_CLOTH, FESTIVAL_BUNTING, FESTIVAL_POST, FESTIVAL_STALL_ROOF,
        FESTIVAL_STALL_WOOD,
    };
    let mut out = Vec::new();
    let post = FESTIVAL_POST.block();
    let banner = FESTIVAL_BANNER_CLOTH.block();
    let bunting = FESTIVAL_BUNTING.block();
    let stall_wood = FESTIVAL_STALL_WOOD.block();
    let stall_roof = FESTIVAL_STALL_ROOF.block();
    for (dx, dy) in [(-3i32, -3i32), (3, -3), (-3, 3), (3, 3), (-4, 0), (4, 0), (0, -4), (0, 4)] {
        let x = center.x + dx;
        let y = center.y + dy;
        for z in 0..=2 {
            out.push((Vec3::new(x, y, center.z + z), post));
        }
        out.push((Vec3::new(x, y, center.z + 3), banner));
        out.push((Vec3::new(x, y, center.z + 4), bunting));
    }
    // Bunting garlands strung between the posts over the square edge.
    for (dx, dy) in [(-3i32, 0), (3, 0), (0, -3), (0, 3)] {
        out.push((Vec3::new(center.x + dx, center.y + dy, center.z + 4), bunting));
    }
    // Market stalls just off the square center.
    for dx in [-2i32, 2] {
        for z in 0..=1 {
            out.push((Vec3::new(center.x + dx, center.y + 2, center.z + z), stall_wood));
        }
        out.push((Vec3::new(center.x + dx, center.y + 2, center.z + 2), stall_roof));
    }
    out
}

fn approach(current: i32, target: i32, divisor: i32) -> i32 {
    if target > current {
        let step = ((target - current) / divisor).max(1);
        current.saturating_add(step).min(target)
    } else if target < current {
        let step = ((current - target) / divisor).max(1);
        current.saturating_sub(step).max(target)
    } else {
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noble_ranks_step_up_and_down_from_ruler_to_advisor() {
        assert_eq!(NobleRank::Ruler.promote(), None);
        assert_eq!(NobleRank::Ruler.demote(), None);
        assert_eq!(NobleRank::CourtAdvisor.demote(), None);
        assert_eq!(NobleRank::CourtAdvisor.promote(), Some(NobleRank::GuildMaster));
        assert_eq!(NobleRank::Earl.promote(), Some(NobleRank::Duke));
        assert_eq!(NobleRank::Duke.demote(), Some(NobleRank::Earl));
        for rank in NobleRank::ALL {
            if let Some(up) = rank.promote() {
                assert!(up > rank, "{rank:?} promotes upward");
                assert_eq!(up.demote(), Some(rank));
            }
            if let Some(down) = rank.demote() {
                assert!(down < rank, "{rank:?} demotes downward");
                assert_eq!(down.promote(), Some(rank));
            }
        }
    }

    #[test]
    fn traits_change_district_numbers_and_share_is_conserved() {
        let mut greedy = District::new(1, "Greedy".into(), Vec3::zero(), 32);
        greedy.population = 100;
        greedy.buildings = vec!["farm".into(), "market".into()];
        greedy.tax_rate = 20;
        let mut just = greedy.clone();
        let mut competent = greedy.clone();
        let greedy_noble = Noble {
            traits: NobleTraits { greedy: true, ..Default::default() },
            ..Noble::new(Uuid::nil(), "G".into(), NobleRank::Baron, 1)
        };
        let just_noble = Noble {
            traits: NobleTraits { just: true, ..Default::default() },
            ..Noble::new(Uuid::nil(), "J".into(), NobleRank::Baron, 1)
        };
        let competent_noble = Noble {
            traits: NobleTraits { competent: true, ..Default::default() },
            ..Noble::new(Uuid::nil(), "C".into(), NobleRank::Baron, 1)
        };
        let greedy_income = greedy.advance_day(Some(&greedy_noble), 1);
        let just_income = just.advance_day(Some(&just_noble), 1);
        let competent_income = competent.advance_day(Some(&competent_noble), 1);
        assert!(greedy_income.noble_share > just_income.noble_share);
        assert!(just.loyalty > greedy.loyalty);
        assert!(competent.production > greedy.production);
        assert_eq!(greedy_income.noble_share + greedy_income.ruler_share, greedy_income.tax_income);
        assert_eq!(just_income.noble_share + just_income.ruler_share, just_income.tax_income);
        assert!(greedy.crime > just.crime);
        // Same-day repeat does not double the income.
        assert_eq!(greedy.advance_day(Some(&greedy_noble), 1), greedy_income);
    }

    #[test]
    fn low_loyalty_marks_district_for_rebellion_and_map_view_has_all_fields() {
        let mut district = District::new(2, "North March".into(), Vec3::new(10, 20, 64), 24);
        district.population = 40;
        district.buildings = vec!["farm".into(), "town_hall".into()];
        assert!(!district.should_rebel());
        district.loyalty = 1;
        assert!(district.should_rebel());
        let noble = Noble::new(Uuid::from_u128(7), "Lord Test".into(), NobleRank::Earl, 2);
        district.owner = Some(noble.id);
        district.advance_day(Some(&noble), 2);
        let view = district.map_view(
            Uuid::from_u128(1),
            "Test Realm",
            Some(&noble),
            "Guild Master Test",
            None,
        );
        assert_eq!(view.owner, Some(noble.id));
        assert_eq!(view.owner_name, "Lord Test");
        assert_eq!(view.tax_rate, district.tax_rate);
        assert_eq!(view.loyalty, district.loyalty);
        assert_eq!(view.population, district.population);
        assert_eq!(view.buildings, vec!["farm".to_string(), "town_hall".to_string()]);
        assert_eq!(view.retinue_size, noble.retinue.size());
        assert_eq!(view.castle_pos, district.castle_pos);
        assert_eq!(view.guild_master, "Guild Master Test");
    }

    #[test]
    fn crime_grows_from_hunger_unpaid_wages_high_tax_and_corrupt_noble() {
        let mut district = District::new(1, "Test".into(), Vec3::zero(), 32);
        district.population = 50;
        district.tax_rate = 10;
        let calm = district.crime_causes(None);
        district.hunger = 3;
        assert!(district.crime_causes(None) > calm);
        district.hunger = 0;
        district.unpaid_wages = 4;
        assert!(district.crime_causes(None) > calm);
        district.unpaid_wages = 0;
        district.tax_rate = 40;
        assert!(district.crime_causes(None) > calm);
        let corrupt = Noble {
            traits: NobleTraits { corrupt: true, ..Default::default() },
            ..Noble::new(Uuid::nil(), "Corrupt".into(), NobleRank::Baron, 1)
        };
        assert!(district.crime_causes(Some(&corrupt)) > district.crime_causes(None));
    }

    #[test]
    fn guild_dues_set_price_effect_and_retinue_upkeep_costs_coins() {
        let mut guild = Guild::new(Uuid::from_u128(5), GuildTrade::Smiths, 1);
        guild.dues_percent = 7;
        guild.advance_day(1000);
        assert_eq!(guild.price_percent(), 93);
        assert!(guild.dues_collected > 0);
        let retinue = Retinue::default();
        assert_eq!(retinue.size(), 4);
        assert_eq!(retinue.upkeep_coins(), 1);
    }
}
