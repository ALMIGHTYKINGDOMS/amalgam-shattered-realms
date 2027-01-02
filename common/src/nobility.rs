//! Noble ranks, traits, districts, and district map data for player kingdoms.
//!
//! All fields are serializable with serde defaults so older kingdom saves
//! load and then get their districts created by `Kingdom::ensure_districts`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vek::Vec3;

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
        }
    }

    pub fn modifiers(&self) -> NobleModifiers { self.traits.modifiers() }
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
        }
    }

    /// Advance this district one day. Updates population-driven production,
    /// happiness, loyalty, crime and tax income. Coins are transferred by the
    /// kingdom using `DistrictDayIncome`; this function creates no coins.
    pub fn advance_day(&mut self, noble: Option<&Noble>, day: u64) -> DistrictDayIncome {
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
            - self.crime / 4)
            .clamp(0, 100);
        self.loyalty = approach(self.loyalty, target_loyalty, 4).clamp(0, 100);

        let target_crime = (8
            + mods.crime_delta
            + priority.crime_delta()
            + over_tax / 2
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

    pub fn map_view(&self, kingdom_id: Uuid, kingdom_name: &str, noble: Option<&Noble>) -> DistrictMapView {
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
        let view = district.map_view(Uuid::from_u128(1), "Test Realm", Some(&noble));
        assert_eq!(view.owner, Some(noble.id));
        assert_eq!(view.owner_name, "Lord Test");
        assert_eq!(view.tax_rate, district.tax_rate);
        assert_eq!(view.loyalty, district.loyalty);
        assert_eq!(view.population, district.population);
        assert_eq!(view.buildings, vec!["farm".to_string(), "town_hall".to_string()]);
    }
}
