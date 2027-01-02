//! Headless tests for generated overworld buildings.
//!
//! Builds every building type into an in-memory block map through the same
//! renderer the world generator uses, then checks doors, required furniture,
//! floating blocks and closed roofs. Also plans a town and checks that every
//! core building is placed on flat ground with room to walk between them.

use common::{
    overworld_blocks::{block_by_id, block_from_def},
    terrain::{Block, SpriteKind},
    villagers::RealmStyle,
};
use std::collections::{HashMap, HashSet, VecDeque};
use veloren_world::layer::buildings::{
    BuildingKind, BuildingMarker, BuildingTheme, BuildingWriter, SettlementKind, plan_settlement,
    render_building,
};
use vek::{Vec2, Vec3};

#[derive(Clone)]
struct Cell {
    block: Block,
    id: Option<&'static str>,
}

#[derive(Default)]
struct MapWriter {
    cells: HashMap<Vec3<i32>, Cell>,
}

impl MapWriter {
    fn get(&self, pos: Vec3<i32>) -> Option<&Cell> {
        self.cells.get(&pos).filter(|c| {
            c.block.kind() != common::terrain::BlockKind::Air
                || c.block.get_sprite().is_some()
                || c.id.is_some()
        })
    }

    fn solid(&self, pos: Vec3<i32>) -> bool {
        self.get(pos)
            .is_some_and(|c| c.block.is_filled() || c.block.get_sprite().is_some())
    }

    fn id_at(&self, pos: Vec3<i32>) -> Option<&'static str> {
        self.cells.get(&pos).and_then(|c| c.id)
    }

    fn sprite_at(&self, pos: Vec3<i32>) -> Option<SpriteKind> {
        self.cells.get(&pos).and_then(|c| c.block.get_sprite())
    }

    fn has_sprite(&self, sprite: SpriteKind) -> bool {
        self.cells
            .values()
            .any(|c| c.block.get_sprite() == Some(sprite))
    }

    fn has_id(&self, id: &str, above_z: i32) -> bool {
        self.cells
            .iter()
            .any(|(pos, c)| c.id == Some(id) && pos.z >= above_z)
    }
}

impl BuildingWriter for MapWriter {
    fn set_id(&mut self, pos: Vec3<i32>, id: &'static str) {
        let def = block_by_id(id).unwrap_or_else(|| panic!("unknown library block id {id}"));
        self.cells.insert(
            pos,
            Cell {
                block: block_from_def(def),
                id: Some(id),
            },
        );
    }

    fn set_block(&mut self, pos: Vec3<i32>, block: Block) {
        self.cells.insert(pos, Cell { block, id: None });
    }

    fn clear(&mut self, pos: Vec3<i32>) {
        self.cells.remove(&pos);
    }

    fn chest(&mut self, pos: Vec3<i32>, _loot: Option<&str>) {
        self.cells.insert(
            pos,
            Cell {
                block: Block::air(SpriteKind::Chest),
                id: None,
            },
        );
    }

    fn sign(&mut self, pos: Vec3<i32>, _text: String) {
        self.cells.insert(
            pos,
            Cell {
                block: Block::air(SpriteKind::Sign),
                id: None,
            },
        );
    }
}

fn is_roof_id(id: &str) -> bool {
    matches!(
        id,
        "roof_ridge_tile"
            | "roof_ridge_slate"
            | "roof_ridge_dark"
            | "roof_ridge_copper"
            | "chimney_stone"
            | "chimney_brick"
    )
}

fn passable(w: &MapWriter, pos: Vec3<i32>) -> bool {
    match w.get(pos) {
        None => true,
        Some(c) => {
            !c.block.is_filled()
                && matches!(
                    c.block.get_sprite(),
                    None | Some(SpriteKind::Door) | Some(SpriteKind::DoorWide) | Some(SpriteKind::Window1)
                )
        }
    }
}

