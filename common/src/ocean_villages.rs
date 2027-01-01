//! Shared rules and data for the three coastal fishing villages.
//!
//! Villages, named workers and their entity configs live in
//! `assets/common/ocean/ocean_villages.ron` and `assets/common/entity/ocean_villages`.
//! This module defines the village layout, worker jobs, dock/boat fishing and
//! the fish market that buys a player's catch.

use crate::fishing::{self, FishRarity, WaterKind};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::OnceLock;
use vek::Vec2;

const VILLAGES_RON: &str = include_str!("../../assets/common/ocean/ocean_villages.ron");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum CoastalJob {
    Fisher,
    NetMender,
    Fishmonger,
    Dockhand,
    LighthouseKeeper,
}

impl CoastalJob {
    pub const ALL: [Self; 5] = [
        Self::Fisher,
        Self::NetMender,
        Self::Fishmonger,
        Self::Dockhand,
        Self::LighthouseKeeper,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fisher => "Fisher",
            Self::NetMender => "Net Mender",
            Self::Fishmonger => "Fishmonger",
            Self::Dockhand => "Dockhand",
            Self::LighthouseKeeper => "Lighthouse Keeper",
        }
    }

    pub const fn can_fish_from_dock(self) -> bool {
        matches!(self, Self::Fisher | Self::Dockhand)
    }

    pub const fn can_fish_from_boat(self) -> bool { matches!(self, Self::Fisher) }

    pub const fn buys_catch(self) -> bool { matches!(self, Self::Fishmonger) }
}

#[derive(Clone, Debug, Deserialize)]
pub struct WorkerDef {
    pub id: String,
    pub name: String,
    pub job: CoastalJob,
    pub entity: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct VillageDef {
    pub id: String,
    pub name: String,
    pub zone: String,
    pub workers: Vec<WorkerDef>,
}

#[derive(Deserialize)]
struct VillageFile {
    villages: Vec<VillageDef>,
}

pub fn villages() -> &'static [VillageDef] {
    static VILLAGES: OnceLock<Vec<VillageDef>> = OnceLock::new();
    VILLAGES
        .get_or_init(|| ron::from_str::<VillageFile>(VILLAGES_RON).expect("valid ocean_villages.ron").villages)
}

pub fn village_by_id(id: &str) -> Option<&'static VillageDef> {
    villages().iter().find(|v| v.id == id)
}

pub const VILLAGE_COUNT: usize = 3;

/// Deterministic village index for a world position, so each site uses one of
/// the three named village layouts and names.
pub fn village_index_for(wpos: Vec2<i32>) -> usize {
    (wpos.x.unsigned_abs() as usize + wpos.y.unsigned_abs() as usize * 2) % VILLAGE_COUNT
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VillagePartKind {
    Dock,
    House,
    FishMarket,
    NetRack,
    DryingRack,
    Lighthouse,
    Warehouse,
    GuildHall,
    ShipwrightYard,
    MarketStall,
    TownHouse,
    Path,
}

#[derive(Clone, Debug)]
pub struct VillagePart {
    pub kind: VillagePartKind,
    /// Offset in blocks from the village site origin.
    pub offset: (i32, i32),
    pub size: (u32, u32),
}

#[derive(Clone, Copy, Debug)]
pub struct WorkerSlot {
    pub worker: usize,
    pub offset: (i32, i32),
}

#[derive(Clone, Debug)]
pub struct VillageLayout {
    pub village_index: usize,
    pub id: &'static str,
    pub name: &'static str,
    pub parts: Vec<VillagePart>,
    pub workers: Vec<WorkerSlot>,
    /// Where the player stands to fish from the dock.
    pub dock_fishing_spot: (i32, i32),
    /// Where the village fishing boat is moored.
    pub boat_mooring: (i32, i32),
}

/// Deterministic village layout. Every village has a dock, two houses, a fish
/// market, net racks, drying racks and a lighthouse with a keeper.
pub fn village_layout(index: usize) -> Option<VillageLayout> {
    let def = villages().get(index)?;
    let parts = vec![
        VillagePart { kind: VillagePartKind::Dock, offset: (18, 0), size: (14, 4) },
        VillagePart { kind: VillagePartKind::House, offset: (-10, -8), size: (7, 6) },
        VillagePart { kind: VillagePartKind::House, offset: (-10, 3), size: (7, 6) },
        VillagePart { kind: VillagePartKind::FishMarket, offset: (-1, -11), size: (8, 6) },
        VillagePart { kind: VillagePartKind::NetRack, offset: (8, -5), size: (5, 2) },
        VillagePart { kind: VillagePartKind::NetRack, offset: (8, 7), size: (5, 2) },
        VillagePart { kind: VillagePartKind::DryingRack, offset: (2, 8), size: (5, 2) },
        VillagePart { kind: VillagePartKind::DryingRack, offset: (2, -5), size: (5, 2) },
        VillagePart { kind: VillagePartKind::Lighthouse, offset: (-20, -3), size: (5, 5) },
        // Port town district: warehouse, guild hall, shipwright yard, stalls and houses.
        VillagePart { kind: VillagePartKind::Warehouse, offset: (-18, 8), size: (10, 7) },
        VillagePart { kind: VillagePartKind::GuildHall, offset: (4, -15), size: (9, 7) },
        VillagePart { kind: VillagePartKind::ShipwrightYard, offset: (20, 8), size: (11, 7) },
        VillagePart { kind: VillagePartKind::MarketStall, offset: (8, -4), size: (4, 3) },
        VillagePart { kind: VillagePartKind::MarketStall, offset: (13, -4), size: (4, 3) },
        VillagePart { kind: VillagePartKind::TownHouse, offset: (-20, -12), size: (6, 5) },
        VillagePart { kind: VillagePartKind::TownHouse, offset: (14, -13), size: (6, 5) },
        VillagePart { kind: VillagePartKind::Path, offset: (-12, -2), size: (34, 3) },
        VillagePart { kind: VillagePartKind::Path, offset: (0, -12), size: (3, 24) },
    ];
    let worker_offsets = [
        (16, -2),  // Fisher on the dock
        (8, -4),   // Net mender by the nets
        (-1, -8),  // Fishmonger at the market
        (17, 2),   // Dockhand on the dock
        (-20, -1), // Lighthouse keeper at the tower
    ];
    let workers = worker_offsets
        .iter()
        .enumerate()
        .map(|(worker, &offset)| WorkerSlot { worker, offset })
        .collect();
    Some(VillageLayout {
        village_index: index,
        id: def.id.as_str(),
        name: def.name.as_str(),
        parts,
        workers,
        dock_fishing_spot: (24, 0),
        boat_mooring: (30, 0),
    })
}

/// A cast from the dock or a moored/owned fishing boat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastSource {
    Dock,
    Boat,
}

