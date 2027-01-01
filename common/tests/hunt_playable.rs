//! Headless checks that the hunting loop is playable on the server without
//! client work: contracts, trail, bait, real skinning tools, yields and worth.

use std::{fs, path::PathBuf};

use veloren_common::{
    cmd::ServerChatCommand,
    hunt::{BAIT_ITEM, HUNT_CONTRACTS, HuntState, TrailProgress, is_skinning_tool},
};

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn repo_read(rel: &str) -> Option<String> { fs::read_to_string(repo_path(rel)).ok() }

fn item_exists(item: &str) -> bool {
    let rel = format!("assets/common/items/{}.ron", item.trim_start_matches("common.items.").replace('.', "/"));
    repo_path(&rel).is_file()
        && veloren_common::comp::Item::new_from_asset(item).is_ok()
}

#[test]
fn hunt_command_is_registered_and_server_has_a_real_handler() {
    let cmd: ServerChatCommand = "hunt".parse().expect("/hunt parses");
    assert!(matches!(cmd, ServerChatCommand::Hunt));
    let _ = cmd.data();
    let ftl = repo_read("assets/voxygen/i18n/en/command.ftl").unwrap_or_default();
    assert!(ftl.contains("command-hunt-desc"));
    let server = repo_read("server/src/cmd.rs").unwrap_or_default();
    for needle in [
        "ServerChatCommand::Hunt => handle_hunt",
        "fn handle_hunt(",
        "\"board\"",
        "\"accept\"",
        "\"track\"",
        "\"bait\"",
        "\"trap\"",
        "\"territory\"",
        "\"gear\"",
        "\"skin\"",
        "\"trophies\"",
        "is_skinning_tool",
        "spawn_hunt_beast",
        "set_hunt_marker",
    ] {
        assert!(server.contains(needle), "server hunt wiring misses {needle}");
    }
}

#[test]
fn contracts_parts_bait_and_tools_are_real_assets() {
    assert!(item_exists(BAIT_ITEM), "bait item {BAIT_ITEM} is missing");
    for c in HUNT_CONTRACTS {
        assert!(item_exists(c.trophy), "{}: trophy {} missing", c.id, c.trophy);
        for part in c.parts {
            assert!(item_exists(part.item), "{}: part {} missing", c.id, part.item);
        }
    }
    // A real skinning tool exists in the item assets.
    let dagger = "common.items.weapons.dagger.starter_dagger";
    assert!(item_exists(dagger), "starter dagger missing");
    assert!(is_skinning_tool(Some(dagger), Some(
        veloren_common::comp::inventory::item::tool::ToolKind::Dagger
    )));
    // No bare-hand skinning and no using unrelated tools.
    assert!(!is_skinning_tool(None, None));
    assert!(!is_skinning_tool(
        Some("common.items.tool.pickaxe.steel"),
        Some(veloren_common::comp::inventory::item::tool::ToolKind::Pick)
    ));
}

#[test]
fn server_runtime_tracks_carcasses_and_secret_chain_markers() {
    let hunt_runtime = repo_read("server/src/hunt.rs").unwrap_or_default();
    for needle in ["record_carcass", "best_carcass", "secret_awake", "marker_sent"] {
        assert!(hunt_runtime.contains(needle), "server hunt runtime misses {needle}");
    }
    let sys = repo_read("server/src/sys/mythic_beasts.rs").unwrap_or_default();
    for needle in [
        "record_carcass",
        "secret_arena_marker",
        "The arena wakes!",
        "MapMarkerUpdate::Owned",
        "griffin_circling_velocity",
        "GriffinDiveGrab",
    ] {
        assert!(sys.contains(needle), "server mythic sys misses {needle}");
    }
    // A full hunt flow from contract to skinning still works in rules.
    let mut state = HuntState::default();
    let origin = vel3(0.0, 0.0, 5.0);
    assert_eq!(state.accept("stonefather", origin, vel3(1.0, 0.0, 0.0)).unwrap().beast_id, "ancient_titan");
    for i in 0..veloren_common::hunt::TRAIL_POINT_COUNT {
        let point = state.trail[i];
        let result = state.track(point);
        if i + 1 == veloren_common::hunt::TRAIL_POINT_COUNT {
            assert!(matches!(result.progress, TrailProgress::Reached { is_last: true, .. }));
        }
    }
    let spot = vel3(4.0, 4.0, 5.0);
    assert!(state.bait(spot, true, Some(10.0)).is_ok());
    assert!(state.set_trap(spot, true).is_ok());
    let skin = state.skin(true, "ancient_titan", spot, spot).unwrap();
    assert!(!skin.story.is_empty());
    assert_eq!(skin.trophy.item, "common.items.crafting_ing.animal_misc.titan_core");
    assert!(skin.total_worth > skin.trophy.worth);
}

fn vel3(x: f32, y: f32, z: f32) -> vek::Vec3<f32> { vek::Vec3::new(x, y, z) }
