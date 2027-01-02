//! Server-owned overworld construction sites.
//!
//! Sites are stored on disk in `<data_dir>/build_sites.ron`, render their
//! current construction stage into real terrain block changes, and advance
//! while their worker is on site.

use std::{
    collections::HashMap,
    fs,
    io,
    path::{Path, PathBuf},
};

use common::{
    building_plan::{
        BuildAssignee, BuildSite, BuildSiteSnapshot, BuildStage, BuildWorker, BuildKind, Material,
        PlacementError, blueprint_for, validate_placement,
    },
    terrain::{Block, SpriteKind},
    villagers::RealmStyle,
};
use serde::{Deserialize, Serialize};
use tracing::warn;
use vek::{Vec2, Vec3};
use world::layer::buildings::{
    BuildingKind as WorldBuildingKind, BuildingTheme, BuildingWriter, make_marker, render_building,
};

const BUILD_SITES_FILE: &str = "build_sites.ron";
const BUILD_SITES_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedBuildSites {
    schema_version: u32,
    sites: Vec<BuildSite>,
    next_id: u64,
}

impl Default for PersistedBuildSites {
    fn default() -> Self {
        Self {
            schema_version: BUILD_SITES_SCHEMA_VERSION,
            sites: Vec::new(),
            next_id: 1,
        }
    }
}

pub struct BuildSiteManager {
    path: PathBuf,
    sites: Vec<BuildSite>,
    next_id: u64,
    /// Fractional work accumulated per site id.
    work_accum: HashMap<u64, f32>,
    /// Optional plain-word message for the next snapshot, e.g. a placement refusal.
    pub message: Option<String>,
}

impl BuildSiteManager {
    pub fn new(data_dir: &Path) -> Self {
        let path = data_dir.join(BUILD_SITES_FILE);
        let mut manager = Self {
            path: path.clone(),
            sites: Vec::new(),
            next_id: 1,
            work_accum: HashMap::new(),
            message: None,
        };
        if path.exists() {
            match fs::read_to_string(&path)
                .ok()
                .and_then(|text| ron::from_str::<PersistedBuildSites>(&text).ok())
            {
                Some(state) => {
                    manager.sites = state.sites;
                    manager.next_id = state.next_id.max(
                        manager
                            .sites
                            .iter()
                            .map(|s| s.id + 1)
                            .max()
                            .unwrap_or(1),
                    );
                },
                None => warn!("Could not read build sites from {}", path.display()),
            }
        }
        manager
    }

    pub fn sites(&self) -> &[BuildSite] { &self.sites }

    pub fn snapshot(&self) -> BuildSiteSnapshot {
        BuildSiteSnapshot {
            sites: self.sites.clone(),
            message: self.message.clone(),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let state = PersistedBuildSites {
            schema_version: BUILD_SITES_SCHEMA_VERSION,
            sites: self.sites.clone(),
            next_id: self.next_id,
        };
        let text = ron::ser::to_string_pretty(&state, ron::ser::PrettyConfig::default())
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&self.path, text)
    }

    fn save_best_effort(&self) {
        if let Err(error) = self.save() {
            warn!("Could not save build sites: {error}");
        }
    }

    /// Check a spot against existing sites and distance.
    pub fn validate_spot(
        &self,
        player_pos: [f32; 3],
        pos: [i32; 3],
        footprint: [i32; 2],
        corner_heights: &[i32],
        water: bool,
        occupied_by_terrain: bool,
    ) -> Result<(), PlacementError> {
        validate_placement(player_pos, pos, corner_heights, water, occupied_by_terrain)?;
        let (x0, x1, y0, y1) = footprint_bounds(pos, footprint);
        for site in &self.sites {
            let (sx0, sx1, sy0, sy1) = footprint_bounds(site.pos, site.footprint);
            if x0 <= sx1 && x1 >= sx0 && y0 <= sy1 && y1 >= sy0 {
                return Err(PlacementError::OverlapsBuilding);
            }
        }
        Ok(())
    }

