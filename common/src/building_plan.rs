//! Build page data and logic: blueprints per building type and level, custom
//! blueprint save/share strings, cost checks against player stock, build
//! orders for kingdom labour or a hired builder, and build progress.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Building types that can be ordered from the Build page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildKind {
    House,
    Shop,
    Smithy,
    Inn,
    Warehouse,
    Farm,
    Well,
    WallSegment,
    Tower,
    Gate,
    Barracks,
    Temple,
    MarketStall,
    Workshop,
    Stable,
    Bridge,
    MineEntrance,
}

impl BuildKind {
    pub const ALL: [Self; 17] = [
        Self::House,
        Self::Shop,
        Self::Smithy,
        Self::Inn,
        Self::Warehouse,
        Self::Farm,
        Self::Well,
        Self::WallSegment,
        Self::Tower,
        Self::Gate,
        Self::Barracks,
        Self::Temple,
        Self::MarketStall,
        Self::Workshop,
        Self::Stable,
        Self::Bridge,
        Self::MineEntrance,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::House => "House",
            Self::Shop => "Shop",
            Self::Smithy => "Smithy",
            Self::Inn => "Inn",
            Self::Warehouse => "Warehouse",
            Self::Farm => "Farm",
            Self::Well => "Well",
            Self::WallSegment => "Wall segment",
            Self::Tower => "Tower",
            Self::Gate => "Gate",
            Self::Barracks => "Barracks",
            Self::Temple => "Temple",
            Self::MarketStall => "Market stall",
            Self::Workshop => "Workshop",
            Self::Stable => "Stable",
            Self::Bridge => "Bridge",
            Self::MineEntrance => "Mine entrance",
        }
    }

    /// Id of the matching overworld building renderer type.
    pub fn world_kind_id(self) -> &'static str {
        match self {
            Self::House => "cottage",
            Self::Shop => "shop",
            Self::Smithy => "smithy",
            Self::Inn => "tavern",
            Self::Warehouse => "storehouse",
            Self::Farm => "bakery",
            Self::Well => "well",
            Self::WallSegment => "wall_segment",
            Self::Tower => "watchtower",
            Self::Gate => "gate",
            Self::Barracks => "manor",
            Self::Temple => "chapel",
            Self::MarketStall => "market_stall",
            Self::Workshop => "townhouse",
            Self::Stable => "mill",
            Self::Bridge => "castle_keep",
            Self::MineEntrance => "storehouse",
        }
    }

    /// True when the building has a door opening in the blueprint preview.
    pub fn has_door(self) -> bool {
        !matches!(self, Self::Well | Self::WallSegment | Self::MarketStall)
    }

    /// Base cost weight per level (bigger civic buildings cost more).
    pub fn weight(self) -> u32 {
        match self {
            Self::Well | Self::WallSegment | Self::MarketStall => 2,
            Self::Gate | Self::House | Self::MineEntrance => 4,
            Self::Workshop | Self::Shop | Self::Farm | Self::Stable | Self::Bridge => 6,
            Self::Smithy | Self::Warehouse | Self::Tower => 8,
            Self::Inn | Self::Temple => 10,
            Self::Barracks => 14,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Material {
    /// Item id, e.g. `common.items.realm_blocks.hearthwake_reach.hw_bld_l1_wall`.
    pub item: String,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlueprintBlock {
    /// Block id.
    pub id: String,
    pub pos: [i32; 3],
}

/// Visible construction stage of an ordered building.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildStage {
    Foundation,
    Walls,
    Roof,
    Finishing,
    Complete,
}

impl Default for BuildStage {
    fn default() -> Self { Self::Complete }
}

impl BuildStage {
    /// Stage from order progress. Zero progress is the foundation stage.
    pub fn for_progress(progress: u32, total: u32) -> Self {
        if total == 0 || progress >= total {
            return Self::Complete;
        }
        let frac = progress as f32 / total as f32;
        if frac < 0.25 {
            Self::Foundation
        } else if frac < 0.55 {
            Self::Walls
        } else if frac < 0.8 {
            Self::Roof
        } else {
            Self::Finishing
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Foundation => "Foundation",
            Self::Walls => "Walls",
            Self::Roof => "Roof",
            Self::Finishing => "Finishing",
            Self::Complete => "Complete",
        }
    }
}

/// Block role from a block id, used for blueprint legends and preview colours.
pub fn role_of_block(id: &str) -> &'static str {
    for role in [
        "foundation",
        "floor_civic",
        "floor_alt",
        "floor",
        "wall_civic",
        "wall_alt",
        "wall",
        "roof_alt",
        "roof",
        "ridge",
        "pillar",
        "beam",
        "door",
        "window",
        "stain",
        "trim",
    ] {
        if id.ends_with(&format!("_{role}")) {
            return role;
        }
    }
    "wall"
}

/// A buildable blueprint: a building type and level, its material list and
/// the block placements used for progress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blueprint {
    pub kind: BuildKind,
    pub level: u8,
    pub materials: Vec<Material>,
    pub blocks: Vec<BlueprintBlock>,
}

