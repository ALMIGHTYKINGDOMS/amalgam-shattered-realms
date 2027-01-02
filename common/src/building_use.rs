//! NPC use of building markers: beds to sleep in at night, shop counters and
//! stock spots, and work places such as the smithy forge or tavern bar.

use serde::{Deserialize, Serialize};
use vek::Vec3;

/// A building marker reduced to what villagers need at runtime.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingUse {
    pub building_id: String,
    /// Debug name of the building kind, e.g. `Cottage`, `Shop`, `Smithy`.
    pub kind: String,
    #[serde(default)]
    pub home_id: Option<String>,
    #[serde(default)]
    pub shop_id: Option<String>,
    #[serde(default)]
    pub household: Option<String>,
    /// Bed head positions where villagers sleep.
    #[serde(default)]
    pub sleep_spots: Vec<[i32; 3]>,
    /// Shelves, bookshelves and counters that hold shop stock.
    #[serde(default)]
    pub stock_spots: Vec<[i32; 3]>,
    /// Counters, forges, anvils, ovens, altars and thrones where workers stand.
    #[serde(default)]
    pub work_spots: Vec<[i32; 3]>,
}

fn voxel(p: [i32; 3]) -> Vec3<f32> {
    Vec3::new(p[0] as f32 + 0.5, p[1] as f32 + 0.5, p[2] as f32)
}

fn spot_on(p: [i32; 3], side: bool) -> Vec3<f32> {
    let mut v = voxel(p);
    if side {
        v.x += 1.0;
    }
    v
}

impl BuildingUse {
    pub fn is_home(&self) -> bool {
        self.home_id.is_some() || !self.sleep_spots.is_empty()
    }

    pub fn sleep_spot(&self, index: usize) -> Option<Vec3<f32>> {
        if self.sleep_spots.is_empty() {
            return None;
        }
        Some(voxel(self.sleep_spots[index % self.sleep_spots.len()]))
    }

    /// Counter / forge / bar spot where a worker stands. Falls back to a stock
    /// spot (shop shelf) then to a bed or first spot.
    pub fn work_spot(&self, index: usize) -> Option<Vec3<f32>> {
        if !self.work_spots.is_empty() {
            return Some(spot_on(
                self.work_spots[index % self.work_spots.len()],
                true,
            ));
        }
        if !self.stock_spots.is_empty() {
            return Some(spot_on(
                self.stock_spots[index % self.stock_spots.len()],
                true,
            ));
        }
        None
    }

    /// Number of stock spots that a shopkeeper's stock is based on.
    pub fn stock_spot_count(&self) -> u32 {
        self.stock_spots.len().max(self.work_spots.len()) as u32
    }
}

/// Preferred building kinds for each job, in fallback order.
fn job_kinds(job: &str) -> &'static [&'static str] {
    match job {
        "Merchant" => &["Shop", "MarketStall", "Storehouse"],
        "Innkeeper" => &["Tavern", "Townhouse"],
        "Blacksmith" => &["Smithy"],
        "Baker" => &["Bakery", "Shop"],
        "Butcher" => &["Shop", "MarketStall", "Bakery"],
        "Priest" => &["Chapel"],
        "Ruler" => &["CastleKeep", "TownHall"],
        "Guard" => &["Gate", "Watchtower", "WallSegment"],
        "TownCrier" => &["TownHall", "MarketStall"],
        "Hearthkeeper" => &["Tavern", "TownHall"],
        "Woodcutter" => &["Mill", "Storehouse"],
        "Miner" => &["Smithy", "Storehouse"],
        "Farmer" => &["Mill", "Storehouse", "MarketStall"],
        "Fisherman" => &["MarketStall", "Shop"],
        _ => &[],
    }
}

fn buildings_of<'a>(
    buildings: &'a [BuildingUse],
    kinds: &[&str],
) -> Vec<&'a BuildingUse> {
    let mut out = Vec::new();
    for kind in kinds {
        for b in buildings {
            if &b.kind == kind && !out.contains(&b) {
                out.push(b);
            }
        }
    }
    out
}

/// Pick the bed a villager sleeps in at night. Each home bed is used in turn,
/// and extra villagers share beds in a stable rotation.
pub fn home_for(buildings: &[BuildingUse], index: usize) -> Option<Vec3<f32>> {
    let mut homes: Vec<&BuildingUse> = buildings
        .iter()
        .filter(|b| !b.sleep_spots.is_empty() && b.home_id.is_some())
        .collect();
    if homes.is_empty() {
        // Taverns and other buildings with beds are used when there is no home.
        homes = buildings
            .iter()
            .filter(|b| !b.sleep_spots.is_empty())
            .collect();
    }
    if homes.is_empty() {
        return None;
    }
    let building = homes[index % homes.len()];
    building.sleep_spot(index / homes.len())
}