    /// Create a site. Materials and pay are taken by the caller after this
    /// succeeds. Returns the site and the initial Foundation block changes.
    pub fn create_site(
        &mut self,
        owner: common::uuid::Uuid,
        kingdom_id: Option<common::uuid::Uuid>,
        kind: BuildKind,
        level: u8,
        rotation: u8,
        pos: Vec3<i32>,
        assignee: BuildAssignee,
        worker_start: Vec3<f32>,
        worker_name: String,
        settlement: String,
    ) -> (BuildSite, Vec<(Vec3<i32>, Block)>) {
        let level = level.clamp(1, 5);
        let bp = blueprint_for(kind, level);
        let weight = kind.weight();
        let w = (4 + (weight / 4) as i32).min(9);
        let d = (3 + (weight / 6) as i32).min(6);
        let id = self.next_id;
        self.next_id += 1;
        let total = bp.total_blocks();
        let (wage_total, name) = match &assignee {
            BuildAssignee::Kingdom { .. } => (0, "Town worker".to_string()),
            BuildAssignee::HiredBuilder {
                name,
                wage_per_block,
            } => (wage_per_block.saturating_mul(total), name.clone()),
        };
        let site = BuildSite {
            id,
            owner,
            kingdom_id,
            kind,
            level,
            rotation: rotation % 4,
            pos: [pos.x, pos.y, pos.z],
            footprint: [w, d],
            materials: bp.materials.clone(),
            paid: bp.materials.clone(),
            assignee,
            progress: 0,
            total,
            stage: BuildStage::Foundation,
            wage_total,
            pay_taken: wage_total,
            worker: BuildWorker {
                name: if name.is_empty() {
                    worker_name
                } else {
                    name
                },
                pos: [worker_start.x, worker_start.y, worker_start.z],
                arrived: false,
                speed: 3.0,
            },
            reason: None,
            status: format!("Waiting for worker from {settlement}"),
        };
        let changes = render_site_changes(&site);
        self.sites.push(site.clone());
        self.save_best_effort();
        (site, changes)
    }

    /// Cancel a site owned by `owner`. Returns refunded materials and pay, plus
    /// block changes that clear the unfinished building from the world.
    pub fn cancel_site(
        &mut self,
        owner: common::uuid::Uuid,
        id: u64,
    ) -> Result<(Vec<Material>, u32, Vec<(Vec3<i32>, Block)>), String> {
        let Some(index) = self.sites.iter().position(|s| s.id == id) else {
            return Err("That build order does not exist.".to_string());
        };
        if self.sites[index].owner != owner {
            return Err("You can only cancel your own build order.".to_string());
        }
        let site = self.sites.remove(index);
        self.work_accum.remove(&id);
        let changes = clear_site_changes(&site);
        let refund = if site.is_done() {
            Vec::new()
        } else {
            site.paid.clone()
        };
        let pay_refund = if site.is_done() { 0 } else { site.pay_taken };
        self.save_best_effort();
        Ok((refund, pay_refund, changes))
    }

    /// Advance workers and construction. Returns block changes and whether any
    /// site changed. `block_at` supplies the current terrain block, if loaded.
    pub fn tick<F>(&mut self, dt: f32, mut block_at: F) -> (Vec<(Vec3<i32>, Block)>, bool)
    where
        F: FnMut(Vec3<i32>) -> Option<Block>,
    {
        let dt = dt.clamp(0.0, 1.0);
        let mut changes = Vec::new();
        let mut changed = false;
        for site in &mut self.sites {
            if site.is_done() {
                continue;
            }
            let old_stage = site.stage;
            let old_progress = site.progress;
            if site.reason.is_none() && !site.worker.arrived {
                step_worker(site, dt, &mut block_at);
            }
            if site.reason.is_none() && site.worker.arrived {
                let accum = self.work_accum.entry(site.id).or_default();
                *accum += (site.worker.speed * 0.8 * dt).max(0.0);
                let amount = accum.floor() as u32;
                if amount > 0 {
                    *accum -= amount as f32;
                    site.advance(amount);
                }
                if !site.is_done() {
                    site.status = site.stage.label().to_string();
                }
            }
            if site.stage != old_stage || site.progress != old_progress {
                changes.extend(render_site_changes(site));
                changed = true;
            } else if site.reason.is_some() && site.status.starts_with("Waiting") {
                changed = true;
            }
        }
        if changed {
            self.save_best_effort();
        }
        (changes, changed)
    }
}

pub fn footprint_bounds(pos: [i32; 3], footprint: [i32; 2]) -> (i32, i32, i32, i32) {
    let w = footprint[0].max(1);
    let d = footprint[1].max(1);
    let x0 = pos[0] - w / 2;
    let y0 = pos[1] - d / 2;
    (x0, x0 + w - 1, y0, y0 + d - 1)
}