impl Blueprint {
    pub fn display_name(&self) -> String {
        format!("{} (level {})", self.kind.display_name(), self.level)
    }

    pub fn total_blocks(&self) -> u32 {
        self.blocks.len() as u32
    }
}

fn material_set(level: u8) -> &'static [&'static str] {
    match level.clamp(1, 5) {
        1 => &[
            "common.items.log.wood",
            "common.items.crafting_ing.stones",
            "common.items.overworld_library.planks_oak_wall",
        ],
        2 => &[
            "common.items.log.wood",
            "common.items.crafting_ing.stones",
            "common.items.overworld_library.planks_oak_wall",
        ],
        3 => &[
            "common.items.overworld_library.planks_oak_wall",
            "common.items.overworld_library.stonefam_cobble_block",
            "common.items.mineral.ingot.iron",
        ],
        4 => &[
            "common.items.overworld_library.stonefam_bricks_block",
            "common.items.overworld_library.planks_oak_wall",
            "common.items.mineral.ingot.iron",
            "common.items.overworld_library.roof_tiles_wall",
        ],
        _ => &[
            "common.items.overworld_library.stonefam_polished_block",
            "common.items.mineral.ingot.steel",
            "common.items.overworld_library.roof_ridge_slate",
            "common.items.overworld_library.stonefam_marble_block",
        ],
    }
}

fn blueprint_role(kind: BuildKind, level: u8, x: i32, y: i32, z: i32) -> &'static str {
    let w = (4 + (kind.weight() / 4) as i32).min(9);
    let d = (3 + (kind.weight() / 6) as i32).min(6);
    let wall_h = 2 + (level as i32).min(3);
    let edge = x == 0 || x == w - 1 || y == 0 || y == d - 1;
    let corner = (x == 0 || x == w - 1) && (y == 0 || y == d - 1);
    if z == 0 {
        if corner {
            "foundation"
        } else if edge {
            "floor"
        } else {
            "floor_alt"
        }
    } else if z >= wall_h + 1 {
        if x == w / 2 {
            "ridge"
        } else {
            "roof"
        }
    } else if z == wall_h {
        "trim"
    } else if edge {
        if corner {
            "pillar"
        } else if kind.has_door() && z == 1 && x == w / 2 && y == d - 1 {
            "door"
        } else if (x + y + z) % 3 == 0 {
            "window"
        } else if z == 1 && (x + y) % 2 == 0 {
            "beam"
        } else {
            "wall"
        }
    } else {
        "beam"
    }
}

fn blueprint_block_id(level: u8, role: &str) -> String {
    format!("bld_l{}_{}", level.clamp(1, 5), role)
}

/// Footprint size [width, depth] for a building type and level.
pub fn blueprint_footprint(kind: BuildKind, level: u8) -> [i32; 2] {
    let _ = level.clamp(1, 5);
    let weight = kind.weight();
    [
        (4 + (weight / 4) as i32).min(9),
        (3 + (weight / 6) as i32).min(6),
    ]
}

