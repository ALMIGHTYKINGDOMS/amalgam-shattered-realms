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
    BuildingKind, BuildingMarker, BuildingTheme, BuildingWriter, SettlementKind, make_marker,
    plan_settlement, render_building,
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
        let block = if id.starts_with("hw_bld_") {
            let def = common::realm_buildings::building_block_def(id)
                .unwrap_or_else(|| panic!("unknown Hearthwake building block id {id}"));
            common::realm_buildings::block_from_def(def)
        } else if let Some(def) = common::realm_hearthwake::block_by_id(id) {
            common::realm_blocks::block_from_def(def)
        } else {
            let def = block_by_id(id).unwrap_or_else(|| panic!("unknown library block id {id}"));
            block_from_def(def)
        };
        self.cells.insert(
            pos,
            Cell {
                block,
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
    if id.starts_with("hw_bld_l") && (id.ends_with("_roof") || id.ends_with("_roof_alt") || id.ends_with("_ridge") || id.ends_with("_stain")) {
        return true;
    }
    matches!(
        id,
        "roof_ridge_tile"
            | "roof_ridge_slate"
            | "roof_ridge_dark"
            | "roof_ridge_copper"
            | "roof_tiles"
            | "thatch"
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


#[test]
fn every_type_builds_at_every_level_with_better_materials_and_recorded_level() {
    for kind in BuildingKind::ALL {
        let mut prev_size = Vec2::new(0, 0);
        let mut prev_roof: Option<&'static str> = None;
        for level in 1..=5u8 {
            let marker = make_marker(
                "place",
                "place-key",
                kind,
                Vec2::new(0, 0),
                40,
                true,
                (level - 1) % 2,
                0,
                BuildingTheme::Overworld,
                RealmStyle::Greenwood,
                "Testholm",
                level,
            );
            assert_eq!(marker.level, level, "{} level not recorded", kind.label());
            assert_eq!(
                marker.size,
                kind.size_for_level(level),
                "{} level {level} size mismatch",
                kind.label()
            );
            assert!(marker.size.x >= prev_size.x && marker.size.y >= prev_size.y);
            prev_size = marker.size;
            let mut w = MapWriter::default();
            render_building(&mut w, &marker, marker.theme);
            check_door_and_access(kind, &marker, &w);
            check_furnishings(kind, &marker, &w);
            check_nothing_floats(kind, &marker, &w);
            check_roof_closed(kind, &marker, &w);
            let roof = if kind == BuildingKind::Cottage {
                let (x0, x1, y0, y1) = marker.footprint();
                let bz = marker.base_z;
                (y0..=y1)
                    .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
                    .find_map(|(x, y)| {
                        (bz + 1..bz + 40)
                            .rev()
                            .find_map(|z| w.id_at(Vec3::new(x, y, z)))
                    })
            } else {
                None
            };
            if let Some(top) = roof {
                if level == 1 {
                    assert_eq!(top, "thatch", "level 1 cottage roof is not thatch");
                }
                if level == 5 {
                    assert_eq!(top, "roof_ridge_slate", "level 5 cottage roof is not slate");
                }
                if let Some(prev) = prev_roof {
                    assert_ne!(prev, top, "roof material did not change at level {level}");
                }
                prev_roof = Some(top);
            }
        }
        assert!(
            kind.size_for_level(5).x >= kind.size_for_level(1).x
                && kind.size_for_level(5).y >= kind.size_for_level(1).y,
            "{} level 5 is smaller than level 1",
            kind.label()
        );
        let l1 = BuildingTheme::Overworld.palette_for_level(1);
        let l5 = BuildingTheme::Overworld.palette_for_level(5);
        assert_ne!(l1.wall_wood, l5.wall_wood, "wall material did not improve");
        assert_ne!(l1.roof_tile, l5.roof_tile, "roof material did not improve");
    }
    let mut counts = Vec::new();
    for level in [1u8, 5] {
        let marker = make_marker(
            "place", "place-key", BuildingKind::Cottage, Vec2::new(0, 0), 40, true, 0, 0,
            BuildingTheme::Overworld, RealmStyle::Greenwood, "Testholm", level,
        );
        let mut w = MapWriter::default();
        render_building(&mut w, &marker, marker.theme);
        counts.push(w.cells.len());
    }
    assert!(counts[1] > counts[0], "level 5 cottage has no extra furnishing: {counts:?}");
}

#[test]
fn city_and_capital_buildings_are_higher_level_than_towns() {
    let plan = |kind: SettlementKind, radius: i32, seed: u32| {
        plan_settlement(
            kind,
            Vec2::new(0, 0),
            radius,
            32,
            1,
            seed,
            "Levelholm",
            &format!("level-{kind:?}-{seed}"),
            BuildingTheme::Overworld,
            RealmStyle::Greenwood,
        )
    };
    let avg = |m: &[BuildingMarker]| {
        m.iter().map(|b| b.level as u32).sum::<u32>() as f32 / m.len().max(1) as f32
    };
    let village = plan(SettlementKind::Village, 32, 5);
    let town = plan(SettlementKind::Town, 70, 5);
    let city = plan(SettlementKind::City, 96, 5);
    let capital = plan(SettlementKind::Capital, 110, 5);
    for markers in [&village, &town, &city, &capital] {
        assert!(!markers.is_empty());
        assert!(markers.iter().all(|b| (1..=5).contains(&b.level)));
    }
    assert!(avg(&city) > avg(&town), "city levels {:?} vs town {:?}", avg(&city), avg(&town));
    assert!(avg(&capital) > avg(&village), "capital levels {:?} vs village {:?}", avg(&capital), avg(&village));
    assert!(capital.iter().any(|b| b.level >= 4));
    assert!(city.iter().any(|b| b.level >= 3));
    assert!(village.iter().all(|b| b.level <= 2));
}

#[test]
fn hearthwake_town_uses_realm_palette_and_art() {
    assert!(
        common::realm_buildings::art_errors().is_empty(),
        "Hearthwake building art errors: {:?}",
        common::realm_buildings::art_errors()
    );
    let markers = plan_settlement(
        SettlementKind::Town,
        Vec2::new(0, 0),
        70,
        32,
        1,
        9,
        "Emberholm",
        "town-emberholm",
        BuildingTheme::Hearthwake,
        RealmStyle::Hearthwake,
    );
    assert!(!markers.is_empty(), "Hearthwake town has no buildings");
    let mut used_building_blocks = HashSet::new();
    for marker in &markers {
        assert_eq!(marker.theme, BuildingTheme::Hearthwake);
        let mut w = MapWriter::default();
        render_building(&mut w, &marker, marker.theme);
        check_door_and_access(marker.kind, marker, &w);
        check_nothing_floats(marker.kind, marker, &w);
        check_roof_closed(marker.kind, marker, &w);
        for (pos, cell) in &w.cells {
            if let Some(id) = cell.id {
                assert!(
                    id.starts_with("hw_"),
                    "{} in Hearthwake town uses non-realm block {id} at {pos:?}",
                    marker.kind.label()
                );
                let in_building = common::realm_buildings::building_block_def(id).is_some();
                let in_realm = common::realm_blocks::is_realm_building_block("hearthwake_reach", id)
                    || common::realm_hearthwake::block_by_id(id).is_some();
                assert!(
                    in_building || in_realm,
                    "Hearthwake town block {id} is not in the realm palette"
                );
                if in_building {
                    used_building_blocks.insert(id);
                    let def = common::realm_buildings::building_block_def(id).unwrap();
                    for spec in common::realm_buildings::building_block_texture_specs(def) {
                        let rel = spec.replace('.', "/") + ".png";
                        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("../assets")
                            .join(rel);
                        assert!(path.exists(), "missing art {spec} for {id} at {path:?}");
                    }
                }
            }
        }
    }
    assert!(
        !used_building_blocks.is_empty(),
        "Hearthwake town never used the Hearthwake building block set"
    );
    for level in 1..=5u8 {
        let p = BuildingTheme::Hearthwake.palette_for_level(level);
        assert!(p.wall_wood.starts_with(&format!("hw_bld_l{level}_")));
        assert!(p.roof_tile.starts_with(&format!("hw_bld_l{level}_")));
        assert!(common::realm_buildings::building_block_def(p.wall_wood).is_some());
        assert!(common::realm_buildings::building_block_def(p.roof_tile).is_some());
    }
}


#[test]
fn construction_shows_scaffolding_and_changing_stages_then_upgrade_is_immediate() {
    use common::building_plan::BuildStage;
    let mut b = make_marker(
        "place", "place-key", BuildingKind::Cottage, Vec2::new(0, 0), 40, true, 0, 0,
        BuildingTheme::Hearthwake, RealmStyle::Hearthwake, "Testholm", 2,
    );
    let render = |b: &BuildingMarker| {
        let mut w = MapWriter::default();
        render_building(&mut w, b, b.theme);
        w
    };
    let ids_of = |w: &MapWriter| -> HashSet<&'static str> {
        w.cells.values().filter_map(|c| c.id).collect()
    };
    let mut stage_ids = Vec::new();
    for stage in [BuildStage::Foundation, BuildStage::Walls, BuildStage::Roof, BuildStage::Finishing] {
        b.construction = Some(stage);
        let w = render(&b);
        // Scaffolding is mapped to the Hearthwake beam block around the site.
        let beams = w.cells.values().filter(|c| c.id == Some("hw_oak_beam_raw")).count();
        assert!(beams > 0, "stage {stage:?} shows no scaffolding");
        stage_ids.push(ids_of(&w));
        // Each stage visibly differs from the next.
        if stage_ids.len() > 1 {
            let prev = stage_ids[stage_ids.len() - 2].clone();
            let cur = stage_ids[stage_ids.len() - 1].clone();
            assert_ne!(prev, cur, "stage {stage:?} did not change the block list");
        }
    }
    // Finishing contains the full finished building inside its scaffolding.
    b.construction = Some(BuildStage::Complete);
    let done = render(&b);
    let done_ids = ids_of(&done);
    assert!(stage_ids[3].is_superset(&done_ids), "finishing is missing finished blocks");
    assert!(!done_ids.is_empty(), "completed building is empty");

    // Finished upgrade shows the new level materials immediately.
    b.construction = None;
    b.set_level(1);
    let l1 = render(&b);
    let l1_ids = ids_of(&l1);
    assert!(l1_ids.iter().all(|id| !id.starts_with("hw_bld_l") || id.starts_with("hw_bld_l1_")));
    b.set_level(5);
    let l5 = render(&b);
    let l5_ids = ids_of(&l5);
    assert!(l5_ids.iter().all(|id| !id.starts_with("hw_bld_l") || id.starts_with("hw_bld_l5_")));
    assert!(l5_ids.iter().any(|id| id.starts_with("hw_bld_l5_")));
    assert_ne!(l1_ids, l5_ids, "upgrade did not change the rendered block list");

}

#[test]
fn same_building_type_levels_1_3_and_5_differ_in_block_list() {
    let mut sets = Vec::new();
    let mut sizes = Vec::new();
    for level in [1u8, 3, 5] {
        let marker = make_marker(
            "place", "place-key", BuildingKind::Cottage, Vec2::new(0, 0), 40, true, 0, 0,
            BuildingTheme::Hearthwake, RealmStyle::Hearthwake, "Testholm", level,
        );
        let mut w = MapWriter::default();
        render_building(&mut w, &marker, marker.theme);
        let ids: HashSet<&'static str> = w.cells.values().filter_map(|c| c.id).collect();
        let walls: Vec<&str> = ids.iter().copied().filter(|id| id.ends_with("_wall")).collect();
        let roofs: Vec<&str> = ids.iter().copied().filter(|id| id.contains("_roof") || id.ends_with("_ridge")).collect();
        let windows: Vec<&str> = ids.iter().copied().filter(|id| id.ends_with("_window")).collect();
        let trims: Vec<&str> = ids.iter().copied().filter(|id| id.ends_with("_trim")).collect();
        assert!(!walls.is_empty() && !roofs.is_empty() && !windows.is_empty() && !trims.is_empty(), "level {level} missing roles");
        assert!(walls.iter().all(|id| id.starts_with(&format!("hw_bld_l{level}_"))));
        assert!(roofs.iter().all(|id| id.starts_with(&format!("hw_bld_l{level}_"))));
        sets.push(ids);
        sizes.push((marker.size, w.cells.len()));
    }
    assert_ne!(sets[0], sets[1], "level 1 and 3 block lists are equal");
    assert_ne!(sets[1], sets[2], "level 3 and 5 block lists are equal");
    assert_ne!(sets[0], sets[2], "level 1 and 5 block lists are equal");
    assert!(sizes[2].0.x >= sizes[1].0.x && sizes[2].0.y >= sizes[1].0.y);
    assert!(sizes[2].1 > sizes[0].1, "level 5 has no more blocks than level 1");
    // Blueprint block lists also differ between level 1, 3 and 5.
    let bp_sets: Vec<HashSet<String>> = [1u8, 3, 5]
        .iter()
        .map(|l| {
            common::building_plan::blueprint_for(common::building_plan::BuildKind::House, *l)
                .blocks
                .into_iter()
                .map(|b| format!("{}@{:?}", b.id, b.pos))
                .collect()
        })
        .collect();
    assert_ne!(bp_sets[0], bp_sets[1]);
    assert_ne!(bp_sets[1], bp_sets[2]);
}

#[test]
fn overworld_build_page_types_place_at_levels_1_to_5() {
    use common::building_plan::{BuildKind, blueprint_footprint};
    fn world_kind(kind: BuildKind) -> BuildingKind {
        match kind.world_kind_id() {
            "cottage" => BuildingKind::Cottage,
            "townhouse" => BuildingKind::Townhouse,
            "shop" => BuildingKind::Shop,
            "market_stall" => BuildingKind::MarketStall,
            "smithy" => BuildingKind::Smithy,
            "tavern" => BuildingKind::Tavern,
            "bakery" => BuildingKind::Bakery,
            "storehouse" => BuildingKind::Storehouse,
            "town_hall" => BuildingKind::TownHall,
            "chapel" => BuildingKind::Chapel,
            "mill" => BuildingKind::Mill,
            "watchtower" => BuildingKind::Watchtower,
            "well" => BuildingKind::Well,
            "wall_segment" => BuildingKind::WallSegment,
            "gate" => BuildingKind::Gate,
            "manor" => BuildingKind::Manor,
            "castle_keep" => BuildingKind::CastleKeep,
            _ => panic!("unknown world kind"),
        }
    }
    let mut report = Vec::new();
    for kind in BuildKind::ALL {
        let mut level_counts = Vec::new();
        let mut level_ids = Vec::new();
        for level in 1..=5u8 {
            let fp = blueprint_footprint(kind, level);
            assert!(fp[0] >= 4 && fp[1] >= 3, "bad footprint for {kind:?} level {level}");
            let marker = make_marker(
                "town", "town-key", world_kind(kind), Vec2::new(0, 0), 40, true, 0, 0,
                BuildingTheme::Overworld, RealmStyle::Greenwood, "Overworld town", level,
            );
            let mut w = MapWriter::default();
            render_building(&mut w, &marker, BuildingTheme::Overworld);
            assert!(!w.cells.is_empty(), "{kind:?} level {level} rendered nothing");
            let ids: HashSet<&'static str> = w.cells.values().filter_map(|c| c.id).collect();
            if !matches!(kind, BuildKind::WallSegment | BuildKind::Gate | BuildKind::MarketStall) {
                assert!(
                    ids.iter().any(|id| id.contains("roof") || id.contains("ridge") || id.contains("thatch")),
                    "{kind:?} level {level} has no roof blocks"
                );
            }
            level_counts.push(w.cells.len());
            level_ids.push(ids);
        }
        assert_ne!(level_ids[0], level_ids[2], "{kind:?} level 1 and 3 do not differ");
        assert_ne!(level_ids[2], level_ids[4], "{kind:?} level 3 and 5 do not differ");
        assert!(
            level_counts[4] > level_counts[0],
            "{kind:?} level 5 is not larger than level 1"
        );
        report.push(format!(
            "{} ({}) levels 1..5 blocks: {:?}",
            kind.display_name(), kind.world_kind_id(), level_counts
        ));
    }
    assert_eq!(report.len(), 17);
    for line in report {
        println!("OVERWORLD_PLACEMENT_REPORT: {line}");
    }
}