fn step_worker<F>(site: &mut BuildSite, dt: f32, block_at: &mut F)
where
    F: FnMut(Vec3<i32>) -> Option<Block>,
{
    let target = Vec3::new(site.pos[0] as f32 + 0.5, site.pos[1] as f32 + 0.5, site.worker.pos[2]);
    let cur = Vec3::from(site.worker.pos);
    let delta = (target - cur).with_z(0.0);
    let dist = delta.magnitude();
    let step = site.worker.speed * dt;
    if dist <= step.max(0.75) {
        site.worker.pos = [target.x, target.y, target.z];
        site.worker.arrived = true;
        site.status = site.stage.label().to_string();
        return;
    }
    let next = cur + delta.normalized() * step;
    let nx = next.x.floor() as i32;
    let ny = next.y.floor() as i32;
    let base_z = site.pos[2];
    // Probe the column ahead of the worker.
    if let Some(block) = block_at(Vec3::new(nx, ny, base_z)) {
        if block.is_liquid() {
            site.reason = Some("The worker cannot reach the site: water is in the way.".to_string());
            site.status = site.reason.clone().unwrap_or_default();
            return;
        }
    }
    // Find the ground near the site height; a large drop or cliff blocks walking.
    let mut ground = None;
    for z in ((base_z - 6)..=(base_z + 4)).rev() {
        if let Some(block) = block_at(Vec3::new(nx, ny, z)) {
            if block.is_filled() && !block.is_liquid() {
                ground = Some(z);
                break;
            }
        }
    }
    if let Some(gz) = ground {
        if (gz - base_z).abs() > 3 {
            site.reason = Some("The worker cannot reach the site: the ground is too steep.".to_string());
            site.status = site.reason.clone().unwrap_or_default();
            return;
        }
    } else if block_at(Vec3::new(nx, ny, base_z - 1)).is_none() {
        site.reason = Some("The worker cannot reach the site: there is no clear path.".to_string());
        site.status = site.reason.clone().unwrap_or_default();
        return;
    }
    site.worker.pos = [next.x, next.y, next.z];
}

fn world_kind(kind: BuildKind) -> WorldBuildingKind {
    match kind.world_kind_id() {
        "cottage" => WorldBuildingKind::Cottage,
        "townhouse" => WorldBuildingKind::Townhouse,
        "shop" => WorldBuildingKind::Shop,
        "market_stall" => WorldBuildingKind::MarketStall,
        "smithy" => WorldBuildingKind::Smithy,
        "tavern" => WorldBuildingKind::Tavern,
        "bakery" => WorldBuildingKind::Bakery,
        "storehouse" => WorldBuildingKind::Storehouse,
        "town_hall" => WorldBuildingKind::TownHall,
        "chapel" => WorldBuildingKind::Chapel,
        "mill" => WorldBuildingKind::Mill,
        "watchtower" => WorldBuildingKind::Watchtower,
        "well" => WorldBuildingKind::Well,
        "wall_segment" => WorldBuildingKind::WallSegment,
        "gate" => WorldBuildingKind::Gate,
        "manor" => WorldBuildingKind::Manor,
        "castle_keep" => WorldBuildingKind::CastleKeep,
        _ => WorldBuildingKind::Cottage,
    }
}

struct ChangeWriter {
    cells: HashMap<Vec3<i32>, Block>,
}

impl BuildingWriter for ChangeWriter {
    fn set_id(&mut self, pos: Vec3<i32>, id: &'static str) {
        if let Some(def) = common::overworld_blocks::block_by_id(id) {
            self.cells.insert(pos, common::overworld_blocks::block_from_def(def));
        } else {
            self.cells.insert(pos, Block::empty());
        }
    }

    fn set_block(&mut self, pos: Vec3<i32>, block: Block) {
        self.cells.insert(pos, block);
    }

    fn clear(&mut self, pos: Vec3<i32>) { self.cells.insert(pos, Block::empty()); }

    fn chest(&mut self, pos: Vec3<i32>, _loot: Option<&str>) {
        self.cells.insert(pos, Block::air(SpriteKind::Chest));
    }

    fn sign(&mut self, pos: Vec3<i32>, _text: String) {
        self.cells.insert(pos, Block::air(SpriteKind::Sign));
    }
}

/// Render a site at its current stage into block changes.
pub fn render_site_changes(site: &BuildSite) -> Vec<(Vec3<i32>, Block)> {
    let center = Vec2::new(site.pos[0], site.pos[1]);
    let mut marker = make_marker(
        &format!("site-{}", site.id),
        &format!("site-{}", site.id),
        world_kind(site.kind),
        center,
        site.pos[2],
        true,
        site.rotation,
        site.id as usize,
        BuildingTheme::Overworld,
        RealmStyle::Greenwood,
        &format!("Site {}", site.id),
        site.level,
    );
    marker.construction = Some(site.stage);
    let mut writer = ChangeWriter {
        cells: HashMap::new(),
    };
    render_building(&mut writer, &marker, BuildingTheme::Overworld);
    writer.cells.into_iter().collect()
}