/// One blueprint for a building type at a level (1..=5).
pub fn blueprint_for(kind: BuildKind, level: u8) -> Blueprint {
    let level = level.clamp(1, 5);
    let weight = kind.weight();
    let mats = material_set(level);
    let materials: Vec<Material> = mats
        .iter()
        .enumerate()
        .map(|(i, item)| Material {
            item: item.to_string(),
            count: weight * (level as u32) * (if i == 0 { 2 } else { 1 }),
        })
        .collect();
    let w = (4 + (weight / 4) as i32).min(9);
    let d = (3 + (weight / 6) as i32).min(6);
    let wall_h = 2 + level.min(3) as i32;
    let layer = (w * d) as u32;
    // Full shell: foundation, walls, trim and a roof layer.
    let total = layer * (wall_h as u32 + 2);
    let blocks = (0..total)
        .map(|i| {
            let x = (i % w as u32) as i32;
            let y = ((i / w as u32) % d as u32) as i32;
            let z = (i / layer) as i32;
            let role = blueprint_role(kind, level, x, y, z);
            BlueprintBlock {
                id: blueprint_block_id(level, role),
                pos: [x, y, z],
            }
        })
        .collect();
    Blueprint {
        kind,
        level,
        materials,
        blocks,
    }
}

/// All blueprints: 17 building types x 5 levels.
pub fn blueprints() -> Vec<Blueprint> {
    let mut out = Vec::with_capacity(17 * 5);
    for kind in BuildKind::ALL {
        for level in 1..=5 {
            out.push(blueprint_for(kind, level));
        }
    }
    out
}

/// A player stock: item id -> count.
pub type Stock = BTreeMap<String, u32>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CostCheck {
    pub affordable: bool,
    pub missing: Vec<Material>,
}

/// Check whether the stock covers every material of the blueprint.
pub fn cost_check(materials: &[Material], stock: &Stock) -> CostCheck {
    let mut needed: BTreeMap<&str, u32> = BTreeMap::new();
    for m in materials {
        *needed.entry(m.item.as_str()).or_default() += m.count;
    }
    let missing: Vec<Material> = needed
        .into_iter()
        .filter_map(|(item, count)| {
            let have = stock.get(item).copied().unwrap_or(0);
            (have < count).then(|| Material {
                item: item.to_string(),
                count: count - have,
            })
        })
        .collect();
    CostCheck {
        affordable: missing.is_empty(),
        missing,
    }
}

/// Who carries out the build order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildAssignee {
    /// Settlement / kingdom labour (the settlement id or name).
    Kingdom { settlement: String },
    /// A hired builder with a per-block wage.
    HiredBuilder { name: String, wage_per_block: u32 },
}