/// Pick the work spot for a job: shop counter, smithy forge, tavern bar, etc.
pub fn work_for(buildings: &[BuildingUse], job: &str, index: usize) -> Option<Vec3<f32>> {
    let kinds = job_kinds(job);
    if kinds.is_empty() {
        return None;
    }
    let candidates = buildings_of(buildings, kinds);
    let usable: Vec<&BuildingUse> = candidates
        .into_iter()
        .filter(|b| !b.work_spots.is_empty() || !b.stock_spots.is_empty())
        .collect();
    if usable.is_empty() {
        return None;
    }
    usable[index % usable.len()].work_spot(index / usable.len())
}

/// Stock multiplier for a trading job. A shop with more stock spots carries
/// more goods, so its stock comes from the shop's stock spots.
pub fn stock_multiplier(buildings: &[BuildingUse], job: &str, index: usize) -> u32 {
    let kinds = job_kinds(job);
    if kinds.is_empty() {
        return 1;
    }
    let candidates = buildings_of(buildings, kinds);
    let with_stock: Vec<&BuildingUse> = candidates
        .into_iter()
        .filter(|b| !b.stock_spots.is_empty())
        .collect();
    if with_stock.is_empty() {
        return 1;
    }
    let building = with_stock[index % with_stock.len()];
    building.stock_spot_count().clamp(1, 8)
}

/// The stock spot positions of the shop assigned to a worker, for server stock
/// checks and build-inventory hooks.
pub fn stock_spots_for(
    buildings: &[BuildingUse],
    job: &str,
    index: usize,
) -> Vec<[i32; 3]> {
    let kinds = job_kinds(job);
    let with_stock: Vec<&BuildingUse> = buildings
        .iter()
        .filter(|b| kinds.contains(&b.kind.as_str()) && !b.stock_spots.is_empty())
        .collect();
    if with_stock.is_empty() {
        return Vec::new();
    }
    with_stock[index % with_stock.len()]
        .stock_spots
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn building(
        id: &str,
        kind: &str,
        home: Option<&str>,
        shop: Option<&str>,
        sleep: &[[i32; 3]],
        stock: &[[i32; 3]],
        work: &[[i32; 3]],
    ) -> BuildingUse {
        BuildingUse {
            building_id: id.to_string(),
            kind: kind.to_string(),
            home_id: home.map(str::to_string),
            shop_id: shop.map(str::to_string),
            household: None,
            sleep_spots: sleep.to_vec(),
            stock_spots: stock.to_vec(),
            work_spots: work.to_vec(),
        }
    }

    #[test]
    fn villagers_walk_to_a_bed_and_a_work_spot() {
        let buildings = vec![
            building(
                "home-0",
                "Cottage",
                Some("home-00"),
                None,
                &[[4, 4, 70], [5, 4, 70]],
                &[],
                &[],
            ),
            building(
                "shop-0",
                "Shop",
                None,
                Some("shop-00"),
                &[],
                &[[10, 10, 70], [9, 10, 70]],
                &[[10, 10, 70]],
            ),
            building(
                "smithy-0",
                "Smithy",
                None,
                None,
                &[],
                &[],
                &[[20, 20, 70]],
            ),
            building(
                "tavern-0",
                "Tavern",
                None,
                None,
                &[[30, 30, 70]],
                &[[30, 31, 70]],
                &[[30, 31, 70]],
            ),
        ];
        // Night bed.
        let home = home_for(&buildings, 0).unwrap();
        assert_eq!(home, Vec3::new(4.5, 4.5, 70.0));
        let home2 = home_for(&buildings, 1).unwrap();
        assert_eq!(home2, Vec3::new(5.5, 4.5, 70.0));
        // Shopkeeper stands at the shop counter.
        let shop = work_for(&buildings, "Merchant", 0).unwrap();
        assert_eq!(shop, Vec3::new(11.5, 10.5, 70.0));
        // Smith stands at the forge/anvil spot.
        let smith = work_for(&buildings, "Blacksmith", 0).unwrap();
        assert_eq!(smith, Vec3::new(21.5, 20.5, 70.0));
        // Innkeeper stands at the tavern bar (counter).
        let inn = work_for(&buildings, "Innkeeper", 0).unwrap();
        assert_eq!(inn, Vec3::new(31.5, 31.5, 70.0));
        // Stock comes from the shop's stock spots.
        let spots = stock_spots_for(&buildings, "Merchant", 0);
        assert_eq!(spots, vec![[10, 10, 70], [9, 10, 70]]);
        assert_eq!(stock_multiplier(&buildings, "Merchant", 0), 2);
        assert_eq!(stock_spots_for(&buildings, "Farmer", 0), Vec::<[i32; 3]>::new());
    }
}