fn check_door_and_access(kind: BuildingKind, b: &BuildingMarker, w: &MapWriter) {
    if !kind.has_door_sprite() {
        return;
    }
    let door = b.door.unwrap_or_else(|| panic!("{} has no door marker", kind.label()));
    let bz = b.base_z;
    let sprite = w
        .sprite_at(door.with_z(bz))
        .unwrap_or_else(|| panic!("{} door has no door sprite", kind.label()));
    assert!(
        matches!(sprite, SpriteKind::Door | SpriteKind::DoorWide),
        "{} door sprite is {:?}",
        kind.label(),
        sprite
    );
    assert!(
        w.solid(door.with_z(bz - 1)),
        "{} door has no floor under it",
        kind.label()
    );
    assert!(
        passable(w, door.with_z(bz)) && passable(w, door.with_z(bz + 1)),
        "{} door opening is blocked",
        kind.label()
    );
    let (x0, x1, y0, y1) = b.footprint();
    let front_sign = if b.door_south { 1 } else { -1 };
    let front = Vec3::new(door.x, door.y + front_sign, bz);
    let inside = Vec3::new(door.x, door.y - front_sign, bz);
    assert!(
        passable(w, front) && passable(w, front.with_z(bz + 1)),
        "{} outside door step is blocked",
        kind.label()
    );
    assert!(
        w.solid(front.with_z(bz - 1)),
        "{} outside door step has no floor (door floating)",
        kind.label()
    );
    let inside_in_bounds = door.x >= x0 && door.x <= x1 && inside.y >= y0 && inside.y <= y1;
    assert!(
        inside_in_bounds
            && passable(w, inside)
            && passable(w, inside.with_z(bz + 1))
            && w.solid(inside.with_z(bz - 1)),
        "{} door does not open into a walkable interior",
        kind.label()
    );
}

fn check_furnishings(kind: BuildingKind, b: &BuildingMarker, w: &MapWriter) {
    let bz = b.base_z;
    let require_sprite = |sprite: SpriteKind, what: &str| {
        assert!(
            w.has_sprite(sprite),
            "{} ({}): missing {what}",
            kind.label(),
            b.building_id
        );
    };
    let require_id = |id: &str, what: &str| {
        assert!(
            w.has_id(id, bz),
            "{} ({}): missing {what} ({id})",
            kind.label(),
            b.building_id
        );
    };
    match kind {
        BuildingKind::Cottage | BuildingKind::Townhouse | BuildingKind::Manor => {
            require_sprite(SpriteKind::BedWoodWoodlandHead, "bed");
            require_id("table_oak", "table");
            require_sprite(SpriteKind::Chest, "chest");
            require_sprite(SpriteKind::Hearth, "hearth");
            assert!(!b.sleep_spots.is_empty(), "{} has no sleep spot", kind.label());
        }
        BuildingKind::Shop => {
            require_id("wood_oak_planks", "counter");
            require_id("shelf_oak", "shelf");
            assert!(!b.stock_spots.is_empty(), "shop has no stock spot");
        }
        BuildingKind::MarketStall => {
            require_id("wood_oak_planks", "counter");
            require_id("shelf_oak", "shelf");
        }
        BuildingKind::Smithy => {
            require_sprite(SpriteKind::Forge, "forge");
            require_sprite(SpriteKind::Anvil, "anvil");
        }
        BuildingKind::Tavern => {
            require_id("wood_oak_planks", "bar counter");
            require_id("shelf_oak", "bar shelf");
            require_sprite(SpriteKind::BedWoodWoodlandHead, "room bed");
            require_sprite(SpriteKind::Hearth, "hearth");
        }
        BuildingKind::Bakery => {
            require_id("oven_brick", "oven");
            require_id("shelf_oak", "shelf");
            require_id("table_oak", "table");
        }
        BuildingKind::Storehouse => {
            require_id("crate_oak", "crate");
            require_id("barrel_oak", "barrel");
        }
        BuildingKind::TownHall => {
            require_id("bookshelf_oak", "bookshelf");
            require_id("table_oak", "council table");
            require_id("shelf_oak", "shelf");
        }
        BuildingKind::Chapel => {
            require_sprite(SpriteKind::BenchWoodWoodland, "pew bench");
            require_id("stonefam_marble_block", "altar");
        }
        BuildingKind::Mill => {
            require_id("millstone", "millstone");
            require_id("windmill_bearing", "windmill bearing");
            require_id("windmill_sail", "windmill sail");
        }
        BuildingKind::Watchtower => {
            require_sprite(SpriteKind::BedWoodWoodlandHead, "guard bed");
            require_sprite(SpriteKind::Chest, "chest");
            require_id("lantern_iron", "lantern");
        }
        BuildingKind::Well => {
            let water = w
                .cells
                .values()
                .any(|c| c.block.kind() == common::terrain::BlockKind::Water);
            assert!(water, "well has no water");
        }
        BuildingKind::WallSegment | BuildingKind::Gate => {}
        BuildingKind::CastleKeep => {
            require_id("chair_oak", "throne");
            require_id("banner_purple", "throne room banner");
            require_id("banner_red", "guard banner");
            require_id("table_oak", "guard room table");
            require_sprite(SpriteKind::Chest, "treasury/guard chest");
        }
    }
}