pub fn can_cast(job: CoastalJob, source: CastSource) -> bool {
    match source {
        CastSource::Dock => job.can_fish_from_dock(),
        CastSource::Boat => job.can_fish_from_boat(),
    }
}

/// Whether a player at a village can cast from the dock (always) or from a
/// boat they own while near the village mooring.
pub fn player_can_cast(source: CastSource, has_boat: bool, at_village: bool) -> bool {
    at_village && (source == CastSource::Dock || has_boat)
}

fn sea_fish() -> Vec<&'static fishing::FishDef> {
    fishing::all_fish()
        .iter()
        .filter(|f| f.water == WaterKind::Sea)
        .collect()
}

/// Pick a raw sea fish for a village zone and roll in `0..1`.
pub fn dock_catch(zone: &str, roll: f32) -> Option<String> {
    let fish = sea_fish();
    if fish.is_empty() {
        return None;
    }
    // Warm reefs favour grouper and marlin; cold water favours cod-like fish.
    let mut pool: Vec<&fishing::FishDef> = match zone {
        "tropical_reef" => fish.iter().copied().rev().collect(),
        "polar" => fish.iter().copied().collect(),
        _ => fish,
    };
    if zone == "polar" {
        pool.reverse();
    }
    let idx = ((roll.clamp(0.0, 0.999) * pool.len() as f32).floor() as usize).min(pool.len() - 1);
    let id = &pool[idx].id;
    Some(fishing::fish_item_id(id, false))
}

/// Base coin price per fish rarity.
pub fn rarity_price(rarity: FishRarity) -> u32 {
    match rarity {
        FishRarity::Common => 4,
        FishRarity::Uncommon => 7,
        FishRarity::Rare => 12,
        FishRarity::Epic => 20,
    }
}

/// Price the fish market pays for one raw fish item, if it buys it.
pub fn buy_price(item_id: &str) -> Option<u32> {
    let fish = sea_fish();
    for def in fish {
        if fishing::fish_item_id(&def.id, false) == item_id {
            return Some(rarity_price(def.rarity));
        }
    }
    for def in crate::ocean_life::all_life() {
        if def.drops.iter().any(|d| d == item_id) && def.kind != "plant" {
            return Some(def.health.max(4.0).round() as u32);
        }
    }
    None
}

/// Sell `qty` of a catch at the fish market. Only raw fish (and ocean life
/// catches) are bought; cooked fish and unrelated items are refused.
pub fn sell_catch(job: CoastalJob, item_id: &str, qty: u32) -> Result<u32, &'static str> {
    if !job.buys_catch() {
        return Err("this worker does not buy fish");
    }
    if qty == 0 {
        return Err("nothing to sell");
    }
    if item_id.ends_with("_cooked") {
        return Err("the market buys raw catch only");
    }
    let price = buy_price(item_id).ok_or("the market does not buy that item")?;
    Ok(price * qty)
}

pub fn buy_price_for_village(village_index: usize, item_id: &str) -> Option<u32> {
    let layout = village_layout(village_index)?;
    let _ = layout;
    buy_price(item_id)
}