fn clear_site_changes(site: &BuildSite) -> Vec<(Vec3<i32>, Block)> {
    let (x0, x1, y0, y1) = footprint_bounds(site.pos, site.footprint);
    let mut changes = Vec::new();
    for x in (x0 - 2)..=(x1 + 2) {
        for y in (y0 - 2)..=(y1 + 2) {
            for z in site.pos[2]..(site.pos[2] + 28) {
                changes.push((Vec3::new(x, y, z), Block::empty()));
            }
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "veloren-build-sites-{name}-{}",
            common::uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn kingdom_assignee() -> BuildAssignee {
        BuildAssignee::Kingdom {
            settlement: "Testtown".into(),
        }
    }

    fn create(manager: &mut BuildSiteManager, kind: BuildKind, level: u8) -> BuildSite {
        let owner = common::uuid::Uuid::new_v4();
        let (site, changes) = manager.create_site(
            owner,
            None,
            kind,
            level,
            0,
            Vec3::new(0, 0, 64),
            kingdom_assignee(),
            Vec3::new(5.0, 0.0, 64.0),
            "Worker".into(),
            "Testtown".into(),
        );
        assert!(!changes.is_empty());
        site
    }

    #[test]
    fn sites_persist_type_level_and_materials() {
        let dir = temp_dir("persist");
        let owner = common::uuid::Uuid::new_v4();
        let id;
        {
            let mut manager = BuildSiteManager::new(&dir);
            let assignee = kingdom_assignee();
            let (site, _) = manager.create_site(
                owner,
                None,
                BuildKind::Inn,
                3,
                1,
                Vec3::new(12, -4, 70),
                assignee,
                Vec3::new(20.0, -4.0, 70.0),
                "Worker".into(),
                "Testtown".into(),
            );
            id = site.id;
            assert_eq!(site.kind, BuildKind::Inn);
            assert_eq!(site.level, 3);
            assert!(!site.materials.is_empty());
        }
        let reloaded = BuildSiteManager::new(&dir);
        let site = reloaded.sites().iter().find(|s| s.id == id).unwrap();
        assert_eq!(site.kind, BuildKind::Inn);
        assert_eq!(site.level, 3);
        assert_eq!(site.materials, blueprint_for(BuildKind::Inn, 3).materials);
    }

    #[test]
    fn worker_walks_works_and_stages_change() {
        let dir = temp_dir("work");
        let mut manager = BuildSiteManager::new(&dir);
        let site = create(&mut manager, BuildKind::House, 1);
        let mut stages: Vec<BuildStage> = Vec::new();
        let mut changes_seen = false;
        for _ in 0..1200 {
            let solid = Block::new(common::terrain::BlockKind::Rock, vek::Rgb::new(120, 120, 120));
            let (changes, _) = manager.tick(0.1, |pos| if pos.z <= 63 { Some(solid) } else { None });
            changes_seen |= !changes.is_empty();
            let s = manager.sites().iter().find(|s| s.id == site.id).unwrap();
            if !stages.contains(&s.stage) { stages.push(s.stage); }
            if s.is_done() {
                break;
            }
        }
        let s = manager.sites().iter().find(|s| s.id == site.id).unwrap();
        assert!(s.worker.arrived);
        assert!(s.is_done());
        assert!(stages.contains(&BuildStage::Complete));
        assert!(changes_seen);
    }

    #[test]
    fn unreachable_worker_sets_plain_reason_and_holds_progress() {
        let dir = temp_dir("blocked");
        let mut manager = BuildSiteManager::new(&dir);
        let site = create(&mut manager, BuildKind::House, 1);
        let water = Block::water(SpriteKind::Empty);
        let _ = manager.tick(0.5, |pos| {
            if (1..=5).contains(&pos.x) && pos.z == 64 {
                Some(water)
            } else if pos.z <= 63 {
                Some(Block::new(common::terrain::BlockKind::Rock, vek::Rgb::new(120, 120, 120)))
            } else {
                None
            }
        });
        let s = manager.sites().iter().find(|s| s.id == site.id).unwrap();
        assert!(s.reason.as_deref().unwrap_or_default().contains("cannot reach"));
        assert_eq!(s.progress, 0);
    }

    #[test]
    fn cancel_returns_materials_and_clears_blocks() {
        let dir = temp_dir("cancel");
        let mut manager = BuildSiteManager::new(&dir);
        let site = create(&mut manager, BuildKind::Shop, 2);
        let (refund, pay, changes) = manager.cancel_site(site.owner, site.id).unwrap();
        assert_eq!(refund, site.paid);
        assert_eq!(pay, 0);
        assert!(!changes.is_empty());
        assert!(manager.sites().is_empty());
    }
}