impl BuildAssignee {
    pub fn label(&self) -> String {
        match self {
            Self::Kingdom { settlement } => format!("Kingdom labour ({settlement})"),
            Self::HiredBuilder {
                name,
                wage_per_block,
            } => format!("Hired builder {name} ({wage_per_block} per block)"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildOrder {
    pub blueprint: Blueprint,
    pub assignee: BuildAssignee,
    /// Blocks placed so far (0..=total).
    pub progress: u32,
    pub total: u32,
    /// Materials taken from stock when the order was accepted.
    pub paid: Vec<Material>,
    /// Total wage owed for a hired builder (0 for kingdom labour).
    pub wage_total: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrderError {
    InvalidLevel(u8),
    EmptyBlueprint,
    Unaffordable(Vec<Material>),
}

impl fmt::Display for OrderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLevel(level) => write!(f, "invalid building level {level}"),
            Self::EmptyBlueprint => write!(f, "blueprint has no blocks"),
            Self::Unaffordable(missing) => {
                write!(f, "missing materials: ")?;
                for (i, m) in missing.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{} x{}", m.item, m.count)?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for OrderError {}

/// Hand a blueprint to kingdom labour or a hired builder. The order is only
/// accepted when the player stock covers the full material cost; the cost is
/// deducted from the passed stock.
pub fn place_order(
    blueprint: Blueprint,
    assignee: BuildAssignee,
    stock: &mut Stock,
) -> Result<BuildOrder, OrderError> {
    if !(1..=5).contains(&blueprint.level) {
        return Err(OrderError::InvalidLevel(blueprint.level));
    }
    if blueprint.blocks.is_empty() {
        return Err(OrderError::EmptyBlueprint);
    }
    let check = cost_check(&blueprint.materials, stock);
    if !check.affordable {
        return Err(OrderError::Unaffordable(check.missing));
    }
    let mut paid: BTreeMap<String, u32> = BTreeMap::new();
    for m in &blueprint.materials {
        *paid.entry(m.item.clone()).or_default() += m.count;
    }
    for (item, count) in &paid {
        if let Some(have) = stock.get_mut(item) {
            *have -= *count;
        }
    }
    let total = blueprint.total_blocks();
    let wage_total = match &assignee {
        BuildAssignee::Kingdom { .. } => 0,
        BuildAssignee::HiredBuilder {
            wage_per_block, ..
        } => wage_per_block.saturating_mul(total),
    };
    let paid: Vec<Material> = paid
        .into_iter()
        .map(|(item, count)| Material { item, count })
        .collect();
    Ok(BuildOrder {
        blueprint,
        assignee,
        progress: 0,
        total,
        paid,
        wage_total,
    })
}

impl BuildOrder {
    /// Blocks placed as a fraction in 0.0..=1.0.
    pub fn progress_fraction(&self) -> f32 {
        if self.total == 0 {
            1.0
        } else {
            self.progress as f32 / self.total as f32
        }
    }

    pub fn is_done(&self) -> bool {
        self.progress >= self.total
    }

    /// Record placed blocks. Returns the number of newly placed blocks.
    pub fn place_blocks(&mut self, count: u32) -> u32 {
        let before = self.progress;
        self.progress = (self.progress + count).min(self.total);
        self.progress - before
    }
}

/// A player-made blueprint: a compact list of blocks with ids and positions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomBlueprint {
    pub name: String,
    pub blocks: Vec<BlueprintBlock>,
}

impl CustomBlueprint {
    pub fn material_list(&self) -> Vec<Material> {
        let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
        for b in &self.blocks {
            *counts.entry(b.id.as_str()).or_default() += 1;
        }
        counts
            .into_iter()
            .map(|(id, count)| Material {
                item: id.to_string(),
                count,
            })
            .collect()
    }

    /// Compact save/share string: `BP1;<name>;<id>,<x>,<y>,<z>|<id>,<x>,<y>,<z>...`.
    pub fn to_share_string(&self) -> String {
        let sanitized: String = self
            .name
            .chars()
            .map(|c| if c == ';' || c == '|' { '_' } else { c })
            .collect();
        let blocks: Vec<String> = self
            .blocks
            .iter()
            .map(|b| format!("{},{},{},{}", b.id, b.pos[0], b.pos[1], b.pos[2]))
            .collect();
        format!("BP1;{};{}", sanitized, blocks.join("|"))
    }

    pub fn from_share_string(s: &str) -> Option<Self> {
        let mut parts = s.splitn(3, ';');
        if parts.next()? != "BP1" {
            return None;
        }
        let name = parts.next()?.to_string();
        let rest = parts.next().unwrap_or("");
        let mut blocks = Vec::new();
        if rest.is_empty() {
            return Some(Self { name, blocks });
        }
        for entry in rest.split('|') {
            let fields: Vec<&str> = entry.split(',').collect();
            if fields.len() != 4 || fields[0].is_empty() {
                return None;
            }
            let x = fields[1].parse().ok()?;
            let y = fields[2].parse().ok()?;
            let z = fields[3].parse().ok()?;
            blocks.push(BlueprintBlock {
                id: fields[0].to_string(),
                pos: [x, y, z],
            });
        }
        Some(Self { name, blocks })
    }
}

/// Distance in blocks the player may place a site away from themselves.
pub const MAX_BUILD_DISTANCE: f32 = 32.0;

/// Why a placement spot is refused, in plain words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementError {
    TooFar,
    InWater,
    OnSlope,
    OverlapsBuilding,
}

impl std::fmt::Display for PlacementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooFar => write!(f, "Too far away. Pick a spot within {MAX_BUILD_DISTANCE} blocks."),
            Self::InWater => write!(f, "This spot is in water. Pick dry ground."),
            Self::OnSlope => write!(f, "The ground is too steep here. Pick flat ground."),
            Self::OverlapsBuilding => write!(f, "This spot is inside another building. Pick a clear spot."),
        }
    }
}

/// Validate a player-picked build spot. Heights are the ground heights at the
/// footprint corners, `occupied` is true when another building already covers it.
pub fn validate_placement(
    player_pos: [f32; 3],
    site_pos: [i32; 3],
    corner_heights: &[i32],
    water: bool,
    occupied: bool,
) -> Result<(), PlacementError> {
    let dx = site_pos[0] as f32 - player_pos[0];
    let dy = site_pos[1] as f32 - player_pos[1];
    let dz = site_pos[2] as f32 - player_pos[2];
    if (dx * dx + dy * dy + dz * dz).sqrt() > MAX_BUILD_DISTANCE {
        return Err(PlacementError::TooFar);
    }
    if water {
        return Err(PlacementError::InWater);
    }
    if let (Some(min), Some(max)) = (corner_heights.iter().min(), corner_heights.iter().max()) {
        if max - min > 1 {
            return Err(PlacementError::OnSlope);
        }
    }
    if occupied {
        return Err(PlacementError::OverlapsBuilding);
    }
    Ok(())
}

/// A worker walking to a construction site.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildWorker {
    pub name: String,
    /// Current world position (x, y, z).
    pub pos: [f32; 3],
    pub arrived: bool,
    pub speed: f32,
}

