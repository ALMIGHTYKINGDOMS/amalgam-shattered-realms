pub mod actor;
pub mod airship;
pub mod architect;
pub mod faction;
pub mod household;
pub mod nature;
pub mod quest;
pub mod report;
pub mod sentiment;
pub mod site;

pub use self::{
    actor::{Actor, Actors},
    faction::{Faction, FactionId, Factions},
    household::{Household, HouseholdId, Households},
    nature::Nature,
    quest::Quests,
    report::{Report, ReportId, ReportKind, Reports},
    sentiment::{Sentiment, Sentiments},
    site::{Site, SiteId, Sites},
};
use airship::AirshipSim;
use architect::Architect;
use common::{resources::TimeOfDay, rtsim::ActorId};
use enum_map::{Enum, EnumMap, enum_map};
use serde::{Deserialize, Serialize, de, ser};
use std::{
    cmp::PartialEq,
    fmt,
    io::{Read, Write},
    marker::PhantomData,
};

/// The current version of rtsim data.
///
/// Note that this number does *not* need incrementing on every change: most
/// field removals/additions are fine. This number should only be incremented
/// when we wish to perform a *hard purge* of rtsim data.
pub const CURRENT_VERSION: u32 = 13;

#[derive(Clone, Serialize, Deserialize)]
pub struct Data {
    // Absence of field just implied version = 0
    #[serde(default)]
    pub version: u32,

    pub nature: Nature,
    #[serde(default)]
    pub actors: Actors,
    #[serde(default)]
    pub sites: Sites,
    #[serde(default)]
    pub factions: Factions,
    #[serde(default)]
    pub reports: Reports,
    #[serde(default)]
    pub architect: Architect,
    #[serde(default)]
    pub quests: Quests,

    #[serde(default)]
    pub tick: u64,
    #[serde(default)]
    pub time_of_day: TimeOfDay,

    // If true, rtsim data will be ignored (and, hence, overwritten on next save) on load.
    #[serde(default)]
    pub should_purge: bool,

    #[serde(default)]
    pub households: Households,

    /// Day counter for the slow living-world clock.
    #[serde(default)]
    pub life_day: u32,
    /// Shared town purse used for wages when a household cannot pay.
    #[serde(default = "default_kingdom_purse")]
    pub kingdom_purse: u32,

    #[serde(skip)]
    pub airship_sim: AirshipSim,
}

pub enum ReadError {
    Load(rmp_serde::decode::Error),
    // Preserve old data
    VersionMismatch(Box<Data>),
}

impl fmt::Debug for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Load(err) => err.fmt(f),
            Self::VersionMismatch(_) => write!(f, "VersionMismatch"),
        }
    }
}

pub type WriteError = rmp_serde::encode::Error;

fn default_kingdom_purse() -> u32 { 1000 }

impl Data {
    pub fn spawn_actor(&mut self, actor: Actor) -> ActorId {
        let home = actor.home;
        let id = self.actors.create_actor(actor);
        if let Some(home) = home.and_then(|home| self.sites.get_mut(home)) {
            home.population.insert(id);
        }
        id
    }

    pub fn from_reader<R: Read>(reader: R) -> Result<Box<Self>, ReadError> {
        let mut data: Data = rmp_serde::decode::from_read(reader).map_err(ReadError::Load)?;
        if data.version > CURRENT_VERSION {
            return Err(ReadError::VersionMismatch(Box::new(data)));
        }
        data.migrate();
        Ok(Box::new(data))
    }

    /// Migrate older saves forward in place instead of purging them.
    pub fn migrate(&mut self) {
        let from = self.version;
        if from < 12 {
            self.migrate_living_from_legacy();
        }
        if from < 13 && self.kingdom_purse == 0 {
            self.kingdom_purse = default_kingdom_purse();
        }
        if from < CURRENT_VERSION {
            self.version = CURRENT_VERSION;
        }
        self.normalize_living();
    }

    pub fn write_to<W: Write>(&self, mut writer: W) -> Result<(), WriteError> {
        rmp_serde::encode::write_named(&mut writer, self)
    }

    /// Perform whatever initial preparation is required for rtsim data to be
    /// ready for simulation.
    ///
    /// This might include populating caches, normalising data, etc.
    pub fn prepare(&mut self) {
        self.quests.prepare();
        self.normalize_living();
    }
}

fn rugged_ser_enum_map<
    K: Enum + Serialize,
    V: From<i16> + PartialEq + Serialize,
    S: ser::Serializer,
    const DEFAULT: i16,
>(
    map: &EnumMap<K, V>,
    ser: S,
) -> Result<S::Ok, S::Error> {
    ser.collect_map(map.iter().filter(|(_, v)| v != &&V::from(DEFAULT)))
}

fn rugged_de_enum_map<
    'a,
    K: Enum + Deserialize<'a>,
    V: From<i16> + Deserialize<'a>,
    D: de::Deserializer<'a>,
    const DEFAULT: i16,
>(
    de: D,
) -> Result<EnumMap<K, V>, D::Error> {
    struct Visitor<K, V, const DEFAULT: i16>(PhantomData<(K, V)>);

    impl<'de, K, V, const DEFAULT: i16> de::Visitor<'de> for Visitor<K, V, DEFAULT>
    where
        K: Enum + Deserialize<'de>,
        V: From<i16> + Deserialize<'de>,
    {
        type Value = EnumMap<K, V>;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            write!(formatter, "a map")
        }

        fn visit_map<M: de::MapAccess<'de>>(self, mut access: M) -> Result<Self::Value, M::Error> {
            let mut entries = EnumMap::default();
            while let Some((key, value)) = access.next_entry()? {
                entries[key] = Some(value);
            }
            Ok(enum_map! { key => entries[key].take().unwrap_or_else(|| V::from(DEFAULT)) })
        }
    }

    de.deserialize_map(Visitor::<_, _, DEFAULT>(PhantomData))
}