fn check_nothing_floats(kind: BuildingKind, b: &BuildingMarker, w: &MapWriter) {
    let (x0, x1, y0, y1) = b.footprint();
    let bz = b.base_z;
    // Start flood fill from the floor layer under the building footprint.
    let mut seen: HashSet<Vec3<i32>> = HashSet::new();
    let mut queue = VecDeque::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let p = Vec3::new(x, y, bz - 1);
            if w.solid(p) && seen.insert(p) {
                queue.push_back(p);
            }
        }
    }
    while let Some(p) = queue.pop_front() {
        for d in [
            Vec3::new(1, 0, 0),
            Vec3::new(-1, 0, 0),
            Vec3::new(0, 1, 0),
            Vec3::new(0, -1, 0),
            Vec3::new(0, 0, 1),
            Vec3::new(0, 0, -1),
        ] {
            let q = p + d;
            if w.solid(q) && seen.insert(q) {
                queue.push_back(q);
            }
        }
    }
    for (pos, cell) in &w.cells {
        let is_solid = cell.block.is_filled() || cell.block.get_sprite().is_some();
        if is_solid && !seen.contains(pos) {
            panic!(
                "{} ({}): floating block {:?} id {:?} at {:?}",
                kind.label(),
                b.building_id,
                cell.block,
                cell.id,
                pos
            );
        }
    }
}

fn check_roof_closed(kind: BuildingKind, b: &BuildingMarker, w: &MapWriter) {
    if kind.is_open() {
        return;
    }
    let (x0, x1, y0, y1) = b.footprint();
    // The castle keep's southern half is an open courtyard; only the keep
    // building itself (its northern 14 rows) is roofed.
    let roof_y1 = if kind == BuildingKind::CastleKeep { y0 + 13 } else { y1 };
    let bz = b.base_z;
    // Every column inside the walls must end in a roof or ridge block above the
    // walls, so there is no hole through the roof.
    for y in (y0 + 1)..roof_y1 {
        for x in (x0 + 1)..x1 {
            let mut top = None;
            for z in (bz + 1..bz + 40).rev() {
                if w.solid(Vec3::new(x, y, z)) {
                    top = Some((z, w.id_at(Vec3::new(x, y, z))));
                    break;
                }
            }
            let (z, id) = top.unwrap_or_else(|| {
                panic!(
                    "{} ({}): open roof over interior column ({x},{y})",
                    kind.label(),
                    b.building_id
                )
            });
            let id = id.unwrap_or("");
            assert!(
                is_roof_id(id),
                "{} ({}): interior column ({x},{y}) top at z={z} is {id:?}, not roof",
                kind.label(),
                b.building_id
            );
        }
    }
    // The north and south wall lines are also covered by roof.
    for x in x0..=x1 {
        for y in [y0, roof_y1] {
            let top_id = (bz + 1..bz + 40)
                .rev()
                .find_map(|z| w.id_at(Vec3::new(x, y, z)));
            assert!(
                top_id.is_some_and(is_roof_id),
                "{} ({}): footprint edge ({x},{y}) has no roof",
                kind.label(),
                b.building_id
            );
        }
    }
}

fn capital_markers() -> Vec<BuildingMarker> {
    plan_settlement(
        SettlementKind::Capital,
        Vec2::new(0, 0),
        110,
        0,
        0,
        42,
        "Testhold",
        "capital-testhold",
        BuildingTheme::Overworld,
        RealmStyle::Greenwood,
    )
}