/// A server-owned construction site in the overworld.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildSite {
    pub id: u64,
    pub owner: crate::uuid::Uuid,
    pub kingdom_id: Option<crate::uuid::Uuid>,
    pub kind: BuildKind,
    pub level: u8,
    pub rotation: u8,
    /// Base block position of the site.
    pub pos: [i32; 3],
    pub footprint: [i32; 2],
    /// Full material list needed by this blueprint.
    pub materials: Vec<Material>,
    /// Materials taken from the player when the order started.
    pub paid: Vec<Material>,
    pub assignee: BuildAssignee,
    pub progress: u32,
    pub total: u32,
    pub stage: BuildStage,
    pub wage_total: u32,
    pub pay_taken: u32,
    pub worker: BuildWorker,
    /// Plain-word reason the worker cannot reach or finish the site.
    pub reason: Option<String>,
    /// Plain-word status shown on the Build page.
    pub status: String,
}

impl BuildSite {
    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            1.0
        } else {
            (self.progress as f32 / self.total as f32).clamp(0.0, 1.0)
        }
    }

    pub fn is_done(&self) -> bool { self.stage == BuildStage::Complete }

    pub fn blocks(&self) -> Option<Blueprint> {
        Some(blueprint_for(self.kind, self.level))
    }

    /// Advance site work by `blocks` blocks and update its visible stage.
    pub fn advance(&mut self, blocks: u32) {
        if self.reason.is_some() || self.is_done() {
            return;
        }
        self.progress = (self.progress + blocks).min(self.total);
        self.stage = BuildStage::for_progress(self.progress, self.total);
        if self.is_done() {
            self.status = "Complete".to_string();
        }
    }
}