pub fn content_errors() -> Vec<String> {
    let mut errors = Vec::new();
    if villages().len() != VILLAGE_COUNT {
        errors.push(format!("expected {VILLAGE_COUNT} fishing villages, got {}", villages().len()));
    }
    for (i, village) in villages().iter().enumerate() {
        if village.workers.len() != 5 {
            errors.push(format!("{} should have 5 named workers", village.id));
        }
        for job in CoastalJob::ALL {
            if !village.workers.iter().any(|w| w.job == job) {
                errors.push(format!("{} missing worker with job {:?}", village.id, job));
            }
        }
        for worker in &village.workers {
            let rel = worker
                .entity
                .strip_prefix("common.entity.")
                .map(|p| p.replace('.', "/"));
            if let Some(rel) = rel {
                let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("..")
                    .join(format!("assets/common/entity/{rel}.ron"));
                if !path.is_file() {
                    errors.push(format!("{} worker {} entity missing", village.id, worker.id));
                }
            }
            if worker.name.split_whitespace().count() < 2 {
                errors.push(format!("{} worker {} needs a full name", village.id, worker.id));
            }
        }
        let Some(layout) = village_layout(i) else {
            errors.push(format!("missing layout for village {i}"));
            continue;
        };
        for kind in [
            VillagePartKind::Dock,
            VillagePartKind::House,
            VillagePartKind::FishMarket,
            VillagePartKind::NetRack,
            VillagePartKind::DryingRack,
            VillagePartKind::Lighthouse,
        ] {
            if !layout.parts.iter().any(|p| p.kind == kind) {
                errors.push(format!("{} layout missing {:?}", village.id, kind));
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_villages_have_required_parts_and_named_workers() {
        let errors = content_errors();
        assert!(errors.is_empty(), "village content errors: {errors:#?}");
        assert_eq!(villages().len(), 3);
        let mut names = std::collections::HashSet::new();
        for i in 0..3 {
            let layout = village_layout(i).expect("layout");
            assert_eq!(layout.workers.len(), 5);
            let parts = &layout.parts;
            assert!(parts.iter().filter(|p| p.kind == VillagePartKind::House).count() >= 2);
            assert!(parts.iter().any(|p| p.kind == VillagePartKind::Dock));
            assert!(parts.iter().any(|p| p.kind == VillagePartKind::FishMarket));
            assert!(parts.iter().any(|p| p.kind == VillagePartKind::Lighthouse));
            assert!(parts.iter().any(|p| p.kind == VillagePartKind::NetRack));
            assert!(parts.iter().any(|p| p.kind == VillagePartKind::DryingRack));
            for worker in &villages()[i].workers {
                assert!(names.insert(worker.name.clone()), "duplicate worker name");
            }
            let jobs: Vec<_> = villages()[i].workers.iter().map(|w| w.job).collect();
            for job in CoastalJob::ALL {
                assert!(jobs.contains(&job));
            }
        }
    }

    #[test]
    fn dock_and_boat_fishing_rules() {
        assert!(can_cast(CoastalJob::Fisher, CastSource::Dock));
        assert!(can_cast(CoastalJob::Fisher, CastSource::Boat));
        assert!(can_cast(CoastalJob::Dockhand, CastSource::Dock));
        assert!(!can_cast(CoastalJob::Dockhand, CastSource::Boat));
        assert!(!can_cast(CoastalJob::Fishmonger, CastSource::Dock));
        assert!(player_can_cast(CastSource::Dock, false, true));
        assert!(!player_can_cast(CastSource::Boat, false, true));
        assert!(player_can_cast(CastSource::Boat, true, true));
        assert!(!player_can_cast(CastSource::Boat, true, false));
        let catch = dock_catch("temperate", 0.1).expect("catch");
        assert!(catch.starts_with("common.items.food.fish."));
        assert!(!catch.ends_with("_cooked"));
        assert_ne!(dock_catch("temperate", 0.1), dock_catch("tropical_reef", 0.1));
    }

    #[test]
    fn fish_market_buys_catch_only() {
        let catch = dock_catch("temperate", 0.4).expect("catch");
        let value = sell_catch(CoastalJob::Fishmonger, &catch, 3).expect("sale");
        assert!(value >= 12);
        assert!(sell_catch(CoastalJob::Fisher, &catch, 1).is_err());
        assert!(sell_catch(CoastalJob::Fishmonger, &catch, 0).is_err());
        let cooked = format!("{}_cooked", catch.trim_end_matches("_raw"));
        assert!(sell_catch(CoastalJob::Fishmonger, &cooked, 1).is_err());
        assert!(sell_catch(CoastalJob::Fishmonger, "common.items.mineral.ingot.iron", 1).is_err());
        let pearl = "common.items.ocean.dive_finds.siren_pearl";
        let price = sell_catch(CoastalJob::Fishmonger, pearl, 1).expect("pearl sale");
        assert!(price >= 8);
    }
}
