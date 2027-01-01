//! Client binding table for every original navy art manifest entry.
//!
//! Ship models and overlays are loaded by `scene::figure::load`, and harbour
//! props are spawned as object bodies with the art ids below. Every entry of
//! `common::navy::NAVY_ART` must appear here so no art file sits unused.

use common::{
    comp::body::ship,
    navy::{NAVY_ART, NavyArtEntry},
};

#[derive(Clone, Copy, Debug)]
pub struct ClientBinding {
    pub id: &'static str,
    pub role: &'static str,
}

/// Every navy manifest entry and the client path that uses it.
pub const CLIENT_BINDINGS: [ClientBinding; 26] = [
    ClientBinding { id: "ship_sloop", role: "ship_model" },
    ClientBinding { id: "ship_trade_cog", role: "ship_model" },
    ClientBinding { id: "ship_warship", role: "ship_model" },
    ClientBinding { id: "ghost_ship", role: "ship_model" },
    ClientBinding { id: "mermaid", role: "night_creature" },
    ClientBinding { id: "sea_serpent", role: "night_creature" },
    ClientBinding { id: "pirate_king", role: "boss_model" },
    ClientBinding { id: "dockmaster", role: "harbour_worker" },
    ClientBinding { id: "shipwright", role: "harbour_worker" },
    ClientBinding { id: "quartermaster", role: "harbour_worker" },
    ClientBinding { id: "harbour_watch", role: "harbour_worker" },
    ClientBinding { id: "tavern_keeper", role: "harbour_worker" },
    ClientBinding { id: "sail_patched", role: "ship_sail_overlay" },
    ClientBinding { id: "sail_royal", role: "ship_sail_overlay" },
    ClientBinding { id: "sail_ghost", role: "ship_sail_overlay" },
    ClientBinding { id: "cannon_iron", role: "ship_cannon_overlay" },
    ClientBinding { id: "cannon_bronze", role: "ship_cannon_overlay" },
    ClientBinding { id: "cannon_obsidian", role: "ship_cannon_overlay" },
    ClientBinding { id: "figurehead_mermaid", role: "ship_figurehead_overlay" },
    ClientBinding { id: "figurehead_kraken", role: "ship_figurehead_overlay" },
    ClientBinding { id: "figurehead_ghost", role: "ship_figurehead_overlay" },
    ClientBinding { id: "dock_jetty", role: "harbour_prop_object" },
    ClientBinding { id: "harbour_crane", role: "harbour_prop_object" },
    ClientBinding { id: "harbour_crate", role: "harbour_prop_object" },
    ClientBinding { id: "harbour_tavern_sign", role: "harbour_prop_object" },
    ClientBinding { id: "pirate_king_ship", role: "flagship_model" },
];

pub fn art(id: &str) -> Option<&'static NavyArtEntry> {
    NAVY_ART.iter().find(|entry| entry.id == id)
}

/// Voxygen voxel asset key for one manifest entry, e.g. `npc.navy.ship_sloop`.
pub fn model_key(entry: &NavyArtEntry) -> String {
    entry
        .model_file
        .trim_start_matches("assets/voxygen/voxel/")
        .trim_end_matches(".vox")
        .replace('/', ".")
}

pub fn ship_art_id(body: ship::Body) -> Option<&'static str> {
    match body {
        ship::Body::NavySloop => Some("ship_sloop"),
        ship::Body::NavyTradeCog => Some("ship_trade_cog"),
        ship::Body::NavyWarship => Some("ship_warship"),
        ship::Body::GhostShip => Some("ghost_ship"),
        ship::Body::PirateKingShip => Some("pirate_king_ship"),
        _ => None,
    }
}

/// Model layers drawn together for one navy ship: own hull, sail, cannon and
/// figurehead art. Each layer has a voxel offset added to the hull.
pub fn ship_layers(body: ship::Body) -> Vec<(&'static str, [i32; 3])> {
    let Some(hull) = ship_art_id(body) else {
        return Vec::new();
    };
    let (sail, cannon, figurehead) = match body {
        ship::Body::NavySloop => ("sail_patched", "cannon_iron", "figurehead_mermaid"),
        ship::Body::NavyTradeCog => ("sail_royal", "cannon_bronze", "figurehead_kraken"),
        ship::Body::NavyWarship => ("sail_royal", "cannon_iron", "figurehead_kraken"),
        ship::Body::GhostShip => ("sail_ghost", "cannon_obsidian", "figurehead_ghost"),
        ship::Body::PirateKingShip => ("sail_royal", "cannon_obsidian", "figurehead_kraken"),
        _ => return vec![(hull, [0, 0, 0])],
    };
    vec![
        (hull, [0, 0, 0]),
        (sail, [12, 0, 8]),
        (cannon, [8, 8, 4]),
        (figurehead, [-6, 0, 4]),
    ]
}

/// All model keys the client can load for navy art (used by preload/test).
pub fn all_model_keys() -> Vec<String> {
    NAVY_ART.iter().map(model_key).collect()
}