/// All build sites sent to a player, plus an optional plain-word message.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildSiteSnapshot {
    pub sites: Vec<BuildSite>,
    pub message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stock_with(bp: &Blueprint) -> Stock {
        let mut stock = Stock::new();
        for m in &bp.materials {
            *stock.entry(m.item.clone()).or_default() += m.count;
        }
        stock
    }

    #[test]
    fn blueprint_list_covers_every_type_and_level() {
        let list = blueprints();
        assert_eq!(list.len(), 17 * 5);
        for kind in BuildKind::ALL {
            for level in 1..=5 {
                let bp = blueprint_for(kind, level);
                assert_eq!(bp.kind, kind);
                assert_eq!(bp.level, level);
                assert!(!bp.materials.is_empty());
                assert_eq!(bp.level, level.clamp(1, 5));
                assert!(bp.total_blocks() > 0);
            }
        }
        // Higher levels cost more and use more blocks; every blueprint has walls and a roof.
        let l1 = blueprint_for(BuildKind::House, 1);
        let l5 = blueprint_for(BuildKind::House, 5);
        assert!(l5.total_blocks() > l1.total_blocks());
        assert_ne!(l1.materials, l5.materials);
        for level in [1, 3, 5] {
            let bp = blueprint_for(BuildKind::House, level);
            let roles: std::collections::BTreeSet<&str> =
                bp.blocks.iter().map(|b| role_of_block(&b.id)).collect();
            for role in ["foundation", "wall", "door", "window", "roof", "ridge", "trim"] {
                assert!(roles.contains(role), "level {level} missing {role}: {roles:?}");
            }
        }
    }

    #[test]
    fn cost_check_reports_affordable_and_missing() {
        let bp = blueprint_for(BuildKind::Smithy, 2);
        let stock = stock_with(&bp);
        assert!(cost_check(&bp.materials, &stock).affordable);
        let mut poor = Stock::new();
        poor.insert(bp.materials[0].item.clone(), bp.materials[0].count - 1);
        let check = cost_check(&bp.materials, &poor);
        assert!(!check.affordable);
        assert_eq!(check.missing.len(), bp.materials.len());
        let first = check
            .missing
            .iter()
            .find(|m| m.item == bp.materials[0].item)
            .unwrap();
        assert_eq!(first.count, 1);
    }

    #[test]
    fn affordable_order_starts_at_zero_progress() {
        for assignee in [
            BuildAssignee::Kingdom {
                settlement: "hearthwake".to_string(),
            },
            BuildAssignee::HiredBuilder {
                name: "Bram".to_string(),
                wage_per_block: 3,
            },
        ] {
            let bp = blueprint_for(BuildKind::House, 1);
            let mut stock = stock_with(&bp);
            let order = place_order(bp.clone(), assignee.clone(), &mut stock).unwrap();
            assert_eq!(order.progress, 0);
            assert_eq!(order.total, bp.total_blocks());
            assert!(!order.is_done());
            match &order.assignee {
                BuildAssignee::Kingdom { settlement } => assert_eq!(settlement, "hearthwake"),
                BuildAssignee::HiredBuilder { wage_per_block, .. } => {
                    assert_eq!(order.wage_total, wage_per_block * order.total);
                }
            }
            // Stock was paid.
            assert!(stock.values().all(|v| *v == 0) || stock.is_empty());
            if matches!(order.assignee, BuildAssignee::Kingdom { .. }) {
                assert_eq!(order.wage_total, 0);
            }
        }
    }

    #[test]
    fn unaffordable_order_is_rejected_and_stock_kept() {
        let bp = blueprint_for(BuildKind::Barracks, 5);
        let mut stock = stock_with(&bp);
        let first = bp.materials[0].item.clone();
        *stock.get_mut(&first).unwrap() -= 1;
        let before = stock.clone();
        let err = place_order(
            bp,
            BuildAssignee::Kingdom {
                settlement: "hearthwake".to_string(),
            },
            &mut stock,
        )
        .unwrap_err();
        match err {
            OrderError::Unaffordable(missing) => {
                assert_eq!(missing.len(), 1);
                assert_eq!(missing[0].item, first);
                assert_eq!(missing[0].count, 1);
            }
            other => panic!("unexpected error: {other}"),
        }
        assert_eq!(stock, before);
    }

    #[test]
    fn progress_rises_from_zero_to_done() {
        let bp = blueprint_for(BuildKind::Inn, 3);
        let mut stock = stock_with(&bp);
        let mut order = place_order(
            bp,
            BuildAssignee::HiredBuilder {
                name: "Bram".to_string(),
                wage_per_block: 2,
            },
            &mut stock,
        )
        .unwrap();
        assert_eq!(order.progress, 0);
        let total = order.total;
        assert_eq!(order.place_blocks(3), 3);
        assert_eq!(order.progress, 3);
        assert!(!order.is_done());
        // Overshooting clamps at done.
        let placed = order.place_blocks(total + 100);
        assert_eq!(placed, total - 3);
        assert_eq!(order.progress, total);
        assert!(order.is_done());
        assert_eq!(order.progress_fraction(), 1.0);
    }

    #[test]
    fn custom_blueprint_share_roundtrip() {
        let bp = CustomBlueprint {
            name: "Watchpost".to_string(),
            blocks: vec![
                BlueprintBlock {
                    id: "hw_bld_l2_wall".to_string(),
                    pos: [1, 2, 3],
                },
                BlueprintBlock {
                    id: "hw_bld_l2_wall".to_string(),
                    pos: [-4, 0, 3],
                },
                BlueprintBlock {
                    id: "hw_bld_l2_roof".to_string(),
                    pos: [1, 2, 7],
                },
            ],
        };
        let shared = bp.to_share_string();
        assert!(shared.starts_with("BP1;Watchpost;"));
        let parsed = CustomBlueprint::from_share_string(&shared).unwrap();
        assert_eq!(parsed, bp);
        let mats = bp.material_list();
        assert_eq!(mats.len(), 2);
        assert_eq!(mats.iter().map(|m| m.count).sum::<u32>(), 3);
        assert!(CustomBlueprint::from_share_string("bad").is_none());
        assert!(CustomBlueprint::from_share_string("BP1;name;id,1,2").is_none());
    }

    #[test]
    fn blueprint_material_ids_exist_in_item_registry() {
        let registry: std::collections::BTreeSet<String> = crate::comp::item::all_item_defs_expect()
            .into_iter()
            .collect();
        for bp in blueprints() {
            for m in &bp.materials {
                assert!(
                    registry.contains(&m.item),
                    "blueprint material id {} is not a real item",
                    m.item
                );
            }
        }
    }

    #[test]
    fn placement_refuses_slope_water_building_and_far_spots() {
        let p = [0.0, 0.0, 0.0];
        assert!(validate_placement(p, [4, 0, 0], &[64, 64, 64, 64], false, false).is_ok());
        assert_eq!(validate_placement(p, [4, 0, 0], &[64, 66, 64, 64], false, false), Err(PlacementError::OnSlope));
        assert_eq!(validate_placement(p, [4, 0, 0], &[64, 64, 64, 64], true, false), Err(PlacementError::InWater));
        assert_eq!(validate_placement(p, [4, 0, 0], &[64, 64, 64, 64], false, true), Err(PlacementError::OverlapsBuilding));
        assert_eq!(validate_placement(p, [100, 0, 0], &[64, 64, 64, 64], false, false), Err(PlacementError::TooFar));
    }

    #[test]
    fn site_advances_through_stages_and_holds_reason() {
        let bp = blueprint_for(BuildKind::House, 2);
        let mut site = BuildSite {
            id: 1,
            owner: crate::uuid::Uuid::new_v4(),
            kingdom_id: None,
            kind: BuildKind::House,
            level: 2,
            rotation: 0,
            pos: [0, 0, 64],
            footprint: [5, 4],
            materials: bp.materials.clone(),
            paid: bp.materials.clone(),
            assignee: BuildAssignee::Kingdom { settlement: "Town".into() },
            progress: 0,
            total: bp.total_blocks(),
            stage: BuildStage::Foundation,
            wage_total: 0,
            pay_taken: 0,
            worker: BuildWorker { name: "Worker".into(), pos: [0.0, 0.0, 64.0], arrived: true, speed: 2.0 },
            reason: None,
            status: "Foundation".into(),
        };
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..100 {
            seen.insert(format!("{:?}", site.stage));
            site.advance(1);
        }
        assert!(site.is_done());
        assert_eq!(site.progress, site.total);
        for stage in ["Foundation", "Walls", "Roof", "Finishing", "Complete"] {
            assert!(seen.contains(stage), "missing stage {stage}");
        }
        let mut blocked = site.clone();
        blocked.reason = Some("The ground is too steep here.".into());
        blocked.progress = 0;
        blocked.advance(5);
        assert_eq!(blocked.progress, 0);
    }
}