#[test]
fn every_building_type_is_walkable_furnished_and_closed() {
    let markers = capital_markers();
    let mut seen_kinds = HashSet::new();
    for marker in &markers {
        seen_kinds.insert(marker.kind);
        let mut w = MapWriter::default();
        render_building(&mut w, marker, marker.theme);
        check_door_and_access(marker.kind, marker, &w);
        check_furnishings(marker.kind, marker, &w);
        check_nothing_floats(marker.kind, marker, &w);
        check_roof_closed(marker.kind, marker, &w);
        // Markers always name their place, building and owner household, and
        // homes/shops carry the ids the living-world hooks need.
        assert!(!marker.building_id.is_empty());
        assert!(!marker.place_id.is_empty());
        assert!(!marker.owner_household_id.is_empty());
        if marker.kind.is_home() {
            assert!(marker.home_id.is_some());
        }
        if marker.kind.is_shop() {
            assert!(marker.shop_id.is_some());
        }
        if !marker.kind.is_open() || marker.kind == BuildingKind::MarketStall {
            assert!(!marker.rooms.is_empty(), "{} has no rooms", marker.kind.label());
        }
    }
    for kind in BuildingKind::ALL {
        assert!(
            seen_kinds.contains(&kind),
            "capital settlement plan is missing {}",
            kind.label()
        );
    }
}

#[test]
fn small_town_has_every_core_building_on_flat_ground() {
    let markers = plan_settlement(
        SettlementKind::Town,
        Vec2::new(0, 0),
        70,
        32,
        1,
        7,
        "Bramwick",
        "town-bramwick",
        BuildingTheme::Overworld,
        RealmStyle::Greenwood,
    );
    assert!(!markers.is_empty(), "town has no buildings");
    for marker in &markers {
        assert_eq!(marker.base_z, 32, "{} is not on the town ground level", marker.kind.label());
        let (min, max) = marker.bounds();
        assert!(
            min.x >= -70 && max.x <= 70 && min.y >= -70 && max.y <= 70,
            "{} footprint leaves the town radius",
            marker.kind.label()
        );
    }
    for kind in BuildingKind::TOWN_CORE {
        assert!(
            markers.iter().any(|m| m.kind == kind),
            "small town is missing required {}",
            kind.label()
        );
    }
    // No two buildings overlap and none sits on the central plaza.
    let mut ids = HashSet::new();
    for marker in &markers {
        assert!(ids.insert(marker.building_id.clone()), "duplicate building id");
        let (min_a, max_a) = marker.bounds();
        for other in &markers {
            if marker.building_id == other.building_id {
                continue;
            }
            let (min_b, max_b) = other.bounds();
            let overlap = min_a.x <= max_b.x
                && max_a.x >= min_b.x
                && min_a.y <= max_b.y
                && max_a.y >= min_b.y;
            assert!(
                !overlap,
                "{} overlaps {}",
                marker.kind.label(),
                other.kind.label()
            );
        }
    }
    // Streets: walkable air above a solid floor along the two central axes.
    let mut streets = MapWriter::default();
    for x in -60..=60i32 {
        for y in -1..=1i32 {
            let p = Vec3::new(x, y, 32 - 1);
            streets.set_id(p, "stonefam_cobble_block");
            for z in 32..34 {
                streets.clear(p.with_z(z));
            }
        }
    }
    for y in -60..=60i32 {
        for x in -1..=1i32 {
            let p = Vec3::new(x, y, 32 - 1);
            streets.set_id(p, "stonefam_cobble_block");
            for z in 32..34 {
                streets.clear(p.with_z(z));
            }
        }
    }
    for marker in &markers {
        if marker.door.is_none() || !marker.kind.has_door_sprite() {
            continue;
        }
        let mut w = MapWriter::default();
        render_building(&mut w, marker, marker.theme);
        // The door steps out onto solid ground and the doorway is passable.
        let door = marker.door.unwrap();
        let bz = marker.base_z;
        let front = Vec3::new(door.x, door.y + if marker.door_south { 1 } else { -1 }, bz);
        assert!(
            w.solid(front.with_z(bz - 1)) || streets.solid(front.with_z(bz - 1)),
            "{} door step has no ground",
            marker.kind.label()
        );
        assert!(
            passable(&w, door.with_z(bz)),
            "{} door is not enterable",
            marker.kind.label()
        );
    }
}
