//! Build page data and logic: blueprints per building type and level, custom
//! blueprint save/share strings, cost checks against player stock, build
//! orders for kingdom labour or a hired builder, and build progress.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Building types that can be ordered from the Build page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildKind {
    Cottage,
    Townhouse,
    Shop,
    MarketStall,
    Smithy,
    Tavern,
    Bakery,
    Storehouse,
    TownHall,
    Chapel,
    Mill,
    Watchtower,
    Well,
    Wall,
    Gate,
    Manor,
    CastleKeep,
}

impl BuildKind {
    pub const ALL: [Self; 17] = [
        Self::Cottage,
        Self::Townhouse,
        Self::Shop,
        Self::MarketStall,
        Self::Smithy,
        Self::Tavern,
        Self::Bakery,
        Self::Storehouse,
        Self::TownHall,
        Self::Chapel,
        Self::Mill,
        Self::Watchtower,
        Self::Well,
        Self::Wall,
        Self::Gate,
        Self::Manor,
        Self::CastleKeep,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Cottage => "Cottage",
            Self::Townhouse => "Townhouse",
            Self::Shop => "Shop",
            Self::MarketStall => "Market stall",
            Self::Smithy => "Smithy",
            Self::Tavern => "Tavern",
            Self::Bakery => "Bakery",
            Self::Storehouse => "Storehouse",
            Self::TownHall => "Town hall",
            Self::Chapel => "Chapel",
            Self::Mill => "Mill",
            Self::Watchtower => "Watchtower",
            Self::Well => "Well",
            Self::Wall => "Wall",
            Self::Gate => "Gate",
            Self::Manor => "Manor",
            Self::CastleKeep => "Castle keep",
        }
    }

    /// True when the building has a door opening in the blueprint preview.
    pub fn has_door(self) -> bool {
        !matches!(self, Self::Well | Self::Wall | Self::MarketStall)
    }

    /// Base cost weight per level (bigger civic buildings cost more).
    pub fn weight(self) -> u32 {
        match self {
            Self::Well | Self::Wall | Self::MarketStall => 2,
            Self::Gate | Self::Cottage => 4,
            Self::Townhouse | Self::Shop | Self::Bakery => 6,
            Self::Smithy | Self::Storehouse | Self::Watchtower => 8,
            Self::Tavern | Self::Mill | Self::Chapel => 10,
            Self::TownHall | Self::Manor => 14,
            Self::CastleKeep => 20,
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
            "common.items.crafting_ing.wood.logs",
            "common.items.crafting_ing.stone.fragments",
            "common.items.crafting_ing.thatch",
        ],
        2 => &[
            "common.items.crafting_ing.wood.logs",
            "common.items.crafting_ing.stone.fragments",
            "common.items.crafting_ing.wood.planks",
        ],
        3 => &[
            "common.items.crafting_ing.wood.planks",
            "common.items.crafting_ing.stone.blocks",
            "common.items.crafting_ing.metal.ingot",
        ],
        4 => &[
            "common.items.crafting_ing.stone.blocks",
            "common.items.crafting_ing.wood.planks",
            "common.items.crafting_ing.metal.ingot",
            "common.items.crafting_ing.roof.tiles",
        ],
        _ => &[
            "common.items.crafting_ing.stone.blocks",
            "common.items.crafting_ing.metal.ingot",
            "common.items.crafting_ing.roof.slate",
            "common.items.crafting_ing.stone.polished",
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
    format!("hw_bld_l{}_{}", level.clamp(1, 5), role)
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
        let l1 = blueprint_for(BuildKind::Cottage, 1);
        let l5 = blueprint_for(BuildKind::Cottage, 5);
        assert!(l5.total_blocks() > l1.total_blocks());
        assert_ne!(l1.materials, l5.materials);
        for level in [1, 3, 5] {
            let bp = blueprint_for(BuildKind::Cottage, level);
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
            let bp = blueprint_for(BuildKind::Cottage, 1);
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
        let bp = blueprint_for(BuildKind::CastleKeep, 5);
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
        let bp = blueprint_for(BuildKind::Tavern, 3);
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
}
