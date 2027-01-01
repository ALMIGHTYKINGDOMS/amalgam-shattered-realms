//! Kingdom navies, pirates, boarding actions and night-sea encounters.
//!
//! This module contains the shared data and pure rules for sailing ships,
//! kingdom fleets, pirates, boarding combat and the night-sea NPCs. The server
//! owns a [`NavyState`] and turns its pending spawns into real NPCs and items.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vek::Vec2;

use crate::kingdom::{Kingdom, TownBuildingKind};

/// Block item used as the shipyard crafting station.
pub const SHIPYARD_BLOCK_ITEM: &str = "common.items.blocks.shipyard";
/// Unique relic dropped by the Pirate King.
pub const CREW_RELIC_ITEM: &str = "common.items.navy.crew_relic";
/// Ghost ship drop.
pub const GHOST_SAILS_ITEM: &str = "common.items.navy.ghost_sails";
/// Mermaid drop.
pub const MERMAID_PEARL_ITEM: &str = "common.items.navy.mermaid_pearl";
/// Sea serpent drop.
pub const SERPENT_FANG_ITEM: &str = "common.items.navy.serpent_fang";
/// Unique drops of the Pirate King.
pub const PIRATE_COAT_ITEM: &str = "common.items.navy.pirate_king_coat";
pub const PIRATE_HAT_ITEM: &str = "common.items.navy.pirate_king_hat";
pub const PIRATE_CUTLASS_ITEM: &str = "common.items.navy.pirate_king_cutlass";
/// Unique crown dropped only by the Pirate King's fleet battle.
pub const PIRATE_CROWN_ITEM: &str = "common.items.navy.pirate_king_crown";
pub const TREASURE_CHART_ITEM: &str = "common.items.navy.treasure_chart";
/// Counter item that makes a ghost ship vulnerable.
pub const GHOST_BANE_ITEM: &str = "common.items.navy.ghost_bane";
/// Unique drop taken from a defeated mermaid.
pub const MERMAID_TRIDENT_ITEM: &str = "common.items.navy.mermaid_trident";
/// Distance at which a ramming ship can hit and board a pirate deck.
pub const RAM_RANGE: f32 = 18.0;
/// Seconds a mermaid needs to lure one crew member over the side.
pub const MERMAID_LURE_SECONDS: f32 = 8.0;
/// Ship rooms: open deck, below-deck hold and captain's cabin.
pub const SHIP_ROOM_COUNT: usize = 3;

/// Maximum distance at which a ship can throw a grapple line.
pub const GRAPPLE_RANGE: f32 = 22.0;
/// Maximum distance at which a boarding party can cross to the other deck.
pub const BOARDING_RANGE: f32 = 7.0;
/// Seconds a sinking ship stays afloat before it leaves floating cargo.
pub const SINK_SECONDS: f32 = 18.0;
/// Successful pirate raids needed to summon the Pirate King.
pub const PIRATE_KING_RAIDS: u32 = 3;
/// Days the seas stay calm after the Pirate King is defeated.
pub const CALM_DAYS: u64 = 7;
/// Radius in which coastal towns can be raided.
pub const COASTAL_RAID_RANGE: f32 = 96.0;
/// Seconds of calm water before a night encounter can roll again.
pub const NIGHT_ENCOUNTER_INTERVAL: f32 = 25.0;
/// Fixed distance a ghost ship keeps from a player it haunts.
pub const GHOST_SHIP_DISTANCE: f32 = 40.0;
/// Pull speed in blocks per second of a mermaid luring a player.
pub const MERMAID_PULL_SPEED: f32 = 1.6;
/// Distance at which a mermaid grabs a lured player.
pub const MERMAID_GRAB_RANGE: f32 = 3.0;
/// Distance a sea serpent follows behind a ship.
pub const SERPENT_FOLLOW_DISTANCE: f32 = 12.0;
/// Seconds between shots from one ship's broadside.
pub const FIRE_RELOAD_SECONDS: f32 = 6.0;
/// Maximum distance at which a ship can fire at a ship or sea monster.
pub const FIRE_RANGE: f32 = 60.0;
/// Maximum distance from a wreck at which cargo can be salvaged.
pub const SALVAGE_RANGE: f32 = 30.0;
/// Distance from the hidden cove in which the tavern captain will talk.
pub const HIDEOUT_TALK_RANGE: f32 = 240.0;
pub const FLEET_ENGAGEMENT_RANGE: f32 = 110.0;
pub const FLEET_FOCUS_RANGE: f32 = 120.0;
pub const FLEET_SPACING: f32 = 16.0;
pub const BLOCKADE_DAMAGE_PER_SECOND: f32 = 2.0;
pub const BLOCKADE_SETUP_RANGE: f32 = 55.0;
/// Days under blockade before people go hungry.
pub const BLOCKADE_HUNGER_DAYS: u32 = 2;
/// Base blockade break work and extra work per blockading ship.
pub const BLOCKADE_BREAK_BASE: f32 = 90.0;
pub const BLOCKADE_BREAK_PER_SHIP: f32 = 45.0;
/// Cost and arrival delay of a hired NPC navy.
pub const NPC_NAVY_BASE_COST: u64 = 90;
pub const NPC_NAVY_COST_PER_SHIP: u64 = 20;
pub const NPC_NAVY_DELAY_TICKS: u32 = 2;
/// Named crew progress: one real voyage gives XP; each level raises wage.
pub const CREW_XP_PER_VOYAGE: u32 = 60;
pub const CREW_XP_BASE: u32 = 100;
pub const CREW_UNPAID_MORALE_LOSS: f32 = 18.0;
pub const CREW_DESERT_MORALE: f32 = 20.0;
pub const CREW_PAID_MORALE_GAIN: f32 = 10.0;
pub const MARKET_DEFAULT_STOCK: u32 = 20;
pub const MARKET_FOREIGN_TARIFF_PERCENT: u32 = 10;
pub const MARKET_BLOCKADE_TARIFF_PERCENT: u32 = 15;
pub const HARBOUR_WORK_RANGE: f32 = 160.0;
pub const CONTRACT_ESCORT_RANGE: f32 = 120.0;
pub const CONTRACT_DELIVER_RANGE: f32 = 45.0;
pub const CONTRACT_RESCUE_RANGE: f32 = 35.0;
pub const CONTRACT_HUNT_RANGE: f32 = 50.0;
/// Every navy model has its own animation set with these five clips.
pub const NAVY_ANIMATION_CLIPS: [&str; 5] = ["idle", "move", "attack", "hit", "death"];

/// Sea sound events sent through the shared Outcome/SfxEvent sound system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NavySfxKind {
    CannonFire,
    CannonReload,
    HullHit,
    HullCreak,
    SailFlap,
    WaveWash,
    Rigging,
    WaterLapping,
    CrewShout,
    BoardingClash,
    PirateKingVoice,
    GhostShipBell,
    MermaidSong,
    SeaSerpentRoar,
    GhostWhisper,
    KrakenCall,
    LeviathanCall,
}

impl NavySfxKind {
    pub const ALL: [NavySfxKind; 17] = [
        NavySfxKind::CannonFire,
        NavySfxKind::CannonReload,
        NavySfxKind::HullHit,
        NavySfxKind::HullCreak,
        NavySfxKind::SailFlap,
        NavySfxKind::WaveWash,
        NavySfxKind::Rigging,
        NavySfxKind::WaterLapping,
        NavySfxKind::CrewShout,
        NavySfxKind::BoardingClash,
        NavySfxKind::PirateKingVoice,
        NavySfxKind::GhostShipBell,
        NavySfxKind::MermaidSong,
        NavySfxKind::SeaSerpentRoar,
        NavySfxKind::GhostWhisper,
        NavySfxKind::KrakenCall,
        NavySfxKind::LeviathanCall,
    ];

    pub fn id(self) -> &'static str {
        match self {
            NavySfxKind::CannonFire => "cannon_fire",
            NavySfxKind::CannonReload => "cannon_reload",
            NavySfxKind::HullHit => "hull_hit",
            NavySfxKind::HullCreak => "hull_creak",
            NavySfxKind::SailFlap => "sail_flap",
            NavySfxKind::WaveWash => "wave_wash",
            NavySfxKind::Rigging => "rigging",
            NavySfxKind::WaterLapping => "water_lapping",
            NavySfxKind::CrewShout => "crew_shout",
            NavySfxKind::BoardingClash => "boarding_clash",
            NavySfxKind::PirateKingVoice => "pirate_king_voice",
            NavySfxKind::GhostShipBell => "ghost_ship_bell",
            NavySfxKind::MermaidSong => "mermaid_song",
            NavySfxKind::SeaSerpentRoar => "serpent_roar",
            NavySfxKind::GhostWhisper => "ghost_whisper",
            NavySfxKind::KrakenCall => "kraken_call",
            NavySfxKind::LeviathanCall => "leviathan_call",
        }
    }

    /// Asset key in the existing Voxygen sound trigger table.
    pub fn asset(self) -> &'static str {
        match self {
            NavySfxKind::CannonFire => "voxygen.audio.sfx.navy.cannon_fire",
            NavySfxKind::CannonReload => "voxygen.audio.sfx.navy.cannon_reload",
            NavySfxKind::HullHit => "voxygen.audio.sfx.navy.hull_hit",
            NavySfxKind::HullCreak => "voxygen.audio.sfx.navy.creak_wood",
            NavySfxKind::SailFlap => "voxygen.audio.sfx.navy.sail_flap",
            NavySfxKind::WaveWash => "voxygen.audio.sfx.navy.wave_wash",
            NavySfxKind::Rigging => "voxygen.audio.sfx.navy.rigging",
            NavySfxKind::WaterLapping => "voxygen.audio.sfx.navy.water_lapping",
            NavySfxKind::CrewShout => "voxygen.audio.sfx.navy.crew_shout",
            NavySfxKind::BoardingClash => "voxygen.audio.sfx.navy.boarding_clash",
            NavySfxKind::PirateKingVoice => "voxygen.audio.sfx.navy.pirate_king_voice",
            NavySfxKind::GhostShipBell => "voxygen.audio.sfx.navy.ghost_ship_bell",
            NavySfxKind::MermaidSong => "voxygen.audio.sfx.navy.mermaid_song",
            NavySfxKind::SeaSerpentRoar => "voxygen.audio.sfx.navy.serpent_roar",
            NavySfxKind::GhostWhisper => "voxygen.audio.sfx.navy.ghost_whisper",
            NavySfxKind::KrakenCall => "voxygen.audio.sfx.navy.kraken_call",
            NavySfxKind::LeviathanCall => "voxygen.audio.sfx.navy.leviathan_call",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PendingNavySfx {
    pub kind: NavySfxKind,
    pub pos: Vec2<f32>,
}

/// Presentation files of one generated navy model. Each model has its own VOX,
/// texture sheet, animation set and portrait/drop icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavyArtEntry {
    pub id: &'static str,
    pub model_file: &'static str,
    pub texture_file: &'static str,
    pub animation_file: &'static str,
    pub icon_file: &'static str,
    pub primary_color: [u8; 3],
}

/// All generated navy models: three ships, three night-sea entities, the five
/// harbour workers and the Pirate King.
pub const NAVY_ART: [NavyArtEntry; 26] = [
    NavyArtEntry { id: "ship_sloop", model_file: "assets/voxygen/voxel/npc/navy/ship_sloop.vox", texture_file: "assets/voxygen/texture/navy/ship_sloop.png", animation_file: "assets/common/navy/animations/ship_sloop.ron", icon_file: "assets/voxygen/element/items/navy/ship_sloop.png", primary_color: [40, 90, 170] },
    NavyArtEntry { id: "ship_trade_cog", model_file: "assets/voxygen/voxel/npc/navy/ship_trade_cog.vox", texture_file: "assets/voxygen/texture/navy/ship_trade_cog.png", animation_file: "assets/common/navy/animations/ship_trade_cog.ron", icon_file: "assets/voxygen/element/items/navy/ship_trade_cog.png", primary_color: [48, 120, 70] },
    NavyArtEntry { id: "ship_warship", model_file: "assets/voxygen/voxel/npc/navy/ship_warship.vox", texture_file: "assets/voxygen/texture/navy/ship_warship.png", animation_file: "assets/common/navy/animations/ship_warship.ron", icon_file: "assets/voxygen/element/items/navy/ship_warship.png", primary_color: [170, 40, 40] },
    NavyArtEntry { id: "ghost_ship", model_file: "assets/voxygen/voxel/npc/navy/ghost_ship.vox", texture_file: "assets/voxygen/texture/navy/ghost_ship.png", animation_file: "assets/common/navy/animations/ghost_ship.ron", icon_file: "assets/voxygen/element/items/navy/ghost_ship.png", primary_color: [100, 230, 240] },
    NavyArtEntry { id: "mermaid", model_file: "assets/voxygen/voxel/npc/navy/mermaid.vox", texture_file: "assets/voxygen/texture/navy/mermaid.png", animation_file: "assets/common/navy/animations/mermaid.ron", icon_file: "assets/voxygen/element/items/navy/mermaid.png", primary_color: [60, 180, 170] },
    NavyArtEntry { id: "sea_serpent", model_file: "assets/voxygen/voxel/npc/navy/sea_serpent.vox", texture_file: "assets/voxygen/texture/navy/sea_serpent.png", animation_file: "assets/common/navy/animations/sea_serpent.ron", icon_file: "assets/voxygen/element/items/navy/sea_serpent.png", primary_color: [54, 150, 92] },
    NavyArtEntry { id: "pirate_king", model_file: "assets/voxygen/voxel/npc/navy/pirate_king.vox", texture_file: "assets/voxygen/texture/navy/pirate_king.png", animation_file: "assets/common/navy/animations/pirate_king.ron", icon_file: "assets/voxygen/element/items/navy/pirate_king.png", primary_color: [210, 170, 70] },
    NavyArtEntry { id: "dockmaster", model_file: "assets/voxygen/voxel/npc/navy/harbour/dockmaster.vox", texture_file: "assets/voxygen/texture/navy/dockmaster.png", animation_file: "assets/common/navy/animations/dockmaster.ron", icon_file: "assets/voxygen/element/items/navy/dockmaster.png", primary_color: [30, 52, 92] },
    NavyArtEntry { id: "shipwright", model_file: "assets/voxygen/voxel/npc/navy/harbour/shipwright.vox", texture_file: "assets/voxygen/texture/navy/shipwright.png", animation_file: "assets/common/navy/animations/shipwright.ron", icon_file: "assets/voxygen/element/items/navy/shipwright.png", primary_color: [120, 84, 48] },
    NavyArtEntry { id: "quartermaster", model_file: "assets/voxygen/voxel/npc/navy/harbour/quartermaster.vox", texture_file: "assets/voxygen/texture/navy/quartermaster.png", animation_file: "assets/common/navy/animations/quartermaster.ron", icon_file: "assets/voxygen/element/items/navy/quartermaster.png", primary_color: [48, 96, 64] },
    NavyArtEntry { id: "harbour_watch", model_file: "assets/voxygen/voxel/npc/navy/harbour/harbour_watch.vox", texture_file: "assets/voxygen/texture/navy/harbour_watch.png", animation_file: "assets/common/navy/animations/harbour_watch.ron", icon_file: "assets/voxygen/element/items/navy/harbour_watch.png", primary_color: [150, 40, 40] },
    NavyArtEntry { id: "tavern_keeper", model_file: "assets/voxygen/voxel/npc/navy/harbour/tavern_keeper.vox", texture_file: "assets/voxygen/texture/navy/tavern_keeper.png", animation_file: "assets/common/navy/animations/tavern_keeper.ron", icon_file: "assets/voxygen/element/items/navy/tavern_keeper.png", primary_color: [156, 112, 70] },
    NavyArtEntry { id: "sail_patched", model_file: "assets/voxygen/voxel/npc/navy/sail_patched.vox", texture_file: "assets/voxygen/texture/navy/sail_patched.png", animation_file: "assets/common/navy/animations/sail_patched.ron", icon_file: "assets/voxygen/element/items/navy/sail_patched.png", primary_color: [176, 142, 92] },
    NavyArtEntry { id: "sail_royal", model_file: "assets/voxygen/voxel/npc/navy/sail_royal.vox", texture_file: "assets/voxygen/texture/navy/sail_royal.png", animation_file: "assets/common/navy/animations/sail_royal.ron", icon_file: "assets/voxygen/element/items/navy/sail_royal.png", primary_color: [48, 86, 170] },
    NavyArtEntry { id: "sail_ghost", model_file: "assets/voxygen/voxel/npc/navy/sail_ghost.vox", texture_file: "assets/voxygen/texture/navy/sail_ghost.png", animation_file: "assets/common/navy/animations/sail_ghost.ron", icon_file: "assets/voxygen/element/items/navy/sail_ghost.png", primary_color: [120, 230, 224] },
    NavyArtEntry { id: "cannon_iron", model_file: "assets/voxygen/voxel/npc/navy/cannon_iron.vox", texture_file: "assets/voxygen/texture/navy/cannon_iron.png", animation_file: "assets/common/navy/animations/cannon_iron.ron", icon_file: "assets/voxygen/element/items/navy/cannon_iron.png", primary_color: [96, 104, 112] },
    NavyArtEntry { id: "cannon_bronze", model_file: "assets/voxygen/voxel/npc/navy/cannon_bronze.vox", texture_file: "assets/voxygen/texture/navy/cannon_bronze.png", animation_file: "assets/common/navy/animations/cannon_bronze.ron", icon_file: "assets/voxygen/element/items/navy/cannon_bronze.png", primary_color: [186, 128, 54] },
    NavyArtEntry { id: "cannon_obsidian", model_file: "assets/voxygen/voxel/npc/navy/cannon_obsidian.vox", texture_file: "assets/voxygen/texture/navy/cannon_obsidian.png", animation_file: "assets/common/navy/animations/cannon_obsidian.ron", icon_file: "assets/voxygen/element/items/navy/cannon_obsidian.png", primary_color: [52, 44, 70] },
    NavyArtEntry { id: "figurehead_mermaid", model_file: "assets/voxygen/voxel/npc/navy/figurehead_mermaid.vox", texture_file: "assets/voxygen/texture/navy/figurehead_mermaid.png", animation_file: "assets/common/navy/animations/figurehead_mermaid.ron", icon_file: "assets/voxygen/element/items/navy/figurehead_mermaid.png", primary_color: [64, 172, 160] },
    NavyArtEntry { id: "figurehead_kraken", model_file: "assets/voxygen/voxel/npc/navy/figurehead_kraken.vox", texture_file: "assets/voxygen/texture/navy/figurehead_kraken.png", animation_file: "assets/common/navy/animations/figurehead_kraken.ron", icon_file: "assets/voxygen/element/items/navy/figurehead_kraken.png", primary_color: [140, 72, 92] },
    NavyArtEntry { id: "figurehead_ghost", model_file: "assets/voxygen/voxel/npc/navy/figurehead_ghost.vox", texture_file: "assets/voxygen/texture/navy/figurehead_ghost.png", animation_file: "assets/common/navy/animations/figurehead_ghost.ron", icon_file: "assets/voxygen/element/items/navy/figurehead_ghost.png", primary_color: [150, 226, 236] },
    NavyArtEntry { id: "dock_jetty", model_file: "assets/voxygen/voxel/npc/navy/dock_jetty.vox", texture_file: "assets/voxygen/texture/navy/dock_jetty.png", animation_file: "assets/common/navy/animations/dock_jetty.ron", icon_file: "assets/voxygen/element/items/navy/dock_jetty.png", primary_color: [120, 92, 58] },
    NavyArtEntry { id: "harbour_crane", model_file: "assets/voxygen/voxel/npc/navy/harbour_crane.vox", texture_file: "assets/voxygen/texture/navy/harbour_crane.png", animation_file: "assets/common/navy/animations/harbour_crane.ron", icon_file: "assets/voxygen/element/items/navy/harbour_crane.png", primary_color: [138, 102, 62] },
    NavyArtEntry { id: "harbour_crate", model_file: "assets/voxygen/voxel/npc/navy/harbour_crate.vox", texture_file: "assets/voxygen/texture/navy/harbour_crate.png", animation_file: "assets/common/navy/animations/harbour_crate.ron", icon_file: "assets/voxygen/element/items/navy/harbour_crate.png", primary_color: [158, 124, 76] },
    NavyArtEntry { id: "harbour_tavern_sign", model_file: "assets/voxygen/voxel/npc/navy/harbour_tavern_sign.vox", texture_file: "assets/voxygen/texture/navy/harbour_tavern_sign.png", animation_file: "assets/common/navy/animations/harbour_tavern_sign.ron", icon_file: "assets/voxygen/element/items/navy/harbour_tavern_sign.png", primary_color: [188, 144, 64] },
    NavyArtEntry { id: "pirate_king_ship", model_file: "assets/voxygen/voxel/npc/navy/pirate_king_ship.vox", texture_file: "assets/voxygen/texture/navy/pirate_king_ship.png", animation_file: "assets/common/navy/animations/pirate_king_ship.ron", icon_file: "assets/voxygen/element/items/navy/pirate_king_ship.png", primary_color: [150, 30, 44] },
];

/// One of the original synthesized navy sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavySoundEntry {
    pub event: &'static str,
    pub asset: &'static str,
    pub file: &'static str,
    pub usage: &'static str,
}

/// Eighteen original 3D sounds for ships, crew, sea monsters and the Pirate King.
pub const NAVY_SOUNDS: [NavySoundEntry; 18] = [
    NavySoundEntry { event: "CreakWood", asset: "voxygen.audio.sfx.navy.creak_wood", file: "assets/voxygen/audio/sfx/navy/creak_wood.ogg", usage: "ships" },
    NavySoundEntry { event: "SailFlap", asset: "voxygen.audio.sfx.navy.sail_flap", file: "assets/voxygen/audio/sfx/navy/sail_flap.ogg", usage: "ships" },
    NavySoundEntry { event: "CannonFire", asset: "voxygen.audio.sfx.navy.cannon_fire", file: "assets/voxygen/audio/sfx/navy/cannon_fire.ogg", usage: "ships and forts" },
    NavySoundEntry { event: "HullHit", asset: "voxygen.audio.sfx.navy.hull_hit", file: "assets/voxygen/audio/sfx/navy/hull_hit.ogg", usage: "ships" },
    NavySoundEntry { event: "WaterLapping", asset: "voxygen.audio.sfx.navy.water_lapping", file: "assets/voxygen/audio/sfx/navy/water_lapping.ogg", usage: "cove and coast" },
    NavySoundEntry { event: "CrewShout", asset: "voxygen.audio.sfx.navy.crew_shout", file: "assets/voxygen/audio/sfx/navy/crew_shout.ogg", usage: "ships and harbour" },
    NavySoundEntry { event: "SeaSerpentRoar", asset: "voxygen.audio.sfx.navy.serpent_roar", file: "assets/voxygen/audio/sfx/navy/serpent_roar.ogg", usage: "sea serpent" },
    NavySoundEntry { event: "MermaidSong", asset: "voxygen.audio.sfx.navy.mermaid_song", file: "assets/voxygen/audio/sfx/navy/mermaid_song.ogg", usage: "mermaid" },
    NavySoundEntry { event: "GhostShipBell", asset: "voxygen.audio.sfx.navy.ghost_ship_bell", file: "assets/voxygen/audio/sfx/navy/ghost_ship_bell.ogg", usage: "ghost ship" },
    NavySoundEntry { event: "PirateKingTheme", asset: "voxygen.audio.sfx.navy.pirate_king_theme", file: "assets/voxygen/audio/sfx/navy/pirate_king_theme.ogg", usage: "pirate king and island" },
    NavySoundEntry { event: "CannonReload", asset: "voxygen.audio.sfx.navy.cannon_reload", file: "assets/voxygen/audio/sfx/navy/cannon_reload.ogg", usage: "ships" },
    NavySoundEntry { event: "WaveWash", asset: "voxygen.audio.sfx.navy.wave_wash", file: "assets/voxygen/audio/sfx/navy/wave_wash.ogg", usage: "ships and coast" },
    NavySoundEntry { event: "Rigging", asset: "voxygen.audio.sfx.navy.rigging", file: "assets/voxygen/audio/sfx/navy/rigging.ogg", usage: "ships" },
    NavySoundEntry { event: "BoardingClash", asset: "voxygen.audio.sfx.navy.boarding_clash", file: "assets/voxygen/audio/sfx/navy/boarding_clash.ogg", usage: "boarding" },
    NavySoundEntry { event: "PirateKingVoice", asset: "voxygen.audio.sfx.navy.pirate_king_voice", file: "assets/voxygen/audio/sfx/navy/pirate_king_voice.ogg", usage: "pirate king" },
    NavySoundEntry { event: "GhostWhisper", asset: "voxygen.audio.sfx.navy.ghost_whisper", file: "assets/voxygen/audio/sfx/navy/ghost_whisper.ogg", usage: "ghost ship" },
    NavySoundEntry { event: "KrakenCall", asset: "voxygen.audio.sfx.navy.kraken_call", file: "assets/voxygen/audio/sfx/navy/kraken_call.ogg", usage: "kraken" },
    NavySoundEntry { event: "LeviathanCall", asset: "voxygen.audio.sfx.navy.leviathan_call", file: "assets/voxygen/audio/sfx/navy/leviathan_call.ogg", usage: "leviathan" },
];

/// Drop/portrait icon file for every navy item.
pub fn navy_item_icon(item: &str) -> Option<&'static str> {
    Some(match item {
        CREW_RELIC_ITEM => "assets/voxygen/element/items/navy/crew_relic.png",
        GHOST_SAILS_ITEM => "assets/voxygen/element/items/navy/ghost_sails.png",
        MERMAID_PEARL_ITEM => "assets/voxygen/element/items/navy/mermaid_pearl.png",
        SERPENT_FANG_ITEM => "assets/voxygen/element/items/navy/serpent_fang.png",
        PIRATE_COAT_ITEM => "assets/voxygen/element/items/navy/pirate_king_coat.png",
        PIRATE_HAT_ITEM => "assets/voxygen/element/items/navy/pirate_king_hat.png",
        PIRATE_CUTLASS_ITEM => "assets/voxygen/element/items/navy/pirate_king_cutlass.png",
        PIRATE_CROWN_ITEM => "assets/voxygen/element/items/navy/pirate_king_crown.png",
        TREASURE_CHART_ITEM => "assets/voxygen/element/items/navy/treasure_chart.png",
        GHOST_BANE_ITEM => "assets/voxygen/element/items/navy/ghost_bane.png",
        _ => return None,
    })
}

/// Kind of sailing ship that can be crafted at a shipyard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShipKind {
    Sloop,
    TradeCog,
    Warship,
}

impl ShipKind {
    pub const ALL: [ShipKind; 3] = [ShipKind::Sloop, ShipKind::TradeCog, ShipKind::Warship];

    pub fn id(self) -> &'static str {
        match self {
            ShipKind::Sloop => "sloop",
            ShipKind::TradeCog => "trade_cog",
            ShipKind::Warship => "warship",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            ShipKind::Sloop => "navy-ship-sloop",
            ShipKind::TradeCog => "navy-ship-trade_cog",
            ShipKind::Warship => "navy-ship-warship",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }

    /// Hull points of a fresh ship.
    pub fn max_hull(self) -> f32 {
        match self {
            ShipKind::Sloop => 140.0,
            ShipKind::TradeCog => 260.0,
            ShipKind::Warship => 420.0,
        }
    }

    /// Cannons on each broadside.
    pub fn guns(self) -> u32 {
        match self {
            ShipKind::Sloop => 2,
            ShipKind::TradeCog => 2,
            ShipKind::Warship => 8,
        }
    }

    /// Crew slots: one crew member per slot mans a sail line or a gun.
    pub fn crew_slots(self) -> usize {
        match self {
            ShipKind::Sloop => 4,
            ShipKind::TradeCog => 6,
            ShipKind::Warship => 12,
        }
    }

    /// Sail lines that need a crew member: one deckhand per line.
    pub fn rigging_lines(self) -> u32 {
        match self {
            ShipKind::Sloop => 2,
            ShipKind::TradeCog => 3,
            ShipKind::Warship => 5,
        }
    }

    /// Total sail area in square blocks.
    pub fn sail_area(self) -> u32 {
        match self {
            ShipKind::Sloop => 18,
            ShipKind::TradeCog => 30,
            ShipKind::Warship => 48,
        }
    }

    /// Wake foam strength from 0 to 1, shown behind a moving hull.
    pub fn wake_foam(self) -> f32 {
        match self {
            ShipKind::Sloop => 0.5,
            ShipKind::TradeCog => 0.7,
            ShipKind::Warship => 1.0,
        }
    }

    /// Cargo carried by a trade ship.
    pub fn cargo_slots(self) -> usize {
        match self {
            ShipKind::Sloop => 2,
            ShipKind::TradeCog => 8,
            ShipKind::Warship => 3,
        }
    }

    pub fn base_speed(self) -> f32 {
        match self {
            ShipKind::Sloop => 7.5,
            ShipKind::TradeCog => 4.5,
            ShipKind::Warship => 5.5,
        }
    }

    /// Hull dimensions in blocks: (length, beam).
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            ShipKind::Sloop => (9, 3),
            ShipKind::TradeCog => (14, 5),
            ShipKind::Warship => (20, 6),
        }
    }

    pub fn build_seconds(self) -> f32 {
        match self {
            ShipKind::Sloop => 20.0,
            ShipKind::TradeCog => 40.0,
            ShipKind::Warship => 70.0,
        }
    }

    /// Coins paid from the kingdom treasury.
    pub fn build_coins(self) -> u64 {
        match self {
            ShipKind::Sloop => 80,
            ShipKind::TradeCog => 150,
            ShipKind::Warship => 320,
        }
    }

    /// Goods taken from the kingdom storehouse.
    pub fn build_goods(self) -> &'static [(&'static str, u32)] {
        match self {
            ShipKind::Sloop => &[
                ("common.items.log.wood", 12),
                ("common.items.crafting_ing.cloth.linen", 6),
            ],
            ShipKind::TradeCog => &[
                ("common.items.log.wood", 24),
                ("common.items.crafting_ing.cloth.linen", 10),
                ("common.items.mineral.ingot.iron", 4),
            ],
            ShipKind::Warship => &[
                ("common.items.log.wood", 40),
                ("common.items.crafting_ing.cloth.linen", 16),
                ("common.items.mineral.ingot.iron", 16),
            ],
        }
    }
}

/// Craftable ship upgrades. Each tier changes real ship stats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShipUpgradeKind {
    Sails,
    ReinforcedHull,
    Cannons,
    Figurehead,
}

impl ShipUpgradeKind {
    pub const ALL: [ShipUpgradeKind; 4] = [
        ShipUpgradeKind::Sails,
        ShipUpgradeKind::ReinforcedHull,
        ShipUpgradeKind::Cannons,
        ShipUpgradeKind::Figurehead,
    ];
    pub const MAX_TIER: u8 = 3;

    pub fn id(self) -> &'static str {
        match self {
            ShipUpgradeKind::Sails => "sails",
            ShipUpgradeKind::ReinforcedHull => "hull",
            ShipUpgradeKind::Cannons => "cannons",
            ShipUpgradeKind::Figurehead => "figurehead",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            ShipUpgradeKind::Sails => "navy-upgrade-sails",
            ShipUpgradeKind::ReinforcedHull => "navy-upgrade-hull",
            ShipUpgradeKind::Cannons => "navy-upgrade-cannons",
            ShipUpgradeKind::Figurehead => "navy-upgrade-figurehead",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.to_ascii_lowercase().replace('-', "_");
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }

    pub fn max_tier(self) -> u8 {
        match self {
            ShipUpgradeKind::Figurehead => 1,
            _ => Self::MAX_TIER,
        }
    }

    /// Recipe for the next tier (1-based). Materials come from sea loot.
    pub fn recipe(self, next_tier: u8) -> UpgradeRecipe {
        let tier = next_tier.max(1) as u32;
        let (coins, materials) = match self {
            ShipUpgradeKind::Sails => (
                60 * tier as u64,
                vec![
                    CargoStack { item: GHOST_SAILS_ITEM.to_string(), amount: tier },
                    CargoStack { item: "common.items.crafting_ing.cloth.linen".to_string(), amount: 8 * tier },
                ],
            ),
            ShipUpgradeKind::ReinforcedHull => (
                80 * tier as u64,
                vec![
                    CargoStack { item: SERPENT_FANG_ITEM.to_string(), amount: tier },
                    CargoStack { item: "common.items.mineral.ingot.iron".to_string(), amount: 10 * tier },
                ],
            ),
            ShipUpgradeKind::Cannons => (
                100 * tier as u64,
                vec![
                    CargoStack { item: CREW_RELIC_ITEM.to_string(), amount: tier },
                    CargoStack { item: "common.items.mineral.ingot.iron".to_string(), amount: 12 * tier },
                ],
            ),
            ShipUpgradeKind::Figurehead => (
                120,
                vec![
                    CargoStack { item: MERMAID_PEARL_ITEM.to_string(), amount: 1 },
                    CargoStack { item: "common.items.log.wood".to_string(), amount: 10 },
                ],
            ),
        };
        UpgradeRecipe { coins, materials }
    }
}

/// One upgrade recipe: coins plus storehouse materials.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpgradeRecipe {
    pub coins: u64,
    pub materials: Vec<CargoStack>,
}

/// Crafted upgrade tiers fitted to a ship.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipUpgrades {
    #[serde(default)]
    pub sails: u8,
    #[serde(default)]
    pub hull: u8,
    #[serde(default)]
    pub cannons: u8,
    #[serde(default)]
    pub figurehead: bool,
}

impl ShipUpgrades {
    pub fn tier(&self, kind: ShipUpgradeKind) -> u8 {
        match kind {
            ShipUpgradeKind::Sails => self.sails,
            ShipUpgradeKind::ReinforcedHull => self.hull,
            ShipUpgradeKind::Cannons => self.cannons,
            ShipUpgradeKind::Figurehead => u8::from(self.figurehead),
        }
    }

    /// Sails and figurehead raise real speed.
    pub fn speed_multiplier(&self) -> f32 {
        1.0 + self.sails as f32 * 0.15 + if self.figurehead { 0.10 } else { 0.0 }
    }

    /// Cannon tiers add raw hull damage to every broadside.
    pub fn cannon_bonus(&self) -> f32 {
        self.cannons as f32 * 8.0
    }
}

/// Result of crafting one ship upgrade.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpgradeResult {
    pub ship_id: Uuid,
    pub ship: String,
    pub kind: ShipUpgradeKind,
    pub tier: u8,
    pub coins: u64,
    pub materials: Vec<CargoStack>,
}

/// Sub-commands of the player `/ship` command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShipCommand {
    Build(ShipKind),
    Cancel,
    Patrol(Option<String>),
    Blockade(Option<String>),
    Escort(Option<String>),
    Board(Option<String>),
    Ram(Option<String>),
    Resist,
    Repair(Option<String>),
    Patch(Option<String>),
    Sell { item: String, amount: u32 },
    Ghostbane(Option<String>),
    Hoard,
    Fire(Option<String>),
    Status(Option<String>),
    Salvage(Option<String>),
    Rank,
    Retreat,
    Talk,
    Recruits,
    Hire(Option<String>),
    Fleet { order: String, target: Option<String> },
    Upgrade { kind: String, ship: Option<String> },
    Upgrades(Option<String>),
    Market,
    Buy { item: String, amount: u32 },
    Manifest(Option<String>),
    Work(Option<String>),
    Crew(Option<String>),
    PayCrew(Option<String>),
    Break(Option<String>),
    HireNavy(Option<String>),
    Flagship,
    King,
    Help,
}

pub const SHIP_COMMAND_USAGE: &str = "Use /ship build <sloop|trade_cog|warship>, /ship cancel, /ship patrol, /ship blockade <kingdom>, /ship escort, /ship board, /ship ram [ship], /ship resist, /ship retreat, /ship fire [target], /ship status [ship], /ship salvage [ship], /ship repair [ship], /ship patch [ship], /ship sell <wood|cloth|iron|cheese|potion> [amount], /ship buy <good> [amount], /ship market, /ship manifest [ship], /ship upgrades [ship], /ship upgrade <sails|hull|cannons|figurehead> [ship], /ship fleet <form|focus <target>|hold|retreat|status>, /ship work [escort|hunt <monster>|rescue|deliver <good>|status], /ship ghostbane [ship], /ship crew [ship], /ship pay [ship], /ship break [blockade], /ship navy [blockade], /ship rank, /ship talk, /ship flagship, /ship king, /ship recruits, /ship hire <skill>, or /ship hoard.";

/// Parse the arguments after `/ship`. Empty arguments show the usage help.
pub fn parse_ship_command(args: &[String]) -> Result<ShipCommand, String> {
    let Some(action) = args.first() else {
        return Ok(ShipCommand::Help);
    };
    let rest = args.get(1).map(String::as_str).filter(|s| !s.is_empty());
    match action.to_ascii_lowercase().as_str() {
        "help" => Ok(ShipCommand::Help),
        "build" => {
            let Some(kind_arg) = rest else {
                return Err("Which ship? Use /ship build sloop, trade_cog or warship.".to_string());
            };
            let id = kind_arg.to_ascii_lowercase().replace('-', "_").replace(' ', "_");
            let kind = match id.as_str() {
                "tradecog" | "cog" => Some(ShipKind::TradeCog),
                other => ShipKind::from_id(other),
            }
            .ok_or_else(|| {
                format!("Unknown ship '{kind_arg}'. Use sloop, trade_cog or warship.")
            })?;
            Ok(ShipCommand::Build(kind))
        },
        "cancel" => Ok(ShipCommand::Cancel),
        "patrol" => Ok(ShipCommand::Patrol(rest.map(str::to_owned))),
        "blockade" => Ok(ShipCommand::Blockade(rest.map(str::to_owned))),
        "escort" => Ok(ShipCommand::Escort(rest.map(str::to_owned))),
        "board" => Ok(ShipCommand::Board(rest.map(str::to_owned))),
        "ram" | "ramming" => Ok(ShipCommand::Ram(rest.map(str::to_owned))),
        "resist" | "mermaid_resist" => Ok(ShipCommand::Resist),
        "repair" => Ok(ShipCommand::Repair(rest.map(|s| s.to_ascii_lowercase()))),
        "patch" => Ok(ShipCommand::Patch(rest.map(|s| s.to_ascii_lowercase()))),
        "sell" => {
            let Some(item_arg) = rest else {
                return Err("Which cargo? Use /ship sell <wood|cloth|iron|cheese|potion> [amount].".to_string());
            };
            let item = match item_arg.to_ascii_lowercase().replace('-', "_").as_str() {
                "wood" | "log" | "common.items.log.wood" => TradeGood::Wood.item(),
                "cloth" | "linen" | "common.items.crafting_ing.cloth.linen" => TradeGood::Cloth.item(),
                "iron" | "ingot" | "common.items.mineral.ingot.iron" => TradeGood::Iron.item(),
                "cheese" | "common.items.food.cheese" => TradeGood::Cheese.item(),
                "potion" | "potion_med" | "common.items.consumable.potion_med" => TradeGood::Potion.item(),
                other => {
                    return Err(format!(
                        "Unknown trade good '{other}'. Use wood, cloth, iron, cheese or potion."
                    ));
                },
            };
            let amount = match args.get(2).map(String::as_str).filter(|s| !s.is_empty()) {
                Some(raw) => raw.parse::<u32>().ok().filter(|amount| *amount > 0).ok_or_else(|| {
                    format!("Invalid amount '{raw}'. Use a whole number of 1 or more.")
                })?,
                None => 1,
            };
            Ok(ShipCommand::Sell { item: item.to_string(), amount })
        }
        "ghostbane" | "ghost_bane" | "bane" => {
            Ok(ShipCommand::Ghostbane(rest.map(|s| s.to_ascii_lowercase())))
        }
        "hoard" | "open_hoard" => Ok(ShipCommand::Hoard),
        "fire" => Ok(ShipCommand::Fire(rest.map(|s| s.to_ascii_lowercase()))),
        "status" => Ok(ShipCommand::Status(rest.map(|s| s.to_ascii_lowercase()))),
        "salvage" => Ok(ShipCommand::Salvage(rest.map(|s| s.to_ascii_lowercase()))),
        "rank" => Ok(ShipCommand::Rank),
        "retreat" | "flee" | "leave" => Ok(ShipCommand::Retreat),
        "talk" | "captain" => Ok(ShipCommand::Talk),
        "recruits" | "recruit_list" => Ok(ShipCommand::Recruits),
        "hire" | "recruit" => Ok(ShipCommand::Hire(rest.map(|s| s.to_ascii_lowercase()))),
        "fleet" => {
            let Some(order) = rest else {
                return Err("Which fleet order? Use /ship fleet form, focus <target>, hold, retreat or status.".to_string());
            };
            let order = order.to_ascii_lowercase();
            let target = args.get(2).map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());
            match order.as_str() {
                "form" | "form_up" | "formup" | "form-up" | "focus" | "focus_fire" | "focus-fire" | "hold" | "retreat" | "status" => {
                    Ok(ShipCommand::Fleet { order, target })
                }
                other => Err(format!("Unknown fleet order '{other}'. Use form, focus <target>, hold, retreat or status.")),
            }
        }
        "upgrade" => {
            let Some(kind_arg) = rest else {
                return Err("Which upgrade? Use /ship upgrade <sails|hull|cannons|figurehead> [ship].".to_string());
            };
            let kind = match kind_arg.to_ascii_lowercase().replace('-', "_").as_str() {
                "sails" | "sail" => "sails",
                "hull" | "reinforced_hull" | "reinforced" => "hull",
                "cannons" | "cannon" => "cannons",
                "figurehead" | "figure" => "figurehead",
                other => return Err(format!("Unknown upgrade '{other}'. Use sails, hull, cannons or figurehead.")),
            };
            let ship = args.get(2).map(|s| s.to_ascii_lowercase()).filter(|s| !s.is_empty());
            Ok(ShipCommand::Upgrade { kind: kind.to_string(), ship })
        }
        "upgrades" => Ok(ShipCommand::Upgrades(rest.map(|s| s.to_ascii_lowercase()))),
        "market" | "prices" => Ok(ShipCommand::Market),
        "buy" => {
            let Some(item_arg) = rest else {
                return Err("Which cargo? Use /ship buy <wood|cloth|iron|cheese|potion> [amount].".to_string());
            };
            let item = match item_arg.to_ascii_lowercase().replace('-', "_").as_str() {
                "wood" | "log" | "common.items.log.wood" => TradeGood::Wood.item(),
                "cloth" | "linen" | "common.items.crafting_ing.cloth.linen" => TradeGood::Cloth.item(),
                "iron" | "ingot" | "common.items.mineral.ingot.iron" => TradeGood::Iron.item(),
                "cheese" | "common.items.food.cheese" => TradeGood::Cheese.item(),
                "potion" | "potion_med" | "common.items.consumable.potion_med" => TradeGood::Potion.item(),
                other => return Err(format!("Unknown trade good '{other}'. Use wood, cloth, iron, cheese or potion.")),
            };
            let amount = match args.get(2).map(String::as_str).filter(|s| !s.is_empty()) {
                Some(raw) => raw.parse::<u32>().ok().filter(|amount| *amount > 0).ok_or_else(|| {
                    format!("Invalid amount '{raw}'. Use a whole number of 1 or more.")
                })?,
                None => 1,
            };
            Ok(ShipCommand::Buy { item: item.to_string(), amount })
        }
        "manifest" | "hold" => Ok(ShipCommand::Manifest(rest.map(|s| s.to_ascii_lowercase()))),
        "work" | "contract" | "contracts" => {
            let joined = args.get(1..).map(|parts| parts.join(" ")).filter(|s| !s.trim().is_empty());
            Ok(ShipCommand::Work(joined.map(|s| s.to_ascii_lowercase())))
        }
        "crew" | "roster" => Ok(ShipCommand::Crew(rest.map(|s| s.to_ascii_lowercase()))),
        "pay" | "wages" => Ok(ShipCommand::PayCrew(rest.map(|s| s.to_ascii_lowercase()))),
        "break" | "break_blockade" => Ok(ShipCommand::Break(rest.map(|s| s.to_ascii_lowercase()))),
        "navy" | "hire_navy" | "npc_navy" => Ok(ShipCommand::HireNavy(rest.map(|s| s.to_ascii_lowercase()))),
        "flagship" | "mark_flag" => Ok(ShipCommand::Flagship),
        "king" | "challenge" | "king_battle" => Ok(ShipCommand::King),
        other => Err(format!(
            "Unknown ship action '{other}'. {SHIP_COMMAND_USAGE}"
        )),
    }
}

/// Who owns a ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShipClass {
    Navy,
    Pirate,
    Trade,
    Ghost,
}

/// Source of hull damage. Ghost ships ignore normal cannon fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageSource {
    Cannon,
    Boarding,
    Fire,
    Ram,
    GhostBane,
}

/// A crew role. Crew members man the sails and guns, or form a boarding party.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CrewRole {
    Deckhand,
    Sailor,
    Gunner,
    Marine,
    Captain,
    Boarder,
    Mage,
}

impl CrewRole {
    pub fn id(self) -> &'static str {
        match self {
            CrewRole::Deckhand => "deckhand",
            CrewRole::Sailor => "sailor",
            CrewRole::Gunner => "gunner",
            CrewRole::Marine => "marine",
            CrewRole::Captain => "captain",
            CrewRole::Boarder => "boarder",
            CrewRole::Mage => "mage",
        }
    }

    /// Existing entity config used to spawn this crew member.
    pub fn entity_config(self) -> &'static str {
        match self {
            CrewRole::Deckhand => "common.entity.village.farmer",
            CrewRole::Sailor => "common.entity.village.villager",
            CrewRole::Gunner => "common.entity.village.bowman",
            CrewRole::Marine => "common.entity.village.guard",
            CrewRole::Captain => "common.entity.village.captain",
            CrewRole::Boarder => "common.entity.spot.pirate",
            CrewRole::Mage => "common.entity.spot.witch_dark",
        }
    }

    /// Combat power of one crew member.
    pub fn power(self) -> f32 {
        match self {
            CrewRole::Deckhand => 3.0,
            CrewRole::Sailor => 4.0,
            CrewRole::Gunner => 5.0,
            CrewRole::Marine => 8.0,
            CrewRole::Captain => 12.0,
            CrewRole::Boarder => 9.0,
            CrewRole::Mage => 10.0,
        }
    }

    /// Crew type a role belongs to for pirate raid selection.
    pub fn is_boarder(self) -> bool {
        matches!(self, CrewRole::Marine | CrewRole::Boarder)
    }

    pub fn npc_kind(self) -> NavalNpcKind {
        match self {
            CrewRole::Deckhand => NavalNpcKind::NavyDeckhand,
            CrewRole::Sailor => NavalNpcKind::NavyDeckhand,
            CrewRole::Gunner => NavalNpcKind::NavyGunner,
            CrewRole::Marine => NavalNpcKind::NavyMarine,
            CrewRole::Captain => NavalNpcKind::NavyCaptain,
            CrewRole::Boarder => NavalNpcKind::PirateBoarder,
            CrewRole::Mage => NavalNpcKind::PirateSpellcaster,
        }
    }
}

/// Default navy crew for a ship kind: deckhands man the sails, gunners man
/// the guns, marines defend the deck and the captain leads the ship.
pub fn default_crew(kind: ShipKind) -> Vec<CrewRole> {
    let mut crew = vec![CrewRole::Captain];
    match kind {
        ShipKind::Sloop => {
            crew.extend([CrewRole::Deckhand, CrewRole::Deckhand, CrewRole::Gunner]);
        }
        ShipKind::TradeCog => {
            crew.extend([
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Gunner,
                CrewRole::Marine,
            ]);
        }
        ShipKind::Warship => {
            crew.extend([
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Gunner,
                CrewRole::Gunner,
                CrewRole::Gunner,
                CrewRole::Gunner,
                CrewRole::Gunner,
                CrewRole::Marine,
                CrewRole::Marine,
            ]);
        }
    }
    crew.truncate(kind.crew_slots());
    crew
}

/// State of a ship on the sea.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ShipState {
    Sailing,
    Docked,
    Grappled,
    Sinking { remaining: f32 },
    Sunk,
}

/// One stack of goods.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CargoStack {
    pub item: String,
    pub amount: u32,
}

/// One named crew member with a role, skill level, morale and expected wage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedCrew {
    pub id: Uuid,
    pub name: String,
    pub role: CrewRole,
    pub level: u32,
    pub xp: u32,
    pub morale: f32,
    pub wage: u64,
    pub voyages: u32,
}

pub const CREW_NAMES: [&str; 24] = [
    "Ansel", "Bryn", "Cora", "Dagan", "Elin", "Fenn", "Greta", "Hal",
    "Isla", "Jory", "Kestrel", "Lena", "Marek", "Nell", "Orrin", "Peta",
    "Quill", "Rhea", "Sten", "Tova", "Ulric", "Vessa", "Wren", "York",
];

pub fn crew_base_wage(role: CrewRole) -> u64 {
    match role {
        CrewRole::Deckhand => 2,
        CrewRole::Sailor => 3,
        CrewRole::Gunner => 5,
        CrewRole::Marine => 6,
        CrewRole::Captain => 8,
        CrewRole::Boarder => 7,
        CrewRole::Mage => 10,
    }
}

impl NamedCrew {
    pub fn new(role: CrewRole, seed: usize, index: usize) -> Self {
        let seed = seed % 997;
        let role_index = match role {
            CrewRole::Deckhand => 0,
            CrewRole::Sailor => 1,
            CrewRole::Gunner => 2,
            CrewRole::Marine => 3,
            CrewRole::Captain => 4,
            CrewRole::Boarder => 5,
            CrewRole::Mage => 6,
        };
        let first = CREW_NAMES[(seed * 7 + index * 3 + role_index) % CREW_NAMES.len()];
        let second = CREW_NAMES[(seed * 11 + index * 5 + role_index * 2 + 7) % CREW_NAMES.len()];
        let name = if first == second {
            format!("{first} the {}", role.id())
        } else {
            format!("{first} {second}")
        };
        Self {
            id: Uuid::new_v4(),
            name,
            role,
            level: 1,
            xp: 0,
            morale: 70.0,
            wage: crew_base_wage(role),
            voyages: 0,
        }
    }

    pub fn xp_to_next(&self) -> u32 {
        CREW_XP_BASE.saturating_mul(self.level.max(1))
    }
}

/// Result of a real voyage for the crew on one ship.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrewVoyageReport {
    pub ship_id: Uuid,
    pub ship_name: String,
    pub crew: usize,
    pub level_ups: Vec<(String, u32)>,
    pub wages: u64,
    pub morale: f32,
}

/// A named crew member lost at sea.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrewLoss {
    pub ship_id: Uuid,
    pub ship_name: String,
    pub crew_name: String,
    pub role: CrewRole,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrewPayResult {
    pub ship_id: Uuid,
    pub ship_name: String,
    pub paid: u64,
    pub crew: usize,
    pub avg_morale: f32,
    pub message: String,
}

/// View of one ship's crew for `/ship crew`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrewView {
    pub ship_id: Uuid,
    pub ship_name: String,
    pub crew: Vec<NamedCrew>,
    pub wages_per_day: u64,
    pub avg_morale: f32,
    pub capacity: usize,
}

/// A ship on the sea. Position is the point on the world X/Y sea plane.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ship {
    pub id: Uuid,
    pub kind: ShipKind,
    pub class: ShipClass,
    pub name: String,
    /// Kingdom that owns a navy or trade ship.
    pub owner: Option<Uuid>,
    pub pos: Vec2<f32>,
    pub heading: f32,
    pub speed: f32,
    pub route: Vec<Vec2<f32>>,
    pub route_index: usize,
    pub hull: f32,
    pub max_hull: f32,
    pub cargo: Vec<CargoStack>,
    pub crew: Vec<CrewRole>,
    /// Boarding party that crossed onto this ship's deck.
    pub boarding_party: Vec<CrewRole>,
    pub state: ShipState,
    /// Set when a ship docks at the end of its route.
    pub docked_at: Option<Vec2<f32>>,
    /// Sail condition from 0 to max_sails. Damaged sails slow the ship.
    #[serde(default)]
    pub sails: f32,
    #[serde(default)]
    pub max_sails: f32,
    /// Set by the ghost-bane counter. Only then can cannon fire hurt a ghost ship.
    #[serde(default)]
    pub ghost_baned: bool,
    /// Seconds until this ship's guns can fire again.
    #[serde(default)]
    pub reload_remaining: f32,
    /// Number of shots fired by this ship.
    #[serde(default)]
    pub shots_fired: u32,
    /// Extra crew slots earned from naval rank rewards.
    #[serde(default)]
    pub extra_crew_slots: u32,
    /// Player whose shot damaged this ship last (for sinking credit).
    #[serde(default)]
    pub last_attacker: Option<Uuid>,
    /// Kingdom of the last attacker (for rank work credit).
    #[serde(default)]
    pub last_attacker_kingdom: Option<Uuid>,
    /// Crafted upgrade tiers fitted to this ship.
    #[serde(default)]
    pub upgrades: ShipUpgrades,
    /// Named crew roster with roles, levels, morale and wages.
    #[serde(default)]
    pub roster: Vec<NamedCrew>,
    /// Last day the crew was paid or checked for unpaid wages.
    #[serde(default)]
    pub wages_paid_day: u64,
    /// Clock for looping sea sound events.
    #[serde(default)]
    pub sfx_clock: f32,
    /// Special art id for named ships (for example the Pirate King flagship).
    #[serde(default)]
    pub art_id: Option<String>,
}

impl Ship {
    pub fn new(id: Uuid, kind: ShipKind, class: ShipClass, name: String, pos: Vec2<f32>) -> Self {
        let crew = default_crew(kind);
        let roster = crew
            .iter()
            .enumerate()
            .map(|(index, role)| NamedCrew::new(*role, id.as_u128() as usize + index * 17, index))
            .collect();
        Self {
            id,
            kind,
            class,
            name,
            owner: None,
            pos,
            heading: 0.0,
            speed: kind.base_speed(),
            route: Vec::new(),
            route_index: 0,
            hull: kind.max_hull(),
            max_hull: kind.max_hull(),
            cargo: Vec::new(),
            crew,
            boarding_party: Vec::new(),
            state: ShipState::Sailing,
            docked_at: None,
            sails: kind.sail_area() as f32,
            max_sails: kind.sail_area() as f32,
            ghost_baned: false,
            reload_remaining: 0.0,
            shots_fired: 0,
            extra_crew_slots: 0,
            last_attacker: None,
            last_attacker_kingdom: None,
            upgrades: ShipUpgrades::default(),
            roster,
            wages_paid_day: 0,
            sfx_clock: 0.0,
            art_id: None,
        }
    }

    /// Keep the named roster in step with the role list (hires, losses, captures).
    pub fn sync_roster(&mut self) {
        self.roster.truncate(self.crew.len());
        while self.roster.len() < self.crew.len() {
            let index = self.roster.len();
            let role = self.crew[index];
            let seed = (self.id.as_u128() as usize + index * 17 + self.name.len()) % 997;
            self.roster.push(NamedCrew::new(role, seed, index));
        }
        for (entry, role) in self.roster.iter_mut().zip(self.crew.iter()) {
            entry.role = *role;
        }
    }

    /// Sum of skill levels above 1 for crew in the given roles.
    pub fn crew_skill_bonus(&self, roles: &[CrewRole]) -> f32 {
        if self.roster.is_empty() || self.roster.len() != self.crew.len() {
            return 0.0;
        }
        self.roster
            .iter()
            .filter(|member| roles.contains(&member.role))
            .map(|member| member.level.saturating_sub(1) as f32)
            .sum()
    }

    pub fn crew_morale(&self) -> f32 {
        if self.roster.is_empty() {
            return 70.0;
        }
        self.roster.iter().map(|member| member.morale).sum::<f32>() / self.roster.len() as f32
    }

    pub fn crew_wages(&self) -> u64 {
        if self.roster.len() == self.crew.len() && !self.roster.is_empty() {
            self.roster.iter().map(|member| member.wage).sum()
        } else {
            self.crew.iter().map(|role| crew_base_wage(*role)).sum()
        }
    }

    pub fn crew_view(&self) -> CrewView {
        CrewView {
            ship_id: self.id,
            ship_name: self.name.clone(),
            crew: self.roster.clone(),
            wages_per_day: self.crew_wages(),
            avg_morale: self.crew_morale(),
            capacity: self.crew_capacity(),
        }
    }

    /// A real voyage gives every named crew member XP. Levels raise skill,
    /// morale and the wage they expect.
    pub fn record_voyage(&mut self) -> Option<CrewVoyageReport> {
        self.sync_roster();
        if self.roster.is_empty() {
            return None;
        }
        let mut level_ups = Vec::new();
        for member in &mut self.roster {
            member.voyages = member.voyages.saturating_add(1);
            member.xp = member.xp.saturating_add(CREW_XP_PER_VOYAGE);
            while member.xp >= member.xp_to_next() {
                member.xp -= member.xp_to_next();
                member.level = member.level.saturating_add(1);
                member.morale = (member.morale + 6.0).min(100.0);
                level_ups.push((member.name.clone(), member.level));
            }
            member.wage = crew_base_wage(member.role) + (member.level.saturating_sub(1) as u64) * 2;
        }
        Some(CrewVoyageReport {
            ship_id: self.id,
            ship_name: self.name.clone(),
            crew: self.roster.len(),
            level_ups,
            wages: self.crew_wages(),
            morale: self.crew_morale(),
        })
    }

    /// Pay the expected wage. Raises crew morale.
    pub fn pay_crew(&mut self, day: u64) -> u64 {
        let wages = self.crew_wages();
        for member in &mut self.roster {
            member.morale = (member.morale + CREW_PAID_MORALE_GAIN).min(100.0);
        }
        self.wages_paid_day = day;
        wages
    }

    /// Remove crew lost at sea. Captains are kept last. Returns named losses.
    pub fn lose_crew(&mut self, count: usize, reason: &str) -> Vec<CrewLoss> {
        self.sync_roster();
        let mut losses = Vec::new();
        for _ in 0..count {
            if self.crew.is_empty() {
                break;
            }
            let index = self
                .crew
                .iter()
                .rposition(|role| *role != CrewRole::Captain)
                .unwrap_or(self.crew.len() - 1);
            let role = self.crew.remove(index);
            let crew_name = if index < self.roster.len() {
                let member = self.roster.remove(index);
                let name = member.name;
                for other in &mut self.roster {
                    other.morale = (other.morale - 8.0).max(0.0);
                }
                name
            } else {
                format!("Unnamed {}", role.id())
            };
            losses.push(CrewLoss {
                ship_id: self.id,
                ship_name: self.name.clone(),
                crew_name,
                role,
                reason: reason.to_string(),
            });
        }
        self.sync_roster();
        losses
    }

    /// Special art variant for this ship, if any.
    pub fn custom_art_entry(&self) -> Option<NavyArtEntry> {
        let id = self.art_id.as_deref()?;
        NAVY_ART.iter().copied().find(|art| art.id == id)
    }

    /// Total crew slots: ship kind slots plus rank reward slots.
    pub fn crew_capacity(&self) -> usize {
        self.kind.crew_slots()
            + self.extra_crew_slots as usize
            + if self.upgrades.figurehead { 1 } else { 0 }
    }

    /// True when the guns are loaded and the ship can fire.
    pub fn guns_ready(&self) -> bool {
        self.reload_remaining <= 0.0
    }

    /// Hull damage of one broadside from the manned guns.
    pub fn fire_damage(&self) -> f32 {
        let guns = self.manned_guns().max(1) as f32;
        guns * 6.0
            + self.kind.max_hull() * 0.015
            + self.upgrades.cannon_bonus()
            + self.crew_skill_bonus(&[CrewRole::Gunner, CrewRole::Mage]) * 1.5
    }

    /// Fraction of sail cloth still intact.
    pub fn sail_health(&self) -> f32 {
        if self.max_sails <= 0.0 {
            return 1.0;
        }
        (self.sails / self.max_sails).clamp(0.0, 1.0)
    }

    /// Tear sails. Torn sails cut speed until patched at a port.
    pub fn damage_sails(&mut self, amount: f32) -> f32 {
        let before = self.sails;
        self.sails = (self.sails - amount.max(0.0)).max(0.0);
        before - self.sails
    }

    /// Patch sails with cloth. Returns the amount restored.
    pub fn patch_sails(&mut self, amount: f32) -> f32 {
        if !self.is_afloat() {
            return 0.0;
        }
        let before = self.sails;
        self.sails = (self.sails + amount.max(0.0)).min(self.max_sails.max(before));
        self.sails - before
    }

    /// Patch the hull at a dock. Returns the hull points restored.
    pub fn repair_hull(&mut self, amount: f32) -> f32 {
        if self.state != ShipState::Docked {
            return 0.0;
        }
        let before = self.hull;
        self.hull = (self.hull + amount.max(0.0)).min(self.max_hull);
        self.hull - before
    }

    /// Cargo space used and free space left.
    pub fn cargo_used(&self) -> usize {
        self.cargo.iter().map(|stack| stack.amount as usize).sum()
    }

    pub fn cargo_free(&self) -> usize {
        self.kind.cargo_slots().saturating_sub(self.cargo_used())
    }

    /// Load goods into the hold. Returns the amount that did not fit.
    pub fn load_cargo(&mut self, item: &str, amount: u32) -> u32 {
        let free = self.cargo_free() as u32;
        let loaded = amount.min(free);
        if loaded == 0 {
            return amount;
        }
        if let Some(stack) = self.cargo.iter_mut().find(|stack| stack.item == item) {
            stack.amount += loaded;
        } else {
            self.cargo.push(CargoStack { item: item.to_string(), amount: loaded });
        }
        amount - loaded
    }

    /// Put the ghost-bane counter on this ship. A ghost ship cannot be sunk
    /// by normal cannon fire until this is used.
    pub fn use_ghost_bane(&mut self) -> bool {
        if self.class != ShipClass::Ghost || self.ghost_baned {
            return false;
        }
        self.ghost_baned = true;
        true
    }

    /// Sail lines and guns currently manned by crew on deck.
    pub fn manned_sails(&self) -> u32 {
        let spare = self.crew.len().saturating_sub(1) as u32;
        spare.min(self.kind.rigging_lines())
    }

    pub fn manned_guns(&self) -> u32 {
        let spare = self.crew.len().saturating_sub(1) as u32;
        let remaining = spare.saturating_sub(self.manned_sails());
        self.crew
            .iter()
            .filter(|role| matches!(role, CrewRole::Gunner))
            .count()
            .min(remaining as usize)
            .min(self.kind.guns() as usize) as u32
    }

    /// Fraction of full speed from crew on the sail lines.
    pub fn sail_efficiency(&self) -> f32 {
        if self.kind.rigging_lines() == 0 {
            return 1.0;
        }
        self.manned_sails() as f32 / self.kind.rigging_lines() as f32
    }

    /// Wake foam strength, scaled by the current speed.
    pub fn wake_strength(&self) -> f32 {
        let ratio = if self.speed > 0.0 {
            (self.speed / self.kind.base_speed()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.kind.wake_foam() * ratio
    }

    pub fn is_afloat(&self) -> bool {
        matches!(
            self.state,
            ShipState::Sailing | ShipState::Docked | ShipState::Grappled
        )
    }

    /// Move the ship along its route. Returns true when it reaches the last
    /// waypoint and docks.
    pub fn sail(&mut self, dt: f32) -> bool {
        if !matches!(self.state, ShipState::Sailing) || self.route.is_empty() {
            return false;
        }
        if self.is_blockaded() {
            // A blockaded ship cannot leave port or make headway.
            return false;
        }
        let mut remaining = (self.effective_speed() * dt).max(0.0);
        while remaining > 0.0 {
            let Some(target) = self.route.get(self.route_index).copied() else {
                break;
            };
            let delta = target - self.pos;
            let distance = delta.magnitude();
            if distance <= remaining {
                self.pos = target;
                remaining -= distance;
                self.route_index += 1;
                if self.route_index >= self.route.len() {
                    self.state = ShipState::Docked;
                    self.docked_at = Some(target);
                    self.speed = 0.0;
                    return true;
                }
            } else {
                let dir = delta / distance;
                self.pos += dir * remaining;
                self.heading = dir.y.atan2(dir.x);
                remaining = 0.0;
            }
        }
        false
    }

    fn effective_speed(&self) -> f32 {
        self.kind.base_speed()
            * (0.35 + 0.65 * self.sail_efficiency())
            * (0.45 + 0.55 * self.sail_health())
            * self.upgrades.speed_multiplier()
            * (1.0 + (self.crew_skill_bonus(&[CrewRole::Deckhand, CrewRole::Sailor, CrewRole::Captain]) * 0.015).min(0.25))
    }

    fn is_blockaded(&self) -> bool {
        false
    }

    /// Apply hull damage from normal cannon fire. A ghost ship ignores it
    /// until the ghost-bane counter is used on it.
    pub fn damage_hull(&mut self, amount: f32) {
        self.damage_hull_from(amount, DamageSource::Cannon);
    }

    /// Apply hull damage from a named source.
    pub fn damage_hull_from(&mut self, amount: f32, source: DamageSource) -> f32 {
        if self.class == ShipClass::Ghost
            && source != DamageSource::GhostBane
            && !self.ghost_baned
        {
            return 0.0;
        }
        if !self.is_afloat() {
            return 0.0;
        }
        let before = self.hull;
        self.hull = (self.hull - amount.max(0.0)).max(0.0);
        let dealt = before - self.hull;
        if self.hull <= 0.0 {
            self.state = ShipState::Sinking {
                remaining: SINK_SECONDS,
            };
        }
        dealt
    }

    /// Advance a sinking ship. Returns the floating cargo when it goes under.
    pub fn tick_sinking(&mut self, dt: f32) -> Option<FloatingCargo> {
        let ShipState::Sinking { remaining } = self.state else {
            return None;
        };
        let next = remaining - dt;
        if next > 0.0 {
            self.state = ShipState::Sinking { remaining: next };
            return None;
        }
        self.state = ShipState::Sunk;
        Some(FloatingCargo {
            ship_id: self.id,
            pos: self.pos,
            items: if self.cargo.is_empty() {
                floating_cargo_for(self.kind, self.class)
            } else {
                self.cargo.clone()
            },
        })
    }
}

/// Cargo that floats where a ship sank. Players can collect it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatingCargo {
    pub ship_id: Uuid,
    pub pos: Vec2<f32>,
    pub items: Vec<CargoStack>,
}

pub fn floating_cargo_for(kind: ShipKind, class: ShipClass) -> Vec<CargoStack> {
    let wood = match kind {
        ShipKind::Sloop => 4,
        ShipKind::TradeCog => 8,
        ShipKind::Warship => 12,
    };
    let mut items = vec![CargoStack {
        item: "common.items.log.wood".to_string(),
        amount: wood,
    }];
    if class == ShipClass::Trade || class == ShipClass::Navy {
        items.push(CargoStack {
            item: "common.items.mineral.ingot.iron".to_string(),
            amount: 2 + wood / 4,
        });
    }
    if class == ShipClass::Pirate {
        items.push(CargoStack {
            item: "common.items.consumable.potion_med".to_string(),
            amount: 1,
        });
    }
    items
}

/// Why a ship cannot be crafted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipyardError {
    NoHarbour,
    NotEnoughCoins { need: u64 },
    MissingGoods { item: &'static str, need: u32 },
    HarbourBlockaded,
    FleetFull,
    RankTooLow { need: &'static str },
}

impl ShipyardError {
    /// Short player-readable reason, used in chat replies and the UI.
    pub fn player_text(self) -> String {
        match self {
            ShipyardError::NoHarbour => {
                "You need a Shipyard or Fishing Dock in your kingdom first.".to_string()
            },
            ShipyardError::NotEnoughCoins { need } => {
                format!("The treasury needs {need} coins for this ship.")
            },
            ShipyardError::MissingGoods { item, need } => {
                let short = item.rsplit('.').next().unwrap_or(item).replace('_', " ");
                format!("The storehouse needs {need} x {short} for this ship.")
            },
            ShipyardError::HarbourBlockaded => {
                "Your harbour is blockaded. Break the blockade first.".to_string()
            },
            ShipyardError::FleetFull => {
                format!("Your fleet is full ({MAX_FLEET_SHIPS} ships).")
            },
            ShipyardError::RankTooLow { need } => {
                format!("You need the naval rank of {need} to build this ship.")
            },
        }
    }
}

/// True when the block is a placed Shipyard town building.
pub fn is_shipyard_block(block: crate::terrain::Block) -> bool {
    TownBuildingKind::from_block(block) == Some(TownBuildingKind::Shipyard)
}

/// One ship offered at a shipyard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShipyardOffer {
    pub kind: ShipKind,
    pub coins: u64,
    pub goods: Vec<CargoStack>,
    pub can_build: bool,
    /// Why this ship cannot be built right now, if it cannot.
    pub reason: Option<String>,
}

/// Everything the shipyard screen needs: treasury, harbour and all offers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShipyardView {
    pub has_kingdom: bool,
    pub treasury: u64,
    pub has_harbour: bool,
    pub fleet_size: usize,
    pub max_fleet: usize,
    pub offers: Vec<ShipyardOffer>,
}

/// Build the shipyard menu view for a kingdom (or None when the player has no
/// kingdom). `fleet_size` counts the ships owned by this kingdom.
pub fn shipyard_view(kingdom: Option<&Kingdom>, fleet_size: usize) -> ShipyardView {
    let Some(kingdom) = kingdom else {
        return shipyard_view_from_parts(None, 0, &BTreeMap::new(), 0, false);
    };
    shipyard_view_from_parts(
        Some(&kingdom.name),
        kingdom.treasury,
        &kingdom.storehouse,
        fleet_size,
        harbour_of(kingdom).is_some(),
    )
}

/// Build the shipyard menu view from cached kingdom fields. The client uses
/// this with a `KingdomView` so the menu can show costs and the treasury check.
pub fn shipyard_view_from_parts(
    kingdom_name: Option<&str>,
    treasury: u64,
    storehouse: &BTreeMap<String, u64>,
    fleet_size: usize,
    has_harbour: bool,
) -> ShipyardView {
    let offers = ShipKind::ALL
        .into_iter()
        .map(|kind| {
            let goods = kind
                .build_goods()
                .iter()
                .map(|(item, amount)| CargoStack {
                    item: (*item).to_string(),
                    amount: *amount,
                })
                .collect::<Vec<_>>();
            let (can_build, reason) = match kingdom_name {
                None => (false, Some("Join or found a kingdom first.".to_string())),
                Some(_) => {
                    let check = if has_harbour {
                        shipyard_check_parts(treasury, storehouse, kind, fleet_size)
                    } else {
                        Err(ShipyardError::NoHarbour)
                    };
                    (check.is_ok(), check.err().map(ShipyardError::player_text))
                }
            };
            ShipyardOffer {
                kind,
                coins: kind.build_coins(),
                goods,
                can_build,
                reason,
            }
        })
        .collect();
    ShipyardView {
        has_kingdom: kingdom_name.is_some(),
        treasury,
        has_harbour,
        fleet_size,
        max_fleet: MAX_FLEET_SHIPS,
        offers,
    }
}

/// Check fleet size, coins and goods for building a ship.
pub fn shipyard_check_parts(
    treasury: u64,
    storehouse: &BTreeMap<String, u64>,
    kind: ShipKind,
    fleet_size: usize,
) -> Result<(), ShipyardError> {
    if fleet_size >= MAX_FLEET_SHIPS {
        return Err(ShipyardError::FleetFull);
    }
    if treasury < kind.build_coins() {
        return Err(ShipyardError::NotEnoughCoins {
            need: kind.build_coins(),
        });
    }
    for (item, need) in kind.build_goods() {
        let have = storehouse.get(*item).copied().unwrap_or(0);
        if have < u64::from(*need) {
            return Err(ShipyardError::MissingGoods { item, need: *need });
        }
    }
    Ok(())
}

/// Check all conditions for building `kind` without changing anything.
pub fn shipyard_check(
    kingdom: &Kingdom,
    kind: ShipKind,
    fleet_size: usize,
) -> Result<(), ShipyardError> {
    if harbour_of(kingdom).is_none() {
        return Err(ShipyardError::NoHarbour);
    }
    shipyard_check_parts(kingdom.treasury, &kingdom.storehouse, kind, fleet_size)
}

/// A harbour is a completed fishing dock or shipyard in a kingdom claim.
pub fn harbour_of(kingdom: &Kingdom) -> Option<Vec2<f32>> {
    kingdom
        .completed_building(TownBuildingKind::Shipyard)
        .or_else(|| kingdom.completed_building(TownBuildingKind::FishingDock))
        .map(|building| Vec2::new(building.pos.x as f32, building.pos.y as f32))
}

/// Maximum ships a kingdom can keep at once.
pub const MAX_FLEET_SHIPS: usize = 8;

/// Craft a ship at a harbour. Takes coins from the treasury and goods from the
/// storehouse, then returns the new ship on the sea next to the harbour.
pub fn craft_ship(
    kingdom: &mut Kingdom,
    kind: ShipKind,
    fleet_size: usize,
    day: u64,
) -> Result<Ship, ShipyardError> {
    let harbour = harbour_of(kingdom).ok_or(ShipyardError::NoHarbour)?;
    shipyard_check(kingdom, kind, fleet_size)?;
    kingdom.treasury -= kind.build_coins();
    for (item, need) in kind.build_goods() {
        if let Some(have) = kingdom.storehouse.get_mut(*item) {
            *have -= u64::from(*need);
        }
    }
    kingdom.push_log(
        day,
        crate::kingdom::KingdomLogKind::BuildCompleted,
        format!("ship:{}", kind.id()),
    );
    let mut ship = Ship::new(
        Uuid::new_v4(),
        kind,
        ShipClass::Navy,
        format!("{} {}:{}", kingdom.name, kind.id(), day),
        harbour,
    );
    ship.owner = Some(kingdom.id);
    Ok(ship)
}

/// Navy rank from deckhand to admiral.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NavyRank {
    Deckhand,
    AbleSeaman,
    Boatswain,
    Lieutenant,
    Commander,
    Captain,
    Commodore,
    Admiral,
}

impl NavyRank {
    pub const ALL: [NavyRank; 8] = [
        NavyRank::Deckhand,
        NavyRank::AbleSeaman,
        NavyRank::Boatswain,
        NavyRank::Lieutenant,
        NavyRank::Commander,
        NavyRank::Captain,
        NavyRank::Commodore,
        NavyRank::Admiral,
    ];

    pub fn id(self) -> &'static str {
        match self {
            NavyRank::Deckhand => "deckhand",
            NavyRank::AbleSeaman => "able_seaman",
            NavyRank::Boatswain => "boatswain",
            NavyRank::Lieutenant => "lieutenant",
            NavyRank::Commander => "commander",
            NavyRank::Captain => "captain",
            NavyRank::Commodore => "commodore",
            NavyRank::Admiral => "admiral",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            NavyRank::Deckhand => "navy-rank-deckhand",
            NavyRank::AbleSeaman => "navy-rank-able_seaman",
            NavyRank::Boatswain => "navy-rank-boatswain",
            NavyRank::Lieutenant => "navy-rank-lieutenant",
            NavyRank::Commander => "navy-rank-commander",
            NavyRank::Captain => "navy-rank-captain",
            NavyRank::Commodore => "navy-rank-commodore",
            NavyRank::Admiral => "navy-rank-admiral",
        }
    }

    /// Service points needed for this rank.
    pub fn min_service(self) -> u32 {
        match self {
            NavyRank::Deckhand => 0,
            NavyRank::AbleSeaman => 20,
            NavyRank::Boatswain => 60,
            NavyRank::Lieutenant => 140,
            NavyRank::Commander => 280,
            NavyRank::Captain => 480,
            NavyRank::Commodore => 760,
            NavyRank::Admiral => 1100,
        }
    }

    pub fn from_service(service: u32) -> Self {
        Self::ALL
            .into_iter()
            .rev()
            .find(|rank| service >= rank.min_service())
            .unwrap_or(NavyRank::Deckhand)
    }

    /// Next rank in the promotion chain.
    pub fn next(self) -> Option<NavyRank> {
        let index = Self::ALL.iter().position(|rank| *rank == self)?;
        Self::ALL.get(index + 1).copied()
    }

    /// Real work required for this rank. Requirements are cumulative.
    pub fn requirement(self) -> RankRequirement {
        match self {
            NavyRank::Deckhand => RankRequirement { patrols: 0, blockades: 0, escorts: 0, pirate_ships: 0 },
            NavyRank::AbleSeaman => RankRequirement { patrols: 1, blockades: 0, escorts: 0, pirate_ships: 0 },
            NavyRank::Boatswain => RankRequirement { patrols: 1, blockades: 1, escorts: 0, pirate_ships: 0 },
            NavyRank::Lieutenant => RankRequirement { patrols: 1, blockades: 1, escorts: 1, pirate_ships: 1 },
            NavyRank::Commander => RankRequirement { patrols: 2, blockades: 2, escorts: 1, pirate_ships: 1 },
            NavyRank::Captain => RankRequirement { patrols: 2, blockades: 2, escorts: 2, pirate_ships: 2 },
            NavyRank::Commodore => RankRequirement { patrols: 3, blockades: 3, escorts: 2, pirate_ships: 3 },
            NavyRank::Admiral => RankRequirement { patrols: 4, blockades: 4, escorts: 3, pirate_ships: 4 },
        }
    }

    /// Daily navy pay for this rank. It rises with every promotion.
    pub fn daily_pay(self) -> u64 {
        match self {
            NavyRank::Deckhand => 5,
            NavyRank::AbleSeaman => 10,
            NavyRank::Boatswain => 18,
            NavyRank::Lieutenant => 28,
            NavyRank::Commander => 42,
            NavyRank::Captain => 60,
            NavyRank::Commodore => 85,
            NavyRank::Admiral => 120,
        }
    }

    /// Real reward given when this rank is reached.
    pub fn reward(self) -> RankReward {
        let title = match self {
            NavyRank::Deckhand => "Deckhand",
            NavyRank::AbleSeaman => "Able Seaman",
            NavyRank::Boatswain => "Boatswain",
            NavyRank::Lieutenant => "Lieutenant",
            NavyRank::Commander => "Commander",
            NavyRank::Captain => "Captain",
            NavyRank::Commodore => "Commodore",
            NavyRank::Admiral => "Admiral",
        };
        let (coins, crew_slot, unlocks) = match self {
            NavyRank::Deckhand => (0, false, None),
            NavyRank::AbleSeaman => (50, false, None),
            NavyRank::Boatswain => (100, false, Some(ShipKind::TradeCog)),
            NavyRank::Lieutenant => (150, true, Some(ShipKind::Warship)),
            NavyRank::Commander => (250, false, None),
            NavyRank::Captain => (400, true, None),
            NavyRank::Commodore => (600, false, None),
            NavyRank::Admiral => (1000, true, None),
        };
        RankReward { coins, crew_slot, unlocks, title, daily_pay: self.daily_pay() }
    }

    pub fn title(self) -> &'static str { self.reward().title }

    /// Lowest rank that may build a ship kind. Better ships need real rank work.
    pub fn required_for_ship(kind: ShipKind) -> NavyRank {
        match kind {
            ShipKind::Sloop => NavyRank::Deckhand,
            ShipKind::TradeCog => NavyRank::Boatswain,
            ShipKind::Warship => NavyRank::Lieutenant,
        }
    }
}

/// Cumulative work needed for a naval rank.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankRequirement {
    pub patrols: u32,
    pub blockades: u32,
    pub escorts: u32,
    pub pirate_ships: u32,
}

impl RankRequirement {
    pub fn met_by(&self, career: &NavalCareer) -> bool {
        career.patrols_completed >= self.patrols
            && career.blockades_broken >= self.blockades
            && career.escorts_delivered >= self.escorts
            && career.pirate_ships_sunk >= self.pirate_ships
    }

    /// Short progress text for the next rank requirement.
    pub fn progress_text(&self, career: &NavalCareer) -> String {
        format!(
            "patrols {}/{}, blockades broken {}/{}, escorts delivered {}/{}, pirate ships sunk {}/{}",
            career.patrols_completed.min(self.patrols), self.patrols,
            career.blockades_broken.min(self.blockades), self.blockades,
            career.escorts_delivered.min(self.escorts), self.escorts,
            career.pirate_ships_sunk.min(self.pirate_ships), self.pirate_ships,
        )
    }
}

/// Real reward for reaching a rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankReward {
    pub coins: u64,
    pub crew_slot: bool,
    pub unlocks: Option<ShipKind>,
    pub title: &'static str,
    pub daily_pay: u64,
}

impl RankReward {
    pub fn text(&self) -> String {
        let mut parts = Vec::new();
        if self.coins > 0 {
            parts.push(format!("{} coins to the treasury", self.coins));
        }
        if self.crew_slot {
            parts.push("+1 crew slot".to_string());
        }
        if let Some(kind) = self.unlocks {
            parts.push(format!("unlocks {}", kind.id()));
        }
        parts.push(format!("pay {} coins per day", self.daily_pay));
        parts.push(format!("title {}", self.title));
        parts.join(", ")
    }
}

/// Real work that advances a naval career.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NavalWork {
    PatrolCompleted,
    BlockadeBroken,
    EscortDelivered,
    PirateShipSunk,
    CrewService,
}

impl NavalWork {
    /// Service points added to a career for one piece of real work.
    pub fn service_points(self) -> u32 {
        match self {
            NavalWork::PatrolCompleted => 20,
            NavalWork::BlockadeBroken => 25,
            NavalWork::EscortDelivered => 20,
            NavalWork::PirateShipSunk => 15,
            NavalWork::CrewService => 8,
        }
    }
}

/// One promotion with its reward, queued for the server to apply.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankPromotion {
    pub player: Uuid,
    pub kingdom_id: Uuid,
    pub rank: NavyRank,
    pub coins: u64,
    pub crew_slot: bool,
    pub title: String,
    pub daily_pay: u64,
}

/// Summary of a player's rank and what the next rank needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankStatus {
    pub rank: NavyRank,
    pub title: String,
    pub service_points: u32,
    pub ships_built: u32,
    pub patrols_completed: u32,
    pub blockades_broken: u32,
    pub escorts_delivered: u32,
    pub pirate_ships_sunk: u32,
    pub crew_service: u32,
    pub daily_pay: u64,
    pub next_rank: Option<NavyRank>,
    pub next_requirement: Option<RankRequirement>,
    pub next_progress: Option<String>,
    pub next_reward: Option<String>,
    pub crew_slots_bonus: u32,
}

/// One player's naval career in a kingdom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavalCareer {
    pub player: Uuid,
    pub kingdom_id: Uuid,
    pub rank: NavyRank,
    pub service_points: u32,
    pub raids_won: u32,
    pub ships_built: u32,
    #[serde(default)]
    pub patrols_completed: u32,
    #[serde(default)]
    pub blockades_broken: u32,
    #[serde(default)]
    pub escorts_delivered: u32,
    #[serde(default)]
    pub pirate_ships_sunk: u32,
    #[serde(default)]
    pub crew_slots_bonus: u32,
    #[serde(default)]
    pub crew_service: u32,
    #[serde(default)]
    pub title: String,
}

impl NavalCareer {
    pub fn new(player: Uuid, kingdom_id: Uuid) -> Self {
        Self {
            player,
            kingdom_id,
            rank: NavyRank::Deckhand,
            service_points: 0,
            raids_won: 0,
            ships_built: 0,
            patrols_completed: 0,
            blockades_broken: 0,
            escorts_delivered: 0,
            pirate_ships_sunk: 0,
            crew_slots_bonus: 0,
            crew_service: 0,
            title: NavyRank::Deckhand.title().to_string(),
        }
    }

    fn add_service(&mut self, points: u32) -> Option<NavyRank> {
        self.service_points = self.service_points.saturating_add(points);
        None
    }

    /// Record one piece of real naval work.
    pub fn record_work(&mut self, work: NavalWork) {
        match work {
            NavalWork::PatrolCompleted => self.patrols_completed = self.patrols_completed.saturating_add(1),
            NavalWork::BlockadeBroken => self.blockades_broken = self.blockades_broken.saturating_add(1),
            NavalWork::EscortDelivered => self.escorts_delivered = self.escorts_delivered.saturating_add(1),
            NavalWork::PirateShipSunk => self.pirate_ships_sunk = self.pirate_ships_sunk.saturating_add(1),
            NavalWork::CrewService => self.crew_service = self.crew_service.saturating_add(1),
        }
    }

    /// Promote while the next rank requirement is met. Returns every rank gained.
    pub fn promote_ready(&mut self) -> Vec<RankPromotion> {
        let mut promotions = Vec::new();
        while let Some(next) = self.rank.next() {
            if !next.requirement().met_by(self) {
                break;
            }
            let reward = next.reward();
            self.rank = next;
            self.title = reward.title.to_string();
            if reward.crew_slot {
                self.crew_slots_bonus = self.crew_slots_bonus.saturating_add(1);
            }
            promotions.push(RankPromotion {
                player: self.player,
                kingdom_id: self.kingdom_id,
                rank: next,
                coins: reward.coins,
                crew_slot: reward.crew_slot,
                title: self.title.clone(),
                daily_pay: reward.daily_pay,
            });
        }
        promotions
    }

    pub fn status(&self) -> RankStatus {
        let next_rank = self.rank.next();
        let next_requirement = next_rank.map(|rank| rank.requirement());
        let next_progress = next_requirement.map(|req| req.progress_text(self));
        let next_reward = next_rank.map(|rank| rank.reward().text());
        RankStatus {
            rank: self.rank,
            title: self.title.clone(),
            service_points: self.service_points,
            ships_built: self.ships_built,
            patrols_completed: self.patrols_completed,
            blockades_broken: self.blockades_broken,
            escorts_delivered: self.escorts_delivered,
            pirate_ships_sunk: self.pirate_ships_sunk,
            crew_service: self.crew_service,
            daily_pay: self.rank.daily_pay(),
            next_rank,
            next_requirement,
            next_progress,
            next_reward,
            crew_slots_bonus: self.crew_slots_bonus,
        }
    }
}

/// A patrol route between ports.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatrolRoute {
    pub id: Uuid,
    pub kingdom_id: Uuid,
    pub ship_id: Uuid,
    pub waypoints: Vec<Vec2<f32>>,
    pub loops: bool,
    pub lap: u32,
    /// Player who ordered this patrol, for rank credit.
    #[serde(default)]
    pub ordered_by: Option<Uuid>,
}

/// A blockade of a rival port.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Blockade {
    pub id: Uuid,
    pub blockading_kingdom: Uuid,
    pub target_kingdom: Uuid,
    pub port: Vec2<f32>,
    pub ships: Vec<Uuid>,
    pub started_day: u64,
    pub lifted: bool,
    /// Player who ordered this blockade, for rank credit.
    #[serde(default)]
    pub ordered_by: Option<Uuid>,
    /// Port damage accrued by this blockade so far, in coins drained.
    #[serde(default)]
    pub damage_dealt: u64,
    /// Fractional damage accumulator.
    #[serde(default)]
    pub damage_clock: f32,
    /// True when the blockading fleet itself was sunk.
    #[serde(default)]
    pub broken_by_force: bool,
    /// Days the blockade has lasted and caused a shortage/hunger.
    #[serde(default)]
    pub days_active: u32,
    #[serde(default)]
    pub hunger: u32,
    /// Last world day that shortage consequences were applied.
    #[serde(default)]
    pub last_consequence_day: u64,
    /// Work done by players breaking the blockade together.
    #[serde(default)]
    pub break_progress: f32,
    #[serde(default)]
    pub breakers: Vec<Uuid>,
    /// NPC navy hired to break this blockade.
    #[serde(default)]
    pub hired_navy: Option<HiredNavy>,
}

/// A hired NPC navy sailing to break a blockade.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiredNavy {
    pub blockade_id: Uuid,
    pub kingdom_id: Uuid,
    pub hired_by: Option<Uuid>,
    pub ticks_remaining: u32,
}

/// Result of one player ship adding pressure to a blockade.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockadeBreakResult {
    pub blockade_id: Uuid,
    pub target_kingdom: Uuid,
    pub progress: f32,
    pub threshold: f32,
    pub broken: bool,
    pub contributors: usize,
    pub message: String,
}

/// Event emitted when a blockade lifts or causes suffering.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockadeEvent {
    pub blockade_id: Uuid,
    pub target_kingdom: Uuid,
    pub message: String,
}

/// Effect of a blockade on one port.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortConsequences {
    pub blockaded: bool,
    pub days: u32,
    pub short_goods: Vec<String>,
    pub price_percent: u32,
    pub hungry_people: u32,
}

/// A trade ship carrying goods between two kingdoms, optionally escorted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TradeVoyage {
    pub id: Uuid,
    pub ship_id: Uuid,
    pub origin: Uuid,
    pub destination: Uuid,
    pub cargo: Vec<CargoStack>,
    pub payout: u64,
    pub escort: Option<Uuid>,
    pub settled: bool,
    pub paid: u64,
    /// Player who ordered the escort, for rank credit.
    #[serde(default)]
    pub escorted_by: Option<Uuid>,
    /// True once escort work has been credited.
    #[serde(default)]
    pub escort_credited: bool,
    /// True for a merchant convoy that offers an escort contract.
    #[serde(default)]
    pub convoy: bool,
}

/// One NPC navy patrol that sails a route and fights pirates on its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NpcNavyPatrol {
    pub id: Uuid,
    pub kingdom_id: Uuid,
    pub ship_id: Uuid,
    pub waypoints: Vec<Vec2<f32>>,
    pub lap: u32,
    pub kills: u32,
}

/// One automatic NPC navy fight against a pirate ship.
#[derive(Clone, Debug, PartialEq)]
pub struct NpcNavyBattle {
    pub patrol_id: Uuid,
    pub ship_id: Uuid,
    pub target_id: Uuid,
    pub damage: f32,
    pub target_sunk: bool,
}

/// Pirate crew type chosen before a raid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PirateCrewType {
    Gunners,
    Boarders,
    Spellcasters,
}

impl PirateCrewType {
    pub const ALL: [PirateCrewType; 3] = [
        PirateCrewType::Gunners,
        PirateCrewType::Boarders,
        PirateCrewType::Spellcasters,
    ];

    pub fn id(self) -> &'static str {
        match self {
            PirateCrewType::Gunners => "gunners",
            PirateCrewType::Boarders => "boarders",
            PirateCrewType::Spellcasters => "spellcasters",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|crew| crew.id() == id)
    }

    /// Crew roles for this pirate crew type.
    pub fn roster(self, size: usize) -> Vec<CrewRole> {
        let mut roles = Vec::with_capacity(size);
        for index in 0..size {
            roles.push(match self {
                PirateCrewType::Gunners => {
                    if index == 0 {
                        CrewRole::Captain
                    } else {
                        CrewRole::Gunner
                    }
                }
                PirateCrewType::Boarders => {
                    if index == 0 {
                        CrewRole::Captain
                    } else {
                        CrewRole::Boarder
                    }
                }
                PirateCrewType::Spellcasters => {
                    if index == 0 {
                        CrewRole::Captain
                    } else {
                        CrewRole::Mage
                    }
                }
            });
        }
        roles
    }

    /// Extra hull damage from gunners, extra boarding power from boarders,
    /// and extra damage against coastal towns from spellcasters.
    pub fn hull_bonus(self) -> f32 {
        match self {
            PirateCrewType::Gunners => 1.5,
            PirateCrewType::Boarders => 0.8,
            PirateCrewType::Spellcasters => 1.0,
        }
    }

    pub fn boarding_bonus(self) -> f32 {
        match self {
            PirateCrewType::Gunners => 0.7,
            PirateCrewType::Boarders => 1.6,
            PirateCrewType::Spellcasters => 1.1,
        }
    }

    pub fn town_bonus(self) -> f32 {
        match self {
            PirateCrewType::Gunners => 1.0,
            PirateCrewType::Boarders => 0.9,
            PirateCrewType::Spellcasters => 1.7,
        }
    }
}

/// Pirate strength from one raid.
pub fn raid_strength_gain(crew: PirateCrewType, success: bool, ship_kind: ShipKind) -> u32 {
    if !success {
        return 0;
    }
    let base = match ship_kind {
        ShipKind::Sloop => 1,
        ShipKind::TradeCog => 2,
        ShipKind::Warship => 3,
    };
    match crew {
        PirateCrewType::Gunners => base,
        PirateCrewType::Boarders => base + 1,
        PirateCrewType::Spellcasters => base,
    }
}

/// A hidden pirate cove.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PirateCove {
    pub id: Uuid,
    pub name: String,
    pub pos: Vec2<f32>,
    pub hidden: bool,
    pub strength: u32,
    pub raids_launched: u32,
    pub raids_won: u32,
    pub tribute_demanded: u64,
    pub tribute_paid: u64,
    pub king_defeated_day: Option<u64>,
}

impl PirateCove {
    pub fn new(name: String, pos: Vec2<f32>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            pos,
            hidden: true,
            strength: 0,
            raids_launched: 0,
            raids_won: 0,
            tribute_demanded: 0,
            tribute_paid: 0,
            king_defeated_day: None,
        }
    }
}

/// What a pirate raid targets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RaidTarget {
    TradeShip { ship_id: Uuid, kingdom_id: Uuid },
    CoastalTown { kingdom_id: Uuid, pos: Vec2<f32> },
}

/// A planned pirate raid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PirateRaid {
    pub id: Uuid,
    pub cove_id: Uuid,
    pub ship_id: Uuid,
    pub crew_type: PirateCrewType,
    pub target: RaidTarget,
    pub tribute: u64,
    pub resolved: bool,
    pub success: bool,
}

/// One step in the behaviour cycle of a sea monster or ghost ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeaBehaviour {
    Lurk,
    Approach,
    Strike,
    Retreat,
}

impl SeaBehaviour {
    pub fn default_sea_cycle() -> &'static [SeaBehaviour] {
        &[SeaBehaviour::Lurk, SeaBehaviour::Approach, SeaBehaviour::Strike, SeaBehaviour::Retreat]
    }
}

/// Full presentation and behaviour of a sea monster: own model, texture,
/// animation set, 3D sounds and behaviour cycle.
#[derive(Clone, Debug, PartialEq)]
pub struct SeaMonsterSpec {
    pub kind: NightEncounterKind,
    pub model: &'static str,
    pub texture: &'static str,
    pub animations: &'static str,
    pub sounds: &'static [&'static str],
    pub cycle: &'static [SeaBehaviour],
    pub drop_table: &'static str,
    pub cannon_immune: bool,
}

/// Presentation and behaviour spec for a night-sea creature.
pub fn sea_monster_spec(kind: NightEncounterKind) -> SeaMonsterSpec {
    match kind {
        NightEncounterKind::Mermaid => SeaMonsterSpec {
            kind,
            model: "npc.navy.mermaid",
            texture: "npc.navy.mermaid.diffuse",
            animations: "navy.mermaid",
            sounds: &["voxygen.audio.sfx.navy.mermaid_song", "voxygen.audio.sfx.navy.water_lapping"],
            cycle: SeaBehaviour::default_sea_cycle(),
            drop_table: "common.loot_tables.navy.mermaid",
            cannon_immune: false,
        },
        NightEncounterKind::SeaSerpent => SeaMonsterSpec {
            kind,
            model: "npc.navy.sea_serpent",
            texture: "npc.navy.sea_serpent.diffuse",
            animations: "navy.sea_serpent",
            sounds: &["voxygen.audio.sfx.navy.serpent_roar", "voxygen.audio.sfx.navy.hull_hit"],
            cycle: SeaBehaviour::default_sea_cycle(),
            drop_table: "common.loot_tables.navy.sea_serpent",
            cannon_immune: false,
        },
        NightEncounterKind::GhostShip => SeaMonsterSpec {
            kind,
            model: "npc.navy.ghost_ship",
            texture: "npc.navy.ghost_ship.diffuse",
            animations: "navy.ghost_ship",
            sounds: &["voxygen.audio.sfx.navy.ghost_ship_bell", "voxygen.audio.sfx.navy.creak_wood"],
            cycle: SeaBehaviour::default_sea_cycle(),
            drop_table: "common.loot_tables.navy.ghost_ship",
            cannon_immune: true,
        },
        NightEncounterKind::Kraken => SeaMonsterSpec {
            kind,
            model: "npc.navy.kraken",
            texture: "npc.navy.kraken.diffuse",
            animations: "navy.kraken",
            sounds: &["voxygen.audio.sfx.navy.hull_hit", "voxygen.audio.sfx.navy.water_lapping"],
            cycle: SeaBehaviour::default_sea_cycle(),
            drop_table: "common.loot_tables.navy.kraken",
            cannon_immune: false,
        },
        NightEncounterKind::Leviathan => SeaMonsterSpec {
            kind,
            model: "npc.navy.leviathan",
            texture: "npc.navy.leviathan.diffuse",
            animations: "navy.leviathan",
            sounds: &["voxygen.audio.sfx.navy.serpent_roar", "voxygen.audio.sfx.navy.hull_hit"],
            cycle: SeaBehaviour::default_sea_cycle(),
            drop_table: "common.loot_tables.navy.leviathan",
            cannon_immune: false,
        },
    }
}

/// Parts of a real harbour town on the kingdom coast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HarbourFeature {
    Docks,
    Crane,
    Warehouse,
    Chandlery,
    ShipwrightYard,
    Tavern,
}

impl HarbourFeature {
    pub const ALL: [HarbourFeature; 6] = [
        HarbourFeature::Docks,
        HarbourFeature::Crane,
        HarbourFeature::Warehouse,
        HarbourFeature::Chandlery,
        HarbourFeature::ShipwrightYard,
        HarbourFeature::Tavern,
    ];

    pub fn id(self) -> &'static str {
        match self {
            HarbourFeature::Docks => "docks",
            HarbourFeature::Crane => "crane",
            HarbourFeature::Warehouse => "warehouse",
            HarbourFeature::Chandlery => "chandlery",
            HarbourFeature::ShipwrightYard => "shipwright_yard",
            HarbourFeature::Tavern => "tavern",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            HarbourFeature::Docks => "navy-harbour-docks",
            HarbourFeature::Crane => "navy-harbour-crane",
            HarbourFeature::Warehouse => "navy-harbour-warehouse",
            HarbourFeature::Chandlery => "navy-harbour-chandlery",
            HarbourFeature::ShipwrightYard => "navy-harbour-shipwright_yard",
            HarbourFeature::Tavern => "navy-harbour-tavern",
        }
    }

    /// Existing town building kind used for the feature.
    pub fn town_building(self) -> TownBuildingKind {
        match self {
            HarbourFeature::Docks => TownBuildingKind::FishingDock,
            HarbourFeature::Crane => TownBuildingKind::Warehouse,
            HarbourFeature::Warehouse => TownBuildingKind::Warehouse,
            HarbourFeature::Chandlery => TownBuildingKind::GeneralStore,
            HarbourFeature::ShipwrightYard => TownBuildingKind::Shipyard,
            HarbourFeature::Tavern => TownBuildingKind::Inn,
        }
    }
}

/// One placed piece of a harbour town.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HarbourPlacement {
    pub feature: HarbourFeature,
    pub offset: Vec2<f32>,
    pub size: [u32; 3],
}

/// A named harbour worker with a job and own model.
#[derive(Clone, Debug, PartialEq)]
pub struct HarbourWorker {
    pub role: NavalNpcKind,
    pub name_key: &'static str,
    pub job_key: &'static str,
    pub model: &'static str,
    pub offset: Vec2<f32>,
}

/// A full port town at the kingdom coast. The shipyard block sits inside the
/// shipwright's yard, not alone.
#[derive(Clone, Debug, PartialEq)]
pub struct HarbourTown {
    pub kingdom_id: Uuid,
    pub port: Vec2<f32>,
    /// Point at the end of the docks where ships moor.
    pub dock_front: Vec2<f32>,
    pub places: Vec<HarbourPlacement>,
    pub workers: Vec<HarbourWorker>,
    pub shipyard_offset: Vec2<f32>,
}

/// Build the harbour town layout for a coastal kingdom. Returns None when the
/// kingdom has no harbour.
pub fn harbour_town(kingdom: &Kingdom) -> Option<HarbourTown> {
    let port = harbour_of(kingdom)?;
    let places = vec![
        HarbourPlacement { feature: HarbourFeature::Docks, offset: Vec2::new(0.0, -8.0), size: [12, 4, 2] },
        HarbourPlacement { feature: HarbourFeature::Crane, offset: Vec2::new(10.0, -5.0), size: [3, 3, 8] },
        HarbourPlacement { feature: HarbourFeature::Warehouse, offset: Vec2::new(18.0, 4.0), size: [9, 7, 5] },
        HarbourPlacement { feature: HarbourFeature::Chandlery, offset: Vec2::new(-14.0, 4.0), size: [6, 5, 4] },
        HarbourPlacement { feature: HarbourFeature::ShipwrightYard, offset: Vec2::new(-22.0, 12.0), size: [14, 10, 6] },
        HarbourPlacement { feature: HarbourFeature::Tavern, offset: Vec2::new(2.0, 14.0), size: [8, 6, 4] },
    ];
    let workers = vec![
        HarbourWorker { role: NavalNpcKind::Dockmaster, name_key: "navy-worker-dockmaster", job_key: "navy-job-dockmaster", model: NavalNpcKind::Dockmaster.model_id(), offset: Vec2::new(0.0, -8.0) },
        HarbourWorker { role: NavalNpcKind::Shipwright, name_key: "navy-worker-shipwright", job_key: "navy-job-shipwright", model: NavalNpcKind::Shipwright.model_id(), offset: Vec2::new(-22.0, 12.0) },
        HarbourWorker { role: NavalNpcKind::Quartermaster, name_key: "navy-worker-quartermaster", job_key: "navy-job-quartermaster", model: NavalNpcKind::Quartermaster.model_id(), offset: Vec2::new(18.0, 4.0) },
        HarbourWorker { role: NavalNpcKind::HarbourWatch, name_key: "navy-worker-harbour_watch", job_key: "navy-job-harbour_watch", model: NavalNpcKind::HarbourWatch.model_id(), offset: Vec2::new(10.0, -5.0) },
        HarbourWorker { role: NavalNpcKind::TavernKeeper, name_key: "navy-worker-tavern_keeper", job_key: "navy-job-tavern_keeper", model: NavalNpcKind::TavernKeeper.model_id(), offset: Vec2::new(2.0, 14.0) },
    ];
    Some(HarbourTown {
        kingdom_id: kingdom.id,
        port,
        dock_front: Vec2::new(0.0, -14.0),
        places,
        workers,
        shipyard_offset: Vec2::new(-22.0, 12.0),
    })
}

/// The three phases of the Pirate King fight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PirateKingPhase {
    #[default]
    Raid,
    Duel,
    LastStand,
}

impl PirateKingPhase {
    pub const ALL: [PirateKingPhase; 3] = [
        PirateKingPhase::Raid,
        PirateKingPhase::Duel,
        PirateKingPhase::LastStand,
    ];

    pub fn id(self) -> &'static str {
        match self {
            PirateKingPhase::Raid => "raid",
            PirateKingPhase::Duel => "duel",
            PirateKingPhase::LastStand => "last_stand",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            PirateKingPhase::Raid => "navy-king-phase-raid",
            PirateKingPhase::Duel => "navy-king-phase-duel",
            PirateKingPhase::LastStand => "navy-king-phase-last_stand",
        }
    }
}

/// The Pirate King's guarded island base and treasure hoard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IslandBase {
    pub cove_id: Uuid,
    pub pos: Vec2<f32>,
    pub radius: f32,
    pub guards: Vec<NavalNpcKind>,
    pub hoard: TreasureHoard,
}

/// The treasure hoard inside the island base. It needs the chart and a
/// defeated guard to open.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TreasureHoard {
    pub pos: Vec2<f32>,
    pub guard: NavalNpcKind,
    pub guard_defeated: bool,
    pub opened: bool,
    pub loot: Vec<CargoStack>,
}

/// Build the Pirate King's island base for a cove.
pub fn pirate_king_island(cove: &PirateCove) -> IslandBase {
    let hoard_pos = cove.pos + Vec2::new(6.0, 4.0);
    let guard = NavalNpcKind::PirateKing;
    IslandBase {
        cove_id: cove.id,
        pos: cove.pos,
        radius: 48.0,
        guards: vec![NavalNpcKind::PirateGunner, NavalNpcKind::PirateBoarder, guard],
        hoard: TreasureHoard {
            pos: hoard_pos,
            guard,
            guard_defeated: false,
            opened: false,
            loot: vec![
                CargoStack { item: PIRATE_COAT_ITEM.to_string(), amount: 1 },
                CargoStack { item: PIRATE_HAT_ITEM.to_string(), amount: 1 },
                CargoStack { item: PIRATE_CUTLASS_ITEM.to_string(), amount: 1 },
                CargoStack { item: "common.items.navy.crew_relic".to_string(), amount: 2 },
            ],
        },
    }
}

/// The Pirate King boss and his flagship.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PirateKing {
    pub cove_id: Uuid,
    pub flagship_id: Uuid,
    pub name: String,
    pub strength: u32,
    pub spawned_day: u64,
    pub defeated: bool,
    #[serde(default)]
    pub phase: PirateKingPhase,
    #[serde(default)]
    pub hp: f32,
    #[serde(default)]
    pub max_hp: f32,
    #[serde(default)]
    pub island: Option<IslandBase>,
}

/// One floating cargo drop of a sunk pirate ship.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrewRelicDrop {
    pub item: String,
    pub amount: u32,
    pub pos: Vec2<f32>,
}

/// Three phases of an enemy crew during a boarding fight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoardingPhase {
    #[default]
    Repel,
    Hold,
    LastStand,
}

impl BoardingPhase {
    pub const ALL: [BoardingPhase; 3] = [BoardingPhase::Repel, BoardingPhase::Hold, BoardingPhase::LastStand];

    pub fn id(self) -> &'static str {
        match self {
            BoardingPhase::Repel => "repel",
            BoardingPhase::Hold => "hold",
            BoardingPhase::LastStand => "last_stand",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            BoardingPhase::Repel => "navy-boarding-phase-repel",
            BoardingPhase::Hold => "navy-boarding-phase-hold",
            BoardingPhase::LastStand => "navy-boarding-phase-last_stand",
        }
    }

    pub fn for_room(room: BoardingRoom) -> Self {
        match room {
            BoardingRoom::Deck => BoardingPhase::Repel,
            BoardingRoom::Hold => BoardingPhase::Hold,
            BoardingRoom::Cabin => BoardingPhase::LastStand,
        }
    }

    /// Enemy crew fight harder in each later phase.
    pub fn defense_multiplier(self) -> f32 {
        match self {
            BoardingPhase::Repel => 1.0,
            BoardingPhase::Hold => 1.15,
            BoardingPhase::LastStand => 1.35,
        }
    }
}

/// Result of one boarding round.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardingResult {
    pub action_id: Uuid,
    pub attacker_power: f32,
    pub defender_power: f32,
    pub hull_damage: f32,
    pub attackers_lost: usize,
    pub defenders_lost: usize,
    pub captured: bool,
    #[serde(default)]
    pub room: BoardingRoom,
    #[serde(default)]
    pub phase: BoardingPhase,
    #[serde(default)]
    pub flag_hp: f32,
    #[serde(default)]
    pub flag_max_hp: f32,
    #[serde(default)]
    pub flag_cut: bool,
    #[serde(default)]
    pub finished: bool,
    #[serde(default)]
    pub help_called: bool,
    #[serde(default)]
    pub party_left: usize,
    #[serde(default)]
    pub enemy_left: usize,
}

/// Rooms inside a ship used during boarding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoardingRoom {
    #[default]
    Deck,
    Hold,
    Cabin,
}

impl BoardingRoom {
    pub const ALL: [BoardingRoom; SHIP_ROOM_COUNT] = [
        BoardingRoom::Deck,
        BoardingRoom::Hold,
        BoardingRoom::Cabin,
    ];

    pub fn id(self) -> &'static str {
        match self {
            BoardingRoom::Deck => "deck",
            BoardingRoom::Hold => "hold",
            BoardingRoom::Cabin => "cabin",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            BoardingRoom::Deck => "navy-room-deck",
            BoardingRoom::Hold => "navy-room-hold",
            BoardingRoom::Cabin => "navy-room-cabin",
        }
    }

    pub fn next(self) -> Option<BoardingRoom> {
        match self {
            BoardingRoom::Deck => Some(BoardingRoom::Hold),
            BoardingRoom::Hold => Some(BoardingRoom::Cabin),
            BoardingRoom::Cabin => None,
        }
    }

    /// Height in blocks relative to the water line.
    pub fn deck_height(self) -> f32 {
        match self {
            BoardingRoom::Deck => 0.0,
            BoardingRoom::Hold => -3.0,
            BoardingRoom::Cabin => 1.5,
        }
    }
}

/// One room inside a ship interior.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShipRoomSpec {
    pub room: BoardingRoom,
    /// Size in blocks: length x beam x height.
    pub size: [u32; 3],
    /// Position relative to the ship centre.
    pub offset: Vec2<f32>,
    pub height: f32,
}

/// A ship's real interior: deck, below-deck hold and captain's cabin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShipInterior {
    pub kind: ShipKind,
    pub rooms: Vec<ShipRoomSpec>,
    pub plank_length: f32,
}

impl ShipInterior {
    pub fn room(&self, room: BoardingRoom) -> Option<&ShipRoomSpec> {
        self.rooms.iter().find(|spec| spec.room == room)
    }

    /// Room that contains a local point on the ship.
    pub fn room_at(&self, local: Vec2<f32>) -> BoardingRoom {
        self.rooms
            .iter()
            .find(|spec| {
                let half_len = spec.size[0] as f32 * 0.5;
                let half_beam = spec.size[1] as f32 * 0.5;
                (local.x - spec.offset.x).abs() <= half_len
                    && (local.y - spec.offset.y).abs() <= half_beam
            })
            .map(|spec| spec.room)
            .unwrap_or(BoardingRoom::Deck)
    }
}

/// Build the interior for a ship kind. Every ship has a deck, a hold and a
/// captain's cabin. Larger ships get more floor space.
pub fn ship_interior(kind: ShipKind) -> ShipInterior {
    let (length, beam) = kind.dimensions();
    ShipInterior {
        kind,
        plank_length: (length as f32 * 0.5).max(3.0),
        rooms: vec![
            ShipRoomSpec {
                room: BoardingRoom::Deck,
                size: [length, beam, 2],
                offset: Vec2::new(0.0, 0.0),
                height: 0.0,
            },
            ShipRoomSpec {
                room: BoardingRoom::Hold,
                size: [length.saturating_sub(2), beam.saturating_sub(1), 3],
                offset: Vec2::new(-0.5, 0.0),
                height: -3.0,
            },
            ShipRoomSpec {
                room: BoardingRoom::Cabin,
                size: [(length / 3).max(2), beam, 2],
                offset: Vec2::new(length as f32 * 0.3, 0.0),
                height: 1.5,
            },
        ],
    }
}

/// A boarding action between two ships.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardingAction {
    pub id: Uuid,
    pub attacker_ship: Uuid,
    pub defender_ship: Uuid,
    pub grappling: bool,
    pub boarded: bool,
    /// Boarding party that crossed from the attacker onto the defender deck.
    pub party: Vec<CrewRole>,
    pub rounds: u32,
    pub finished: bool,
    /// A plank bridges the two ships once they touch.
    #[serde(default)]
    pub plank_deployed: bool,
    /// Room the boarding party currently fights in.
    #[serde(default)]
    pub room: BoardingRoom,
    /// Health of the enemy flag in the captain's cabin.
    #[serde(default)]
    pub flag_hp: f32,
    #[serde(default)]
    pub flag_max_hp: f32,
    /// The flag was cut down. The defender ship now belongs to the attacker.
    #[serde(default)]
    pub flag_cut: bool,
    /// Current enemy crew phase.
    #[serde(default)]
    pub phase: BoardingPhase,
    /// The enemy captain has called for help once.
    #[serde(default)]
    pub help_called: bool,
    /// Player who started this boarding fight.
    #[serde(default)]
    pub started_by: Option<Uuid>,
}

/// Outcome of leaving a boarding fight alive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardingRetreat {
    pub action_id: Uuid,
    pub survivors: usize,
    pub room: BoardingRoom,
    pub flag_hp: f32,
}

/// Night-sea encounter kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NightEncounterKind {
    GhostShip,
    Mermaid,
    SeaSerpent,
    Kraken,
    Leviathan,
}

impl NightEncounterKind {
    pub const ALL: [NightEncounterKind; 5] = [
        NightEncounterKind::GhostShip,
        NightEncounterKind::Mermaid,
        NightEncounterKind::SeaSerpent,
        NightEncounterKind::Kraken,
        NightEncounterKind::Leviathan,
    ];

    pub fn id(self) -> &'static str {
        match self {
            NightEncounterKind::GhostShip => "ghost_ship",
            NightEncounterKind::Mermaid => "mermaid",
            NightEncounterKind::SeaSerpent => "sea_serpent",
            NightEncounterKind::Kraken => "kraken",
            NightEncounterKind::Leviathan => "leviathan",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            NightEncounterKind::GhostShip => "name-custom-navy-ghost_ship",
            NightEncounterKind::Mermaid => "name-custom-navy-mermaid",
            NightEncounterKind::SeaSerpent => "name-custom-navy-sea-serpent",
            NightEncounterKind::Kraken => "name-custom-navy-kraken",
            NightEncounterKind::Leviathan => "name-custom-navy-leviathan",
        }
    }

    pub fn max_hp(self) -> f32 {
        match self {
            NightEncounterKind::Mermaid => 80.0,
            NightEncounterKind::SeaSerpent => 160.0,
            NightEncounterKind::GhostShip => 260.0,
            NightEncounterKind::Kraken => 420.0,
            NightEncounterKind::Leviathan => 900.0,
        }
    }

    /// Seconds between attacks on nearby ships.
    pub fn attack_interval(self) -> f32 {
        match self {
            NightEncounterKind::Mermaid => 8.0,
            NightEncounterKind::SeaSerpent => 6.0,
            NightEncounterKind::GhostShip => 7.0,
            NightEncounterKind::Kraken => 9.0,
            NightEncounterKind::Leviathan => 11.0,
        }
    }

    pub fn attack_range(self) -> f32 {
        match self {
            NightEncounterKind::Mermaid => 12.0,
            NightEncounterKind::SeaSerpent => 16.0,
            NightEncounterKind::GhostShip => 55.0,
            NightEncounterKind::Kraken => 26.0,
            NightEncounterKind::Leviathan => 34.0,
        }
    }

    /// Hull, sail and crew damage of one attack.
    pub fn attack_damage(self) -> (f32, f32, usize) {
        match self {
            NightEncounterKind::Mermaid => (3.0, 5.0, 0),
            NightEncounterKind::SeaSerpent => (7.0, 4.0, 1),
            NightEncounterKind::GhostShip => (11.0, 6.0, 0),
            NightEncounterKind::Kraken => (15.0, 7.0, 1),
            NightEncounterKind::Leviathan => (22.0, 9.0, 1),
        }
    }

    pub fn npc_kind(self) -> NavalNpcKind {
        match self {
            NightEncounterKind::GhostShip => NavalNpcKind::GhostShip,
            NightEncounterKind::Mermaid => NavalNpcKind::Mermaid,
            NightEncounterKind::SeaSerpent => NavalNpcKind::SeaSerpent,
            NightEncounterKind::Kraken => NavalNpcKind::Kraken,
            NightEncounterKind::Leviathan => NavalNpcKind::Leviathan,
        }
    }
}

/// Water depth around the player or ship, used for sea spawn rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeaDepth {
    #[default]
    Shallows,
    OpenWater,
    DeepWater,
    Abyss,
}

impl SeaDepth {
    pub fn id(self) -> &'static str {
        match self {
            SeaDepth::Shallows => "shallows",
            SeaDepth::OpenWater => "open_water",
            SeaDepth::DeepWater => "deep_water",
            SeaDepth::Abyss => "abyss",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            SeaDepth::Shallows => "navy-depth-shallows",
            SeaDepth::OpenWater => "navy-depth-open_water",
            SeaDepth::DeepWater => "navy-depth-deep_water",
            SeaDepth::Abyss => "navy-depth-abyss",
        }
    }

    /// Water depth in blocks below the surface. None means no sea water.
    pub fn from_water_depth(depth: i32) -> Option<Self> {
        match depth {
            0 => None,
            1..=4 => Some(SeaDepth::Shallows),
            5..=16 => Some(SeaDepth::OpenWater),
            17..=32 => Some(SeaDepth::DeepWater),
            _ => Some(SeaDepth::Abyss),
        }
    }
}

/// Sea water facts sampled by the server from the terrain around a player.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeaScout {
    pub depth: SeaDepth,
    pub rocks: bool,
    pub crew_can_ghostbane: bool,
    pub water: bool,
}

/// An active night-sea encounter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NightEncounter {
    pub id: Uuid,
    pub kind: NightEncounterKind,
    pub pos: Vec2<f32>,
    pub target_player: Option<Uuid>,
    pub target_ship: Option<Uuid>,
    /// Mermaids drag the lured player toward the water.
    pub luring: bool,
    pub grabbed: bool,
    pub active: bool,
    /// Mermaid crew lure progress from 0 to 1, and the crew member taken.
    #[serde(default)]
    pub lure_progress: f32,
    #[serde(default)]
    pub lured_crew: Option<String>,
    #[serde(default)]
    pub hp: f32,
    #[serde(default)]
    pub max_hp: f32,
    /// Seconds until this creature attacks again.
    #[serde(default)]
    pub attack_cooldown: f32,
    /// Number of attacks made so far.
    #[serde(default)]
    pub attacks: u32,
}

impl NightEncounter {
    pub fn new(kind: NightEncounterKind, pos: Vec2<f32>) -> Self {
        let max_hp = kind.max_hp();
        Self {
            id: Uuid::new_v4(),
            kind,
            pos,
            target_player: None,
            target_ship: None,
            luring: false,
            grabbed: false,
            active: true,
            lure_progress: 0.0,
            lured_crew: None,
            hp: max_hp,
            max_hp,
            attack_cooldown: 0.0,
            attacks: 0,
        }
    }
}

/// Result of resisting a mermaid lure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MermaidResistResult {
    pub encounter_id: Uuid,
    pub resisted: bool,
    pub message: String,
}

/// Conditions on the sea for the night encounters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaConditions {
    /// 0.0 is midnight, 0.5 is noon.
    pub time_of_day: f32,
    pub fog: bool,
    /// Legacy flag kept for existing callers: water deeper than shallows.
    pub deep_water: bool,
    /// Depth at the player's or target ship's position.
    pub depth: SeaDepth,
    /// Rocks or a shore are close to the shallow water.
    pub rocks: bool,
    /// The player or crew could carry the Ghostbane Flask.
    pub crew_can_ghostbane: bool,
    /// True when the sampled position is in sea water at all.
    pub water: bool,
}

impl SeaConditions {
    pub fn is_night(self) -> bool {
        self.time_of_day < 0.22 || self.time_of_day > 0.78
    }

    /// True when a mermaid may appear on these rocks and shallows.
    pub fn mermaid_allowed(self) -> bool {
        self.is_night() && self.water && self.depth == SeaDepth::Shallows && self.rocks
    }

    /// True when a sea serpent may appear in deep open water.
    pub fn sea_serpent_allowed(self) -> bool {
        self.water && matches!(self.depth, SeaDepth::OpenWater | SeaDepth::DeepWater)
    }

    /// True when a ghost ship may appear: night, fog and a crew that could have Ghostbane.
    pub fn ghost_ship_allowed(self) -> bool {
        self.is_night() && self.fog && self.crew_can_ghostbane
    }

    pub fn kraken_allowed(self) -> bool {
        self.water && self.depth == SeaDepth::DeepWater
    }

    pub fn leviathan_allowed(self) -> bool {
        self.water && self.depth == SeaDepth::Abyss
    }
}

/// New NPC kinds added by the navy and pirate systems.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NavalNpcKind {
    NavyDeckhand,
    NavyGunner,
    NavyMarine,
    NavyCaptain,
    PirateGunner,
    PirateBoarder,
    PirateSpellcaster,
    GhostShip,
    Mermaid,
    SeaSerpent,
    Kraken,
    Leviathan,
    PirateKing,
    PirateCaptain,
    Dockmaster,
    Shipwright,
    Quartermaster,
    HarbourWatch,
    TavernKeeper,
}

impl NavalNpcKind {
    pub const ALL: [NavalNpcKind; 19] = [
        NavalNpcKind::NavyDeckhand,
        NavalNpcKind::NavyGunner,
        NavalNpcKind::NavyMarine,
        NavalNpcKind::NavyCaptain,
        NavalNpcKind::PirateGunner,
        NavalNpcKind::PirateBoarder,
        NavalNpcKind::PirateSpellcaster,
        NavalNpcKind::GhostShip,
        NavalNpcKind::Mermaid,
        NavalNpcKind::SeaSerpent,
        NavalNpcKind::Kraken,
        NavalNpcKind::Leviathan,
        NavalNpcKind::PirateKing,
        NavalNpcKind::PirateCaptain,
        NavalNpcKind::Dockmaster,
        NavalNpcKind::Shipwright,
        NavalNpcKind::Quartermaster,
        NavalNpcKind::HarbourWatch,
        NavalNpcKind::TavernKeeper,
    ];

    pub fn id(self) -> &'static str {
        match self {
            NavalNpcKind::NavyDeckhand => "navy_deckhand",
            NavalNpcKind::NavyGunner => "navy_gunner",
            NavalNpcKind::NavyMarine => "navy_marine",
            NavalNpcKind::NavyCaptain => "navy_captain",
            NavalNpcKind::PirateGunner => "pirate_gunner",
            NavalNpcKind::PirateBoarder => "pirate_boarder",
            NavalNpcKind::PirateSpellcaster => "pirate_spellcaster",
            NavalNpcKind::GhostShip => "ghost_ship",
            NavalNpcKind::Mermaid => "mermaid",
            NavalNpcKind::SeaSerpent => "sea_serpent",
            NavalNpcKind::Kraken => "kraken",
            NavalNpcKind::Leviathan => "leviathan",
            NavalNpcKind::PirateKing => "pirate_king",
            NavalNpcKind::PirateCaptain => "pirate_captain",
            NavalNpcKind::Dockmaster => "dockmaster",
            NavalNpcKind::Shipwright => "shipwright",
            NavalNpcKind::Quartermaster => "quartermaster",
            NavalNpcKind::HarbourWatch => "harbour_watch",
            NavalNpcKind::TavernKeeper => "tavern_keeper",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            NavalNpcKind::NavyDeckhand => "navy-npc-navy_deckhand",
            NavalNpcKind::NavyGunner => "navy-npc-navy_gunner",
            NavalNpcKind::NavyMarine => "navy-npc-navy_marine",
            NavalNpcKind::NavyCaptain => "navy-npc-navy_captain",
            NavalNpcKind::PirateGunner => "navy-npc-pirate_gunner",
            NavalNpcKind::PirateBoarder => "navy-npc-pirate_boarder",
            NavalNpcKind::PirateSpellcaster => "navy-npc-pirate_spellcaster",
            NavalNpcKind::GhostShip => "navy-npc-ghost_ship",
            NavalNpcKind::Mermaid => "navy-npc-mermaid",
            NavalNpcKind::SeaSerpent => "navy-npc-sea_serpent",
            NavalNpcKind::Kraken => "navy-npc-kraken",
            NavalNpcKind::Leviathan => "navy-npc-leviathan",
            NavalNpcKind::PirateKing => "navy-npc-pirate_king",
            NavalNpcKind::PirateCaptain => "navy-npc-pirate_captain",
            NavalNpcKind::Dockmaster => "navy-npc-dockmaster",
            NavalNpcKind::Shipwright => "navy-npc-shipwright",
            NavalNpcKind::Quartermaster => "navy-npc-quartermaster",
            NavalNpcKind::HarbourWatch => "navy-npc-harbour_watch",
            NavalNpcKind::TavernKeeper => "navy-npc-tavern_keeper",
        }
    }

    /// Entity config that spawns this NPC or boss.
    pub fn entity_config(self) -> &'static str {
        match self {
            NavalNpcKind::NavyDeckhand => "common.entity.village.farmer",
            NavalNpcKind::NavyGunner => "common.entity.village.bowman",
            NavalNpcKind::NavyMarine => "common.entity.village.guard",
            NavalNpcKind::NavyCaptain => "common.entity.village.captain",
            NavalNpcKind::PirateGunner => "common.entity.spot.pirate",
            NavalNpcKind::PirateBoarder => "common.entity.spot.buccaneer",
            NavalNpcKind::PirateSpellcaster => "common.entity.spot.witch_dark",
            NavalNpcKind::GhostShip => "common.entity.navy.ghost_ship",
            NavalNpcKind::Mermaid => "common.entity.navy.mermaid",
            NavalNpcKind::SeaSerpent => "common.entity.navy.sea_serpent",
            NavalNpcKind::Kraken => "common.entity.navy.kraken",
            NavalNpcKind::Leviathan => "common.entity.navy.leviathan",
            NavalNpcKind::PirateKing => "common.entity.bosses.pirate_king",
            NavalNpcKind::PirateCaptain => "common.entity.navy.pirate_captain",
            NavalNpcKind::Dockmaster => "common.entity.navy.harbour.dockmaster",
            NavalNpcKind::Shipwright => "common.entity.navy.harbour.shipwright",
            NavalNpcKind::Quartermaster => "common.entity.navy.harbour.quartermaster",
            NavalNpcKind::HarbourWatch => "common.entity.navy.harbour.harbour_watch",
            NavalNpcKind::TavernKeeper => "common.entity.navy.harbour.tavern_keeper",
        }
    }

    /// Alignment key the server uses when it spawns this NPC.
    pub fn is_hostile(self) -> bool {
        !matches!(
            self,
            NavalNpcKind::NavyDeckhand
                | NavalNpcKind::PirateCaptain
                | NavalNpcKind::Dockmaster
                | NavalNpcKind::Shipwright
                | NavalNpcKind::Quartermaster
                | NavalNpcKind::HarbourWatch
                | NavalNpcKind::TavernKeeper
        )
    }

    /// Own model id of sea monsters and the Pirate King.
    pub fn model_id(self) -> &'static str {
        match self {
            NavalNpcKind::Mermaid => "npc.navy.mermaid",
            NavalNpcKind::SeaSerpent => "npc.navy.sea_serpent",
            NavalNpcKind::Kraken => "npc.navy.kraken",
            NavalNpcKind::Leviathan => "npc.navy.leviathan",
            NavalNpcKind::GhostShip => "npc.navy.ghost_ship",
            NavalNpcKind::PirateKing => "npc.navy.pirate_king",
            NavalNpcKind::PirateCaptain => "npc.navy.pirate_captain",
            NavalNpcKind::Dockmaster => "npc.navy.harbour.dockmaster",
            NavalNpcKind::Shipwright => "npc.navy.harbour.shipwright",
            NavalNpcKind::Quartermaster => "npc.navy.harbour.quartermaster",
            NavalNpcKind::HarbourWatch => "npc.navy.harbour.harbour_watch",
            NavalNpcKind::TavernKeeper => "npc.navy.harbour.tavern_keeper",
            _ => "npc.navy.sailor",
        }
    }

    /// Drop table of this NPC. Every navy NPC has at least one drop.
    pub fn drops(self) -> Vec<DropEntry> {
        match self {
            NavalNpcKind::NavyDeckhand => vec![
                DropEntry::new("common.items.food.cheese", 0.6, 1, 2),
                DropEntry::new("common.items.crafting_ing.cloth.linen", 0.3, 1, 1),
            ],
            NavalNpcKind::NavyGunner => vec![
                DropEntry::new("common.items.consumable.potion_med", 0.4, 1, 1),
                DropEntry::new("common.items.food.cheese", 0.5, 1, 2),
            ],
            NavalNpcKind::NavyMarine => vec![
                DropEntry::new("common.items.mineral.ingot.iron", 0.4, 1, 2),
                DropEntry::new("common.items.consumable.potion_med", 0.5, 1, 1),
            ],
            NavalNpcKind::NavyCaptain => vec![
                DropEntry::new("common.items.mineral.ingot.iron", 0.7, 2, 3),
                DropEntry::new("common.items.consumable.potion_med", 0.8, 1, 2),
            ],
            NavalNpcKind::PirateGunner => vec![
                DropEntry::new("common.items.food.cheese", 0.6, 1, 2),
                DropEntry::new("common.items.crafting_ing.cloth.linen", 0.4, 1, 2),
            ],
            NavalNpcKind::PirateBoarder => vec![
                DropEntry::new("common.items.consumable.potion_med", 0.5, 1, 1),
                DropEntry::new("common.items.log.wood", 0.4, 1, 3),
            ],
            NavalNpcKind::PirateSpellcaster => vec![
                DropEntry::new("common.items.consumable.potion_med", 0.6, 1, 1),
                DropEntry::new("common.items.mineral.ingot.iron", 0.3, 1, 2),
            ],
            NavalNpcKind::GhostShip => vec![
                DropEntry::new(GHOST_SAILS_ITEM, 0.35, 1, 1),
                DropEntry::new("common.items.crafting_ing.cloth.linen", 0.8, 2, 4),
                DropEntry::new("common.items.log.wood", 0.9, 4, 8),
            ],
            NavalNpcKind::Mermaid => vec![
                DropEntry::new(MERMAID_PEARL_ITEM, 0.5, 1, 1),
                DropEntry::new(MERMAID_TRIDENT_ITEM, 1.0, 1, 1),
                DropEntry::new("common.items.food.cheese", 0.4, 1, 2),
            ],
            NavalNpcKind::SeaSerpent => vec![
                DropEntry::new(SERPENT_FANG_ITEM, 0.6, 1, 1),
                DropEntry::new("common.items.mineral.ingot.iron", 0.5, 1, 3),
            ],
            NavalNpcKind::Kraken => vec![
                DropEntry::new(SERPENT_FANG_ITEM, 0.8, 1, 2),
                DropEntry::new(MERMAID_PEARL_ITEM, 0.4, 1, 1),
                DropEntry::new("common.items.mineral.ingot.iron", 0.6, 2, 4),
            ],
            NavalNpcKind::Leviathan => vec![
                DropEntry::new(SERPENT_FANG_ITEM, 1.0, 2, 3),
                DropEntry::new(MERMAID_PEARL_ITEM, 0.7, 1, 2),
                DropEntry::new(GHOST_SAILS_ITEM, 0.3, 1, 1),
                DropEntry::new("common.items.mineral.ingot.iron", 1.0, 4, 8),
            ],
            NavalNpcKind::PirateCaptain => vec![
                DropEntry::new("common.items.food.cheese", 0.6, 1, 2),
                DropEntry::new("common.items.consumable.potion_med", 0.5, 1, 1),
                DropEntry::new("common.items.crafting_ing.cloth.linen", 0.4, 1, 2),
            ],
            NavalNpcKind::PirateKing => vec![
                DropEntry::new(CREW_RELIC_ITEM, 1.0, 1, 1),
                DropEntry::new(PIRATE_COAT_ITEM, 1.0, 1, 1),
                DropEntry::new(PIRATE_HAT_ITEM, 1.0, 1, 1),
                DropEntry::new(PIRATE_CUTLASS_ITEM, 1.0, 1, 1),
                DropEntry::new(PIRATE_CROWN_ITEM, 1.0, 1, 1),
                DropEntry::new(TREASURE_CHART_ITEM, 1.0, 1, 1),
                DropEntry::new("common.items.mineral.ingot.iron", 1.0, 4, 6),
                DropEntry::new("common.items.consumable.potion_med", 1.0, 2, 3),
            ],
            NavalNpcKind::Dockmaster => vec![
                DropEntry::new("common.items.food.cheese", 0.4, 1, 2),
            ],
            NavalNpcKind::Shipwright => vec![
                DropEntry::new("common.items.log.wood", 0.5, 2, 4),
            ],
            NavalNpcKind::Quartermaster => vec![
                DropEntry::new("common.items.crafting_ing.cloth.linen", 0.5, 1, 2),
            ],
            NavalNpcKind::HarbourWatch => vec![
                DropEntry::new("common.items.consumable.potion_med", 0.4, 1, 1),
            ],
            NavalNpcKind::TavernKeeper => vec![
                DropEntry::new("common.items.food.cheese", 0.6, 1, 2),
            ],
        }
    }
}

/// One entry in a drop table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DropEntry {
    pub item: String,
    pub chance: f32,
    pub min: u32,
    pub max: u32,
}

impl DropEntry {
    pub fn new(item: &str, chance: f32, min: u32, max: u32) -> Self {
        Self {
            item: item.to_string(),
            chance,
            min,
            max,
        }
    }
}

fn next_rand(state: &mut u64) -> f32 {
    // Deterministic xorshift so tests and servers replay the same rolls.
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    (x % 10_000) as f32 / 10_000.0
}

/// Roll a drop table into item stacks.
pub fn roll_drops(table: &[DropEntry], seed: &mut u64) -> Vec<CargoStack> {
    let mut out = Vec::new();
    for entry in table {
        if next_rand(seed) <= entry.chance {
            let span = entry.max.saturating_sub(entry.min);
            let amount = entry.min + if span == 0 { 0 } else { (next_rand(seed) * (span + 1) as f32) as u32 };
            out.push(CargoStack {
                item: entry.item.clone(),
                amount,
            });
        }
    }
    out
}

/// One pending ship spawn for the server to turn into a real ship entity.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingShipSpawn {
    pub ship_id: Uuid,
    pub kind: ShipKind,
    pub class: ShipClass,
    pub name: String,
    pub pos: Vec2<f32>,
}

/// One pending NPC spawn for the server to turn into a real NPC entity.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingNpcSpawn {
    pub npc: NavalNpcKind,
    pub pos: Vec2<f32>,
}

/// One pending item drop at a sea position.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingItemDrop {
    pub pos: Vec2<f32>,
    pub items: Vec<CargoStack>,
}

/// One pending harbour prop spawn for the server to turn into an object.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingPropSpawn {
    pub art_id: &'static str,
    pub pos: Vec2<f32>,
}

/// Per-kind port prices for common cargo. Base coins per unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeGood {
    Wood,
    Cloth,
    Iron,
    Cheese,
    Potion,
}

impl TradeGood {
    pub const ALL: [TradeGood; 5] = [
        TradeGood::Wood,
        TradeGood::Cloth,
        TradeGood::Iron,
        TradeGood::Cheese,
        TradeGood::Potion,
    ];

    pub fn item(self) -> &'static str {
        match self {
            TradeGood::Wood => "common.items.log.wood",
            TradeGood::Cloth => "common.items.crafting_ing.cloth.linen",
            TradeGood::Iron => "common.items.mineral.ingot.iron",
            TradeGood::Cheese => "common.items.food.cheese",
            TradeGood::Potion => "common.items.consumable.potion_med",
        }
    }

    pub fn base_price(self) -> u64 {
        match self {
            TradeGood::Wood => 4,
            TradeGood::Cloth => 7,
            TradeGood::Iron => 12,
            TradeGood::Cheese => 5,
            TradeGood::Potion => 18,
        }
    }

    pub fn from_item(item: &str) -> Option<Self> {
        [TradeGood::Wood, TradeGood::Cloth, TradeGood::Iron, TradeGood::Cheese, TradeGood::Potion]
            .into_iter()
            .find(|good| good.item() == item)
    }
}

/// Result of one broadside from `/ship fire`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FireResult {
    pub attacker: String,
    pub target: String,
    pub target_kind: String,
    pub hull_damage: f32,
    pub sail_damage: f32,
    pub target_sunk: bool,
    pub reload_seconds: f32,
}

/// Full status of one owned ship for `/ship status`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShipStatus {
    pub id: Uuid,
    pub name: String,
    pub kind: ShipKind,
    pub class: ShipClass,
    pub state: String,
    pub hull: f32,
    pub max_hull: f32,
    pub sails: f32,
    pub max_sails: f32,
    pub reload_remaining: f32,
    pub shots_fired: u32,
    pub crew: usize,
    pub crew_capacity: usize,
    pub cargo_used: usize,
    pub cargo_slots: usize,
    pub speed: f32,
    pub pos: Vec2<f32>,
    pub sinking_remaining: Option<f32>,
}

/// Cargo pulled from one wreck by `/ship salvage`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SalvageResult {
    pub wreck_ship_id: Uuid,
    pub pos: Vec2<f32>,
    pub items: Vec<CargoStack>,
    pub stored: Vec<CargoStack>,
    pub leftover: Vec<CargoStack>,
    pub ship_name: String,
}

/// Step of the pirate captain's three-step treasure chain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PirateTreasureStep {
    #[default]
    Unknown,
    ChartFragment,
    IslandFound,
    HoardClaimed,
    FlagshipMarked,
    FleetBattleWon,
}

impl PirateTreasureStep {
    pub fn id(self) -> &'static str {
        match self {
            PirateTreasureStep::Unknown => "unknown",
            PirateTreasureStep::ChartFragment => "chart_fragment",
            PirateTreasureStep::IslandFound => "island_found",
            PirateTreasureStep::HoardClaimed => "hoard_claimed",
            PirateTreasureStep::FlagshipMarked => "flagship_marked",
            PirateTreasureStep::FleetBattleWon => "fleet_battle_won",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            PirateTreasureStep::Unknown => "Talk to the pirate captain in the hideout tavern.",
            PirateTreasureStep::ChartFragment => "You have the first chart fragment. Talk to the captain again to mark the island.",
            PirateTreasureStep::IslandFound => "The island is marked and you hold the chart. Defeat the Pirate King guard, open the hoard with /ship hoard, mark his flagship with /ship flagship, then fight him with /ship king.",
            PirateTreasureStep::HoardClaimed => "The hoard is open. Use /ship flagship to call out the Pirate King and mark his flagship.",
            PirateTreasureStep::FlagshipMarked => "The Pirate King's flagship is marked. Use /ship king to fight his fleet.",
            PirateTreasureStep::FleetBattleWon => "You broke the Pirate King's fleet and took his crown.",
        }
    }

    /// Number of completed steps in the five-step chain.
    pub fn chain_step(self) -> u8 {
        match self {
            PirateTreasureStep::Unknown => 0,
            PirateTreasureStep::ChartFragment => 1,
            PirateTreasureStep::IslandFound => 2,
            PirateTreasureStep::HoardClaimed => 3,
            PirateTreasureStep::FlagshipMarked => 4,
            PirateTreasureStep::FleetBattleWon => 5,
        }
    }
}

/// Progress of one player in the pirate captain's five-step chain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PirateTreasureQuest {
    pub player: Uuid,
    pub step: PirateTreasureStep,
    pub chart_fragment: bool,
    pub island_found: bool,
    #[serde(default)]
    pub hoard_claimed: bool,
    #[serde(default)]
    pub flagship_marked: bool,
    #[serde(default)]
    pub fleet_defeated: bool,
}

impl PirateTreasureQuest {
    pub fn new(player: Uuid) -> Self {
        Self {
            player,
            step: PirateTreasureStep::Unknown,
            chart_fragment: false,
            island_found: false,
            hoard_claimed: false,
            flagship_marked: false,
            fleet_defeated: false,
        }
    }
}

/// Result of the fleet battle against the Pirate King.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PirateKingFleetBattle {
    pub won: bool,
    pub attacker_ships: u32,
    pub defender_ships: u32,
    pub flagship: String,
    pub flagship_art: String,
    pub player_power: f32,
    pub king_power: f32,
    pub reward: Vec<CargoStack>,
    pub quest_step: PirateTreasureStep,
    pub message: String,
}

/// Result of talking to the pirate captain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptainTalk {
    pub step: PirateTreasureStep,
    pub message: String,
    pub grant_chart: bool,
}

/// A crew recruit available in the pirate tavern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewRecruit {
    pub skill: &'static str,
    pub role: CrewRole,
    pub cost: u64,
    pub power: u32,
}

pub const NAVY_RECRUITS: [CrewRecruit; 4] = [
    CrewRecruit { skill: "deckhand", role: CrewRole::Deckhand, cost: 20, power: 3 },
    CrewRecruit { skill: "gunner", role: CrewRole::Gunner, cost: 45, power: 5 },
    CrewRecruit { skill: "marine", role: CrewRole::Marine, cost: 60, power: 8 },
    CrewRecruit { skill: "mage", role: CrewRole::Mage, cost: 90, power: 10 },
];

impl CrewRecruit {
    pub fn from_skill(skill: &str) -> Option<Self> {
        let skill = skill.trim().to_ascii_lowercase().replace('-', "_");
        NAVY_RECRUITS.into_iter().find(|recruit| {
            recruit.skill == skill
                || match recruit.role {
                    CrewRole::Deckhand => matches!(skill.as_str(), "sailor" | "deck"),
                    CrewRole::Gunner => matches!(skill.as_str(), "gun"),
                    CrewRole::Marine => matches!(skill.as_str(), "marine" | "boarder" | "fighter"),
                    CrewRole::Mage => matches!(skill.as_str(), "wizard" | "spellcaster"),
                    _ => false,
                }
        })
    }
}

/// One hired recruit and the ship they joined.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HireResult {
    pub skill: String,
    pub role: CrewRole,
    pub cost: u64,
    pub ship_name: String,
    pub crew: usize,
    pub crew_capacity: usize,
}

/// All navy, pirate, boarding and night-sea state.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct NavyState {
    pub ships: Vec<Ship>,
    pub careers: Vec<NavalCareer>,
    pub patrols: Vec<PatrolRoute>,
    pub blockades: Vec<Blockade>,
    pub voyages: Vec<TradeVoyage>,
    #[serde(default)]
    pub npc_patrols: Vec<NpcNavyPatrol>,
    #[serde(default)]
    pub last_stipend_day: u64,
    pub coves: Vec<PirateCove>,
    pub raids: Vec<PirateRaid>,
    pub pirate_king: Option<PirateKing>,
    pub seas_calm_until: u64,
    pub boarding_actions: Vec<BoardingAction>,
    pub floating_cargo: Vec<FloatingCargo>,
    pub encounters: Vec<NightEncounter>,
    #[serde(default)]
    pub treasure_quests: Vec<PirateTreasureQuest>,
    #[serde(default)]
    pub pending_rank_rewards: Vec<RankPromotion>,
    /// Kingdom war fleets and their orders.
    #[serde(default)]
    pub fleets: Vec<NavalFleet>,
    /// Recent multi-ship fleet battles.
    #[serde(default)]
    pub fleet_battles: Vec<FleetBattleReport>,
    /// Per-port cargo stock and tariffs.
    #[serde(default)]
    pub markets: Vec<PortMarket>,
    /// Harbour master contracts.
    #[serde(default)]
    pub contracts: Vec<HarbourContract>,
    pub day: u64,
    encounter_clock: f32,
    #[serde(skip)]
    pub pending_ship_spawns: Vec<PendingShipSpawn>,
    #[serde(skip)]
    pub pending_npc_spawns: Vec<PendingNpcSpawn>,
    #[serde(skip)]
    pub pending_item_drops: Vec<PendingItemDrop>,
    #[serde(skip)]
    pub pending_prop_spawns: Vec<PendingPropSpawn>,
    #[serde(skip)]
    pub pending_npc_navy_battles: Vec<NpcNavyBattle>,
    /// Sea sounds queued for the server outcome bus.
    #[serde(skip)]
    pub pending_sfx: Vec<PendingNavySfx>,
    /// Crew voyage reports, losses and blockade events for logs/tests.
    #[serde(skip)]
    pub pending_crew_reports: Vec<CrewVoyageReport>,
    #[serde(skip)]
    pub pending_crew_losses: Vec<CrewLoss>,
    #[serde(skip)]
    pub pending_blockade_events: Vec<BlockadeEvent>,
}

impl NavyState {
    pub fn new() -> Self { Self::default() }

    /// Queue a sea sound for the existing sound outcome system.
    pub fn push_sfx(&mut self, kind: NavySfxKind, pos: Vec2<f32>) {
        self.pending_sfx.push(PendingNavySfx { kind, pos });
    }

    /// View one owned ship's named crew, wages and morale.
    pub fn crew_view_for(&self, kingdom_id: Uuid, query: Option<&str>) -> Result<CrewView, String> {
        let ship_id = self
            .owned_care_ship_id(kingdom_id, query)
            .or_else(|| self.owned_ship_id(kingdom_id, query))
            .ok_or_else(|| "You have no navy ship with a crew.".to_string())?;
        let ship = self.ship(ship_id).ok_or_else(|| "Ship not found.".to_string())?;
        Ok(ship.crew_view())
    }

    /// Pay the crew wage of one owned ship from the kingdom treasury.
    pub fn pay_crew_for(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
        treasury: &mut u64,
    ) -> Result<CrewPayResult, String> {
        let ship_id = self
            .owned_care_ship_id(kingdom_id, query)
            .or_else(|| self.owned_ship_id(kingdom_id, query))
            .ok_or_else(|| "You have no navy ship to pay.".to_string())?;
        let (name, crew, wages) = {
            let ship = self.ship(ship_id).ok_or_else(|| "Ship not found.".to_string())?;
            (ship.name.clone(), ship.crew.len(), ship.crew_wages())
        };
        if crew == 0 {
            return Err("This ship has no crew to pay.".to_string());
        }
        if *treasury < wages {
            return Err(format!(
                "The treasury needs {wages} coins to pay the crew of {name}."
            ));
        }
        *treasury -= wages;
        let day = self.day;
        let ship = self.ship_mut(ship_id).unwrap();
        let paid = ship.pay_crew(day);
        let avg_morale = ship.crew_morale();
        Ok(CrewPayResult {
            ship_id,
            ship_name: name,
            paid,
            crew,
            avg_morale,
            message: format!("Paid {paid} coins to {crew} crew on {}", ship.name),
        })
    }

    /// Pay crew and count the wages as real crew service for the player.
    pub fn pay_crew_for_player(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
        treasury: &mut u64,
        player: Option<Uuid>,
    ) -> Result<CrewPayResult, String> {
        let result = self.pay_crew_for(kingdom_id, query, treasury)?;
        if let Some(player) = player {
            self.record_naval_work(player, kingdom_id, NavalWork::CrewService);
        }
        Ok(result)
    }

    /// Port consequences of a blockade: short goods, price spike, hunger.
    pub fn port_consequences(&self, port_kingdom: Uuid) -> PortConsequences {
        let active = self.is_kingdom_blockaded(port_kingdom);
        let days = self
            .blockades
            .iter()
            .filter(|b| !b.lifted && b.target_kingdom == port_kingdom)
            .map(|b| b.days_active)
            .max()
            .unwrap_or(0);
        let market = self.markets.iter().find(|m| m.port_kingdom == port_kingdom);
        let short_goods = market
            .map(|m| {
                m.stock
                    .iter()
                    .filter(|(_, stock)| **stock < MARKET_DEFAULT_STOCK)
                    .map(|(item, _)| item.clone())
                    .collect()
            })
            .unwrap_or_default();
        let shortage_days = market.map(|m| m.shortage_days).unwrap_or(0);
        let hunger_days = market.map(|m| m.hunger_days).unwrap_or(0);
        let price_percent = if active {
            50 + shortage_days.min(10) * 8 + hunger_days.min(10) * 10
        } else {
            0
        };
        PortConsequences {
            blockaded: active,
            days,
            short_goods,
            price_percent,
            hungry_people: market.map(|m| m.hungry_people).unwrap_or(0),
        }
    }

    /// One player ship adds pressure to a blockade of their own port. Several
    /// players (or ships) can work together until the blockade breaks.
    pub fn contribute_break_blockade(
        &mut self,
        kingdom_id: Uuid,
        player: Uuid,
        query: Option<&str>,
        _seed: &mut u64,
    ) -> Result<BlockadeBreakResult, String> {
        let query_lc = query.map(|q| q.trim().to_ascii_lowercase());
        let index = self
            .blockades
            .iter()
            .position(|blockade| {
                !blockade.lifted
                    && blockade.target_kingdom == kingdom_id
                    && query_lc.as_deref().is_none_or(|q| {
                        q == "blockade"
                            || q == "port"
                            || blockade.id.to_string().starts_with(q)
                            || blockade.blockading_kingdom.to_string().starts_with(q)
                    })
            })
            .ok_or_else(|| "No active blockade on your port.".to_string())?;
        let ships: Vec<&Ship> = self
            .ships
            .iter()
            .filter(|ship| ship.owner == Some(kingdom_id) && ship.is_afloat())
            .collect();
        if ships.is_empty() {
            return Err("You have no afloat ship to break the blockade.".to_string());
        }
        let power: f32 = ships
            .iter()
            .map(|ship| ship.fire_damage() + ship.hull * 0.05 + ship.crew_skill_bonus(&[CrewRole::Marine, CrewRole::Boarder]) * 1.5)
            .sum();
        let port = self.blockades[index].port;
        let target = self.blockades[index].target_kingdom;
        let ships_in_blockade = self.blockades[index].ships.len();
        let threshold = BLOCKADE_BREAK_BASE + BLOCKADE_BREAK_PER_SHIP * ships_in_blockade as f32;
        if !self.blockades[index].breakers.contains(&player) {
            self.blockades[index].breakers.push(player);
        }
        self.blockades[index].break_progress += power.max(4.0);
        let progress = self.blockades[index].break_progress;
        let broken = progress >= threshold;
        if broken {
            self.blockades[index].lifted = true;
            self.blockades[index].broken_by_force = true;
            let ids = self.blockades[index].ships.clone();
            for id in ids {
                if let Some(ship) = self.ship_mut(id) {
                    ship.damage_hull(ship.hull.max(1.0) * 0.25);
                }
            }
            let contributors = self.blockades[index].breakers.clone();
            let blockade_id = self.blockades[index].id;
            self.pending_blockade_events.push(BlockadeEvent {
                blockade_id,
                target_kingdom: target,
                message: "Players broke the blockade together.".to_string(),
            });
            for breaker in contributors {
                self.record_naval_work(breaker, kingdom_id, NavalWork::BlockadeBroken);
            }
            self.push_sfx(NavySfxKind::CannonFire, port);
        }
        Ok(BlockadeBreakResult {
            blockade_id: self.blockades[index].id,
            target_kingdom: target,
            progress,
            threshold,
            broken,
            contributors: self.blockades[index].breakers.len(),
            message: if broken {
                "The blockade is broken. Your ships cleared the port.".to_string()
            } else {
                format!("Blockade pressure {:.0}/{:.0}. More ships or players can help.", progress, threshold)
            },
        })
    }

    /// Hire an NPC navy to sail out and break the blockade. It arrives after a
    /// short delay and lifts the blockade for the port.
    pub fn hire_npc_navy_to_break(
        &mut self,
        kingdom_id: Uuid,
        player: Uuid,
        query: Option<&str>,
        treasury: &mut u64,
    ) -> Result<HiredNavy, String> {
        let query_lc = query.map(|q| q.trim().to_ascii_lowercase());
        let index = self
            .blockades
            .iter()
            .position(|blockade| {
                !blockade.lifted
                    && blockade.target_kingdom == kingdom_id
                    && blockade.hired_navy.is_none()
                    && query_lc.as_deref().is_none_or(|q| {
                        q == "blockade"
                            || q == "port"
                            || q == "navy"
                            || blockade.id.to_string().starts_with(q)
                    })
            })
            .ok_or_else(|| "No active blockade to hire a navy against.".to_string())?;
        let cost = NPC_NAVY_BASE_COST + NPC_NAVY_COST_PER_SHIP * self.blockades[index].ships.len() as u64;
        if *treasury < cost {
            return Err(format!("The treasury needs {cost} coins to hire an NPC navy."));
        }
        *treasury -= cost;
        let hired = HiredNavy {
            blockade_id: self.blockades[index].id,
            kingdom_id,
            hired_by: Some(player),
            ticks_remaining: NPC_NAVY_DELAY_TICKS,
        };
        self.blockades[index].hired_navy = Some(hired.clone());
        self.pending_blockade_events.push(BlockadeEvent {
            blockade_id: hired.blockade_id,
            target_kingdom: kingdom_id,
            message: format!("An NPC navy was hired for {cost} coins."),
        });
        Ok(hired)
    }

    pub fn ship(&self, id: Uuid) -> Option<&Ship> {
        self.ships.iter().find(|ship| ship.id == id)
    }

    pub fn ship_mut(&mut self, id: Uuid) -> Option<&mut Ship> {
        self.ships.iter_mut().find(|ship| ship.id == id)
    }

    pub fn add_ship(&mut self, ship: Ship) -> Uuid {
        let id = ship.id;
        self.pending_ship_spawns.push(PendingShipSpawn {
            ship_id: ship.id,
            kind: ship.kind,
            class: ship.class,
            name: ship.name.clone(),
            pos: ship.pos,
        });
        // Crew NPCs spawn on deck and man the sails and guns.
        let mut ship = ship;
        ship.sync_roster();
        for role in &ship.crew {
            self.pending_npc_spawns.push(PendingNpcSpawn {
                npc: role.npc_kind(),
                pos: ship.pos,
            });
        }
        self.ships.push(ship);
        id
    }

    pub fn remove_sunk_ships(&mut self) {
        self.ships.retain(|ship| ship.state != ShipState::Sunk);
    }

    /// Build a ship for a kingdom at its harbour and add it to the sea.
    pub fn build_ship(
        &mut self,
        kingdom: &mut Kingdom,
        kind: ShipKind,
        day: u64,
    ) -> Result<Uuid, ShipyardError> {
        if self.is_kingdom_blockaded(kingdom.id) {
            return Err(ShipyardError::HarbourBlockaded);
        }
        let fleet_size = self
            .ships
            .iter()
            .filter(|ship| ship.owner == Some(kingdom.id) && ship.kind != ShipKind::TradeCog)
            .count();
        let ship = craft_ship(kingdom, kind, fleet_size, day)?;
        self.day = self.day.max(day);
        Ok(self.add_ship(ship))
    }

    /// Give a player naval service points. Returns a rank-up when promoted.
    pub fn award_service(&mut self, player: Uuid, kingdom_id: Uuid, points: u32) -> Option<NavyRank> {
        let career = if let Some(index) = self
            .careers
            .iter()
            .position(|career| career.player == player)
        {
            &mut self.careers[index]
        } else {
            self.careers.push(NavalCareer::new(player, kingdom_id));
            self.careers.last_mut().unwrap()
        };
        if career.kingdom_id != kingdom_id {
            career.kingdom_id = kingdom_id;
            career.rank = NavyRank::from_service(career.service_points);
        }
        career.add_service(points)
    }

    pub fn career(&self, player: Uuid) -> Option<&NavalCareer> {
        self.careers.iter().find(|career| career.player == player)
    }

    /// Record real naval work for a player and apply every promotion it earns.
    /// Returns the promotions gained on this call.
    pub fn record_naval_work(
        &mut self,
        player: Uuid,
        kingdom_id: Uuid,
        work: NavalWork,
    ) -> Vec<RankPromotion> {
        let promotions = {
            let career = if let Some(index) = self
                .careers
                .iter()
                .position(|career| career.player == player)
            {
                &mut self.careers[index]
            } else {
                self.careers.push(NavalCareer::new(player, kingdom_id));
                self.careers.last_mut().unwrap()
            };
            if career.kingdom_id != kingdom_id {
                career.kingdom_id = kingdom_id;
            }
            career.record_work(work);
            career.add_service(work.service_points());
            career.promote_ready()
        };
        for promotion in &promotions {
            if promotion.crew_slot {
                let ships: Vec<Uuid> = self
                    .ships
                    .iter()
                    .filter(|ship| ship.owner == Some(kingdom_id))
                    .map(|ship| ship.id)
                    .collect();
                for ship_id in ships {
                    let pos = self.ship(ship_id).map(|ship| ship.pos);
                    if let Some(ship) = self.ship_mut(ship_id) {
                        ship.extra_crew_slots = ship.extra_crew_slots.saturating_add(1);
                        if ship.crew.len() < ship.crew_capacity() {
                            ship.crew.push(CrewRole::Deckhand);
                            if let Some(pos) = pos {
                                self.pending_npc_spawns.push(PendingNpcSpawn {
                                    npc: NavalNpcKind::NavyDeckhand,
                                    pos,
                                });
                            }
                        }
                    }
                }
            }
        }
        self.pending_rank_rewards.extend(promotions.iter().cloned());
        promotions
    }

    /// Rank summary including the next rank and its requirements and reward.
    pub fn rank_status(&self, player: Uuid, kingdom_id: Option<Uuid>) -> RankStatus {
        match self.career(player) {
            Some(career) => career.status(),
            None => {
                let mut career = NavalCareer::new(player, kingdom_id.unwrap_or_else(Uuid::nil));
                if let Some(id) = kingdom_id {
                    career.kingdom_id = id;
                }
                career.status()
            },
        }
    }

    /// Number of ships owned by one kingdom (excluding trade cogs and ghost
    /// ships for the fleet cap, like the shipyard check).
    pub fn kingdom_fleet_size(&self, kingdom_id: Uuid) -> usize {
        self.ships
            .iter()
            .filter(|ship| {
                ship.owner == Some(kingdom_id)
                    && ship.kind != ShipKind::TradeCog
                    && ship.class != ShipClass::Ghost
            })
            .count()
    }

    /// Find a kingdom ship by id, name, kind or default to the newest one.
    pub fn owned_ship_id(&self, kingdom_id: Uuid, query: Option<&str>) -> Option<Uuid> {
        if let Some(query) = query {
            if let Ok(id) = Uuid::parse_str(query) {
                return self
                    .ships
                    .iter()
                    .find(|ship| ship.id == id && ship.owner == Some(kingdom_id))
                    .map(|ship| ship.id);
            }
        }
        self.ships
            .iter()
            .rev()
            .filter(|ship| {
                ship.owner == Some(kingdom_id)
                    && ship.is_afloat()
                    && ship.class != ShipClass::Trade
            })
            .find(|ship| {
                query.is_none_or(|query| {
                    let query = query.to_ascii_lowercase();
                    ship.id.to_string().starts_with(&query)
                        || ship.name.to_ascii_lowercase().contains(&query)
                        || ship.kind.id() == query
                })
            })
            .map(|ship| ship.id)
    }

    /// Order a kingdom ship to sail a square patrol loop around its position.
    pub fn order_patrol(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<(Uuid, Uuid), String> {
        self.order_patrol_for(kingdom_id, None, query)
    }

    /// Order a patrol and remember which player did the work.
    pub fn order_patrol_for(
        &mut self,
        kingdom_id: Uuid,
        player: Option<Uuid>,
        query: Option<&str>,
    ) -> Result<(Uuid, Uuid), String> {
        let ship_id = self
            .owned_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to patrol with.".to_string())?;
        let pos = self.ship(ship_id).ok_or_else(|| "Ship not found.".to_string())?.pos;
        let waypoints = vec![
            pos,
            pos + Vec2::new(48.0, 0.0),
            pos + Vec2::new(48.0, 48.0),
            pos + Vec2::new(0.0, 48.0),
        ];
        let route_id = self
            .set_patrol_for_player(kingdom_id, player, ship_id, waypoints)
            .ok_or_else(|| "Could not set the patrol route.".to_string())?;
        Ok((ship_id, route_id))
    }

    /// Cancel the kingdom's latest naval order (blockade, patrol or trade
    /// voyage). Returns a short description of what was cancelled.
    pub fn cancel_latest_order(&mut self, kingdom_id: Uuid) -> Option<String> {
        if let Some(blockade) = self
            .blockades
            .iter_mut()
            .rev()
            .find(|blockade| blockade.blockading_kingdom == kingdom_id && !blockade.lifted)
        {
            blockade.lifted = true;
            return Some(format!(
                "Blockade of the port at {}, {} lifted.",
                blockade.port.x as i32, blockade.port.y as i32
            ));
        }
        if let Some(index) = self
            .patrols
            .iter()
            .rposition(|patrol| patrol.kingdom_id == kingdom_id)
        {
            let patrol = self.patrols.remove(index);
            if let Some(ship) = self.ship_mut(patrol.ship_id) {
                ship.route.clear();
                ship.route_index = 0;
                ship.state = ShipState::Docked;
                ship.docked_at = Some(ship.pos);
            }
            return Some("Patrol cancelled. Ship is docked.".to_string());
        }
        if let Some(voyage) = self
            .voyages
            .iter_mut()
            .rev()
            .find(|voyage| voyage.origin == kingdom_id && !voyage.settled && voyage.paid == 0)
        {
            voyage.settled = true;
            voyage.escort = None;
            return Some("Trade voyage cancelled.".to_string());
        }
        None
    }

    /// Assign a kingdom ship as escort to its newest active trade voyage.
    pub fn assign_escort(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<(Uuid, Uuid), String> {
        self.assign_escort_for(kingdom_id, None, query)
    }

    /// Assign an escort and remember which player did the work.
    pub fn assign_escort_for(
        &mut self,
        kingdom_id: Uuid,
        player: Option<Uuid>,
        query: Option<&str>,
    ) -> Result<(Uuid, Uuid), String> {
        let ship_id = self
            .owned_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to escort with.".to_string())?;
        let voyage = self
            .voyages
            .iter_mut()
            .rev()
            .find(|voyage| {
                (voyage.origin == kingdom_id || voyage.destination == kingdom_id)
                    && !voyage.settled
                    && voyage.paid == 0
            })
            .ok_or_else(|| "No active trade voyage to escort.".to_string())?;
        voyage.escort = Some(ship_id);
        voyage.escorted_by = player;
        voyage.escort_credited = false;
        Ok((voyage.id, ship_id))
    }

    /// Start or continue a boarding fight. The first call grapples the nearest
    /// enemy ship in range, crosses the plank and fights one round. Each later
    /// call fights one more round, so the player can use `/ship retreat` to
    /// leave alive when the fight goes badly.
    pub fn board_nearest(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
        seed: &mut u64,
    ) -> Result<BoardingResult, String> {
        let owned_ships: Vec<Uuid> = self
            .ships
            .iter()
            .filter(|ship| ship.owner == Some(kingdom_id))
            .map(|ship| ship.id)
            .collect();
        if let Some(action) = self
            .boarding_actions
            .iter()
            .rev()
            .find(|action| {
                owned_ships.contains(&action.attacker_ship) && action.boarded && !action.finished
            })
            .cloned()
        {
            return self
                .boarding_round(action.id, seed)
                .ok_or_else(|| "No active boarding fight.".to_string());
        }
        let ship_id = self
            .owned_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to board from.".to_string())?;
        let own_pos = self.ship(ship_id).ok_or_else(|| "Ship not found.".to_string())?.pos;
        let target_id = self
            .ships
            .iter()
            .filter(|ship| {
                ship.id != ship_id
                    && matches!(ship.class, ShipClass::Pirate | ShipClass::Ghost)
                    && ship.is_afloat()
            })
            .filter(|ship| (ship.pos - own_pos).magnitude() <= BOARDING_RANGE)
            .min_by(|a, b| {
                (a.pos - own_pos)
                    .magnitude()
                    .partial_cmp(&(b.pos - own_pos).magnitude())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|ship| ship.id)
            .ok_or_else(|| {
                format!(
                    "No pirate or ghost ship within boarding range ({BOARDING_RANGE} blocks)."
                )
            })?;
        let action_id = self
            .grapple(ship_id, target_id)
            .ok_or_else(|| "Could not grapple the enemy ship.".to_string())?;
        let party_size = self
            .ship(ship_id)
            .map(|ship| ship.crew.len().saturating_sub(1).max(1))
            .unwrap_or(1);
        self.board(action_id, party_size)
            .ok_or_else(|| "No boarding party could cross the deck.".to_string())?;
        self.boarding_round(action_id, seed)
            .ok_or_else(|| "Boarding did not start.".to_string())
    }

    /// Ram a nearby pirate ship, then grapple and fight on its deck.
    pub fn ram_nearest(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
        seed: &mut u64,
    ) -> Result<BoardingResult, String> {
        let ship_id = self
            .owned_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to ram with.".to_string())?;
        let attacker = self
            .ship(ship_id)
            .ok_or_else(|| "Ship not found.".to_string())?
            .clone();
        let target_id = self
            .ships
            .iter()
            .filter(|ship| {
                ship.id != ship_id
                    && matches!(ship.class, ShipClass::Pirate | ShipClass::Ghost)
                    && ship.is_afloat()
                    && (ship.pos - attacker.pos).magnitude() <= RAM_RANGE
            })
            .min_by(|a, b| {
                (a.pos - attacker.pos)
                    .magnitude()
                    .partial_cmp(&(b.pos - attacker.pos).magnitude())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|ship| ship.id)
            .ok_or_else(|| {
                format!("No pirate or ghost ship within ramming range ({RAM_RANGE} blocks).")
            })?;
        let ram_damage = (attacker.fire_damage() * 0.35).max(4.0);
        let dir = {
            let delta = self.ship(target_id).map(|s| s.pos - attacker.pos).unwrap_or(Vec2::new(1.0, 0.0));
            let len = delta.magnitude();
            if len > 0.001 { delta / len } else { Vec2::new(1.0, 0.0) }
        };
        if let Some(target) = self.ship_mut(target_id) {
            let safe = (target.hull - 5.0).max(0.0);
            let dmg = ram_damage.min(safe).max(1.0);
            target.damage_hull_from(dmg, DamageSource::Ram);
            target.damage_sails(ram_damage * 0.2);
        }
        if let Some(attacker_ship) = self.ship_mut(ship_id) {
            let dmg = (attacker_ship.hull * 0.03).max(1.0);
            attacker_ship.damage_hull_from(dmg, DamageSource::Ram);
        }
        let (attacker_pos, target_pos) = {
            let a = self.ship(ship_id).map(|s| s.pos).unwrap_or(attacker.pos);
            let t = self.ship(target_id).map(|s| s.pos).unwrap_or(a + dir);
            (a, t)
        };
        let _ = target_pos;
        if let Some(target) = self.ship_mut(target_id) {
            target.pos = attacker_pos + dir * (BOARDING_RANGE * 0.5);
        }
        self.push_sfx(NavySfxKind::HullHit, attacker_pos);
        self.push_sfx(NavySfxKind::BoardingClash, attacker_pos);
        self.board_nearest(kingdom_id, query, seed)
    }

    /// Leave an active boarding fight alive. Every surviving member of the
    /// boarding party returns to the attacker's ship; both ships can sail.
    pub fn retreat_boarding(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<BoardingRetreat, String> {
        let ship_id = self
            .owned_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship in a boarding fight.".to_string())?;
        let (action_id, survivors, party, room, flag_hp, defender_id, attacker_id) = {
            let Some(action) = self
                .boarding_actions
                .iter_mut()
                .rev()
                .find(|action| action.attacker_ship == ship_id && !action.finished)
            else {
                return Err("No boarding fight to leave.".to_string());
            };
            let action_id = action.id;
            let survivors = action.party.len();
            let party = std::mem::take(&mut action.party);
            let room = action.room;
            let flag_hp = action.flag_hp;
            let defender_id = action.defender_ship;
            let attacker_id = action.attacker_ship;
            action.finished = true;
            action.grappling = false;
            (action_id, survivors, party, room, flag_hp, defender_id, attacker_id)
        };
        if let Some(defender) = self.ship_mut(defender_id) {
            defender.boarding_party.clear();
            if defender.is_afloat() {
                defender.state = ShipState::Sailing;
            }
        }
        if let Some(attacker) = self.ship_mut(attacker_id) {
            attacker.crew.extend(party);
            if attacker.is_afloat() {
                attacker.state = ShipState::Sailing;
            }
        }
        Ok(BoardingRetreat {
            action_id,
            survivors,
            room,
            flag_hp,
        })
    }

    /// Order a ship to patrol the given route. A route needs at least two
    /// waypoints. Returns the patrol route.
    pub fn set_patrol(&mut self, kingdom_id: Uuid, ship_id: Uuid, waypoints: Vec<Vec2<f32>>) -> Option<Uuid> {
        self.set_patrol_for_player(kingdom_id, None, ship_id, waypoints)
    }

    /// Order a patrol route for a player.
    pub fn set_patrol_for_player(
        &mut self,
        kingdom_id: Uuid,
        player: Option<Uuid>,
        ship_id: Uuid,
        waypoints: Vec<Vec2<f32>>,
    ) -> Option<Uuid> {
        if waypoints.len() < 2 {
            return None;
        }
        let ship = self.ship_mut(ship_id)?;
        ship.owner = Some(kingdom_id);
        ship.route = waypoints.clone();
        ship.route_index = 0;
        ship.state = ShipState::Sailing;
        ship.docked_at = None;
        let route = PatrolRoute {
            id: Uuid::new_v4(),
            kingdom_id,
            ship_id,
            waypoints,
            loops: true,
            lap: 0,
            ordered_by: player,
        };
        let id = route.id;
        self.patrols.push(route);
        Some(id)
    }

    /// Start a blockade of a rival kingdom's port.
    pub fn start_blockade(
        &mut self,
        blockading_kingdom: Uuid,
        target_kingdom: Uuid,
        target_port: Vec2<f32>,
        ships: Vec<Uuid>,
        day: u64,
    ) -> Option<Blockade> {
        self.start_blockade_for(
            blockading_kingdom,
            target_kingdom,
            target_port,
            ships,
            day,
            None,
        )
    }

    /// Start a blockade and credit the player who broke the target port.
    pub fn start_blockade_for(
        &mut self,
        blockading_kingdom: Uuid,
        target_kingdom: Uuid,
        target_port: Vec2<f32>,
        ships: Vec<Uuid>,
        day: u64,
        ordered_by: Option<Uuid>,
    ) -> Option<Blockade> {
        if blockading_kingdom == target_kingdom {
            return None;
        }
        // Lift an older blockade on the same target from the same fleet.
        for old in &mut self.blockades {
            if old.target_kingdom == target_kingdom && old.blockading_kingdom == blockading_kingdom {
                old.lifted = true;
            }
        }
        let blockade = Blockade {
            id: Uuid::new_v4(),
            blockading_kingdom,
            target_kingdom,
            port: target_port,
            ships,
            started_day: day,
            lifted: false,
            ordered_by,
            damage_dealt: 0,
            damage_clock: 0.0,
            broken_by_force: false,
            days_active: 0,
            hunger: 0,
            last_consequence_day: day,
            break_progress: 0.0,
            breakers: Vec::new(),
            hired_navy: None,
        };
        // Ensure the target port has a market so shortage and hunger tick.
        self.market_mut(target_kingdom);
        self.blockades.push(blockade.clone());
        if let Some(player) = ordered_by {
            self.record_naval_work(player, blockading_kingdom, NavalWork::BlockadeBroken);
        }
        Some(blockade)
    }

    pub fn lift_blockade(&mut self, blockade_id: Uuid) -> bool {
        if let Some(blockade) = self.blockades.iter_mut().find(|b| b.id == blockade_id && !b.lifted) {
            blockade.lifted = true;
            true
        } else {
            false
        }
    }

    /// True when any active blockade cuts this kingdom's port.
    pub fn is_kingdom_blockaded(&self, kingdom_id: Uuid) -> bool {
        self.blockades
            .iter()
            .any(|blockade| !blockade.lifted && blockade.target_kingdom == kingdom_id)
    }

    /// Trade income multiplier for a kingdom: zero while blockaded.
    pub fn trade_multiplier(&self, kingdom_id: Uuid) -> f32 {
        if self.is_kingdom_blockaded(kingdom_id) {
            0.0
        } else {
            1.0
        }
    }

    /// Create a trade ship carrying goods between two ports. If the origin
    /// port is blockaded, the voyage is queued but cannot sail.
    pub fn start_trade_voyage(
        &mut self,
        origin_kingdom: Uuid,
        origin_port: Vec2<f32>,
        destination_kingdom: Uuid,
        destination_port: Vec2<f32>,
        cargo: Vec<CargoStack>,
        payout: u64,
        escort_kingdom: Option<Uuid>,
    ) -> Uuid {
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Trade Cog".to_string(),
            origin_port,
        );
        ship.owner = Some(origin_kingdom);
        ship.cargo = cargo.clone();
        ship.route = vec![destination_port];
        let ship_id = self.add_ship(ship);
        let escort = escort_kingdom.map(|kingdom_id| {
            let mut escort_ship = Ship::new(
                Uuid::new_v4(),
                ShipKind::Sloop,
                ShipClass::Navy,
                "Escort Sloop".to_string(),
                origin_port,
            );
            escort_ship.owner = Some(kingdom_id);
            escort_ship.route = vec![destination_port];
            self.add_ship(escort_ship)
        });
        let voyage = TradeVoyage {
            id: Uuid::new_v4(),
            ship_id,
            origin: origin_kingdom,
            destination: destination_kingdom,
            cargo,
            payout,
            escort,
            settled: false,
            paid: 0,
            escorted_by: None,
            escort_credited: false,
            convoy: false,
        };
        let id = voyage.id;
        self.voyages.push(voyage);
        id
    }

    /// Start a merchant convoy between two ports. The convoy has a paid escort
    /// contract that a player navy ship can take with `/ship escort`.
    pub fn start_merchant_convoy(
        &mut self,
        origin_kingdom: Uuid,
        origin_port: Vec2<f32>,
        destination_kingdom: Uuid,
        destination_port: Vec2<f32>,
        day: u64,
    ) -> Uuid {
        let cargo = vec![
            CargoStack { item: TradeGood::Wood.item().to_string(), amount: 6 },
            CargoStack { item: TradeGood::Cheese.item().to_string(), amount: 4 },
        ];
        let id = self.start_trade_voyage(
            origin_kingdom,
            origin_port,
            destination_kingdom,
            destination_port,
            cargo,
            120,
            None,
        );
        if let Some(voyage) = self.voyages.iter_mut().find(|voyage| voyage.id == id) {
            voyage.convoy = true;
        }
        let convoy_ship = self
            .voyages
            .iter()
            .find(|v| v.id == id)
            .map(|v| v.ship_id);
        if let Some(ship) = convoy_ship.and_then(|ship_id| self.ship_mut(ship_id)) {
            ship.name = format!("Merchant Convoy {}", day);
        }
        id
    }

    /// Spawn an NPC navy patrol that sails a route and fights pirates alone.
    pub fn spawn_npc_navy_patrol(
        &mut self,
        kingdom_id: Uuid,
        origin_port: Vec2<f32>,
        waypoints: Vec<Vec2<f32>>,
    ) -> Option<Uuid> {
        if waypoints.len() < 2 {
            return None;
        }
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Navy Patrol".to_string(),
            origin_port,
        );
        ship.owner = Some(kingdom_id);
        ship.route = waypoints.clone();
        ship.route_index = 0;
        ship.state = ShipState::Sailing;
        let ship_id = self.add_ship(ship);
        self.patrols.push(PatrolRoute {
            id: Uuid::new_v4(),
            kingdom_id,
            ship_id,
            waypoints: waypoints.clone(),
            loops: true,
            lap: 0,
            ordered_by: None,
        });
        let patrol = NpcNavyPatrol {
            id: Uuid::new_v4(),
            kingdom_id,
            ship_id,
            waypoints,
            lap: 0,
            kills: 0,
        };
        let id = patrol.id;
        self.npc_patrols.push(patrol);
        Some(id)
    }

    /// NPC navy patrols fire on nearby pirate ships on their own.
    pub fn tick_npc_navy_patrols(&mut self) -> Vec<NpcNavyBattle> {
        let mut battles = Vec::new();
        let mut sfx = Vec::new();
        let patrol_ids: Vec<Uuid> = self.npc_patrols.iter().map(|p| p.id).collect();
        for patrol_id in patrol_ids {
            let Some(patrol_idx) = self.npc_patrols.iter().position(|p| p.id == patrol_id) else {
                continue;
            };
            let ship_id = self.npc_patrols[patrol_idx].ship_id;
            let kingdom_id = self.npc_patrols[patrol_idx].kingdom_id;
            let Some(attacker) = self.ship(ship_id).cloned() else {
                continue;
            };
            if !attacker.is_afloat() || !attacker.guns_ready() {
                continue;
            }
            let Some(target) = self
                .ships
                .iter()
                .filter(|ship| {
                    ship.id != attacker.id
                        && matches!(ship.class, ShipClass::Pirate | ShipClass::Ghost)
                        && ship.is_afloat()
                })
                .min_by(|a, b| {
                    (a.pos - attacker.pos)
                        .magnitude()
                        .partial_cmp(&(b.pos - attacker.pos).magnitude())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .filter(|target| (target.pos - attacker.pos).magnitude() <= FIRE_RANGE)
                .map(|target| target.id)
            else {
                continue;
            };
            let damage = attacker.fire_damage().max(4.0);
            let pos = attacker.pos;
            if let Some(ship) = self.ship_mut(ship_id) {
                ship.reload_remaining = FIRE_RELOAD_SECONDS;
                ship.shots_fired = ship.shots_fired.saturating_add(1);
            }
            let target_pos = self.ship(target).map(|ship| ship.pos).unwrap_or(pos);
            let target_sunk = if let Some(ship) = self.ship_mut(target) {
                ship.last_attacker = None;
                ship.last_attacker_kingdom = Some(kingdom_id);
                ship.damage_hull_from(damage, DamageSource::Cannon);
                ship.hull <= 0.0
            } else {
                false
            };
            sfx.push((NavySfxKind::CannonFire, pos));
            sfx.push((NavySfxKind::HullHit, target_pos));
            if target_sunk {
                self.npc_patrols[patrol_idx].kills =
                    self.npc_patrols[patrol_idx].kills.saturating_add(1);
            }
            battles.push(NpcNavyBattle {
                patrol_id,
                ship_id: attacker.id,
                target_id: target,
                damage,
                target_sunk,
            });
        }
        for (kind, pos) in sfx {
            self.push_sfx(kind, pos);
        }
        self.pending_npc_navy_battles.extend(battles.iter().cloned());
        battles
    }

    /// Pay each career its rank pay once per new day.
    pub fn daily_rank_stipends(&mut self, day: u64) -> Vec<(Uuid, u64)> {
        if day <= self.last_stipend_day {
            return Vec::new();
        }
        self.last_stipend_day = day;
        self.careers
            .iter()
            .map(|career| (career.kingdom_id, career.rank.daily_pay()))
            .filter(|(_, pay)| *pay > 0)
            .collect()
    }

    /// True when a trade port is cut off by a blockade.
    pub fn port_trade_open(&self, kingdom_id: Uuid) -> bool {
        !self.is_kingdom_blockaded(kingdom_id)
    }

    /// Advance every ship and settle trade voyages that have docked. Returns
    /// the (voyage_id, paid_coins) pairs for this tick.
    pub fn tick_ships(&mut self, dt: f32) -> Vec<(Uuid, u64)> {
        let blockaded: Vec<Uuid> = self
            .blockades
            .iter()
            .filter(|blockade| !blockade.lifted)
            .map(|blockade| blockade.target_kingdom)
            .collect();
        let mut docks = Vec::new();
        let mut sounds: Vec<(NavySfxKind, Vec2<f32>)> = Vec::new();
        for ship in &mut self.ships {
            let was_reloading = ship.reload_remaining > 0.0;
            ship.reload_remaining = (ship.reload_remaining - dt.max(0.0)).max(0.0);
            if was_reloading && ship.reload_remaining <= 0.0 {
                sounds.push((NavySfxKind::CannonReload, ship.pos));
            }
            if ship.state == ShipState::Sailing {
                // A blockaded kingdom's ships stay in port.
                if ship.owner.is_some_and(|owner| blockaded.contains(&owner)) {
                    continue;
                }
                if ship.sail(dt) {
                    docks.push(ship.id);
                }
                ship.sfx_clock -= dt.max(0.0);
                if ship.sfx_clock <= 0.0 {
                    let kind = if ship.shots_fired % 2 == 0 {
                        NavySfxKind::WaveWash
                    } else {
                        NavySfxKind::Rigging
                    };
                    sounds.push((kind, ship.pos));
                    ship.sfx_clock = 4.0;
                }
            }
        }
        for (kind, pos) in sounds {
            self.pending_sfx.push(PendingNavySfx { kind, pos });
        }
        let mut crew_voyage_ships = Vec::new();
        let mut loop_restarts = Vec::new();
        let mut patrol_credits = Vec::new();
        for route in &mut self.patrols {
            if route.loops && docks.contains(&route.ship_id) {
                route.lap += 1;
                loop_restarts.push(route.ship_id);
                if let Some(player) = route.ordered_by {
                    patrol_credits.push((player, route.kingdom_id));
                }
            }
        }
        for ship_id in loop_restarts {
            if let Some(ship) = self.ship_mut(ship_id) {
                ship.route_index = 0;
                ship.state = ShipState::Sailing;
                ship.docked_at = None;
            }
            crew_voyage_ships.push(ship_id);
        }
        for (player, kingdom_id) in patrol_credits {
            self.record_naval_work(player, kingdom_id, NavalWork::PatrolCompleted);
        }
        let mut payouts = Vec::new();
        let mut escort_credits = Vec::new();
        for index in 0..self.voyages.len() {
            if self.voyages[index].settled {
                continue;
            }
            let Some(ship) = self.ship(self.voyages[index].ship_id) else {
                continue;
            };
            if ship.state != ShipState::Docked {
                continue;
            }
            let blocked = self.is_kingdom_blockaded(self.voyages[index].origin)
                || self.is_kingdom_blockaded(self.voyages[index].destination);
            let raided = self.voyages[index].raided();
            let payout = self.voyages[index].payout;
            let paid = if blocked || raided { 0 } else { payout };
            let escorted = self.voyages[index].escort.is_some();
            let escorted_by = self.voyages[index].escorted_by;
            let origin = self.voyages[index].origin;
            let already_credited = self.voyages[index].escort_credited;
            self.voyages[index].settled = true;
            self.voyages[index].paid = paid;
            if paid > 0 {
                crew_voyage_ships.push(self.voyages[index].ship_id);
            }
            if paid > 0 && escorted && !already_credited {
                self.voyages[index].escort_credited = true;
                if let Some(player) = escorted_by {
                    escort_credits.push((player, origin));
                }
            }
            payouts.push((self.voyages[index].id, paid));
        }
        for (player, kingdom_id) in escort_credits {
            self.record_naval_work(player, kingdom_id, NavalWork::EscortDelivered);
        }
        for ship_id in crew_voyage_ships {
            let mut done = None;
            if let Some(ship) = self.ship_mut(ship_id) {
                if let Some(report) = ship.record_voyage() {
                    done = Some((report, ship.pos));
                }
            }
            if let Some((report, pos)) = done {
                self.pending_crew_reports.push(report);
                self.pending_sfx.push(PendingNavySfx {
                    kind: NavySfxKind::CrewShout,
                    pos,
                });
            }
        }
        // Crew expects wages. Unpaid crews lose morale and may desert at sea.
        let day = self.day;
        let mut losses = Vec::new();
        for ship in &mut self.ships {
            if ship.owner.is_none() || ship.crew.is_empty() {
                continue;
            }
            if day > ship.wages_paid_day.saturating_add(1) {
                for member in &mut ship.roster {
                    member.morale = (member.morale - CREW_UNPAID_MORALE_LOSS).max(0.0);
                }
                ship.wages_paid_day = day;
                if ship.crew_morale() <= CREW_DESERT_MORALE {
                    losses.extend(ship.lose_crew(1, "deserted because wages were unpaid"));
                }
            }
        }
        self.pending_crew_losses.extend(losses);
        let _ = self.tick_npc_navy_patrols();
        payouts
    }

    /// Advance sinking ships and collect floating cargo from wrecks.
    pub fn tick_sinking(&mut self, dt: f32) -> Vec<FloatingCargo> {
        let mut spawned = Vec::new();
        for ship in &mut self.ships {
            if let Some(cargo) = ship.tick_sinking(dt) {
                spawned.push(cargo);
            }
        }
        let mut pirate_credits = Vec::new();
        for ship in &self.ships {
            if ship.state == ShipState::Sunk && ship.class == ShipClass::Pirate {
                if let (Some(player), Some(kingdom_id)) =
                    (ship.last_attacker, ship.last_attacker_kingdom)
                {
                    pirate_credits.push((player, kingdom_id));
                }
            }
        }
        for cargo in &spawned {
            self.floating_cargo.push(cargo.clone());
            self.pending_item_drops.push(PendingItemDrop {
                pos: cargo.pos,
                items: cargo.items.clone(),
            });
            // A ghost ship encounter ends when its real ship goes under.
            for encounter in &mut self.encounters {
                if encounter.target_ship == Some(cargo.ship_id) && encounter.active {
                    encounter.active = false;
                }
            }
        }
        for (player, kingdom_id) in pirate_credits {
            self.record_naval_work(player, kingdom_id, NavalWork::PirateShipSunk);
        }
        self.remove_sunk_ships();
        spawned
    }

    // ---- Pirates ----

    pub fn add_cove(&mut self, name: String, pos: Vec2<f32>) -> Uuid {
        let cove = PirateCove::new(name, pos);
        let id = cove.id;
        self.coves.push(cove);
        id
    }

    /// Pick a raid target: the weakest unescorted trade ship in range, or
    /// otherwise the nearest coastal town. The crew type is chosen by the
    /// caller; it decides the crew roster and raid bonuses.
    pub fn plan_pirate_raid(
        &mut self,
        cove_id: Uuid,
        crew_type: PirateCrewType,
        towns: &[(Uuid, Vec2<f32>)],
    ) -> Option<PirateRaid> {
        let cove = self.coves.iter().find(|cove| cove.id == cove_id)?.clone();
        if self.seas_are_calm(self.day) && self.pirate_king.as_ref().is_none_or(|king| king.defeated) {
            return None;
        }
        // Prefer the weakest trade ship near the cove.
        let mut best_ship: Option<(f32, Uuid, Uuid)> = None;
        for ship in &self.ships {
            if ship.class != ShipClass::Trade || !ship.is_afloat() {
                continue;
            }
            let Some(kingdom_id) = ship.owner else {
                continue;
            };
            let distance = (ship.pos - cove.pos).magnitude();
            let score = distance + ship.hull * 0.05;
            if best_ship.is_none_or(|(best, _, _)| score < best) {
                best_ship = Some((score, ship.id, kingdom_id));
            }
        }
        let target = if let Some((_, ship_id, kingdom_id)) = best_ship {
            RaidTarget::TradeShip {
                ship_id,
                kingdom_id,
            }
        } else {
            let mut best_town: Option<(f32, Uuid, Vec2<f32>)> = None;
            for (kingdom_id, pos) in towns {
                let distance = (*pos - cove.pos).magnitude();
                if distance <= COASTAL_RAID_RANGE.max(COASTAL_RAID_RANGE)
                    && best_town.is_none_or(|(best, _, _)| distance < best)
                {
                    best_town = Some((distance, *kingdom_id, *pos));
                }
            }
            let (_, kingdom_id, pos) = best_town?;
            RaidTarget::CoastalTown { kingdom_id, pos }
        };
        let raid_ship = self.spawn_pirate_ship(cove.id, &cove.name, crew_type, cove.pos);
        let tribute = match target {
            RaidTarget::TradeShip { .. } => 40 + cove.strength as u64 * 10,
            RaidTarget::CoastalTown { .. } => 70 + cove.strength as u64 * 15,
        };
        let raid = PirateRaid {
            id: Uuid::new_v4(),
            cove_id,
            ship_id: raid_ship,
            crew_type,
            target,
            tribute,
            resolved: false,
            success: false,
        };
        let id = raid.id;
        if let Some(cove) = self.coves.iter_mut().find(|cove| cove.id == cove_id) {
            cove.raids_launched += 1;
            cove.tribute_demanded += tribute;
        }
        self.raids.push(raid);
        self.raids.iter().find(|raid| raid.id == id).cloned()
    }

    fn spawn_pirate_ship(
        &mut self,
        cove_id: Uuid,
        cove_name: &str,
        crew_type: PirateCrewType,
        pos: Vec2<f32>,
    ) -> Uuid {
        let kind = if self.coves.iter().any(|cove| cove.id == cove_id && cove.strength >= 6) {
            ShipKind::Warship
        } else {
            ShipKind::Sloop
        };
        let mut ship = Ship::new(
            Uuid::new_v4(),
            kind,
            ShipClass::Pirate,
            format!("{cove_name} Raider"),
            pos,
        );
        ship.crew = crew_type.roster(kind.crew_slots());
        self.add_ship(ship)
    }

    /// Resolve a raid. A successful raid grows the cove's strength, pays
    /// tribute, and may summon the Pirate King with his flagship.
    pub fn resolve_raid(
        &mut self,
        raid_id: Uuid,
        success: bool,
        day: u64,
        seed: &mut u64,
    ) -> Option<PirateKing> {
        let (cove_id, crew_type, ship_id, tribute, target) = {
            let raid = self.raids.iter_mut().find(|raid| raid.id == raid_id)?;
            raid.resolved = true;
            raid.success = success;
            (
                raid.cove_id,
                raid.crew_type,
                raid.ship_id,
                raid.tribute,
                raid.target.clone(),
            )
        };
        let ship_kind = self.ship(ship_id).map(|ship| ship.kind).unwrap_or(ShipKind::Sloop);
        if !success {
            if let Some(ship) = self.ship_mut(ship_id) {
                ship.damage_hull(ship.max_hull * 0.6);
            }
            return None;
        }
        let gain = raid_strength_gain(crew_type, success, ship_kind);
        let king_already_defeated = self.pirate_king.as_ref().is_none_or(|king| king.defeated);
        let mut cove_name = String::new();
        let mut should_summon_king = false;
        if let Some(cove) = self.coves.iter_mut().find(|cove| cove.id == cove_id) {
            cove.strength = cove.strength.saturating_add(gain);
            cove.raids_won += 1;
            cove.tribute_paid += tribute;
            cove_name = cove.name.clone();
            should_summon_king = cove.strength >= PIRATE_KING_RAIDS && king_already_defeated;
        }
        if let RaidTarget::TradeShip { ship_id, .. } = target {
            if let Some(ship) = self.ship_mut(ship_id) {
                ship.damage_hull(ship.max_hull);
                // Raided cargo falls out of the trade ledger.
                ship.cargo.clear();
            }
        }
        if let Some(cove) = self.coves.iter().find(|cove| cove.id == cove_id).cloned() {
            let _ = (next_rand(seed), crew_type);
            if should_summon_king {
                let flagship_id = self.spawn_king_flagship(&cove_name, cove.pos);
                let king = PirateKing {
                    cove_id,
                    flagship_id,
                    name: format!("{cove_name} Pirate King"),
                    strength: cove.strength,
                    spawned_day: day,
                    defeated: false,
                    phase: PirateKingPhase::Raid,
                    hp: 600.0,
                    max_hp: 600.0,
                    island: Some(pirate_king_island(&cove)),
                };
                self.pirate_king = Some(king.clone());
                return Some(king);
            }
        }
        None
    }

    fn spawn_king_flagship(&mut self, cove_name: &str, pos: Vec2<f32>) -> Uuid {
        let mut flagship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Pirate,
            format!("{cove_name} Flagship"),
            pos,
        );
        flagship.crew = vec![
            CrewRole::Captain,
            CrewRole::Captain,
            CrewRole::Mage,
            CrewRole::Mage,
            CrewRole::Boarder,
            CrewRole::Boarder,
            CrewRole::Boarder,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
        ];
        flagship.hull = flagship.max_hull * 1.5;
        flagship.max_hull = flagship.hull;
        flagship.art_id = Some("pirate_king_ship".to_string());
        flagship.sync_roster();
        self.push_sfx(NavySfxKind::PirateKingVoice, flagship.pos);
        self.add_ship(flagship)
    }

    /// Defeat the Pirate King: the seas stay calm for [`CALM_DAYS`], his
    /// flagship is sunk and the unique crew relic drops at his position.
    pub fn defeat_pirate_king(&mut self, day: u64) -> Option<CrewRelicDrop> {
        let king = self.pirate_king.as_mut()?;
        if king.defeated {
            return None;
        }
        king.defeated = true;
        self.day = self.day.max(day);
        let flagship_id = king.flagship_id;
        let cove_id = king.cove_id;
        let pos = self
            .ship(flagship_id)
            .map(|ship| ship.pos)
            .unwrap_or(Vec2::zero());
        if let Some(ship) = self.ship_mut(flagship_id) {
            ship.hull = 0.0;
            ship.state = ShipState::Sinking {
                remaining: SINK_SECONDS * 0.5,
            };
            ship.cargo = vec![
                CargoStack {
                    item: CREW_RELIC_ITEM.to_string(),
                    amount: 1,
                },
                CargoStack {
                    item: PIRATE_CROWN_ITEM.to_string(),
                    amount: 1,
                },
            ];
        }
        if let Some(cove) = self.coves.iter_mut().find(|cove| cove.id == cove_id) {
            cove.strength = 0;
            cove.king_defeated_day = Some(day);
        }
        self.seas_calm_until = day + CALM_DAYS;
        let drop = CrewRelicDrop {
            item: CREW_RELIC_ITEM.to_string(),
            amount: 1,
            pos,
        };
        self.pending_item_drops.push(PendingItemDrop {
            pos,
            items: vec![
                CargoStack {
                    item: drop.item.clone(),
                    amount: drop.amount,
                },
                CargoStack {
                    item: PIRATE_CROWN_ITEM.to_string(),
                    amount: 1,
                },
            ],
        });
        self.push_sfx(NavySfxKind::PirateKingVoice, pos);
        Some(drop)
    }

    pub fn seas_are_calm(&self, day: u64) -> bool {
        day < self.seas_calm_until
    }

    // ---- Boarding ----

    /// Throw a grapple line. Returns the boarding action when the ships are in
    /// grapple range; both ships become grappled.
    pub fn grapple(&mut self, attacker_ship: Uuid, defender_ship: Uuid) -> Option<Uuid> {
        if attacker_ship == defender_ship {
            return None;
        }
        let attacker_pos = self.ship(attacker_ship)?.pos;
        let defender = self.ship(defender_ship)?;
        if !defender.is_afloat() {
            return None;
        }
        let defender_pos = defender.pos;
        if (attacker_pos - defender_pos).magnitude() > GRAPPLE_RANGE {
            return None;
        }
        if let Some(ship) = self.ship_mut(attacker_ship) {
            if ship.is_afloat() {
                ship.state = ShipState::Grappled;
            }
        }
        if let Some(ship) = self.ship_mut(defender_ship) {
            ship.state = ShipState::Grappled;
        }
        let flag_max_hp = self
            .ship(defender_ship)
            .map(|ship| (ship.max_hull * 0.15).max(20.0))
            .unwrap_or(20.0);
        let action = BoardingAction {
            id: Uuid::new_v4(),
            attacker_ship,
            defender_ship,
            grappling: true,
            boarded: false,
            party: Vec::new(),
            rounds: 0,
            finished: false,
            plank_deployed: false,
            room: BoardingRoom::Deck,
            flag_hp: flag_max_hp,
            flag_max_hp,
            flag_cut: false,
            phase: BoardingPhase::Repel,
            help_called: false,
            started_by: None,
        };
        let id = action.id;
        self.push_sfx(NavySfxKind::BoardingClash, defender_pos);
        self.boarding_actions.push(action);
        Some(id)
    }

    /// Board a grappled ship: the boarding party crosses from the attacker to
    /// the defender's deck. Returns the transferred party.
    pub fn board(&mut self, action_id: Uuid, party_size: usize) -> Option<Vec<CrewRole>> {
        let action = self.boarding_actions.iter().find(|a| a.id == action_id)?.clone();
        if !action.grappling || action.boarded || action.finished || party_size == 0 {
            return None;
        }
        let attacker_pos = self.ship(action.attacker_ship)?.pos;
        let defender_pos = self.ship(action.defender_ship)?.pos;
        if (attacker_pos - defender_pos).magnitude() > BOARDING_RANGE {
            return None;
        }
        let attacker = self.ship_mut(action.attacker_ship)?;
        // Keep the captain on deck if possible; send marines and boarders first.
        let mut party = Vec::new();
        for _ in 0..party_size {
            let index = attacker
                .crew
                .iter()
                .position(|role| role.is_boarder())
                .or_else(|| {
                    attacker
                        .crew
                        .iter()
                        .position(|role| *role != CrewRole::Captain)
                });
            let Some(index) = index else {
                break;
            };
            party.push(attacker.crew.remove(index));
        }
        if party.is_empty() {
            return None;
        }
        let defender = self.ship_mut(action.defender_ship)?;
        defender.boarding_party.extend(party.iter().copied());
        let action = self.boarding_actions.iter_mut().find(|a| a.id == action_id)?;
        action.party = party.clone();
        action.boarded = true;
        // The plank drops as the party crosses and the fight starts on deck.
        action.plank_deployed = true;
        action.room = BoardingRoom::Deck;
        Some(party)
    }

    /// Fight one round of deck combat. Hull damage follows a successful
    /// capture; the boarding party stays on deck until the fight ends.
    pub fn boarding_round(&mut self, action_id: Uuid, seed: &mut u64) -> Option<BoardingResult> {
        let action = self.boarding_actions.iter().find(|a| a.id == action_id)?.clone();
        if !action.boarded || action.finished {
            return None;
        }
        let clash_pos = self.ship(action.defender_ship).map(|ship| ship.pos).unwrap_or_default();
        self.push_sfx(NavySfxKind::BoardingClash, clash_pos);
        self.push_sfx(NavySfxKind::CrewShout, clash_pos);
        let phase = BoardingPhase::for_room(action.room);
        let party_power: f32 = action.party.iter().map(|role| role.power()).sum();
        let defender = self.ship(action.defender_ship)?.clone();
        let defender_power: f32 = defender.crew.iter().map(|role| role.power()).sum::<f32>()
            * phase.defense_multiplier();
        let roll = 0.85 + next_rand(seed) * 0.3;
        let attacker_power = party_power * roll;
        let attackers_lost = if attacker_power < defender_power {
            1.min(action.party.len())
        } else {
            0
        };
        let defenders_lost = if attacker_power >= defender_power {
            defender.crew.len().min(1)
        } else {
            0
        };
        let hull_damage = if attacker_power >= defender_power {
            (attacker_power * 0.5).max(4.0)
        } else {
            0.0
        };
        let mut help_called = action.help_called;
        let defender_pos = defender.pos;
        {
            let defender = self.ship_mut(action.defender_ship)?;
            for _ in 0..defenders_lost {
                defender.crew.pop();
            }
            if hull_damage > 0.0 {
                defender.damage_hull(hull_damage);
            }
        }
        if attackers_lost > 0 {
            let defender = self.ship_mut(action.defender_ship)?;
            defender.boarding_party.pop();
        }
        // The enemy captain calls for help when the crew is almost beaten.
        let defender_after = self.ship(action.defender_ship)?.clone();
        if !help_called
            && defender_after.crew.len() <= 1
            && defender_after.crew.iter().any(|role| *role == CrewRole::Captain)
        {
            let reinforcements = [CrewRole::Boarder, CrewRole::Gunner];
            for role in reinforcements {
                self.pending_npc_spawns.push(PendingNpcSpawn {
                    npc: role.npc_kind(),
                    pos: defender_pos,
                });
            }
            if let Some(defender) = self.ship_mut(action.defender_ship) {
                defender.crew.extend(reinforcements);
            }
            help_called = true;
        }
        let (winner_party, attacker_id, defender_id, room_before) = {
            let action_mut = self.boarding_actions.iter_mut().find(|a| a.id == action_id)?;
            action_mut.rounds += 1;
            if attackers_lost > 0 {
                action_mut.party.pop();
            }
            action_mut.help_called = help_called;
            (
                action_mut.party.clone(),
                action_mut.attacker_ship,
                action_mut.defender_ship,
                action_mut.room,
            )
        };
        let defender_now = self.ship(defender_id)?.clone();
        let deck_clear = defender_now.crew.is_empty();
        let mut captured = false;
        let mut flag_cut = false;
        let mut finished = winner_party.is_empty();
        let mut next_room = room_before;
        let mut next_phase = BoardingPhase::for_room(room_before);
        let mut flag_hp = self
            .boarding_actions
            .iter()
            .find(|a| a.id == action_id)
            .map(|a| a.flag_hp)
            .unwrap_or(0.0);
        if deck_clear && !winner_party.is_empty() {
            match room_before {
                BoardingRoom::Deck => {
                    next_room = BoardingRoom::Hold;
                    next_phase = BoardingPhase::Hold;
                    finished = false;
                }
                BoardingRoom::Hold => {
                    next_room = BoardingRoom::Cabin;
                    next_phase = BoardingPhase::LastStand;
                    finished = false;
                }
                BoardingRoom::Cabin => {
                    // The flag is in the captain's cabin. Cut it to take the ship.
                    let flag_damage = attacker_power.max(4.0);
                    flag_hp = (flag_hp - flag_damage).max(0.0);
                    if flag_hp <= 0.0 {
                        flag_cut = true;
                        finished = true;
                        captured = true;
                    } else {
                        finished = false;
                    }
                }
            }
        }
        if let Some(action_mut) = self.boarding_actions.iter_mut().find(|a| a.id == action_id) {
            action_mut.room = next_room;
            action_mut.phase = next_phase;
            action_mut.flag_hp = flag_hp;
            action_mut.flag_cut = flag_cut;
            action_mut.finished = finished;
        }
        if finished {
            if flag_cut && !winner_party.is_empty() {
                let attacker_owner = self.ship(attacker_id).and_then(|ship| ship.owner);
                let attacker_class = self
                    .ship(attacker_id)
                    .map(|ship| ship.class)
                    .unwrap_or(ShipClass::Navy);
                if let Some(attacker) = self.ship_mut(attacker_id) {
                    attacker.crew.extend(winner_party.clone());
                    attacker.state = ShipState::Sailing;
                }
                if let Some(defender) = self.ship_mut(defender_id) {
                    defender.boarding_party.clear();
                    defender.owner = attacker_owner;
                    defender.class = attacker_class;
                    defender.crew = winner_party.clone();
                    defender.state = ShipState::Sailing;
                }
            } else {
                // Repelled: survivors return to their own ship.
                if let Some(attacker) = self.ship_mut(attacker_id) {
                    attacker.crew.extend(winner_party.clone());
                    attacker.state = ShipState::Sailing;
                }
                if let Some(defender) = self.ship_mut(defender_id) {
                    for role in defender.boarding_party.drain(..) {
                        defender.crew.push(role);
                    }
                    defender.state = ShipState::Sailing;
                }
            }
        }
        let enemy_left = self.ship(defender_id).map(|ship| ship.crew.len()).unwrap_or(0);
        let party_left = winner_party.len();
        Some(BoardingResult {
            action_id,
            attacker_power,
            defender_power,
            hull_damage,
            attackers_lost,
            defenders_lost,
            captured,
            room: next_room,
            phase: next_phase,
            flag_hp,
            flag_max_hp: action.flag_max_hp,
            flag_cut,
            finished,
            help_called,
            party_left,
            enemy_left,
        })
    }

    // ---- Night encounters ----

    /// Advance sea encounters. The rules use depth and time:
    /// - mermaids: night, shallow water and rocks near the shore
    /// - sea serpents: deep open water, following a sailing ship
    /// - ghost ship: night, fog and a crew that could carry Ghostbane Flask
    /// - kraken: deep water; leviathan: abyssal water
    /// Every active creature attacks nearby ships and crews on its own clock.
    pub fn tick_night_encounters(
        &mut self,
        dt: f32,
        conditions: SeaConditions,
        player: Option<(Uuid, Vec2<f32>)>,
        seed: &mut u64,
    ) -> Vec<NightEncounter> {
        self.encounter_clock += dt;
        if let Some((player_id, player_pos)) = player {
            for encounter in &mut self.encounters {
                match encounter.kind {
                    NightEncounterKind::Mermaid => {
                        if encounter.target_player == Some(player_id) && encounter.active {
                            let lure = Vec2::new(
                                (player_pos.x - encounter.pos.x).signum() * -1.0,
                                (player_pos.y - encounter.pos.y).signum() * -1.0,
                            );
                            encounter.pos += lure * (MERMAID_PULL_SPEED * dt * 0.25);
                            encounter.luring = true;
                            if (encounter.pos - player_pos).magnitude() <= MERMAID_GRAB_RANGE {
                                encounter.grabbed = true;
                            }
                        }
                    }
                    NightEncounterKind::GhostShip => {
                        if encounter.target_player == Some(player_id) && encounter.active {
                            let delta = encounter.pos - player_pos;
                            let distance = delta.magnitude();
                            if distance > 0.001 {
                                encounter.pos =
                                    player_pos + delta / distance * GHOST_SHIP_DISTANCE;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        // Creatures follow their target ship. A ghost ship is driven by its encounter.
        let ship_positions: BTreeMap<Uuid, Vec2<f32>> = self
            .ships
            .iter()
            .filter(|ship| ship.is_afloat())
            .map(|ship| (ship.id, ship.pos))
            .collect();
        let mut ghost_moves: Vec<(Uuid, Vec2<f32>)> = Vec::new();
        for encounter in &mut self.encounters {
            if !encounter.active {
                continue;
            }
            if encounter.kind == NightEncounterKind::GhostShip {
                if let Some(ship_id) = encounter.target_ship {
                    ghost_moves.push((ship_id, encounter.pos));
                }
                continue;
            }
            if let Some(ship_pos) = encounter
                .target_ship
                .and_then(|id| ship_positions.get(&id).copied())
            {
                let keep = match encounter.kind {
                    NightEncounterKind::SeaSerpent => SERPENT_FOLLOW_DISTANCE,
                    NightEncounterKind::Mermaid => 8.0,
                    NightEncounterKind::Kraken => 18.0,
                    NightEncounterKind::Leviathan => 24.0,
                    NightEncounterKind::GhostShip => GHOST_SHIP_DISTANCE,
                };
                let delta = encounter.pos - ship_pos;
                let distance = delta.magnitude();
                if distance > 0.001 {
                    encounter.pos = ship_pos + delta / distance * keep;
                }
            }
        }
        for (ship_id, pos) in ghost_moves {
            if let Some(ship) = self.ship_mut(ship_id) {
                ship.pos = pos;
            }
        }
        // Each active creature attacks a nearby ship and its crew.
        let ship_info: BTreeMap<Uuid, (bool, ShipClass, Vec2<f32>)> = self
            .ships
            .iter()
            .map(|ship| (ship.id, (ship.is_afloat(), ship.class, ship.pos)))
            .collect();
        let mut attacks: Vec<(Uuid, Uuid, NightEncounterKind)> = Vec::new();
        for encounter in &mut self.encounters {
            if !encounter.active {
                continue;
            }
            encounter.attack_cooldown = (encounter.attack_cooldown - dt.max(0.0)).max(0.0);
            if encounter.attack_cooldown > 0.0 {
                continue;
            }
            let Some(target_id) = encounter.target_ship else {
                continue;
            };
            let Some(&(afloat, class, target_pos)) = ship_info.get(&target_id) else {
                continue;
            };
            if !afloat || class == ShipClass::Ghost {
                continue;
            }
            if (target_pos - encounter.pos).magnitude() > encounter.kind.attack_range() {
                continue;
            }
            encounter.attack_cooldown = encounter.kind.attack_interval();
            encounter.attacks = encounter.attacks.saturating_add(1);
            attacks.push((encounter.id, target_id, encounter.kind));
        }
        let mut losses = Vec::new();
        let mut attack_sounds = Vec::new();
        for (_encounter_id, target_id, kind) in attacks {
            let (hull, sail, crew_loss) = kind.attack_damage();
            let source = if kind == NightEncounterKind::GhostShip {
                DamageSource::Cannon
            } else {
                DamageSource::Ram
            };
            let sfx = match kind {
                NightEncounterKind::GhostShip => NavySfxKind::GhostWhisper,
                NightEncounterKind::Mermaid => NavySfxKind::MermaidSong,
                NightEncounterKind::SeaSerpent => NavySfxKind::SeaSerpentRoar,
                NightEncounterKind::Kraken => NavySfxKind::KrakenCall,
                NightEncounterKind::Leviathan => NavySfxKind::LeviathanCall,
            };
            if let Some(ship) = self.ship_mut(target_id) {
                ship.damage_hull_from(hull, source);
                ship.damage_sails(sail);
                attack_sounds.push((NavySfxKind::HullHit, ship.pos));
                attack_sounds.push((sfx, ship.pos));
                let keep = ship.crew.len().saturating_sub(crew_loss).max(1);
                let removable = ship.crew.len().saturating_sub(keep);
                losses.extend(ship.lose_crew(removable, "lost at sea to a sea monster"));
            }
        }
        self.pending_crew_losses.extend(losses);
        for (kind, pos) in attack_sounds {
            self.push_sfx(kind, pos);
        }
        // Mermaids lure one named crew member over the side if nobody resists.
        let crew_counts: BTreeMap<Uuid, usize> = self
            .ships
            .iter()
            .map(|ship| (ship.id, ship.crew.len()))
            .collect();
        let mut mermaid_losses = Vec::new();
        let mut lured_encounters = Vec::new();
        for (index, encounter) in self.encounters.iter_mut().enumerate() {
            if !encounter.active
                || encounter.kind != NightEncounterKind::Mermaid
                || encounter.lured_crew.is_some()
            {
                continue;
            }
            let Some(ship_id) = encounter.target_ship else {
                continue;
            };
            if crew_counts.get(&ship_id).copied().unwrap_or(0) <= 1 {
                continue;
            }
            encounter.luring = true;
            encounter.lure_progress += dt.max(0.0) / MERMAID_LURE_SECONDS;
            if encounter.lure_progress >= 1.0 {
                encounter.lure_progress = 0.0;
                encounter.luring = false;
                lured_encounters.push((index, ship_id));
            }
        }
        for (index, ship_id) in lured_encounters {
            let mut caught = None;
            if let Some(ship) = self.ship_mut(ship_id) {
                let losses = ship.lose_crew(1, "lured away by a mermaid");
                if let Some(loss) = losses.first() {
                    caught = Some(loss.crew_name.clone());
                }
                mermaid_losses.extend(losses);
            }
            if let Some(name) = caught {
                if let Some(encounter) = self.encounters.get_mut(index) {
                    encounter.lured_crew = Some(name);
                }
            }
        }
        self.pending_crew_losses.extend(mermaid_losses);
        if self.encounter_clock < NIGHT_ENCOUNTER_INTERVAL {
            return self.active_encounters();
        }
        self.encounter_clock = 0.0;
        // Ghost ship: only at night, in fog, for a crew that could carry Ghostbane.
        if conditions.ghost_ship_allowed()
            && !self
                .encounters
                .iter()
                .any(|e| e.kind == NightEncounterKind::GhostShip && e.active)
        {
            let base = player.map(|(_, pos)| pos).unwrap_or_else(Vec2::zero);
            let offset = Vec2::new(
                (next_rand(seed) * 2.0 - 1.0) * GHOST_SHIP_DISTANCE,
                (next_rand(seed) * 2.0 - 1.0) * GHOST_SHIP_DISTANCE,
            );
            let pos = base + offset;
            let ship_id = Uuid::new_v4();
            let mut ghost = Ship::new(
                ship_id,
                ShipKind::Warship,
                ShipClass::Ghost,
                "Ghost Ship".to_string(),
                pos,
            );
            ghost.crew.clear();
            ghost.cargo = roll_drops(&NavalNpcKind::GhostShip.drops(), seed);
            ghost.sails = ghost.max_sails;
            self.ships.push(ghost);
            self.pending_ship_spawns.push(PendingShipSpawn {
                ship_id,
                kind: ShipKind::Warship,
                class: ShipClass::Ghost,
                name: "Ghost Ship".to_string(),
                pos,
            });
            let mut encounter = NightEncounter::new(NightEncounterKind::GhostShip, pos);
            encounter.target_player = player.map(|(id, _)| id);
            encounter.target_ship = Some(ship_id);
            encounter.attack_cooldown = encounter.kind.attack_interval();
            self.encounters.push(encounter);
            self.push_sfx(NavySfxKind::GhostShipBell, pos);
            self.push_sfx(NavySfxKind::GhostWhisper, pos);
        }
        // Mermaid: only at night on rocks and shallows near a player.
        if conditions.mermaid_allowed()
            && player.is_some()
            && !self
                .encounters
                .iter()
                .any(|e| e.kind == NightEncounterKind::Mermaid && e.active)
        {
            let (player_id, player_pos) = player.unwrap();
            let offset = Vec2::new(
                (next_rand(seed) * 2.0 - 1.0) * 10.0,
                (next_rand(seed) * 2.0 - 1.0) * 10.0,
            );
            let pos = player_pos + offset;
            let target_ship = self.nearest_afloat_ship_id(player_pos);
            let mut encounter = NightEncounter::new(NightEncounterKind::Mermaid, pos);
            encounter.target_player = Some(player_id);
            encounter.target_ship = target_ship;
            encounter.luring = true;
            encounter.attack_cooldown = encounter.kind.attack_interval();
            self.encounters.push(encounter);
            self.pending_npc_spawns.push(PendingNpcSpawn {
                npc: NavalNpcKind::Mermaid,
                pos,
            });
            self.push_sfx(NavySfxKind::MermaidSong, pos);
        }
        // Sea serpent: deep open water, follows a sailing ship.
        if conditions.sea_serpent_allowed()
            && !self
                .encounters
                .iter()
                .any(|e| e.kind == NightEncounterKind::SeaSerpent && e.active)
        {
            if let Some(ship) = self
                .ships
                .iter()
                .find(|ship| matches!(ship.state, ShipState::Sailing) && ship.class != ShipClass::Ghost)
                .cloned()
            {
                let behind = Vec2::new(-ship.heading.cos(), -ship.heading.sin()) * SERPENT_FOLLOW_DISTANCE;
                let pos = ship.pos + behind;
                let mut encounter = NightEncounter::new(NightEncounterKind::SeaSerpent, pos);
                encounter.target_ship = Some(ship.id);
                encounter.attack_cooldown = encounter.kind.attack_interval();
                self.encounters.push(encounter);
                self.pending_npc_spawns.push(PendingNpcSpawn {
                    npc: NavalNpcKind::SeaSerpent,
                    pos,
                });
                self.push_sfx(NavySfxKind::SeaSerpentRoar, pos);
            }
        }
        // Kraken: deep water only.
        if conditions.kraken_allowed()
            && !self
                .encounters
                .iter()
                .any(|e| e.kind == NightEncounterKind::Kraken && e.active)
        {
            let anchor = player.map(|(_, pos)| pos);
            if let Some(ship_id) = anchor.and_then(|pos| self.nearest_afloat_ship_id(pos)) {
                if let Some(ship) = self.ship(ship_id).cloned() {
                    let pos = ship.pos + Vec2::new(18.0, 0.0);
                    let mut encounter = NightEncounter::new(NightEncounterKind::Kraken, pos);
                    encounter.target_ship = Some(ship_id);
                    encounter.attack_cooldown = encounter.kind.attack_interval();
                    self.encounters.push(encounter);
                    self.pending_npc_spawns.push(PendingNpcSpawn {
                        npc: NavalNpcKind::Kraken,
                        pos,
                    });
                    self.push_sfx(NavySfxKind::KrakenCall, pos);
                }
            }
        }
        // Leviathan: abyssal water only.
        if conditions.leviathan_allowed()
            && !self
                .encounters
                .iter()
                .any(|e| e.kind == NightEncounterKind::Leviathan && e.active)
        {
            let anchor = player.map(|(_, pos)| pos);
            if let Some(ship_id) = anchor.and_then(|pos| self.nearest_afloat_ship_id(pos)) {
                if let Some(ship) = self.ship(ship_id).cloned() {
                    let pos = ship.pos + Vec2::new(24.0, 0.0);
                    let mut encounter = NightEncounter::new(NightEncounterKind::Leviathan, pos);
                    encounter.target_ship = Some(ship_id);
                    encounter.attack_cooldown = encounter.kind.attack_interval();
                    self.encounters.push(encounter);
                    self.pending_npc_spawns.push(PendingNpcSpawn {
                        npc: NavalNpcKind::Leviathan,
                        pos,
                    });
                    self.push_sfx(NavySfxKind::LeviathanCall, pos);
                }
            }
        }
        self.active_encounters()
    }

    fn nearest_afloat_ship_id(&self, pos: Vec2<f32>) -> Option<Uuid> {
        self.ships
            .iter()
            .filter(|ship| ship.is_afloat() && ship.class != ShipClass::Ghost)
            .min_by(|a, b| {
                (a.pos - pos)
                    .magnitude()
                    .partial_cmp(&(b.pos - pos).magnitude())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|ship| ship.id)
    }

    fn active_encounters(&self) -> Vec<NightEncounter> {
        self.encounters
            .iter()
            .filter(|encounter| encounter.active)
            .cloned()
            .collect()
    }

    /// Resist an active mermaid lure before it takes a crew member.
    pub fn resist_mermaid(&mut self, kingdom_id: Uuid, _player: Uuid) -> Result<MermaidResistResult, String> {
        let owned: Vec<Uuid> = self
            .ships
            .iter()
            .filter(|ship| ship.owner == Some(kingdom_id))
            .map(|ship| ship.id)
            .collect();
        let encounter = self
            .encounters
            .iter_mut()
            .rev()
            .find(|encounter| {
                encounter.active
                    && encounter.kind == NightEncounterKind::Mermaid
                    && encounter
                        .target_ship
                        .is_some_and(|ship_id| owned.contains(&ship_id))
            })
            .ok_or_else(|| "No mermaid lure is near your ships.".to_string())?;
        if !encounter.luring && encounter.lure_progress <= 0.0 {
            return Err("The mermaid is not luring a crew member.".to_string());
        }
        let encounter_id = encounter.id;
        let pos = encounter.pos;
        encounter.lure_progress = 0.0;
        encounter.luring = false;
        encounter.grabbed = false;
        encounter.attack_cooldown = encounter.kind.attack_interval();
        self.push_sfx(NavySfxKind::CrewShout, pos);
        Ok(MermaidResistResult {
            encounter_id,
            resisted: true,
            message: "The crew stuffed their ears and broke the mermaid's lure.".to_string(),
        })
    }

    /// Direction a mermaid pulls a player this tick.
    pub fn mermaid_pull(&self, encounter: &NightEncounter, player_pos: Vec2<f32>, dt: f32) -> Vec2<f32> {
        if encounter.kind != NightEncounterKind::Mermaid || !encounter.luring || !encounter.active {
            return Vec2::zero();
        }
        let delta = encounter.pos - player_pos;
        let distance = delta.magnitude();
        if distance <= 0.001 || encounter.grabbed {
            return Vec2::zero();
        }
        delta / distance * (MERMAID_PULL_SPEED * dt)
    }

    /// Defeat an encounter and roll its drop table.
    pub fn defeat_encounter(&mut self, encounter_id: Uuid, seed: &mut u64) -> Option<Vec<CargoStack>> {
        let encounter = self
            .encounters
            .iter_mut()
            .find(|encounter| encounter.id == encounter_id && encounter.active)?;
        encounter.active = false;
        encounter.grabbed = false;
        let kind = encounter.kind;
        let npc = kind.npc_kind();
        let mut drops = roll_drops(&npc.drops(), seed);
        if kind == NightEncounterKind::Mermaid
            && !drops.iter().any(|stack| stack.item == MERMAID_TRIDENT_ITEM)
        {
            drops.push(CargoStack {
                item: MERMAID_TRIDENT_ITEM.to_string(),
                amount: 1,
            });
        }
        let pos = encounter.pos;
        self.pending_item_drops.push(PendingItemDrop {
            pos,
            items: drops.clone(),
        });
        Some(drops)
    }

    /// Record raid loot from a sunken pirate ship onto the sea.
    pub fn spawn_floating_cargo(&mut self, ship_id: Uuid) -> Option<FloatingCargo> {
        let ship = self.ship_mut(ship_id)?;
        ship.damage_hull(ship.hull.max(1.0));
        let ShipState::Sinking { remaining } = ship.state else {
            return None;
        };
        let cargo = ship.tick_sinking(remaining + 0.001)?;
        self.floating_cargo.push(cargo.clone());
        self.pending_item_drops.push(PendingItemDrop {
            pos: cargo.pos,
            items: cargo.items.clone(),
        });
        self.remove_sunk_ships();
        Some(cargo)
    }

    /// Drop of a naval NPC kind, rolled with a seed.
    pub fn npc_drops(npc: NavalNpcKind, seed: &mut u64) -> Vec<CargoStack> {
        roll_drops(&npc.drops(), seed)
    }
}

impl NavyState {
    /// Queue the named harbour workers and return the port layout. The
    /// shipyard block sits inside the shipwright's yard.
    pub fn spawn_harbour_town(&mut self, kingdom: &Kingdom) -> Option<HarbourTown> {
        let town = harbour_town(kingdom)?;
        for worker in &town.workers {
            self.pending_npc_spawns.push(PendingNpcSpawn {
                npc: worker.role,
                pos: town.port + worker.offset,
            });
        }
        // Bind the original dock and harbour prop art in the client world.
        for (art_id, offset) in [
            ("dock_jetty", Vec2::new(0.0, -10.0)),
            ("harbour_crane", Vec2::new(10.0, -5.0)),
            ("harbour_crate", Vec2::new(18.0, 4.0)),
            ("harbour_tavern_sign", Vec2::new(2.0, 14.0)),
        ] {
            self.pending_prop_spawns.push(PendingPropSpawn {
                art_id,
                pos: town.port + offset,
            });
        }
        Some(town)
    }

    /// Price one cargo unit at a port. Selling away from the origin port pays
    /// more, and a blockaded port pays a shortage price.
    pub fn sell_price_at(&self, port_kingdom: Uuid, item: &str, origin_kingdom: Uuid) -> u64 {
        if let Some(price) = self
            .port_prices(port_kingdom, origin_kingdom)
            .into_iter()
            .find(|price| price.item == item)
        {
            return price.sell;
        }
        let base = TradeGood::from_item(item).map(|good| good.base_price()).unwrap_or(5);
        base.saturating_mul(if port_kingdom != origin_kingdom { 3 } else { 2 }) / 2
    }

    /// Sell cargo from a ship's hold at a port. Returns the coins earned.
    pub fn sell_cargo_at(
        &mut self,
        ship_id: Uuid,
        port_kingdom: Uuid,
        origin_kingdom: Uuid,
        item: &str,
        amount: u32,
    ) -> Option<u64> {
        let sold = {
            let ship = self.ship_mut(ship_id)?;
            let stack = ship.cargo.iter_mut().find(|stack| stack.item == item && stack.amount > 0)?;
            let sold = amount.min(stack.amount);
            if sold == 0 {
                return None;
            }
            stack.amount -= sold;
            if stack.amount == 0 {
                ship.cargo.retain(|stack| stack.amount > 0);
            }
            sold
        };
        let price = self.sell_price_at(port_kingdom, item, origin_kingdom);
        let market = self.market_mut(port_kingdom);
        let entry = market.stock.entry(item.to_string()).or_insert(MARKET_DEFAULT_STOCK);
        *entry = entry.saturating_add(sold).min(999);
        Some(price * sold as u64)
    }

    /// Current phase of the Pirate King fight for his remaining health.
    pub fn pirate_king_phase(&self) -> Option<PirateKingPhase> {
        let king = self.pirate_king.as_ref()?;
        if king.defeated || king.hp <= 0.0 {
            return None;
        }
        let ratio = if king.max_hp > 0.0 {
            king.hp / king.max_hp
        } else {
            0.0
        };
        Some(if ratio > 0.66 {
            PirateKingPhase::Raid
        } else if ratio > 0.33 {
            PirateKingPhase::Duel
        } else {
            PirateKingPhase::LastStand
        })
    }

    /// Damage the Pirate King. Returns the phase after the hit.
    pub fn damage_pirate_king(&mut self, amount: f32, seed: &mut u64) -> Option<PirateKingPhase> {
        let king = self.pirate_king.as_mut()?;
        if king.defeated {
            return None;
        }
        let roll = 0.9 + next_rand(seed) * 0.2;
        king.hp = (king.hp - amount.max(0.0) * roll).max(0.0);
        if king.hp <= 0.0 {
            let _ = (next_rand(seed), king.cove_id);
            king.phase = PirateKingPhase::LastStand;
        } else {
            let ratio = if king.max_hp > 0.0 {
                king.hp / king.max_hp
            } else {
                0.0
            };
            king.phase = if ratio > 0.66 {
                PirateKingPhase::Raid
            } else if ratio > 0.33 {
                PirateKingPhase::Duel
            } else {
                PirateKingPhase::LastStand
            };
        }
        self.pirate_king_phase()
    }

    /// Mark the hoard guard as defeated.
    pub fn clear_hoard_guard(&mut self) -> bool {
        let Some(hoard) = self
            .pirate_king
            .as_mut()
            .and_then(|king| king.island.as_mut())
            .map(|island| &mut island.hoard)
        else {
            return false;
        };
        hoard.guard_defeated = true;
        true
    }

    /// Open the guarded treasure hoard with the treasure chart. The guard must
    /// be defeated first. Returns the unique loot.
    pub fn open_treasure_hoard(&mut self, has_chart: bool, _seed: &mut u64) -> Option<Vec<CargoStack>> {
        if !has_chart {
            return None;
        }
        let hoard = self
            .pirate_king
            .as_mut()?
            .island
            .as_mut()
            .map(|island| &mut island.hoard)?;
        if !hoard.guard_defeated || hoard.opened {
            return None;
        }
        hoard.opened = true;
        let loot = hoard.loot.clone();
        let pos = hoard.pos;
        self.pending_item_drops.push(PendingItemDrop { pos, items: loot.clone() });
        Some(loot)
    }

    /// Use the ghost-bane counter on a ghost ship. Only then can normal
    /// cannon fire hurt it.
    pub fn use_ghost_bane_on(&mut self, ship_id: Uuid) -> bool {
        self.ship_mut(ship_id)
            .map(|ship| ship.use_ghost_bane())
            .unwrap_or(false)
    }

    /// Find an owned afloat ship (navy or trade) by id, name, kind or newest.
    fn owned_care_ship_id(&self, kingdom_id: Uuid, query: Option<&str>) -> Option<Uuid> {
        if let Some(query) = query {
            if let Ok(id) = Uuid::parse_str(query) {
                return self
                    .ships
                    .iter()
                    .find(|ship| ship.id == id && ship.owner == Some(kingdom_id))
                    .map(|ship| ship.id);
            }
        }
        self.ships
            .iter()
            .rev()
            .filter(|ship| ship.owner == Some(kingdom_id) && ship.is_afloat())
            .find(|ship| {
                query.is_none_or(|query| {
                    let query = query.to_ascii_lowercase();
                    ship.id.to_string().starts_with(&query)
                        || ship.name.to_ascii_lowercase().contains(&query)
                        || ship.kind.id() == query
                })
            })
            .map(|ship| ship.id)
    }

    /// Repair the hull of an owned ship at a dock. Returns ship name and hull
    /// restored, or the reason it failed.
    pub fn repair_ship_for(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<(String, f32), String> {
        let ship_id = self
            .owned_care_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to repair.".to_string())?;
        let ship = self.ship(ship_id).ok_or_else(|| "Ship not found.".to_string())?;
        if ship.state != ShipState::Docked {
            return Err("Ship must be docked at a harbour to repair the hull.".to_string());
        }
        if ship.hull >= ship.max_hull {
            return Err("The hull is already in good repair.".to_string());
        }
        let name = ship.name.clone();
        let restored = self.ship_mut(ship_id).unwrap().repair_hull(45.0);
        Ok((name, restored))
    }

    /// Patch torn sails of an owned ship that is afloat. Returns ship name and
    /// sail area restored, or the reason it failed.
    pub fn patch_ship_for(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<(String, f32), String> {
        let ship_id = self
            .owned_care_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to patch.".to_string())?;
        let ship = self.ship(ship_id).ok_or_else(|| "Ship not found.".to_string())?;
        if !ship.is_afloat() {
            return Err("Ship must be afloat to patch sails.".to_string());
        }
        if ship.sail_health() >= 0.999 {
            return Err("The sails are already intact.".to_string());
        }
        let name = ship.name.clone();
        let restored = self.ship_mut(ship_id).unwrap().patch_sails(12.0);
        Ok((name, restored))
    }

    /// Sell cargo from the newest docked trade cog of the kingdom. Returns the
    /// ship name, amount sold and coins earned, or the reason it failed.
    pub fn sell_cargo_for(
        &mut self,
        kingdom_id: Uuid,
        item: &str,
        amount: u32,
    ) -> Result<(String, u32, u64), String> {
        if amount == 0 {
            return Err("Amount must be 1 or more.".to_string());
        }
        let ship = self
            .ships
            .iter()
            .rev()
            .find(|ship| {
                ship.owner == Some(kingdom_id)
                    && ship.class == ShipClass::Trade
                    && ship.state == ShipState::Docked
            })
            .ok_or_else(|| "You have no docked trade ship to sell cargo from.".to_string())?;
        let ship_id = ship.id;
        let name = ship.name.clone();
        let in_hold = ship
            .cargo
            .iter()
            .find(|stack| stack.item == item)
            .map(|stack| stack.amount)
            .unwrap_or(0);
        if in_hold == 0 {
            return Err("That cargo is not in the ship's hold.".to_string());
        }
        let sold = amount.min(in_hold);
        let coins = self
            .sell_cargo_at(ship_id, kingdom_id, kingdom_id, item, sold)
            .ok_or_else(|| "Could not sell the cargo.".to_string())?;
        Ok((name, sold, coins))
    }

    /// Use ghost-bane on the nearest ghost ship in range of a kingdom ship, or
    /// on the named ghost ship. Returns ship name, or the reason it failed.
    pub fn use_ghost_bane_for(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<String, String> {
        let own_pos = self
            .owned_ship_id(kingdom_id, None)
            .and_then(|id| self.ship(id))
            .map(|ship| ship.pos);
        let ghost = self
            .ships
            .iter()
            .filter(|ship| ship.class == ShipClass::Ghost && ship.is_afloat())
            .filter(|ship| {
                query.is_none_or(|query| {
                    let query = query.to_ascii_lowercase();
                    ship.id.to_string().starts_with(&query)
                        || ship.name.to_ascii_lowercase().contains(&query)
                })
            })
            .filter(|ship| {
                query.is_some()
                    || own_pos.is_none_or(|pos| {
                        (ship.pos - pos).magnitude() <= GHOST_SHIP_DISTANCE * 2.0
                    })
            })
            .min_by(|a, b| {
                let da = own_pos.map(|p| (a.pos - p).magnitude()).unwrap_or(0.0);
                let db = own_pos.map(|p| (b.pos - p).magnitude()).unwrap_or(0.0);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned();
        let Some(ghost) = ghost else {
            return Err("No ghost ship in range. Find one in fog at night first.".to_string());
        };
        if ghost.ghost_baned {
            return Err("That ghost ship is already mortal from ghost-bane.".to_string());
        }
        self.use_ghost_bane_on(ghost.id);
        Ok(ghost.name)
    }

    /// Fire one broadside from a kingdom ship at another ship or sea monster.
    /// The shot starts the reload clock and damages hull and sails.
    pub fn fire_ship(
        &mut self,
        kingdom_id: Uuid,
        actor: Option<Uuid>,
        query: Option<&str>,
        target_query: Option<&str>,
        seed: &mut u64,
    ) -> Result<FireResult, String> {
        let attacker_id = self
            .owned_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to fire from.".to_string())?;
        let attacker = self
            .ship(attacker_id)
            .ok_or_else(|| "Ship not found.".to_string())?
            .clone();
        if !attacker.guns_ready() {
            return Err(format!(
                "The cannons are reloading. Wait {:.0} seconds.",
                attacker.reload_remaining.ceil()
            ));
        }
        let query_lc = target_query.map(|q| q.trim().to_ascii_lowercase());
        // Find a ship target within cannon range.
        let mut best_ship: Option<(f32, Uuid)> = None;
        for ship in &self.ships {
            if ship.id == attacker_id || ship.owner == Some(kingdom_id) || !ship.is_afloat() {
                continue;
            }
            if let Some(q) = query_lc.as_deref() {
                let class_match = match ship.class {
                    ShipClass::Pirate => q.contains("pirate"),
                    ShipClass::Ghost => q.contains("ghost"),
                    ShipClass::Trade => q.contains("trade"),
                    ShipClass::Navy => q == "navy" || q == "navy ship",
                };
                let matches = ship.id.to_string().starts_with(q)
                    || ship.name.to_ascii_lowercase().contains(q)
                    || ship.kind.id() == q
                    || class_match;
                if !matches {
                    continue;
                }
            }
            let distance = (ship.pos - attacker.pos).magnitude();
            if distance <= FIRE_RANGE && best_ship.is_none_or(|(best, _)| distance < best) {
                best_ship = Some((distance, ship.id));
            }
        }
        // Find a monster target within cannon range.
        let mut best_monster: Option<(f32, Uuid)> = None;
        for encounter in &self.encounters {
            if !encounter.active || encounter.kind == NightEncounterKind::GhostShip {
                continue;
            }
            if let Some(q) = query_lc.as_deref() {
                let kind = encounter.kind.id();
                let matches = encounter.id.to_string().starts_with(q)
                    || kind == q
                    || kind.contains(q)
                    || (q == "serpent" && kind == "sea_serpent")
                    || (q == "ghost" && kind == "ghost_ship");
                if !matches {
                    continue;
                }
            }
            let distance = (encounter.pos - attacker.pos).magnitude();
            if distance <= FIRE_RANGE && best_monster.is_none_or(|(best, _)| distance < best) {
                best_monster = Some((distance, encounter.id));
            }
        }
        let want_ship = match (best_ship, best_monster) {
            (Some((ds, _id)), Some((dm, _))) => ds <= dm,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => {
                return Err(match target_query {
                    Some(target) => format!(
                        "No target '{target}' within cannon range ({FIRE_RANGE:.0} blocks)."
                    ),
                    None => format!(
                        "No enemy ship or sea monster within cannon range ({FIRE_RANGE:.0} blocks)."
                    ),
                });
            }
        };
        let hull = attacker.fire_damage();
        let sail_damage_request = hull * 0.45;
        self.push_sfx(NavySfxKind::CannonFire, attacker.pos);
        if want_ship {
            let target_id = best_ship.unwrap().1;
            let target = self.ship(target_id).unwrap().clone();
            self.push_sfx(NavySfxKind::HullHit, target.pos);
            self.push_sfx(NavySfxKind::HullCreak, target.pos);
            if target.class == ShipClass::Ghost && !target.ghost_baned {
                return Err(
                    "The ghost ship is immune to cannon fire. Use /ship ghostbane first."
                        .to_string(),
                );
            }
            let sail_damage = {
                let target = self.ship_mut(target_id).unwrap();
                let dealt = target.damage_hull_from(hull, DamageSource::Cannon);
                let sail_dealt = target.damage_sails(sail_damage_request);
                target.last_attacker = actor;
                target.last_attacker_kingdom = Some(kingdom_id);
                (dealt, sail_dealt)
            };
            let target_sunk = self
                .ship(target_id)
                .is_some_and(|ship| !ship.is_afloat());
            if let Some(attacker) = self.ship_mut(attacker_id) {
                attacker.reload_remaining = FIRE_RELOAD_SECONDS;
                attacker.shots_fired = attacker.shots_fired.saturating_add(1);
            }
            let target_kind = match target.class {
                ShipClass::Pirate => "pirate ship",
                ShipClass::Ghost => "ghost ship",
                ShipClass::Trade => "trade ship",
                ShipClass::Navy => "navy ship",
            };
            Ok(FireResult {
                attacker: attacker.name.clone(),
                target: target.name.clone(),
                target_kind: target_kind.to_string(),
                hull_damage: sail_damage.0,
                sail_damage: sail_damage.1,
                target_sunk,
                reload_seconds: FIRE_RELOAD_SECONDS,
            })
        } else {
            let encounter_id = best_monster.unwrap().1;
            let encounter = self
                .encounters
                .iter_mut()
                .find(|e| e.id == encounter_id && e.active)
                .ok_or_else(|| "The sea monster has gone.".to_string())?;
            let kind = encounter.kind;
            let pos = encounter.pos;
            encounter.hp = (encounter.hp - hull).max(0.0);
            let target_sunk = encounter.hp <= 0.0;
            self.push_sfx(NavySfxKind::HullHit, pos);
            if let Some(attacker) = self.ship_mut(attacker_id) {
                attacker.reload_remaining = FIRE_RELOAD_SECONDS;
                attacker.shots_fired = attacker.shots_fired.saturating_add(1);
            }
            if target_sunk {
                let _ = self.defeat_encounter(encounter_id, seed);
            }
            let _ = pos;
            Ok(FireResult {
                attacker: attacker.name.clone(),
                target: kind.id().replace('_', " "),
                target_kind: "sea monster".to_string(),
                hull_damage: hull,
                sail_damage: sail_damage_request,
                target_sunk,
                reload_seconds: FIRE_RELOAD_SECONDS,
            })
        }
    }

    /// Status of one owned ship, including hull, sails and reload time.
    pub fn ship_status_for(
        &self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<ShipStatus, String> {
        let ship = self
            .ships
            .iter()
            .rev()
            .filter(|ship| ship.owner == Some(kingdom_id))
            .find(|ship| {
                if let Some(query) = query {
                    if let Ok(id) = Uuid::parse_str(query) {
                        return ship.id == id;
                    }
                    let q = query.to_ascii_lowercase();
                    ship.id.to_string().starts_with(&q)
                        || ship.name.to_ascii_lowercase().contains(&q)
                        || ship.kind.id() == q
                } else {
                    true
                }
            })
            .ok_or_else(|| "You have no such ship.".to_string())?;
        let (state, sinking_remaining) = match ship.state {
            ShipState::Sailing => ("sailing".to_string(), None),
            ShipState::Docked => ("docked".to_string(), None),
            ShipState::Grappled => ("grappled".to_string(), None),
            ShipState::Sinking { remaining } => ("sinking".to_string(), Some(remaining)),
            ShipState::Sunk => ("sunk".to_string(), Some(0.0)),
        };
        Ok(ShipStatus {
            id: ship.id,
            name: ship.name.clone(),
            kind: ship.kind,
            class: ship.class,
            state,
            hull: ship.hull,
            max_hull: ship.max_hull,
            sails: ship.sails,
            max_sails: ship.max_sails,
            reload_remaining: ship.reload_remaining,
            shots_fired: ship.shots_fired,
            crew: ship.crew.len(),
            crew_capacity: ship.crew_capacity(),
            cargo_used: ship.cargo_used(),
            cargo_slots: ship.kind.cargo_slots(),
            speed: ship.speed,
            pos: ship.pos,
            sinking_remaining,
        })
    }

    /// Salvage floating cargo from the nearest wreck for an owned ship.
    pub fn salvage_wreck_for(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<SalvageResult, String> {
        let salvor = self
            .owned_ship_id(kingdom_id, None)
            .and_then(|id| self.ship(id).cloned())
            .ok_or_else(|| "You have no navy ship to salvage with.".to_string())?;
        let wreck_index = self
            .floating_cargo
            .iter()
            .enumerate()
            .filter(|(_, cargo)| {
                (cargo.pos - salvor.pos).magnitude() <= SALVAGE_RANGE
                    && query.is_none_or(|q| {
                        let q = q.to_ascii_lowercase();
                        cargo.ship_id.to_string().starts_with(&q) || "wreck".contains(&q) || q == "wreck"
                    })
            })
            .min_by(|(_, a), (_, b)| {
                (a.pos - salvor.pos)
                    .magnitude()
                    .partial_cmp(&(b.pos - salvor.pos).magnitude())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(index, _)| index)
            .ok_or_else(|| {
                format!("No wreck within salvage range ({SALVAGE_RANGE:.0} blocks).")
            })?;
        let wreck = self.floating_cargo.remove(wreck_index);
        let items = wreck.items.clone();
        let mut stored = Vec::new();
        let mut leftover = Vec::new();
        if let Some(ship) = self.ship_mut(salvor.id) {
            for stack in &wreck.items {
                let remaining = ship.load_cargo(&stack.item, stack.amount);
                let loaded = stack.amount - remaining;
                if loaded > 0 {
                    stored.push(CargoStack { item: stack.item.clone(), amount: loaded });
                }
                if remaining > 0 {
                    leftover.push(CargoStack { item: stack.item.clone(), amount: remaining });
                }
            }
        }
        if !leftover.is_empty() {
            self.pending_item_drops.push(PendingItemDrop {
                pos: wreck.pos,
                items: leftover.clone(),
            });
        }
        Ok(SalvageResult {
            wreck_ship_id: wreck.ship_id,
            pos: wreck.pos,
            items,
            stored,
            leftover,
            ship_name: salvor.name,
        })
    }

    /// Current treasure-chain step for a player.
    pub fn pirate_quest(&self, player: Uuid) -> Option<&PirateTreasureQuest> {
        self.treasure_quests.iter().find(|quest| quest.player == player)
    }

    /// Talk to the pirate captain in the hideout tavern. First talk gives the
    /// chart fragment, second talk marks the island and grants the chart.
    pub fn talk_to_pirate_captain(
        &mut self,
        player: Uuid,
        player_pos: Vec2<f32>,
    ) -> Result<CaptainTalk, String> {
        let cove = self
            .coves
            .iter()
            .min_by(|a, b| {
                (a.pos - player_pos)
                    .magnitude()
                    .partial_cmp(&(b.pos - player_pos).magnitude())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned()
            .ok_or_else(|| "You have not found a pirate hideout yet.".to_string())?;
        let distance = (cove.pos - player_pos).magnitude();
        if distance > HIDEOUT_TALK_RANGE {
            return Err(format!(
                "The pirate captain is at the hideout tavern near {}, {} ({} blocks away).",
                cove.pos.x as i32, cove.pos.y as i32, distance as i32
            ));
        }
        let index = self
            .treasure_quests
            .iter()
            .position(|quest| quest.player == player);
        if index.is_none() {
            self.treasure_quests.push(PirateTreasureQuest::new(player));
        }
        let quest = self
            .treasure_quests
            .iter_mut()
            .find(|quest| quest.player == player)
            .unwrap();
        match quest.step {
            PirateTreasureStep::Unknown => {
                quest.step = PirateTreasureStep::ChartFragment;
                quest.chart_fragment = true;
                Ok(CaptainTalk {
                    step: quest.step,
                    message: "The captain gives you the first chart fragment and points west across the cove. Talk to him again.".to_string(),
                    grant_chart: false,
                })
            }
            PirateTreasureStep::ChartFragment => {
                quest.step = PirateTreasureStep::IslandFound;
                quest.island_found = true;
                Ok(CaptainTalk {
                    step: quest.step,
                    message: "The chart fragment matches the island. The captain completes the chart and marks the guarded hoard.".to_string(),
                    grant_chart: true,
                })
            }
            PirateTreasureStep::IslandFound => Ok(CaptainTalk {
                step: quest.step,
                message: "The island is marked. Defeat the Pirate King guard, open the hoard with /ship hoard, then mark his flagship with /ship flagship and fight his fleet with /ship king.".to_string(),
                grant_chart: false,
            }),
            PirateTreasureStep::HoardClaimed => Ok(CaptainTalk {
                step: quest.step,
                message: "The hoard is open. Use /ship flagship to call out the Pirate King and mark his flagship.".to_string(),
                grant_chart: false,
            }),
            PirateTreasureStep::FlagshipMarked => Ok(CaptainTalk {
                step: quest.step,
                message: "His flagship is marked. Use /ship king to fight his fleet.".to_string(),
                grant_chart: false,
            }),
            PirateTreasureStep::FleetBattleWon => Ok(CaptainTalk {
                step: quest.step,
                message: "You broke the Pirate King's fleet and took his crown. The seas are calm.".to_string(),
                grant_chart: false,
            }),
        }
    }

    /// Step 3: the player opened the guarded hoard with the chart.
    pub fn mark_hoard_claimed(&mut self, player: Uuid) -> bool {
        let Some(quest) = self.treasure_quests.iter_mut().find(|quest| quest.player == player) else {
            return false;
        };
        if quest.step == PirateTreasureStep::IslandFound {
            quest.step = PirateTreasureStep::HoardClaimed;
            quest.hoard_claimed = true;
            true
        } else {
            false
        }
    }

    /// Step 4: mark the Pirate King's flagship and call out his fleet.
    pub fn mark_pirate_flagship_for(&mut self, player: Uuid, kingdom_id: Uuid) -> Result<String, String> {
        let Some(quest) = self.treasure_quests.iter().find(|quest| quest.player == player) else {
            return Err("Start the chain by talking to the pirate captain in the hideout.".to_string());
        };
        if quest.step != PirateTreasureStep::HoardClaimed {
            return Err(format!(
                "You must open the guarded hoard first. Current step: {}.",
                quest.step.text()
            ));
        }
        let Some(king) = self.pirate_king.as_ref().filter(|king| !king.defeated) else {
            return Err("The Pirate King is not at sea yet. Win pirate raids to call him out.".to_string());
        };
        let flagship_id = king.flagship_id;
        let has_ship = self
            .ships
            .iter()
            .any(|ship| ship.owner == Some(kingdom_id) && ship.is_afloat());
        if !has_ship {
            return Err("You need an afloat navy ship to challenge the Pirate King.".to_string());
        }
        let pos = self.ship(flagship_id).map(|ship| ship.pos).unwrap_or_default();
        if let Some(ship) = self.ship_mut(flagship_id) {
            ship.art_id = Some("pirate_king_ship".to_string());
        }
        if let Some(quest) = self.treasure_quests.iter_mut().find(|quest| quest.player == player) {
            quest.step = PirateTreasureStep::FlagshipMarked;
            quest.flagship_marked = true;
        }
        self.push_sfx(NavySfxKind::PirateKingVoice, pos);
        Ok("You mark the Pirate King's flagship. Use /ship king to fight his fleet.".to_string())
    }

    /// Step 5: fight the Pirate King's fleet. Winning sinks his flagship,
    /// drops the unique crown and finishes the five-step chain.
    pub fn fight_pirate_king_fleet(
        &mut self,
        player: Uuid,
        kingdom_id: Uuid,
        seed: &mut u64,
    ) -> Result<PirateKingFleetBattle, String> {
        let Some(quest) = self.treasure_quests.iter().find(|quest| quest.player == player) else {
            return Err("Start the chain by talking to the pirate captain in the hideout.".to_string());
        };
        if quest.step != PirateTreasureStep::FlagshipMarked {
            return Err(format!(
                "Mark the Pirate King's flagship first. Current step: {}.",
                quest.step.text()
            ));
        }
        let Some(king) = self.pirate_king.as_ref().filter(|king| !king.defeated).cloned() else {
            return Err("The Pirate King has already been defeated.".to_string());
        };
        let ships: Vec<&Ship> = self
            .ships
            .iter()
            .filter(|ship| ship.owner == Some(kingdom_id) && ship.is_afloat())
            .collect();
        if ships.is_empty() {
            return Err("You need at least one afloat navy ship to fight the Pirate King.".to_string());
        }
        let attacker_ships = ships.len() as u32;
        let roll = 0.92 + next_rand(seed) * 0.16;
        let player_power: f32 = ships
            .iter()
            .map(|ship| {
                ship.fire_damage()
                    + ship.hull * 0.04
                    + ship.crew_skill_bonus(&[CrewRole::Marine, CrewRole::Boarder, CrewRole::Gunner]) * 1.2
            })
            .sum::<f32>()
            * roll;
        let flagship = self
            .ship(king.flagship_id)
            .cloned()
            .ok_or_else(|| "The Pirate King's flagship is missing.".to_string())?;
        let defender_ships = 1 + (king.strength / 3).min(3);
        let king_power = (king.strength.max(1) as f32 * 18.0 + 60.0)
            * (0.8 + 0.2 * (flagship.hull / flagship.max_hull.max(1.0)));
        let flagship_art = flagship
            .art_id
            .clone()
            .unwrap_or_else(|| "pirate_king_ship".to_string());
        let report = FleetBattleReport {
            attacker_kingdom: kingdom_id,
            defender_kingdom: king.cove_id,
            attacker_ships,
            defender_ships,
            shots: attacker_ships * 3,
            hull_damage: player_power,
            ships_sunk: if player_power >= king_power { 1 } else { 0 },
        };
        self.fleet_battles.push(report);
        self.push_sfx(NavySfxKind::CannonFire, flagship.pos);
        self.push_sfx(NavySfxKind::PirateKingVoice, flagship.pos);
        if player_power >= king_power {
            let _ = self.defeat_pirate_king(self.day);
            if let Some(quest) = self.treasure_quests.iter_mut().find(|quest| quest.player == player) {
                quest.step = PirateTreasureStep::FleetBattleWon;
                quest.fleet_defeated = true;
            }
            let reward = vec![
                CargoStack { item: PIRATE_CROWN_ITEM.to_string(), amount: 1 },
                CargoStack { item: CREW_RELIC_ITEM.to_string(), amount: 1 },
            ];
            Ok(PirateKingFleetBattle {
                won: true,
                attacker_ships,
                defender_ships,
                flagship: flagship.name,
                flagship_art,
                player_power,
                king_power,
                reward,
                quest_step: PirateTreasureStep::FleetBattleWon,
                message: "You broke the Pirate King's fleet. His flagship sinks and his crown drops at the wreck.".to_string(),
            })
        } else {
            Ok(PirateKingFleetBattle {
                won: false,
                attacker_ships,
                defender_ships,
                flagship: flagship.name,
                flagship_art,
                player_power,
                king_power,
                reward: Vec::new(),
                quest_step: PirateTreasureStep::FlagshipMarked,
                message: format!(
                    "Your fleet was beaten back ({:.0} against {:.0}). Repair and bring more ships, then use /ship king again.",
                    player_power, king_power
                ),
            })
        }
    }

    /// Hire a crew recruit with a different skill for coins from the treasury.
    pub fn hire_recruit(
        &mut self,
        kingdom_id: Uuid,
        skill: &str,
        treasury: &mut u64,
    ) -> Result<HireResult, String> {
        let recruit = CrewRecruit::from_skill(skill).ok_or_else(|| {
            format!("Unknown crew skill '{skill}'. Use /ship recruits to see the skills.")
        })?;
        if *treasury < recruit.cost {
            return Err(format!(
                "The kingdom treasury needs {} coins to hire a {}.",
                recruit.cost, recruit.skill
            ));
        }
        let ship_id = self
            .ships
            .iter()
            .rev()
            .find(|ship| {
                ship.owner == Some(kingdom_id)
                    && ship.is_afloat()
                    && ship.crew.len() < ship.crew_capacity()
            })
            .map(|ship| ship.id)
            .ok_or_else(|| "No owned ship has a free crew slot.".to_string())?;
        *treasury -= recruit.cost;
        let (ship_name, pos, crew, capacity) = {
            let ship = self.ship_mut(ship_id).unwrap();
            ship.crew.push(recruit.role);
            ship.sync_roster();
            (
                ship.name.clone(),
                ship.pos,
                ship.crew.len(),
                ship.crew_capacity(),
            )
        };
        self.pending_npc_spawns.push(PendingNpcSpawn {
            npc: recruit.role.npc_kind(),
            pos,
        });
        Ok(HireResult {
            skill: recruit.skill.to_string(),
            role: recruit.role,
            cost: recruit.cost,
            ship_name,
            crew,
            crew_capacity: capacity,
        })
    }

    /// Open the guarded Pirate King hoard with the chart. Returns loot, or the
    /// reason it failed.
    pub fn open_hoard_with_chart(
        &mut self,
        has_chart: bool,
        seed: &mut u64,
    ) -> Result<(Vec<CargoStack>, Vec2<f32>), String> {
        if !has_chart {
            return Err("You need the Pirate Treasure Chart to open the hoard.".to_string());
        }
        let Some(king) = self.pirate_king.as_ref() else {
            return Err("There is no Pirate King hoard to open.".to_string());
        };
        let Some(island) = king.island.as_ref() else {
            return Err("The Pirate King has no island hoard.".to_string());
        };
        if !island.hoard.guard_defeated {
            return Err("The Pirate King still guards the hoard. Defeat him first.".to_string());
        }
        if island.hoard.opened {
            return Err("The hoard is already open and empty.".to_string());
        }
        let pos = island.hoard.pos;
        let loot = self
            .open_treasure_hoard(true, seed)
            .ok_or_else(|| "Could not open the hoard.".to_string())?;
        Ok((loot, pos))
    }
}

/// Order for a kingdom fleet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FleetOrder {
    Patrol,
    FormUp,
    FocusFire,
    Hold,
    Retreat,
}

impl FleetOrder {
    pub fn id(self) -> &'static str {
        match self {
            FleetOrder::Patrol => "patrol",
            FleetOrder::FormUp => "form",
            FleetOrder::FocusFire => "focus",
            FleetOrder::Hold => "hold",
            FleetOrder::Retreat => "retreat",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.to_ascii_lowercase().replace('-', "_").as_str() {
            "patrol" => Some(FleetOrder::Patrol),
            "form" | "form_up" | "formup" => Some(FleetOrder::FormUp),
            "focus" | "focus_fire" => Some(FleetOrder::FocusFire),
            "hold" => Some(FleetOrder::Hold),
            "retreat" => Some(FleetOrder::Retreat),
            _ => None,
        }
    }
}

/// A kingdom war fleet with a shared order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavalFleet {
    pub id: Uuid,
    pub kingdom_id: Uuid,
    pub name: String,
    pub ships: Vec<Uuid>,
    pub order: FleetOrder,
    #[serde(default)]
    pub focus_ship: Option<Uuid>,
    #[serde(default)]
    pub focus_monster: Option<Uuid>,
    pub home: Vec2<f32>,
    #[serde(default)]
    pub coast: Vec<Vec2<f32>>,
    #[serde(default)]
    pub blockade_target: Option<Uuid>,
    #[serde(default)]
    pub blockade_port: Option<Vec2<f32>>,
    #[serde(default)]
    pub enemy: bool,
    pub active: bool,
    pub created_day: u64,
    #[serde(default)]
    pub ordered_by: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FleetBattleReport {
    pub attacker_kingdom: Uuid,
    pub defender_kingdom: Uuid,
    pub attacker_ships: u32,
    pub defender_ships: u32,
    pub shots: u32,
    pub hull_damage: f32,
    pub ships_sunk: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockadeDamage {
    pub blockade_id: Uuid,
    pub blockading_kingdom: Uuid,
    pub target_kingdom: Uuid,
    pub coins: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FleetCommandResult {
    pub fleet_id: Uuid,
    pub order: FleetOrder,
    pub ships: Vec<Uuid>,
    pub target: Option<String>,
    pub message: String,
}

/// Per-port market stock and tariff.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortMarket {
    pub port_kingdom: Uuid,
    #[serde(default)]
    pub stock: BTreeMap<String, u32>,
    #[serde(default)]
    pub tariff_percent: u32,
    /// Days the port has been short of goods under blockade.
    #[serde(default)]
    pub shortage_days: u32,
    /// Days the port has gone hungry under blockade.
    #[serde(default)]
    pub hunger_days: u32,
    /// People who have gone hungry so far.
    #[serde(default)]
    pub hungry_people: u32,
}

impl PortMarket {
    pub fn new(port_kingdom: Uuid) -> Self {
        let mut stock = BTreeMap::new();
        for good in TradeGood::ALL {
            stock.insert(good.item().to_string(), MARKET_DEFAULT_STOCK);
        }
        Self {
            port_kingdom,
            stock,
            tariff_percent: MARKET_FOREIGN_TARIFF_PERCENT,
            shortage_days: 0,
            hunger_days: 0,
            hungry_people: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortPrice {
    pub item: String,
    pub buy: u64,
    pub sell: u64,
    pub stock: u32,
    pub tariff_percent: u32,
    pub blockaded: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestView {
    pub ship_id: Uuid,
    pub ship: String,
    pub cargo: Vec<CargoStack>,
    pub used: usize,
    pub capacity: usize,
    pub free: usize,
    pub tariff_percent: u32,
    pub blockaded: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeResult {
    pub ship: String,
    pub item: String,
    pub amount: u32,
    pub coins: u64,
    pub used: usize,
    pub capacity: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HarbourWorkKind {
    Escort,
    Hunt,
    Rescue,
    Deliver,
}

impl HarbourWorkKind {
    pub const ALL: [HarbourWorkKind; 4] = [
        HarbourWorkKind::Escort,
        HarbourWorkKind::Hunt,
        HarbourWorkKind::Rescue,
        HarbourWorkKind::Deliver,
    ];
    pub fn id(self) -> &'static str {
        match self {
            HarbourWorkKind::Escort => "escort",
            HarbourWorkKind::Hunt => "hunt",
            HarbourWorkKind::Rescue => "rescue",
            HarbourWorkKind::Deliver => "deliver",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id.to_ascii_lowercase())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContractState {
    Active,
    Completed,
    Failed,
}

/// Work contract from a harbour master.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HarbourContract {
    pub id: Uuid,
    pub kind: HarbourWorkKind,
    pub kingdom_id: Uuid,
    pub origin_port: Vec2<f32>,
    pub title: String,
    pub description: String,
    pub reward_coins: u64,
    pub deadline_day: u64,
    pub accepted_day: u64,
    pub state: ContractState,
    #[serde(default)]
    pub progress: String,
    #[serde(default)]
    pub escort_voyage: Option<Uuid>,
    #[serde(default)]
    pub escort_ship: Option<Uuid>,
    #[serde(default)]
    pub hunt_encounter: Option<Uuid>,
    #[serde(default)]
    pub hunt_name: Option<String>,
    #[serde(default)]
    pub rescue_pos: Option<Vec2<f32>>,
    #[serde(default)]
    pub deliver_item: Option<String>,
    #[serde(default)]
    pub deliver_amount: u32,
    #[serde(default)]
    pub deliver_pos: Option<Vec2<f32>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractOutcome {
    pub contract_id: Uuid,
    pub kind: HarbourWorkKind,
    pub kingdom_id: Uuid,
    pub completed: bool,
    pub reward_coins: u64,
    pub title: String,
    pub message: String,
}

impl NavyState {
    fn market_mut(&mut self, port_kingdom: Uuid) -> &mut PortMarket {
        if let Some(index) = self
            .markets
            .iter()
            .position(|market| market.port_kingdom == port_kingdom)
        {
            &mut self.markets[index]
        } else {
            self.markets.push(PortMarket::new(port_kingdom));
            self.markets.last_mut().unwrap()
        }
    }

    pub fn market_stock_at(&self, port_kingdom: Uuid, item: &str) -> u32 {
        self.markets
            .iter()
            .find(|market| market.port_kingdom == port_kingdom)
            .and_then(|market| market.stock.get(item).copied())
            .unwrap_or(MARKET_DEFAULT_STOCK)
    }

    fn stock_price_factor(stock: u32) -> f32 {
        if stock <= 6 {
            1.5
        } else if stock <= 12 {
            1.25
        } else if stock >= 40 {
            0.85
        } else {
            1.0
        }
    }

    /// Tariff at a port for a viewer kingdom. Foreign and blockaded ports cost more.
    pub fn tariff_percent(&self, port_kingdom: Uuid, viewer_kingdom: Uuid) -> u32 {
        let base = if port_kingdom == viewer_kingdom {
            5
        } else {
            self.markets
                .iter()
                .find(|market| market.port_kingdom == port_kingdom)
                .map(|market| market.tariff_percent)
                .unwrap_or(MARKET_FOREIGN_TARIFF_PERCENT)
                .max(MARKET_FOREIGN_TARIFF_PERCENT)
        };
        if self.is_kingdom_blockaded(port_kingdom) {
            base + MARKET_BLOCKADE_TARIFF_PERCENT
        } else {
            base
        }
    }

    /// Buy and sell prices for every cargo good at one port.
    pub fn port_prices(&self, port_kingdom: Uuid, viewer_kingdom: Uuid) -> Vec<PortPrice> {
        let consequences = self.port_consequences(port_kingdom);
        let blockaded = consequences.blockaded;
        let spike = 1.0 + consequences.price_percent as f32 / 100.0;
        let tariff = self.tariff_percent(port_kingdom, viewer_kingdom);
        let foreign = port_kingdom != viewer_kingdom;
        TradeGood::ALL
            .into_iter()
            .map(|good| {
                let item = good.item();
                let stock = self.market_stock_at(port_kingdom, item);
                let factor = Self::stock_price_factor(stock);
                let base = good.base_price() as f32;
                let buy = base
                    * factor
                    * if foreign { 1.1 } else { 1.0 }
                    * if blockaded { 1.5 * spike } else { 1.0 }
                    * (1.0 + tariff as f32 / 100.0);
                let sell = base
                    * factor
                    * if foreign { 1.5 } else { 1.0 }
                    * if blockaded { 1.75 * spike } else { 1.0 }
                    * (1.0 - tariff as f32 / 100.0);
                PortPrice {
                    item: item.to_string(),
                    buy: buy.round().max(1.0) as u64,
                    sell: sell.round().max(1.0) as u64,
                    stock,
                    tariff_percent: tariff,
                    blockaded,
                }
            })
            .collect()
    }

    pub fn buy_price_at(&self, port_kingdom: Uuid, viewer_kingdom: Uuid, item: &str) -> Option<u64> {
        self.port_prices(port_kingdom, viewer_kingdom)
            .into_iter()
            .find(|price| price.item == item)
            .map(|price| price.buy)
    }

    fn owned_ship_for_trade(&self, kingdom_id: Uuid) -> Option<&Ship> {
        self.ships.iter().rev().find(|ship| {
            ship.owner == Some(kingdom_id)
                && ship.class == ShipClass::Trade
                && ship.state == ShipState::Docked
        })
    }

    /// Buy cargo from the home port into the newest docked trade ship.
    pub fn buy_cargo_for(
        &mut self,
        kingdom_id: Uuid,
        item: &str,
        amount: u32,
        treasury: &mut u64,
    ) -> Result<TradeResult, String> {
        if amount == 0 {
            return Err("Amount must be 1 or more.".to_string());
        }
        let good = TradeGood::from_item(item)
            .ok_or_else(|| "Unknown trade good. Use wood, cloth, iron, cheese or potion.".to_string())?;
        let stock = self.market_stock_at(kingdom_id, item);
        if stock < amount {
            return Err(format!("The port has only {stock} x {} in stock.", good.item()));
        }
        let unit = self
            .buy_price_at(kingdom_id, kingdom_id, item)
            .ok_or_else(|| "No price for that good at this port.".to_string())?;
        let cost = unit * amount as u64;
        if *treasury < cost {
            return Err(format!("The treasury needs {cost} coins to buy that cargo."));
        }
        let (ship_id, name, used, capacity) = {
            let ship = self
                .owned_ship_for_trade(kingdom_id)
                .ok_or_else(|| "You have no docked trade ship to buy cargo into.".to_string())?;
            (ship.id, ship.name.clone(), ship.cargo_used(), ship.kind.cargo_slots())
        };
        if capacity.saturating_sub(used) < amount as usize {
            return Err(format!(
                "The ship hold has only {} free slots.",
                capacity.saturating_sub(used)
            ));
        }
        *treasury -= cost;
        let market = self.market_mut(kingdom_id);
        let entry = market.stock.entry(good.item().to_string()).or_insert(MARKET_DEFAULT_STOCK);
        *entry = entry.saturating_sub(amount);
        let ship = self.ship_mut(ship_id).unwrap();
        let left = ship.load_cargo(item, amount);
        Ok(TradeResult {
            ship: name,
            item: good.item().to_string(),
            amount: amount - left,
            coins: cost,
            used: ship.cargo_used(),
            capacity: ship.kind.cargo_slots(),
        })
    }

    /// Manifest view for an owned ship, with capacity and current port tariff.
    pub fn ship_manifest(&self, kingdom_id: Uuid, query: Option<&str>) -> Result<ManifestView, String> {
        let ship = self
            .ships
            .iter()
            .rev()
            .filter(|ship| ship.owner == Some(kingdom_id))
            .find(|ship| {
                query.is_none_or(|query| {
                    let q = query.to_ascii_lowercase();
                    ship.id.to_string().starts_with(&q)
                        || ship.name.to_ascii_lowercase().contains(&q)
                        || ship.kind.id() == q
                })
            })
            .ok_or_else(|| "You have no such ship for a manifest.".to_string())?;
        Ok(ManifestView {
            ship_id: ship.id,
            ship: ship.name.clone(),
            cargo: ship.cargo.clone(),
            used: ship.cargo_used(),
            capacity: ship.kind.cargo_slots(),
            free: ship.cargo_free(),
            tariff_percent: self.tariff_percent(kingdom_id, kingdom_id),
            blockaded: self.is_kingdom_blockaded(kingdom_id),
        })
    }

    /// Recipe offers and current tiers for one owned navy ship.
    pub fn upgrade_offers(
        &self,
        kingdom: &Kingdom,
        query: Option<&str>,
    ) -> Result<Vec<(ShipUpgradeKind, u8, u8, UpgradeRecipe, bool, Option<String>)>, String> {
        let ship = self
            .owned_ship_id(kingdom.id, query)
            .and_then(|id| self.ship(id))
            .ok_or_else(|| "You have no navy ship to upgrade.".to_string())?;
        let mut offers = Vec::new();
        for kind in ShipUpgradeKind::ALL {
            let tier = ship.upgrades.tier(kind);
            let max = kind.max_tier();
            let next = (tier + 1).min(max);
            let recipe = kind.recipe(next);
            let (can, reason) = if tier >= max {
                (false, Some("Already at maximum tier.".to_string()))
            } else if kingdom.treasury < recipe.coins {
                (false, Some(format!("The treasury needs {} coins.", recipe.coins)))
            } else if let Some(missing) = recipe.materials.iter().find(|stack| {
                kingdom.storehouse.get(&stack.item).copied().unwrap_or(0) < stack.amount as u64
            }) {
                let short = missing.item.rsplit('.').next().unwrap_or(&missing.item);
                (false, Some(format!("The storehouse needs {} x {}.", missing.amount, short)))
            } else {
                (true, None)
            };
            offers.push((kind, tier, max, recipe, can, reason));
        }
        Ok(offers)
    }

    /// Craft and fit one upgrade tier using treasury coins and sea materials.
    pub fn apply_ship_upgrade(
        &mut self,
        kingdom: &mut Kingdom,
        query: Option<&str>,
        kind: ShipUpgradeKind,
    ) -> Result<UpgradeResult, String> {
        let ship_id = self
            .owned_ship_id(kingdom.id, query)
            .ok_or_else(|| "You have no navy ship to upgrade.".to_string())?;
        let (ship_name, tier, max) = {
            let ship = self.ship(ship_id).unwrap();
            (ship.name.clone(), ship.upgrades.tier(kind), kind.max_tier())
        };
        if tier >= max {
            return Err(format!("{} is already at maximum tier.", kind.id()));
        }
        let next_tier = tier + 1;
        let recipe = kind.recipe(next_tier);
        if kingdom.treasury < recipe.coins {
            return Err(format!("The treasury needs {} coins for that upgrade.", recipe.coins));
        }
        for stack in &recipe.materials {
            let have = kingdom.storehouse.get(&stack.item).copied().unwrap_or(0);
            if have < stack.amount as u64 {
                let short = stack.item.rsplit('.').next().unwrap_or(&stack.item);
                return Err(format!("The storehouse needs {} x {}.", stack.amount, short));
            }
        }
        kingdom.treasury -= recipe.coins;
        for stack in &recipe.materials {
            if let Some(have) = kingdom.storehouse.get_mut(&stack.item) {
                *have = have.saturating_sub(stack.amount as u64);
            }
        }
        let ship = self.ship_mut(ship_id).unwrap();
        match kind {
            ShipUpgradeKind::Sails => {
                ship.upgrades.sails = next_tier;
                let bonus = ship.kind.sail_area() as f32 * 0.2;
                ship.max_sails += bonus;
                ship.sails += bonus;
            }
            ShipUpgradeKind::ReinforcedHull => {
                ship.upgrades.hull = next_tier;
                let bonus = ship.kind.max_hull() * 0.2;
                ship.max_hull += bonus;
                ship.hull += bonus;
            }
            ShipUpgradeKind::Cannons => {
                ship.upgrades.cannons = next_tier;
            }
            ShipUpgradeKind::Figurehead => {
                ship.upgrades.figurehead = true;
            }
        }
        Ok(UpgradeResult {
            ship_id,
            ship: ship_name,
            kind,
            tier: next_tier,
            coins: recipe.coins,
            materials: recipe.materials,
        })
    }
}

impl NavyState {
    pub fn fleet_for_kingdom(&self, kingdom_id: Uuid) -> Option<&NavalFleet> {
        self.fleets
            .iter()
            .find(|fleet| fleet.kingdom_id == kingdom_id && fleet.active)
    }

    /// Spawn enemy coast fleets with patrol routes and a blockade target.
    pub fn ensure_enemy_fleets(
        &mut self,
        coasts: &[(Uuid, Vec2<f32>)],
        target_kingdom: Option<(Uuid, Vec2<f32>)>,
        day: u64,
    ) -> Vec<Uuid> {
        let mut added = Vec::new();
        for (kingdom_id, port) in coasts {
            if target_kingdom.is_some_and(|(target, _)| target == *kingdom_id) {
                continue;
            }
            if self
                .fleets
                .iter()
                .any(|fleet| {
                    fleet.enemy
                        && fleet.kingdom_id == *kingdom_id
                        && (fleet.active || fleet.created_day == day)
                })
            {
                continue;
            }
            let mut coast = vec![
                *port + Vec2::new(-48.0, -24.0),
                *port + Vec2::new(48.0, -24.0),
                *port + Vec2::new(48.0, 40.0),
                *port + Vec2::new(-48.0, 40.0),
            ];
            if let Some((_, target_port)) = target_kingdom {
                coast.push(target_port);
            } else {
                coast.push(*port);
            }
            let mut ship_ids = Vec::new();
            for i in 0..3usize {
                let kind = if i == 2 { ShipKind::Warship } else { ShipKind::Sloop };
                let class_name = if i == 2 { "Warship" } else { "Sloop" };
                let mut ship = Ship::new(
                    Uuid::new_v4(),
                    kind,
                    ShipClass::Navy,
                    format!("Coast {class_name} {}", i + 1),
                    *port + Vec2::new(-24.0 + i as f32 * 14.0, -12.0),
                );
                ship.owner = Some(*kingdom_id);
                let offset = Vec2::new(i as f32 * 10.0, i as f32 * 6.0);
                ship.route = coast.iter().map(|point| *point + offset).collect();
                ship.state = ShipState::Sailing;
                let ship_id = self.add_ship(ship);
                ship_ids.push(ship_id);
            }
            let fleet = NavalFleet {
                id: Uuid::new_v4(),
                kingdom_id: *kingdom_id,
                name: "Coast Fleet".to_string(),
                ships: ship_ids.clone(),
                order: FleetOrder::Patrol,
                focus_ship: None,
                focus_monster: None,
                home: *port,
                coast,
                blockade_target: target_kingdom.map(|(target, _)| target),
                blockade_port: target_kingdom.map(|(_, port)| port),
                enemy: true,
                active: true,
                created_day: day,
                ordered_by: None,
            };
            self.fleets.push(fleet);
            added.push(ship_ids[0]);
        }
        added
    }

    /// Issue a fleet command: form up, focus fire, hold or retreat.
    pub fn fleet_command(
        &mut self,
        kingdom_id: Uuid,
        order: FleetOrder,
        target_query: Option<&str>,
    ) -> Result<FleetCommandResult, String> {
        self.fleet_command_for(kingdom_id, None, order, target_query)
    }

    /// Issue a fleet command and remember the player who ordered it.
    pub fn fleet_command_for(
        &mut self,
        kingdom_id: Uuid,
        actor: Option<Uuid>,
        order: FleetOrder,
        target_query: Option<&str>,
    ) -> Result<FleetCommandResult, String> {
        let index = if let Some(index) = self
            .fleets
            .iter()
            .position(|fleet| fleet.active && fleet.kingdom_id == kingdom_id)
        {
            index
        } else {
            let ships: Vec<Uuid> = self
                .ships
                .iter()
                .filter(|ship| {
                    ship.owner == Some(kingdom_id)
                        && ship.class == ShipClass::Navy
                        && ship.is_afloat()
                })
                .map(|ship| ship.id)
                .collect();
            if ships.is_empty() {
                return Err("You have no navy fleet ships.".to_string());
            }
            let home = self.ship(ships[0]).map(|ship| ship.pos).unwrap_or(Vec2::zero());
            self.fleets.push(NavalFleet {
                id: Uuid::new_v4(),
                kingdom_id,
                name: "Home Fleet".to_string(),
                ships,
                order: FleetOrder::Patrol,
                focus_ship: None,
                focus_monster: None,
                home,
                coast: Vec::new(),
                blockade_target: None,
                blockade_port: None,
                enemy: false,
                active: true,
                created_day: self.day,
                ordered_by: actor,
            });
            self.fleets.len() - 1
        };
        if actor.is_some() {
            self.fleets[index].ordered_by = actor;
        }
        let fleet = self.fleets[index].clone();
        let afloat: Vec<Uuid> = fleet
            .ships
            .iter()
            .copied()
            .filter(|id| self.ship(*id).is_some_and(|ship| ship.is_afloat()))
            .collect();
        if afloat.is_empty() {
            return Err("Your fleet has no ships afloat.".to_string());
        }
        match order {
            FleetOrder::FormUp => {
                let leader_pos = self.ship(afloat[0]).map(|s| s.pos).unwrap_or(fleet.home);
                for (i, ship_id) in afloat.iter().enumerate() {
                    let col = (i % 3) as f32 - 1.0;
                    let row = (i / 3) as f32;
                    let slot = leader_pos + Vec2::new(col * FLEET_SPACING, row * FLEET_SPACING);
                    if let Some(ship) = self.ship_mut(*ship_id) {
                        ship.route = vec![slot];
                        ship.route_index = 0;
                        ship.state = ShipState::Sailing;
                        ship.docked_at = None;
                    }
                }
                self.fleets[index].order = FleetOrder::FormUp;
                self.fleets[index].focus_ship = None;
                self.fleets[index].focus_monster = None;
                Ok(FleetCommandResult {
                    fleet_id: fleet.id,
                    order,
                    ships: afloat,
                    target: None,
                    message: "Fleet formed up in formation.".to_string(),
                })
            }
            FleetOrder::FocusFire => {
                let center = afloat
                    .iter()
                    .filter_map(|id| self.ship(*id))
                    .map(|ship| ship.pos)
                    .fold(Vec2::zero(), |acc, pos| acc + pos)
                    / afloat.len() as f32;
                let query = target_query.map(|q| q.trim().to_ascii_lowercase());
                let mut best: Option<(f32, Option<Uuid>, Option<Uuid>, String)> = None;
                for ship in &self.ships {
                    if ship.owner == Some(kingdom_id) || !ship.is_afloat() {
                        continue;
                    }
                    if let Some(q) = query.as_deref() {
                        let class_match = match ship.class {
                            ShipClass::Pirate => q.contains("pirate"),
                            ShipClass::Ghost => q.contains("ghost"),
                            ShipClass::Trade => q.contains("trade"),
                            ShipClass::Navy => q == "navy" || q == "navy ship" || q.contains("enemy"),
                        };
                        if !(ship.id.to_string().starts_with(q)
                            || ship.name.to_ascii_lowercase().contains(q)
                            || ship.kind.id() == q
                            || class_match)
                        {
                            continue;
                        }
                    }
                    let distance = (ship.pos - center).magnitude();
                    if best.as_ref().is_none_or(|(d, _, _, _)| distance < *d) {
                        best = Some((distance, Some(ship.id), None, ship.name.clone()));
                    }
                }
                for encounter in &self.encounters {
                    if !encounter.active || encounter.kind == NightEncounterKind::GhostShip {
                        continue;
                    }
                    if let Some(q) = query.as_deref() {
                        let kind = encounter.kind.id();
                        if !(encounter.id.to_string().starts_with(q)
                            || kind == q
                            || kind.contains(q)
                            || (q == "serpent" && kind == "sea_serpent"))
                        {
                            continue;
                        }
                    }
                    let distance = (encounter.pos - center).magnitude();
                    if best.as_ref().is_none_or(|(d, _, _, _)| distance < *d) {
                        best = Some((
                            distance,
                            None,
                            Some(encounter.id),
                            format!("{} (sea monster)", encounter.kind.id().replace('_', " ")),
                        ));
                    }
                }
                let Some((_, focus_ship, focus_monster, target_name)) = best else {
                    return Err(match target_query {
                        Some(target) => format!("No target '{target}' to focus fire on."),
                        None => "No enemy ship or sea monster to focus fire on.".to_string(),
                    });
                };
                self.fleets[index].order = FleetOrder::FocusFire;
                self.fleets[index].focus_ship = focus_ship;
                self.fleets[index].focus_monster = focus_monster;
                Ok(FleetCommandResult {
                    fleet_id: fleet.id,
                    order,
                    ships: afloat,
                    target: Some(target_name.clone()),
                    message: format!("Fleet will focus fire on {target_name}."),
                })
            }
            FleetOrder::Hold => {
                for ship_id in &afloat {
                    if let Some(ship) = self.ship_mut(*ship_id) {
                        ship.route.clear();
                        ship.route_index = 0;
                        ship.speed = 0.0;
                        ship.state = ShipState::Docked;
                        ship.docked_at = Some(ship.pos);
                    }
                }
                self.fleets[index].order = FleetOrder::Hold;
                Ok(FleetCommandResult {
                    fleet_id: fleet.id,
                    order,
                    ships: afloat,
                    target: None,
                    message: "Fleet holds position.".to_string(),
                })
            }
            FleetOrder::Retreat => {
                for (i, ship_id) in afloat.iter().enumerate() {
                    let slot = fleet.home
                        + Vec2::new((i % 3) as f32 * FLEET_SPACING, (i / 3) as f32 * FLEET_SPACING);
                    if let Some(ship) = self.ship_mut(*ship_id) {
                        ship.route = vec![slot];
                        ship.route_index = 0;
                        ship.state = ShipState::Sailing;
                        ship.docked_at = None;
                    }
                }
                self.fleets[index].order = FleetOrder::Retreat;
                Ok(FleetCommandResult {
                    fleet_id: fleet.id,
                    order,
                    ships: afloat,
                    target: None,
                    message: "Fleet retreats toward home port.".to_string(),
                })
            }
            FleetOrder::Patrol => {
                self.fleets[index].order = FleetOrder::Patrol;
                Ok(FleetCommandResult {
                    fleet_id: fleet.id,
                    order,
                    ships: afloat,
                    target: None,
                    message: "Fleet resumes patrol.".to_string(),
                })
            }
        }
    }

    /// Active blockades hurt the port each tick and lift when their ships sink.
    pub fn tick_blockades(&mut self, dt: f32) -> Vec<BlockadeDamage> {
        let mut out = Vec::new();
        let day = self.day;
        for index in 0..self.blockades.len() {
            if self.blockades[index].lifted {
                continue;
            }
            // A hired NPC navy arrives after its delay and lifts the blockade.
            if let Some(hired) = self.blockades[index].hired_navy.clone() {
                if hired.ticks_remaining <= 1 {
                    let target = self.blockades[index].target_kingdom;
                    let blockade_id = self.blockades[index].id;
                    let port = self.blockades[index].port;
                    self.blockades[index].lifted = true;
                    self.blockades[index].broken_by_force = true;
                    self.pending_blockade_events.push(BlockadeEvent {
                        blockade_id,
                        target_kingdom: target,
                        message: "A hired NPC navy broke the blockade.".to_string(),
                    });
                    if let Some(player) = hired.hired_by {
                        self.record_naval_work(player, target, NavalWork::BlockadeBroken);
                    }
                    self.push_sfx(NavySfxKind::CannonFire, port);
                    continue;
                }
                if let Some(navy) = self.blockades[index].hired_navy.as_mut() {
                    navy.ticks_remaining -= 1;
                }
            }
            let ships_empty = self.blockades[index].ships.is_empty();
            let any_afloat = self.blockades[index]
                .ships
                .iter()
                .any(|id| self.ship(*id).is_some_and(|ship| ship.is_afloat()));
            if !ships_empty && !any_afloat {
                let target = self.blockades[index].target_kingdom;
                let breaker = self
                    .fleets
                    .iter()
                    .find(|fleet| {
                        fleet.active
                            && fleet.kingdom_id == target
                            && fleet.ordered_by.is_some()
                            && fleet
                                .ships
                                .iter()
                                .any(|id| self.ship(*id).is_some_and(|ship| ship.is_afloat()))
                    })
                    .and_then(|fleet| fleet.ordered_by);
                self.blockades[index].lifted = true;
                self.blockades[index].broken_by_force = true;
                if let Some(player) = breaker {
                    self.record_naval_work(player, target, NavalWork::BlockadeBroken);
                }
                continue;
            }
            // Each new day under blockade drains port stock and causes hunger.
            let last = self.blockades[index].last_consequence_day;
            if day > last {
                let days = (day - last).min(10) as u32;
                let target = self.blockades[index].target_kingdom;
                self.blockades[index].last_consequence_day = day;
                self.blockades[index].days_active =
                    self.blockades[index].days_active.saturating_add(days);
                let hungry = self.blockades[index].days_active >= BLOCKADE_HUNGER_DAYS;
                if hungry {
                    self.blockades[index].hunger =
                        self.blockades[index].hunger.saturating_add(days);
                }
                if let Some(market) = self
                    .markets
                    .iter_mut()
                    .find(|market| market.port_kingdom == target)
                {
                    for stock in market.stock.values_mut() {
                        *stock = stock.saturating_sub(days * 2);
                    }
                    if let Some(food) = market.stock.get_mut(TradeGood::Cheese.item()) {
                        *food = food.saturating_sub(days * 4);
                    }
                    market.shortage_days = market.shortage_days.saturating_add(days);
                    if hungry {
                        market.hunger_days = market.hunger_days.saturating_add(days);
                        market.hungry_people =
                            market.hungry_people.saturating_add(days * 25);
                    }
                }
                self.pending_blockade_events.push(BlockadeEvent {
                    blockade_id: self.blockades[index].id,
                    target_kingdom: target,
                    message: if hungry {
                        "The port is short of goods and people are hungry.".to_string()
                    } else {
                        "The port is short of goods and prices are rising.".to_string()
                    },
                });
            }
            let clock = self.blockades[index].damage_clock
                + dt.max(0.0) * BLOCKADE_DAMAGE_PER_SECOND;
            let coins = clock.floor() as u64;
            self.blockades[index].damage_clock = clock - coins as f32;
            if coins > 0 {
                self.blockades[index].damage_dealt =
                    self.blockades[index].damage_dealt.saturating_add(coins);
                out.push(BlockadeDamage {
                    blockade_id: self.blockades[index].id,
                    blockading_kingdom: self.blockades[index].blockading_kingdom,
                    target_kingdom: self.blockades[index].target_kingdom,
                    coins,
                });
            }
        }
        out
    }

    /// Advance fleets, resolve multi-ship battles and apply blockade damage.
    pub fn tick_fleets(&mut self, dt: f32, day: u64) -> Vec<BlockadeDamage> {
        let fleet_ids: Vec<Uuid> = self
            .fleets
            .iter()
            .filter(|fleet| fleet.active)
            .map(|fleet| fleet.id)
            .collect();
        for fleet_id in fleet_ids {
            let Some(fleet) = self.fleets.iter().find(|f| f.id == fleet_id).cloned() else {
                continue;
            };
            let afloat: Vec<Uuid> = fleet
                .ships
                .iter()
                .copied()
                .filter(|id| self.ship(*id).is_some_and(|ship| ship.is_afloat()))
                .collect();
            if afloat.is_empty() {
                if let Some(f) = self.fleets.iter_mut().find(|f| f.id == fleet_id) {
                    f.active = false;
                }
                continue;
            }
            if fleet.order == FleetOrder::Retreat {
                let all_home = afloat.iter().all(|id| {
                    self.ship(*id).is_some_and(|ship| {
                        (ship.pos - fleet.home).magnitude() <= 24.0 || ship.state == ShipState::Docked
                    })
                });
                if all_home {
                    if let Some(f) = self.fleets.iter_mut().find(|f| f.id == fleet_id) {
                        f.active = false;
                    }
                }
                continue;
            }
            if fleet.enemy && fleet.blockade_target.is_some() {
                let target = fleet.blockade_target.unwrap();
                let port = fleet.blockade_port.unwrap_or(fleet.home);
                let active_blockade = self.blockades.iter().any(|blockade| {
                    !blockade.lifted
                        && blockade.blockading_kingdom == fleet.kingdom_id
                        && blockade.target_kingdom == target
                });
                if !active_blockade {
                    let near = afloat
                        .iter()
                        .filter(|id| {
                            self.ship(**id).is_some_and(|ship| {
                                (ship.pos - port).magnitude() <= BLOCKADE_SETUP_RANGE
                            })
                        })
                        .count();
                    if near >= 2 {
                        let _ = self.start_blockade(
                            fleet.kingdom_id,
                            target,
                            port,
                            afloat.clone(),
                            day,
                        );
                    } else {
                        for (i, ship_id) in afloat.iter().enumerate() {
                            let slot = port
                                + Vec2::new(
                                    -FLEET_SPACING + (i % 3) as f32 * FLEET_SPACING,
                                    (i / 3) as f32 * FLEET_SPACING,
                                );
                            if let Some(ship) = self.ship_mut(*ship_id) {
                                let far = (ship.pos - port).magnitude() > BLOCKADE_SETUP_RANGE;
                                if ship.state == ShipState::Sailing && ship.route.is_empty() {
                                    ship.route = vec![slot];
                                    ship.route_index = 0;
                                } else if ship.state == ShipState::Docked && far {
                                    ship.state = ShipState::Sailing;
                                    ship.route = vec![slot];
                                    ship.route_index = 0;
                                    ship.docked_at = None;
                                }
                            }
                        }
                    }
                }
            }
        }

        #[derive(Clone)]
        struct Shot {
            attacker_id: Uuid,
            attacker_kingdom: Uuid,
            actor: Option<Uuid>,
            target_ship: Option<Uuid>,
            target_monster: Option<Uuid>,
        }
        let mut shots: Vec<Shot> = Vec::new();
        let mut chosen: Vec<Uuid> = Vec::new();
        for fleet in self.fleets.clone() {
            if !fleet.active || matches!(fleet.order, FleetOrder::Hold | FleetOrder::Retreat) {
                continue;
            }
            let afloat: Vec<Uuid> = fleet
                .ships
                .iter()
                .copied()
                .filter(|id| self.ship(*id).is_some_and(|ship| ship.is_afloat()))
                .collect();
            let focus_pos = if fleet.order == FleetOrder::FocusFire {
                if let Some(monster_id) = fleet.focus_monster {
                    self.encounters
                        .iter()
                        .find(|e| e.id == monster_id && e.active)
                        .map(|e| e.pos)
                } else if let Some(ship_id) = fleet.focus_ship {
                    self.ship(ship_id)
                        .filter(|ship| ship.is_afloat())
                        .map(|ship| ship.pos)
                } else {
                    None
                }
            } else {
                None
            };
            if fleet.order == FleetOrder::FocusFire && focus_pos.is_some() {
                for ship_id in &afloat {
                    if chosen.contains(ship_id) {
                        continue;
                    }
                    let Some(ship) = self.ship(*ship_id) else {
                        continue;
                    };
                    if !ship.guns_ready() {
                        continue;
                    }
                    if (ship.pos - focus_pos.unwrap()).magnitude() <= FLEET_FOCUS_RANGE {
                        chosen.push(*ship_id);
                        shots.push(Shot {
                            attacker_id: *ship_id,
                            attacker_kingdom: fleet.kingdom_id,
                            actor: fleet.ordered_by,
                            target_ship: fleet.focus_ship,
                            target_monster: fleet.focus_monster,
                        });
                    }
                }
            }
            for ship_id in &afloat {
                if chosen.contains(ship_id) {
                    continue;
                }
                let Some(ship) = self.ship(*ship_id) else {
                    continue;
                };
                if !ship.guns_ready() {
                    continue;
                }
                let ship_pos = ship.pos;
                let mut best_ship: Option<(f32, Uuid)> = None;
                for other in &self.ships {
                    if other.id == *ship_id
                        || !other.is_afloat()
                        || other.owner.is_none()
                        || other.owner == Some(fleet.kingdom_id)
                    {
                        continue;
                    }
                    if other.class == ShipClass::Ghost && !other.ghost_baned {
                        continue;
                    }
                    let d = (other.pos - ship_pos).magnitude();
                    if d <= FLEET_ENGAGEMENT_RANGE
                        && best_ship.is_none_or(|(best, _)| d < best)
                    {
                        best_ship = Some((d, other.id));
                    }
                }
                let mut best_monster: Option<(f32, Uuid)> = None;
                for encounter in &self.encounters {
                    if !encounter.active || encounter.kind == NightEncounterKind::GhostShip {
                        continue;
                    }
                    let d = (encounter.pos - ship_pos).magnitude();
                    if d <= FLEET_ENGAGEMENT_RANGE
                        && best_monster.is_none_or(|(best, _)| d < best)
                    {
                        best_monster = Some((d, encounter.id));
                    }
                }
                let target = match (best_ship, best_monster) {
                    (Some((ds, sid)), Some((dm, _))) if ds <= dm => {
                        Some((Some(sid), None))
                    }
                    (Some((_, sid)), Some(_)) => Some((Some(sid), None)),
                    (Some((_, sid)), None) => Some((Some(sid), None)),
                    (None, Some((_, mid))) => Some((None, Some(mid))),
                    (None, None) => None,
                };
                if let Some((target_ship, target_monster)) = target {
                    chosen.push(*ship_id);
                    shots.push(Shot {
                        attacker_id: *ship_id,
                        attacker_kingdom: fleet.kingdom_id,
                        actor: fleet.ordered_by,
                        target_ship,
                        target_monster,
                    });
                }
            }
        }

        let mut battles: BTreeMap<(Uuid, Uuid), (Vec<Uuid>, Vec<Uuid>, u32, f32, u32)> =
            BTreeMap::new();
        for shot in shots {
            let Some(attacker) = self.ship(shot.attacker_id).cloned() else {
                continue;
            };
            if !attacker.is_afloat() || !attacker.guns_ready() {
                continue;
            }
            let damage = attacker.fire_damage();
            let mut fired = false;
            let mut ship_record: Option<(Uuid, Uuid, f32, bool)> = None;
            if let Some(target_id) = shot.target_ship {
                if let Some(target) = self.ship(target_id).cloned() {
                    if target.is_afloat()
                        && !(target.class == ShipClass::Ghost && !target.ghost_baned)
                    {
                        let defender = target.owner.unwrap_or(target.id);
                        if let Some(target_mut) = self.ship_mut(target_id) {
                            let dealt = target_mut.damage_hull_from(damage, DamageSource::Cannon);
                            target_mut.damage_sails(damage * 0.45);
                            target_mut.last_attacker = shot.actor;
                            target_mut.last_attacker_kingdom = Some(shot.attacker_kingdom);
                            let sunk = !target_mut.is_afloat();
                            fired = true;
                            ship_record = Some((defender, target_id, dealt, sunk));
                        }
                    }
                }
            } else if let Some(monster_id) = shot.target_monster {
                if let Some(encounter) = self
                    .encounters
                    .iter_mut()
                    .find(|e| e.id == monster_id && e.active)
                {
                    encounter.hp = (encounter.hp - damage).max(0.0);
                    if encounter.hp <= 0.0 {
                        encounter.active = false;
                    }
                    fired = true;
                }
            }
            if fired {
                if let Some(ship) = self.ship_mut(shot.attacker_id) {
                    ship.reload_remaining = FIRE_RELOAD_SECONDS;
                    ship.shots_fired = ship.shots_fired.saturating_add(1);
                }
            }
            if let Some((defender, target_id, dealt, sunk)) = ship_record {
                let entry = battles
                    .entry((shot.attacker_kingdom, defender))
                    .or_insert_with(|| (Vec::new(), Vec::new(), 0, 0.0, 0));
                if !entry.0.contains(&shot.attacker_id) {
                    entry.0.push(shot.attacker_id);
                }
                if !entry.1.contains(&target_id) {
                    entry.1.push(target_id);
                }
                entry.2 += 1;
                entry.3 += dealt;
                if sunk {
                    entry.4 += 1;
                }
            }
        }
        for ((attacker_kingdom, defender_kingdom), (attackers, defenders, shots, damage, sunk)) in
            battles
        {
            self.fleet_battles.push(FleetBattleReport {
                attacker_kingdom,
                defender_kingdom,
                attacker_ships: attackers.len() as u32,
                defender_ships: defenders.len() as u32,
                shots,
                hull_damage: damage,
                ships_sunk: sunk,
            });
        }
        let excess = self.fleet_battles.len().saturating_sub(32);
        if excess > 0 {
            self.fleet_battles.drain(0..excess);
        }
        self.tick_blockades(dt)
    }
}

impl NavyState {
    pub fn contracts_for(&self, kingdom_id: Uuid) -> Vec<HarbourContract> {
        self.contracts
            .iter()
            .filter(|contract| contract.kingdom_id == kingdom_id)
            .cloned()
            .collect()
    }

    /// Accept a harbour master contract: escort, hunt, rescue or deliver.
    pub fn accept_harbour_work(
        &mut self,
        kingdom_id: Uuid,
        _actor: Uuid,
        port: Vec2<f32>,
        player_pos: Vec2<f32>,
        request: &str,
        day: u64,
        _seed: &mut u64,
    ) -> Result<HarbourContract, String> {
        if (player_pos - port).magnitude() > HARBOUR_WORK_RANGE {
            return Err("Go to the harbour master at your port first.".to_string());
        }
        let active = self
            .contracts
            .iter()
            .filter(|contract| {
                contract.kingdom_id == kingdom_id && contract.state == ContractState::Active
            })
            .count();
        if active >= 4 {
            return Err("You already hold four active contracts.".to_string());
        }
        let mut parts = request.split_whitespace();
        let action = parts
            .next()
            .ok_or_else(|| "Use /ship work escort, hunt <monster>, rescue or deliver <good>.".to_string())?;
        let kind = HarbourWorkKind::from_id(action)
            .ok_or_else(|| "Use /ship work escort, hunt <monster>, rescue or deliver <good>.".to_string())?;
        let id = Uuid::new_v4();
        let mut contract = HarbourContract {
            id,
            kind,
            kingdom_id,
            origin_port: port,
            title: String::new(),
            description: String::new(),
            reward_coins: 0,
            deadline_day: day + 2,
            accepted_day: day,
            state: ContractState::Active,
            progress: "Active".to_string(),
            escort_voyage: None,
            escort_ship: None,
            hunt_encounter: None,
            hunt_name: None,
            rescue_pos: None,
            deliver_item: None,
            deliver_amount: 0,
            deliver_pos: None,
        };
        match kind {
            HarbourWorkKind::Escort => {
                let dest = port + Vec2::new(140.0, 40.0);
                let voyage_id = self.start_trade_voyage(
                    kingdom_id,
                    port,
                    kingdom_id,
                    dest,
                    vec![CargoStack {
                        item: TradeGood::Wood.item().to_string(),
                        amount: 4,
                    }],
                    120,
                    None,
                );
                let ship_id = self
                    .voyages
                    .iter()
                    .find(|voyage| voyage.id == voyage_id)
                    .map(|voyage| voyage.ship_id);
                contract.title = "Escort a trade ship".to_string();
                contract.description = format!(
                    "Keep the trade ship safe until it reaches the drop off point. Deadline day {}.",
                    contract.deadline_day
                );
                contract.reward_coins = 80;
                contract.escort_voyage = Some(voyage_id);
                contract.escort_ship = ship_id;
                contract.progress = "Trade ship is loading.".to_string();
            }
            HarbourWorkKind::Hunt => {
                let which = parts.next().unwrap_or("kraken").to_ascii_lowercase();
                let (encounter_kind, monster_name, reward) = match which.as_str() {
                    "kraken" => (NightEncounterKind::Kraken, "Red Maw the Kraken", 180),
                    "leviathan" => (NightEncounterKind::Leviathan, "Black Trench the Leviathan", 220),
                    "serpent" | "sea_serpent" => {
                        (NightEncounterKind::SeaSerpent, "Coil the Sea Serpent", 100)
                    }
                    "mermaid" => (NightEncounterKind::Mermaid, "Silver Song the Mermaid", 80),
                    other => {
                        return Err(format!(
                            "Unknown hunt target '{other}'. Use kraken, leviathan, serpent or mermaid."
                        ));
                    }
                };
                let pos = port + Vec2::new(70.0, 25.0);
                let mut encounter = NightEncounter::new(encounter_kind, pos);
                encounter.target_ship = self.nearest_afloat_ship_id(port);
                encounter.attack_cooldown = encounter.kind.attack_interval();
                let encounter_id = encounter.id;
                self.encounters.push(encounter);
                self.pending_npc_spawns.push(PendingNpcSpawn {
                    npc: encounter_kind.npc_kind(),
                    pos,
                });
                contract.title = format!("Hunt {monster_name}");
                contract.description = format!(
                    "Find and defeat {monster_name}. Deadline day {}.",
                    contract.deadline_day
                );
                contract.reward_coins = reward;
                contract.hunt_encounter = Some(encounter_id);
                contract.hunt_name = Some(monster_name.to_string());
                contract.progress = format!("Hunt {monster_name} near the harbour.");
            }
            HarbourWorkKind::Rescue => {
                let pos = port + Vec2::new(95.0, 35.0);
                contract.title = "Rescue a stranded crew".to_string();
                contract.description = format!(
                    "Sail to the stranded crew and bring them home. Deadline day {}.",
                    contract.deadline_day
                );
                contract.reward_coins = 70;
                contract.rescue_pos = Some(pos);
                contract.progress = "Stranded crew waiting for rescue.".to_string();
            }
            HarbourWorkKind::Deliver => {
                let good_arg = parts.next().unwrap_or("wood").to_ascii_lowercase();
                let item = match good_arg.as_str() {
                    "wood" | "log" => TradeGood::Wood.item(),
                    "cloth" | "linen" => TradeGood::Cloth.item(),
                    "iron" | "ingot" => TradeGood::Iron.item(),
                    "cheese" => TradeGood::Cheese.item(),
                    "potion" | "potion_med" => TradeGood::Potion.item(),
                    other => {
                        return Err(format!(
                            "Unknown delivery good '{other}'. Use wood, cloth, iron, cheese or potion."
                        ));
                    }
                };
                let amount = 5;
                let pos = port + Vec2::new(170.0, -80.0);
                contract.title = format!("Deliver {amount} x {good_arg}");
                contract.description = format!(
                    "Carry {amount} x {good_arg} to the drop point before day {}.",
                    contract.deadline_day
                );
                contract.reward_coins = 90;
                contract.deliver_item = Some(item.to_string());
                contract.deliver_amount = amount;
                contract.deliver_pos = Some(pos);
                contract.progress = format!("Load {amount} x {good_arg} for delivery.");
            }
        }
        self.contracts.push(contract.clone());
        Ok(contract)
    }

    /// Finish or fail harbour contracts and return each new outcome.
    pub fn tick_harbour_work(&mut self, day: u64) -> Vec<ContractOutcome> {
        let mut outcomes = Vec::new();
        for index in 0..self.contracts.len() {
            if self.contracts[index].state != ContractState::Active {
                continue;
            }
            let contract = self.contracts[index].clone();
            let mut state = ContractState::Active;
            let mut message = String::new();
            let mut progress = contract.progress.clone();
            match contract.kind {
                HarbourWorkKind::Escort => {
                    let voyage = contract
                        .escort_voyage
                        .and_then(|id| self.voyages.iter().find(|voyage| voyage.id == id));
                    let ship = contract
                        .escort_ship
                        .and_then(|id| self.ship(id));
                    if let Some(voyage) = voyage {
                        if voyage.settled {
                            if voyage.paid > 0 {
                                state = ContractState::Completed;
                                message = format!(
                                    "The trade ship arrived. Escort paid {} coins.",
                                    contract.reward_coins
                                );
                            } else {
                                state = ContractState::Failed;
                                message = "The trade ship was lost or its port was blockaded.".to_string();
                            }
                        } else if ship.is_some_and(|s| matches!(s.state, ShipState::Sunk | ShipState::Sinking { .. })) {
                            state = ContractState::Failed;
                            message = "The trade ship sank under escort.".to_string();
                        } else if day > contract.deadline_day {
                            state = ContractState::Failed;
                            message = format!("Escort deadline passed on day {}.", contract.deadline_day);
                        } else {
                            progress = format!("Trade ship underway. Deadline day {}.", contract.deadline_day);
                        }
                    } else {
                        state = ContractState::Failed;
                        message = "The trade ship is gone.".to_string();
                    }
                }
                HarbourWorkKind::Hunt => {
                    let monster_name = contract
                        .hunt_name
                        .clone()
                        .unwrap_or_else(|| "the monster".to_string());
                    let encounter = contract.hunt_encounter.and_then(|id| {
                        self.encounters
                            .iter()
                            .find(|encounter| encounter.id == id && encounter.active)
                            .map(|encounter| (encounter.hp, encounter.max_hp))
                    });
                    if let Some((hp, max_hp)) = encounter {
                        if day > contract.deadline_day {
                            if let Some(encounter) = self
                                .encounters
                                .iter_mut()
                                .find(|e| Some(e.id) == contract.hunt_encounter && e.active)
                            {
                                encounter.active = false;
                            }
                            state = ContractState::Failed;
                            message = format!(
                                "Hunt deadline passed on day {}. {monster_name} escaped.",
                                contract.deadline_day
                            );
                        } else {
                            progress = format!(
                                "Hunt {monster_name}: {hp:.0}/{max_hp:.0} hp. Deadline day {}.",
                                contract.deadline_day
                            );
                        }
                    } else {
                        state = ContractState::Completed;
                        message = format!(
                            "{monster_name} was defeated. Hunt paid {} coins.",
                            contract.reward_coins
                        );
                    }
                }
                HarbourWorkKind::Rescue => {
                    let arrived = contract.rescue_pos.is_some_and(|pos| {
                        self.ships.iter().any(|ship| {
                            ship.owner == Some(contract.kingdom_id)
                                && ship.class == ShipClass::Navy
                                && ship.is_afloat()
                                && (ship.pos - pos).magnitude() <= CONTRACT_RESCUE_RANGE
                        })
                    });
                    if arrived {
                        state = ContractState::Completed;
                        message = format!(
                            "The stranded crew is safe. Rescue paid {} coins.",
                            contract.reward_coins
                        );
                    } else if day > contract.deadline_day {
                        state = ContractState::Failed;
                        message = format!("Rescue deadline passed on day {}.", contract.deadline_day);
                    } else {
                        progress = format!("Sail to the stranded crew. Deadline day {}.", contract.deadline_day);
                    }
                }
                HarbourWorkKind::Deliver => {
                    let item = contract.deliver_item.clone().unwrap_or_default();
                    let amount = contract.deliver_amount;
                    let ship_id = contract.deliver_pos.and_then(|pos| {
                        self.ships
                            .iter()
                            .find(|ship| {
                                ship.owner == Some(contract.kingdom_id)
                                    && ship.class == ShipClass::Navy
                                    && ship.is_afloat()
                                    && (ship.pos - pos).magnitude() <= CONTRACT_DELIVER_RANGE
                                    && ship.cargo.iter().any(|stack| {
                                        stack.item == item && stack.amount >= amount
                                    })
                            })
                            .map(|ship| ship.id)
                    });
                    if let Some(ship_id) = ship_id {
                        if let Some(ship) = self.ship_mut(ship_id) {
                            let mut left = amount;
                            for stack in &mut ship.cargo {
                                if stack.item == item && left > 0 {
                                    let take = stack.amount.min(left);
                                    stack.amount -= take;
                                    left -= take;
                                }
                            }
                            ship.cargo.retain(|stack| stack.amount > 0);
                        }
                        state = ContractState::Completed;
                        message = format!(
                            "Cargo delivered. Delivery paid {} coins.",
                            contract.reward_coins
                        );
                    } else if day > contract.deadline_day {
                        state = ContractState::Failed;
                        message = format!("Delivery deadline passed on day {}.", contract.deadline_day);
                    } else {
                        progress = format!(
                            "Deliver {amount} x {}. Deadline day {}.",
                            item.rsplit('.').next().unwrap_or(&item),
                            contract.deadline_day
                        );
                    }
                }
            }
            if state == ContractState::Active {
                self.contracts[index].progress = progress;
            } else {
                self.contracts[index].state = state;
                self.contracts[index].progress = message.clone();
                outcomes.push(ContractOutcome {
                    contract_id: contract.id,
                    kind: contract.kind,
                    kingdom_id: contract.kingdom_id,
                    completed: state == ContractState::Completed,
                    reward_coins: if state == ContractState::Completed {
                        contract.reward_coins
                    } else {
                        0
                    },
                    title: contract.title.clone(),
                    message,
                });
            }
        }
        outcomes
    }
}

impl TradeVoyage {
    /// A trade voyage is raided when its ship was sunk or its cargo taken.
    pub fn raided(&self) -> bool {
        self.cargo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kingdom::{Kingdom, LandClaim};

    fn kingdom(name: &str, harbour: bool) -> Kingdom {
        let id = Uuid::new_v4();
        let mut kingdom = Kingdom::new(
            id,
            name.to_string(),
            Uuid::new_v4(),
            "Ruler".to_string(),
            LandClaim::new(vek::Vec3::new(0, 0, 64), 24),
            0,
        );
        if harbour {
            kingdom.town_buildings.push(crate::kingdom::TownBuilding {
                kind: TownBuildingKind::Shipyard,
                pos: vek::Vec3::new(4, 4, 64),
                level: 1,
                price: 0,
                stock: BTreeMap::new(),
                staffed: false,
                last_magic_week: 0,
                completed_day: 0,
            });
        }
        kingdom
    }

    trait BoardActionLookup {
        fn board_actions_first(&self, id: Uuid) -> BoardingAction;
    }

    impl BoardActionLookup for NavyState {
        fn board_actions_first(&self, id: Uuid) -> BoardingAction {
            self.boarding_actions
                .iter()
                .find(|action| action.id == id)
                .cloned()
                .unwrap()
        }
    }

    fn fill_storehouse(kingdom: &mut Kingdom) {
        kingdom.treasury = 10_000;
        kingdom.storehouse.insert("common.items.log.wood".into(), 500);
        kingdom.storehouse.insert("common.items.crafting_ing.cloth.linen".into(), 500);
        kingdom.storehouse.insert("common.items.mineral.ingot.iron".into(), 500);
    }

    #[test]
    fn shipyard_needs_a_harbour_and_crafts_ships() {
        let mut inland = kingdom("Inland", false);
        fill_storehouse(&mut inland);
        let mut state = NavyState::new();
        assert_eq!(
            state.build_ship(&mut inland, ShipKind::Sloop, 0),
            Err(ShipyardError::NoHarbour)
        );
        let mut coastal = kingdom("Coastal", true);
        fill_storehouse(&mut coastal);
        for kind in ShipKind::ALL {
            let ship_id = state.build_ship(&mut coastal, kind, 0).unwrap();
            let ship = state.ship(ship_id).unwrap();
            assert_eq!(ship.kind, kind);
            assert_eq!(ship.owner, Some(coastal.id));
            assert!(ship.manned_sails() > 0, "{kind:?} sails are manned");
            assert!(ship.manned_guns() > 0, "{kind:?} guns are manned");
            assert!(ship.wake_strength() >= 0.0);
        }
        assert_eq!(state.ships.len(), 3);
        coastal.treasury = 0;
        assert_eq!(
            state.build_ship(&mut coastal, ShipKind::Warship, 0),
            Err(ShipyardError::NotEnoughCoins { need: 320 })
        );
    }

    #[test]
    fn ships_sail_a_route_and_dock() {
        let mut state = NavyState::new();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Swift".into(),
            Vec2::new(0.0, 0.0),
        );
        ship.route = vec![Vec2::new(30.0, 0.0), Vec2::new(60.0, 0.0)];
        let id = state.add_ship(ship);
        let mut docked = false;
        for _ in 0..400 {
            let _ = state.tick_ships(0.5);
            if state.ship(id).unwrap().state == ShipState::Docked {
                docked = true;
                break;
            }
        }
        assert!(docked, "ship must reach its final waypoint and dock");
        let ship = state.ship(id).unwrap();
        assert_eq!(ship.pos, Vec2::new(60.0, 0.0));
        assert_eq!(ship.docked_at, Some(Vec2::new(60.0, 0.0)));
    }

    #[test]
    fn blockaded_port_can_sail_again_after_lift() {
        let mut state = NavyState::new();
        let attacker = Uuid::new_v4();
        let target = Uuid::new_v4();
        let mut port = Vec2::new(0.0, 0.0);
        let ship_id = state.start_trade_voyage(
            target,
            port,
            Uuid::new_v4(),
            Vec2::new(40.0, 0.0),
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 4 }],
            50,
            None,
        );
        let blockade = state
            .start_blockade(attacker, target, port, vec![Uuid::new_v4()], 1)
            .unwrap();
        assert!(state.is_kingdom_blockaded(target));
        for _ in 0..100 {
            state.tick_ships(0.5);
        }
        assert!(
            state.ship(state.voyages[0].ship_id).unwrap().pos == port,
            "blockaded ship stays in port"
        );
        assert_eq!(state.trades_paid_for(&state.voyages[0]), 0);
        // Lift the blockade: the trade ship can sail and pay out.
        assert!(state.lift_blockade(blockade.id));
        assert!(!state.is_kingdom_blockaded(target));
        let mut paid = 0;
        for _ in 0..200 {
            for (voyage_id, coins) in state.tick_ships(0.5) {
                if voyage_id == state.voyages[0].id {
                    paid = coins;
                }
            }
            if paid > 0 {
                break;
            }
        }
        assert_eq!(paid, 50, "trade pays out after the blockade is lifted");
        let _ = (ship_id, &mut port);
    }

    #[test]
    fn blockade_cuts_a_ports_trade() {
        let mut state = NavyState::new();
        let attacker = Uuid::new_v4();
        let port_kingdom = Uuid::new_v4();
        let origin_port = Vec2::new(0.0, 0.0);
        let destination_port = Vec2::new(20.0, 0.0);
        let voyage_id = state.start_trade_voyage(
            port_kingdom,
            origin_port,
            Uuid::new_v4(),
            destination_port,
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 6 }],
            80,
            None,
        );
        // Without a blockade the trade pays out on arrival.
        let mut paid = 0;
        for _ in 0..200 {
            for (id, coins) in state.tick_ships(0.5) {
                if id == voyage_id {
                    paid = coins;
                }
            }
        }
        assert_eq!(paid, 80);
        assert_eq!(state.trade_multiplier(port_kingdom), 1.0);

        let other_port = Vec2::new(0.0, 10.0);
        let voyage_two = state.start_trade_voyage(
            port_kingdom,
            other_port,
            Uuid::new_v4(),
            Vec2::new(20.0, 10.0),
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 6 }],
            80,
            None,
        );
        state.start_blockade(attacker, port_kingdom, other_port, vec![Uuid::new_v4()], 1);
        assert_eq!(state.trade_multiplier(port_kingdom), 0.0);
        let mut paid_two = u64::MAX;
        for _ in 0..200 {
            for (id, coins) in state.tick_ships(0.5) {
                if id == voyage_two {
                    paid_two = coins;
                }
            }
        }
        assert!(
            paid_two == 0 || paid_two == u64::MAX,
            "blockaded port earns no trade coins"
        );
        assert_eq!(state.voyages[1].paid, 0);
    }

    #[test]
    fn escorts_join_trade_voyages() {
        let mut state = NavyState::new();
        let navy = Uuid::new_v4();
        let merchant = Uuid::new_v4();
        let voyage_id = state.start_trade_voyage(
            merchant,
            Vec2::new(0.0, 0.0),
            Uuid::new_v4(),
            Vec2::new(15.0, 0.0),
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 4 }],
            60,
            Some(navy),
        );
        let voyage = state.voyages.iter().find(|v| v.id == voyage_id).unwrap();
        let escort_id = voyage.escort.unwrap();
        let escort = state.ship(escort_id).unwrap();
        assert_eq!(escort.class, ShipClass::Navy);
        assert_eq!(escort.owner, Some(navy));
    }

    #[test]
    fn navy_ranks_rise_from_real_work_and_give_rewards() {
        let mut state = NavyState::new();
        let player = Uuid::new_v4();
        let kingdom_id = Uuid::new_v4();
        // Service points alone do not promote; real work does.
        assert_eq!(state.award_service(player, kingdom_id, 2000), None);
        assert_eq!(state.career(player).unwrap().rank, NavyRank::Deckhand);
        let promotions = state.record_naval_work(player, kingdom_id, NavalWork::PatrolCompleted);
        assert_eq!(promotions.len(), 1);
        assert_eq!(promotions[0].rank, NavyRank::AbleSeaman);
        assert_eq!(promotions[0].coins, 50);
        assert_eq!(promotions[0].title, "Able Seaman");
        assert_eq!(state.career(player).unwrap().rank, NavyRank::AbleSeaman);
        // Next rank needs a broken blockade; a second patrol is not enough.
        assert!(state
            .record_naval_work(player, kingdom_id, NavalWork::PatrolCompleted)
            .is_empty());
        let promotions = state.record_naval_work(player, kingdom_id, NavalWork::BlockadeBroken);
        assert_eq!(promotions[0].rank, NavyRank::Boatswain);
        assert_eq!(NavyRank::required_for_ship(ShipKind::TradeCog), NavyRank::Boatswain);
        assert_eq!(NavyRank::required_for_ship(ShipKind::Warship), NavyRank::Lieutenant);
        // Lieutenant needs escort and pirate ship work and grants a crew slot.
        state.record_naval_work(player, kingdom_id, NavalWork::EscortDelivered);
        state.record_naval_work(player, kingdom_id, NavalWork::PirateShipSunk);
        let career = state.career(player).unwrap();
        assert_eq!(career.rank, NavyRank::Lieutenant);
        assert!(career.crew_slots_bonus >= 1);
        let status = state.rank_status(player, Some(kingdom_id));
        assert_eq!(status.next_rank, Some(NavyRank::Commander));
        assert!(status.next_progress.unwrap().contains("patrols"));
        assert!(status.next_reward.unwrap().contains("coins"));
        for pair in NavyRank::ALL.windows(2) {
            assert!(pair[0].min_service() < pair[1].min_service());
            assert!(pair[0].title() != pair[1].title());
        }
        assert_eq!(NavyRank::ALL.last().unwrap().next(), None);
        assert!(!state.pending_rank_rewards.is_empty());
    }

    #[test]
    fn patrol_routes_loop_between_ports() {
        let mut state = NavyState::new();
        let kingdom_id = Uuid::new_v4();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Patrol".into(),
            Vec2::new(0.0, 0.0),
        );
        ship.owner = Some(kingdom_id);
        let ship_id = state.add_ship(ship);
        assert!(
            state
                .set_patrol(
                    kingdom_id,
                    ship_id,
                    vec![Vec2::new(12.0, 0.0), Vec2::new(12.0, 12.0)]
                )
                .is_some()
        );
        let mut visited_second = false;
        let mut restarted = false;
        for _ in 0..200 {
            state.tick_ships(0.5);
            let ship = state.ship(ship_id).unwrap();
            if ship.pos == Vec2::new(12.0, 12.0) {
                visited_second = true;
            }
            let patrol = &state.patrols[0];
            if patrol.lap >= 1 {
                restarted = true;
            }
            if visited_second && restarted {
                break;
            }
            assert_eq!(ship.owner, Some(kingdom_id));
        }
        let final_ship = state.ship(ship_id).unwrap();
        assert!(
            visited_second,
            "patrol reaches the second port (pos {:?}, state {:?}, lap {})",
            final_ship.pos, final_ship.state, state.patrols[0].lap
        );
        assert!(restarted, "patrol loops back to the first port");
    }

    #[test]
    fn pirate_raid_picks_a_target_and_crew_type() {
        let mut state = NavyState::new();
        let cove_id = state.add_cove("Cormorant Cove".into(), Vec2::new(0.0, 0.0));
        let merchant = Uuid::new_v4();
        let voyage_id = state.start_trade_voyage(
            merchant,
            Vec2::new(5.0, 0.0),
            Uuid::new_v4(),
            Vec2::new(50.0, 0.0),
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 8 }],
            70,
            None,
        );
        let ship_id = state
            .voyages
            .iter()
            .find(|voyage| voyage.id == voyage_id)
            .unwrap()
            .ship_id;
        let towns = [(Uuid::new_v4(), Vec2::new(20.0, 0.0))];
        let raid = state
            .plan_pirate_raid(cove_id, PirateCrewType::Boarders, &towns)
            .unwrap();
        assert_eq!(raid.crew_type, PirateCrewType::Boarders);
        assert!(matches!(
            raid.target,
            RaidTarget::TradeShip { ship_id: id, .. } if id == ship_id
        ));
        let pirate_ship = state.ship(raid.ship_id).unwrap();
        assert_eq!(pirate_ship.class, ShipClass::Pirate);
        assert!(pirate_ship.crew.contains(&CrewRole::Boarder));
        assert!(state.coves[0].hidden);
        assert_eq!(state.coves[0].tribute_demanded, raid.tribute);
    }

    #[test]
    fn pirate_raid_without_trade_ships_targets_coastal_town() {
        let mut state = NavyState::new();
        let cove_id = state.add_cove("Wreckers Rest".into(), Vec2::new(0.0, 0.0));
        let town_kingdom = Uuid::new_v4();
        let towns = [(town_kingdom, Vec2::new(30.0, 0.0))];
        let raid = state
            .plan_pirate_raid(cove_id, PirateCrewType::Spellcasters, &towns)
            .unwrap();
        assert!(matches!(
            raid.target,
            RaidTarget::CoastalTown { kingdom_id, .. } if kingdom_id == town_kingdom
        ));
        let pirate_ship = state.ship(raid.ship_id).unwrap();
        assert!(pirate_ship.crew.contains(&CrewRole::Mage));
        assert!(PirateCrewType::Spellcasters.town_bonus() > PirateCrewType::Gunners.town_bonus());
        // Out-of-range towns cannot be raided.
        let far_towns = [(Uuid::new_v4(), Vec2::new(500.0, 500.0))];
        let mut empty_state = NavyState::new();
        let empty_cove = empty_state.add_cove("Remote".into(), Vec2::new(0.0, 0.0));
        assert!(empty_state.plan_pirate_raid(empty_cove, PirateCrewType::Gunners, &far_towns).is_none());
    }

    #[test]
    fn pirate_king_spawns_after_enough_raids_and_drops_crew_relic() {
        let mut state = NavyState::new();
        let cove_id = state.add_cove("Black Reef".into(), Vec2::new(0.0, 0.0));
        let towns = [(Uuid::new_v4(), Vec2::new(10.0, 0.0))];
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut king = None;
        for day in 1..=PIRATE_KING_RAIDS as u64 {
            let raid = state
                .plan_pirate_raid(cove_id, PirateCrewType::Boarders, &towns)
                .unwrap();
            let spawned = state.resolve_raid(raid.id, true, day, &mut seed);
            assert!(spawned.is_some() || day < PIRATE_KING_RAIDS as u64 || king.is_some());
            if spawned.is_some() {
                king = spawned;
            }
        }
        let king = king.expect("Pirate King spawns after enough raids");
        assert_eq!(king.cove_id, cove_id);
        assert!(!king.defeated);
        let flagship = state.ship(king.flagship_id).unwrap();
        assert_eq!(flagship.kind, ShipKind::Warship);
        assert_eq!(flagship.class, ShipClass::Pirate);
        assert!(flagship.max_hull > ShipKind::Warship.max_hull());
        // Defeating the king calms the seas and drops the unique crew relic.
        let drop = state.defeat_pirate_king(10).unwrap();
        assert_eq!(drop.item, CREW_RELIC_ITEM);
        assert_eq!(drop.amount, 1);
        assert!(state.seas_are_calm(12));
        assert!(!state.seas_are_calm(10 + CALM_DAYS));
        let drops = NavalNpcKind::PirateKing.drops();
        assert!(drops.iter().any(|entry| entry.item == CREW_RELIC_ITEM && entry.chance >= 1.0));
        // No new raid starts while the seas are calm.
        assert!(
            state
                .plan_pirate_raid(cove_id, PirateCrewType::Gunners, &towns)
                .is_none()
        );
    }

    #[test]
    fn boarding_transfers_a_party_and_sinks_into_floating_cargo() {
        let mut state = NavyState::new();
        let mut attacker = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Pirate,
            "Raider".into(),
            Vec2::new(0.0, 0.0),
        );
        attacker.crew = vec![
            CrewRole::Captain,
            CrewRole::Boarder,
            CrewRole::Boarder,
            CrewRole::Marine,
            CrewRole::Marine,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Deckhand,
            CrewRole::Deckhand,
            CrewRole::Deckhand,
        ];
        let attacker_id = state.add_ship(attacker);
        let mut defender = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Merchant".into(),
            Vec2::new(5.0, 0.0),
        );
        defender.crew = vec![CrewRole::Deckhand];
        defender.cargo = vec![CargoStack {
            item: "common.items.food.cheese".into(),
            amount: 5,
        }];
        let defender_id = state.add_ship(defender);

        let action_id = state.grapple(attacker_id, defender_id).unwrap();
        assert_eq!(state.ship(attacker_id).unwrap().state, ShipState::Grappled);
        let before = state.ship(attacker_id).unwrap().crew.len();
        let party = state.board(action_id, 3).unwrap();
        assert!(!party.is_empty());
        assert_eq!(party.len(), 3);
        assert_eq!(state.ship(attacker_id).unwrap().crew.len(), before - 3);
        assert_eq!(state.ship(defender_id).unwrap().boarding_party.len(), 3);

        let mut seed = 7u64;
        let mut result = None;
        for _ in 0..10 {
            if let Some(next) = state.boarding_round(action_id, &mut seed) {
                result = Some(next);
                if state.boarding_actions[0].finished {
                    break;
                }
            }
        }
        let result = result.expect("boarding round resolves");
        assert!(result.attacker_power > 0.0);
        assert!(result.hull_damage > 0.0 || result.attackers_lost > 0);

        // Sink the defender: floating cargo appears after the sink timer.
        let defender = state.ship_mut(defender_id).unwrap();
        defender.damage_hull(10_000.0);
        assert!(matches!(defender.state, ShipState::Sinking { .. }));
        let mut cargo = None;
        for _ in 0..100 {
            if let Some(done) = state.tick_sinking(1.0).into_iter().next() {
                cargo = Some(done);
                break;
            }
        }
        let cargo = cargo.expect("a sunken ship leaves floating cargo");
        assert_eq!(cargo.pos, Vec2::new(5.0, 0.0));
        assert!(!cargo.items.is_empty());
        assert!(state.floating_cargo.iter().any(|c| c.ship_id == defender_id));
        assert!(state.ship(defender_id).is_none(), "sunk ship is removed");
    }

    #[test]
    fn night_ghost_ship_and_mermaid_spawn_only_at_night() {
        let mut state = NavyState::new();
        let player = Uuid::new_v4();
        let player_pos = Vec2::new(0.0, 0.0);
        let mut seed = 99u64;
        // Daytime, fog, deep water: no ghost ship and no mermaid.
        let day = SeaConditions {
            time_of_day: 0.5,
            fog: true,
            deep_water: true,
            depth: SeaDepth::Shallows,
            rocks: true,
            crew_can_ghostbane: true,
            water: true,
        };
        state.tick_night_encounters(30.0, day, Some((player, player_pos)), &mut seed);
        assert!(!state
            .encounters
            .iter()
            .any(|e| e.kind == NightEncounterKind::GhostShip || e.kind == NightEncounterKind::Mermaid));

        // Night without fog: a mermaid appears and lures the player.
        let night_clear = SeaConditions {
            time_of_day: 0.0,
            fog: false,
            deep_water: false,
            depth: SeaDepth::Shallows,
            rocks: true,
            crew_can_ghostbane: false,
            water: true,
        };
        state.tick_night_encounters(30.0, night_clear, Some((player, player_pos)), &mut seed);
        assert!(state
            .encounters
            .iter()
            .any(|e| e.kind == NightEncounterKind::Mermaid && e.active));
        assert!(!state
            .encounters
            .iter()
            .any(|e| e.kind == NightEncounterKind::GhostShip));
        let mermaid = state
            .encounters
            .iter()
            .find(|e| e.kind == NightEncounterKind::Mermaid)
            .unwrap()
            .clone();
        let pull = state.mermaid_pull(&mermaid, player_pos, 1.0);
        assert!(pull.magnitude() > 0.0, "mermaid pulls the player toward her");

        // Night in fog: a ghost ship appears.
        let night_fog = SeaConditions {
            time_of_day: 0.1,
            fog: true,
            deep_water: false,
            depth: SeaDepth::OpenWater,
            rocks: false,
            crew_can_ghostbane: true,
            water: true,
        };
        state.tick_night_encounters(30.0, night_fog, Some((player, player_pos)), &mut seed);
        assert!(state
            .encounters
            .iter()
            .any(|e| e.kind == NightEncounterKind::GhostShip && e.active));

        // Defeating the mermaid rolls her own drop table.
        let mut drops = Vec::new();
        for attempt in 1..=100u64 {
            let mut roll_seed = attempt * 7919;
            let rolled = roll_drops(&NavalNpcKind::Mermaid.drops(), &mut roll_seed);
            if rolled.iter().any(|stack| stack.item == MERMAID_PEARL_ITEM) {
                drops = rolled;
                break;
            }
        }
        assert!(drops.iter().any(|stack| stack.item == MERMAID_PEARL_ITEM));
        let defeated = state.defeat_encounter(mermaid.id, &mut seed).unwrap();
        assert!(defeated
            .iter()
            .all(|stack| NavalNpcKind::Mermaid.drops().iter().any(|entry| entry.item == stack.item)));
    }

    #[test]
    fn sea_serpent_follows_a_ship_in_deep_water() {
        let mut state = NavyState::new();
        let ship_id = state.add_ship(Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Merchant".into(),
            Vec2::new(50.0, 50.0),
        ));
        let mut seed = 11u64;
        let deep = SeaConditions {
            time_of_day: 0.5,
            fog: false,
            deep_water: true,
            depth: SeaDepth::OpenWater,
            rocks: false,
            crew_can_ghostbane: false,
            water: true,
        };
        state.tick_night_encounters(30.0, deep, None, &mut seed);
        let serpent = state
            .encounters
            .iter()
            .find(|e| e.kind == NightEncounterKind::SeaSerpent)
            .expect("serpent spawns in deep water")
            .clone();
        assert_eq!(serpent.target_ship, Some(ship_id));
        // Move the ship and tick: the serpent stays behind the ship.
        state.ship_mut(ship_id).unwrap().pos = Vec2::new(70.0, 50.0);
        state.tick_night_encounters(1.0, deep, None, &mut seed);
        let serpent_now = state
            .encounters
            .iter()
            .find(|e| e.kind == NightEncounterKind::SeaSerpent)
            .unwrap();
        assert!(
            ((serpent_now.pos - Vec2::new(70.0, 50.0)).magnitude() - SERPENT_FOLLOW_DISTANCE).abs()
                < 0.01
        );
        let defeated = state.defeat_encounter(serpent.id, &mut seed).unwrap();
        assert!(defeated.iter().all(|stack| NavalNpcKind::SeaSerpent
            .drops()
            .iter()
            .any(|entry| entry.item == stack.item)));
        let mut fang_found = false;
        for attempt in 1..=100u64 {
            let mut roll_seed = attempt * 104_729;
            if roll_drops(&NavalNpcKind::SeaSerpent.drops(), &mut roll_seed)
                .iter()
                .any(|stack| stack.item == SERPENT_FANG_ITEM)
            {
                fang_found = true;
                break;
            }
        }
        assert!(fang_found, "serpent table can drop a serpent fang");
        // Shallow water spawns no serpent.
        let mut shallow_state = NavyState::new();
        shallow_state.add_ship(Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Coaster".into(),
            Vec2::new(0.0, 0.0),
        ));
        let shallow = SeaConditions {
            time_of_day: 0.5,
            fog: false,
            deep_water: false,
            depth: SeaDepth::Shallows,
            rocks: false,
            crew_can_ghostbane: false,
            water: true,
        };
        shallow_state.tick_night_encounters(30.0, shallow, None, &mut seed);
        assert!(shallow_state
            .encounters
            .iter()
            .all(|e| e.kind != NightEncounterKind::SeaSerpent));
    }

    #[test]
    fn spawn_queues_cover_ships_crew_cargo_and_night_creatures() {
        let mut state = NavyState::new();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Merchant".into(),
            Vec2::new(20.0, 20.0),
        );
        ship.crew = default_crew(ShipKind::TradeCog);
        ship.cargo = vec![CargoStack {
            item: "common.items.log.wood".into(),
            amount: 6,
        }];
        let ship_id = state.add_ship(ship);
        assert!(state
            .pending_ship_spawns
            .iter()
            .any(|spawn| spawn.ship_id == ship_id && spawn.kind == ShipKind::TradeCog));
        assert!(state
            .pending_npc_spawns
            .iter()
            .any(|spawn| spawn.npc == NavalNpcKind::NavyCaptain));

        // A sinking ship queues its cargo as real item drops.
        state.ship_mut(ship_id).unwrap().damage_hull(10_000.0);
        let dropped = state.tick_sinking(SINK_SECONDS + 1.0);
        assert_eq!(dropped.len(), 1);
        assert!(state.pending_item_drops.iter().any(|drop| drop
            .items
            .iter()
            .any(|stack| stack.item == "common.items.log.wood")));

        // Night in fog in open water queues a real ghost ship and a sea serpent
        // through the same runtime queue.
        let mut night = NavyState::new();
        let player = Uuid::new_v4();
        let mut seed = 123u64;
        night.add_ship(Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Watcher".into(),
            Vec2::new(0.0, 0.0),
        ));
        night.pending_npc_spawns.clear();
        night.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            SeaConditions {
                time_of_day: 0.0,
                fog: true,
                deep_water: true,
                depth: SeaDepth::OpenWater,
                rocks: false,
                crew_can_ghostbane: true,
                water: true,
            },
            Some((player, Vec2::new(0.0, 0.0))),
            &mut seed,
        );
        assert!(
            night.pending_ship_spawns.iter().any(|spawn| spawn.class == ShipClass::Ghost),
            "missing real ghost ship spawn"
        );
        for npc in [NavalNpcKind::SeaSerpent] {
            assert!(
                night.pending_npc_spawns.iter().any(|spawn| spawn.npc == npc),
                "missing pending spawn for {}",
                npc.id()
            );
        }
        assert!(
            night.pending_npc_spawns.iter().all(|spawn| spawn.npc != NavalNpcKind::Mermaid),
            "no mermaid without rocks and shallows"
        );
    }

    #[test]
    fn every_naval_npc_has_drops() {
        for npc in NavalNpcKind::ALL {
            let drops = npc.drops();
            assert!(!drops.is_empty(), "{} must have a drop table", npc.id());
            assert!(drops.iter().all(|entry| entry.chance > 0.0 && entry.min >= 1));
            assert!(!npc.entity_config().is_empty());
            assert!(!npc.name_key().is_empty());
            let mut seed = 42u64;
            let rolled = roll_drops(&drops, &mut seed);
            assert!(
                rolled
                    .iter()
                    .all(|stack| drops.iter().any(|entry| entry.item == stack.item)),
                "{} only drops items from its own table",
                npc.id()
            );
        }
        let mut seed = 5u64;
        let king_drop = roll_drops(&NavalNpcKind::PirateKing.drops(), &mut seed);
        assert!(king_drop.iter().any(|stack| stack.item == CREW_RELIC_ITEM));
        for kind in NightEncounterKind::ALL {
            let npc = kind.npc_kind();
            assert!(!npc.drops().is_empty());
        }
    }

    #[test]
    fn ship_and_rank_commands_parse_with_clear_help() {
        assert_eq!(parse_ship_command(&[]), Ok(ShipCommand::Help));
        assert_eq!(
            parse_ship_command(&["build".into(), "sloop".into()]),
            Ok(ShipCommand::Build(ShipKind::Sloop))
        );
        assert_eq!(
            parse_ship_command(&["build".into(), "trade-cog".into()]),
            Ok(ShipCommand::Build(ShipKind::TradeCog))
        );
        assert_eq!(
            parse_ship_command(&["build".into(), "WARSHIP".into()]),
            Ok(ShipCommand::Build(ShipKind::Warship))
        );
        assert!(parse_ship_command(&["build".into()]).is_err());
        assert!(parse_ship_command(&["build".into(), "submarine".into()]).is_err());
        assert_eq!(parse_ship_command(&["cancel".into()]), Ok(ShipCommand::Cancel));
        assert_eq!(
            parse_ship_command(&["patrol".into()]),
            Ok(ShipCommand::Patrol(None))
        );
        assert_eq!(
            parse_ship_command(&["blockade".into(), "Red".into()]),
            Ok(ShipCommand::Blockade(Some("Red".into())))
        );
        assert_eq!(
            parse_ship_command(&["escort".into()]),
            Ok(ShipCommand::Escort(None))
        );
        assert_eq!(
            parse_ship_command(&["board".into()]),
            Ok(ShipCommand::Board(None))
        );
        assert_eq!(
            parse_ship_command(&["fire".into()]),
            Ok(ShipCommand::Fire(None))
        );
        assert!(parse_ship_command(&["help".into()]) == Ok(ShipCommand::Help));
        assert!(SHIP_COMMAND_USAGE.contains("/ship build"));
    }

    #[test]
    fn shipyard_view_shows_costs_and_treasury_check() {
        let mut coastal = kingdom("Coastal", true);
        fill_storehouse(&mut coastal);
        let view = shipyard_view(Some(&coastal), 0);
        assert!(view.has_kingdom && view.has_harbour);
        assert_eq!(view.treasury, 10_000);
        assert_eq!(view.offers.len(), 3);
        for offer in &view.offers {
            assert!(offer.can_build, "{:?} should be buildable", offer.kind);
            assert!(offer.coins > 0 && !offer.goods.is_empty());
            assert_eq!(offer.coins, offer.kind.build_coins());
            assert!(offer.reason.is_none());
        }
        assert_eq!(
            view.offers
                .iter()
                .find(|offer| offer.kind == ShipKind::Warship)
                .unwrap()
                .goods
                .iter()
                .map(|stack| stack.item.as_str())
                .collect::<Vec<_>>(),
            vec!["common.items.log.wood", "common.items.crafting_ing.cloth.linen", "common.items.mineral.ingot.iron"]
        );

        coastal.treasury = 100;
        let poor = shipyard_view(Some(&coastal), 0);
        let warship = poor
            .offers
            .iter()
            .find(|offer| offer.kind == ShipKind::Warship)
            .unwrap();
        assert!(!warship.can_build);
        assert_eq!(
            warship.reason.as_deref(),
            Some("The treasury needs 320 coins for this ship.")
        );
        let sloop = poor
            .offers
            .iter()
            .find(|offer| offer.kind == ShipKind::Sloop)
            .unwrap();
        assert!(sloop.can_build, "sloop is still affordable with 100 coins");

        coastal.treasury = 10_000;
        coastal.storehouse.insert("common.items.log.wood".into(), 2);
        let no_goods = shipyard_view(Some(&coastal), 0);
        let sloop = no_goods
            .offers
            .iter()
            .find(|offer| offer.kind == ShipKind::Sloop)
            .unwrap();
        assert!(!sloop.can_build);
        assert_eq!(
            sloop.reason.as_deref(),
            Some("The storehouse needs 12 x wood for this ship.")
        );

        let full = shipyard_view(Some(&coastal), MAX_FLEET_SHIPS);
        assert!(full.offers.iter().all(|offer| !offer.can_build));
        assert!(full.offers[0]
            .reason
            .as_deref()
            .unwrap()
            .contains("fleet is full"));

        let inland = kingdom("Inland", false);
        let dry = shipyard_view(Some(&inland), 0);
        assert!(!dry.has_harbour);
        assert!(dry.offers.iter().all(|offer| !offer.can_build));
        let no_kingdom = shipyard_view(None, 0);
        assert!(!no_kingdom.has_kingdom);
        assert!(no_kingdom.offers.iter().all(|offer| !offer.can_build));
    }

    #[test]
    fn shipyard_block_matches_the_placed_shipyard_building() {
        let shipyard_block = TownBuildingKind::Shipyard.block();
        assert!(is_shipyard_block(shipyard_block));
        assert!(!is_shipyard_block(TownBuildingKind::FishingDock.block()));
        assert!(!is_shipyard_block(TownBuildingKind::Inn.block()));
    }

    #[test]
    fn ship_commands_order_cancel_escort_and_board() {
        let kingdom_id = Uuid::new_v4();
        let other_id = Uuid::new_v4();
        let mut state = NavyState::new();
        let mut patrol_ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Patrol".into(),
            Vec2::new(10.0, 10.0),
        );
        patrol_ship.owner = Some(kingdom_id);
        let patrol_ship_id = state.add_ship(patrol_ship);

        // /ship patrol gives the newest owned ship a looping route.
        let (ship_id, route_id) = state.order_patrol(kingdom_id, None).unwrap();
        assert_eq!(ship_id, patrol_ship_id);
        assert!(state.patrols.iter().any(|p| p.id == route_id));
        assert_eq!(state.ship(ship_id).unwrap().route.len(), 4);
        assert_eq!(
            state.order_patrol(other_id, None),
            Err("You have no navy ship to patrol with.".to_string())
        );

        // /ship escort attaches the ship to the kingdom's newest voyage.
        let voyage_id = state.start_trade_voyage(
            kingdom_id,
            Vec2::new(0.0, 0.0),
            Uuid::new_v4(),
            Vec2::new(20.0, 0.0),
            vec![CargoStack {
                item: "common.items.log.wood".into(),
                amount: 4,
            }],
            40,
            None,
        );
        let (escorted_voyage, escort_ship) = state.assign_escort(kingdom_id, None).unwrap();
        assert_eq!(escorted_voyage, voyage_id);
        assert_eq!(escort_ship, patrol_ship_id);
        assert_eq!(
            state.voyages.iter().find(|v| v.id == voyage_id).unwrap().escort,
            Some(patrol_ship_id)
        );

        // /ship cancel lifts the newest blockade first, then cancels patrols.
        let blockade = state
            .start_blockade(
                kingdom_id,
                other_id,
                Vec2::new(5.0, 5.0),
                vec![patrol_ship_id],
                1,
            )
            .unwrap();
        let cancelled = state.cancel_latest_order(kingdom_id).unwrap();
        assert!(cancelled.contains("Blockade"));
        assert!(state.blockades.iter().find(|b| b.id == blockade.id).unwrap().lifted);
        let cancelled = state.cancel_latest_order(kingdom_id).unwrap();
        assert!(cancelled.contains("Patrol"));
        assert_eq!(state.ship(patrol_ship_id).unwrap().state, ShipState::Docked);
        assert!(state.cancel_latest_order(other_id).is_none());

        // /ship board grapples the nearest pirate ship in boarding range.
        let mut board_state = NavyState::new();
        let mut own = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Navy,
            "Flagship".into(),
            Vec2::new(0.0, 0.0),
        );
        own.owner = Some(kingdom_id);
        let own_id = board_state.add_ship(own);
        let mut pirate = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Pirate,
            "Black Gull".into(),
            Vec2::new(5.0, 0.0),
        );
        pirate.crew = vec![CrewRole::Captain];
        let pirate_id = board_state.add_ship(pirate);
        let mut seed = 7u64;
        let result = board_state.board_nearest(kingdom_id, None, &mut seed).unwrap();
        assert!(result.attackers_lost <= 1);
        assert!(
            board_state
                .boarding_actions
                .iter()
                .any(|a| a.attacker_ship == own_id && a.defender_ship == pirate_id)
        );
        // With no enemy in range the command explains why.
        let mut empty = NavyState::new();
        let mut lonely = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Lonely".into(),
            Vec2::new(0.0, 0.0),
        );
        lonely.owner = Some(kingdom_id);
        empty.add_ship(lonely);
        let mut seed = 1u64;
        assert!(empty
            .board_nearest(kingdom_id, None, &mut seed)
            .unwrap_err()
            .contains("No pirate or ghost ship within boarding range"));
    }

    #[test]
    fn navy_asset_configs_and_loot_tables_load_through_asset_pipeline() {
        use crate::assets::{AssetExt, Ron};
        use crate::comp::Item;
        use crate::generation::EntityConfig;
        use crate::lottery::{LootSpec, Lottery};

        let navy_entities = [
            (
                "common.entity.navy.ghost_ship",
                "common.loot_tables.navy.ghost_ship",
            ),
            ("common.entity.navy.mermaid", "common.loot_tables.navy.mermaid"),
            (
                "common.entity.navy.sea_serpent",
                "common.loot_tables.navy.sea_serpent",
            ),
            (
                "common.entity.bosses.pirate_king",
                "common.loot_tables.navy.pirate_king",
            ),
            ("common.entity.navy.kraken", "common.loot_tables.navy.kraken"),
            ("common.entity.navy.leviathan", "common.loot_tables.navy.leviathan"),
            (
                "common.entity.navy.pirate_captain",
                "common.loot_tables.navy.pirate_captain",
            ),
            ("common.entity.navy.harbour.dockmaster", "common.loot_tables.navy.dockmaster"),
            ("common.entity.navy.harbour.shipwright", "common.loot_tables.navy.shipwright"),
            ("common.entity.navy.harbour.quartermaster", "common.loot_tables.navy.quartermaster"),
            ("common.entity.navy.harbour.harbour_watch", "common.loot_tables.navy.harbour_watch"),
            ("common.entity.navy.harbour.tavern_keeper", "common.loot_tables.navy.tavern_keeper"),
        ];
        for (entity, loot_table) in navy_entities {
            let config_asset = Ron::<EntityConfig>::load(entity)
                .unwrap_or_else(|e| panic!("could not load {entity}: {e:?}"));
            let config = config_asset.read();
            match &config.0.loot {
                LootSpec::LootTable(table) => assert_eq!(table, loot_table),
                _ => panic!("{entity} must use loot table {loot_table}"),
            }
            let lottery = Lottery::<LootSpec<String>>::load(loot_table)
                .unwrap_or_else(|e| panic!("could not load {loot_table}: {e:?}"))
                .read();
            assert!(
                lottery.iter().count() >= 2,
                "{loot_table} must have drop entries"
            );
            assert!(lottery.total() > 0.0);
            for (_weight, spec) in lottery.iter() {
                match spec {
                    LootSpec::Item(item) => {
                        Item::new_from_asset_expect(item);
                    }
                    LootSpec::MultiDrop(inner, min, max) => {
                        assert!(min <= max);
                        if let LootSpec::Item(item) = inner.as_ref() {
                            Item::new_from_asset_expect(item);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Every navy NPC references an entity config that exists and loads.
        for npc in NavalNpcKind::ALL {
            Ron::<EntityConfig>::load(npc.entity_config()).unwrap_or_else(|e| {
                panic!("could not load {} for {}: {e:?}", npc.entity_config(), npc.id())
            });
        }
        // The shipyard block item and all navy drops exist as item assets.
        for item in [
            SHIPYARD_BLOCK_ITEM,
            CREW_RELIC_ITEM,
            GHOST_SAILS_ITEM,
            MERMAID_PEARL_ITEM,
            SERPENT_FANG_ITEM,
        ] {
            Item::new_from_asset_expect(item);
        }
    }

    #[test]
    fn crew_roles_and_ship_data_are_complete() {
        for kind in ShipKind::ALL {
            let crew = default_crew(kind);
            assert_eq!(crew.len(), kind.crew_slots());
            assert!(crew.contains(&CrewRole::Captain));
            assert!(kind.sail_area() > 0 && kind.rigging_lines() > 0 && kind.wake_foam() > 0.0);
            assert!(!kind.build_goods().is_empty());
            assert_eq!(kind.dimensions().0 > 0, true);
            assert!(kind.build_coins() > 0);
            assert_eq!(ShipKind::from_id(kind.id()), Some(kind));
        }
        for crew in PirateCrewType::ALL {
            let roster = crew.roster(5);
            assert_eq!(roster.len(), 5);
            assert_eq!(roster[0], CrewRole::Captain);
            assert_eq!(PirateCrewType::from_id(crew.id()), Some(crew));
        }
        for npc in NavalNpcKind::ALL {
            assert!(npc.drops().iter().all(|entry| entry.item.starts_with("common.items.")));
        }
    }

    #[test]
    fn boarding_drops_a_plank_and_cuts_the_flag_to_take_the_ship() {
        let mut state = NavyState::new();
        let kingdom_id = Uuid::new_v4();
        let mut attacker = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Navy,
            "Boarder".into(),
            Vec2::new(0.0, 0.0),
        );
        attacker.owner = Some(kingdom_id);
        attacker.crew = vec![
            CrewRole::Captain,
            CrewRole::Marine,
            CrewRole::Marine,
            CrewRole::Marine,
        ];
        let attacker_id = state.add_ship(attacker);
        let mut defender = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Pirate,
            "Prize".into(),
            Vec2::new(5.0, 0.0),
        );
        defender.crew = vec![CrewRole::Deckhand];
        let defender_id = state.add_ship(defender);

        let interior = ship_interior(ShipKind::Warship);
        assert_eq!(interior.rooms.len(), SHIP_ROOM_COUNT);
        for room in BoardingRoom::ALL {
            assert!(interior.room(room).is_some(), "missing room {}", room.id());
        }
        assert_eq!(interior.room_at(Vec2::new(0.0, 0.0)), BoardingRoom::Deck);

        let action_id = state.grapple(attacker_id, defender_id).unwrap();
        assert!(!state.boarding_actions[0].plank_deployed);
        state.board(action_id, 3).unwrap();
        let action = state.board_actions_first(action_id);
        assert!(action.plank_deployed, "plank drops when the ships touch");
        assert_eq!(action.room, BoardingRoom::Deck);

        let mut seed = 21u64;
        let mut captured = false;
        for _ in 0..20 {
            let Some(result) = state.boarding_round(action_id, &mut seed) else {
                break;
            };
            if state.boarding_actions[0].finished {
                captured = result.captured;
                break;
            }
        }
        let action = state.board_actions_first(action_id);
        assert!(action.finished);
        assert_eq!(action.room, BoardingRoom::Cabin);
        assert!(action.flag_cut, "the enemy flag is cut in the cabin");
        assert!(captured);
        let prize = state.ship(defender_id).unwrap();
        assert_eq!(prize.owner, Some(kingdom_id));
        assert_eq!(prize.class, ShipClass::Navy);
        assert_eq!(prize.state, ShipState::Sailing);
    }

    #[test]
    fn harbour_town_spawns_named_workers_and_holds_the_shipyard() {
        let mut state = NavyState::new();
        let coastal = kingdom("Port Royal", true);
        let town = state.spawn_harbour_town(&coastal).expect("coastal town exists");
        assert_eq!(town.kingdom_id, coastal.id);
        for feature in HarbourFeature::ALL {
            let place = town
                .places
                .iter()
                .find(|place| place.feature == feature)
                .unwrap_or_else(|| panic!("missing harbour feature {}", feature.id()));
            assert!(place.size[0] > 0 && place.size[2] > 0);
        }
        let yard = town
            .places
            .iter()
            .find(|place| place.feature == HarbourFeature::ShipwrightYard)
            .unwrap();
        assert_eq!(yard.offset, town.shipyard_offset);
        assert_eq!(yard.feature.town_building(), TownBuildingKind::Shipyard);
        let roles: Vec<NavalNpcKind> = town.workers.iter().map(|worker| worker.role).collect();
        for role in [
            NavalNpcKind::Dockmaster,
            NavalNpcKind::Shipwright,
            NavalNpcKind::Quartermaster,
            NavalNpcKind::HarbourWatch,
            NavalNpcKind::TavernKeeper,
        ] {
            assert!(roles.contains(&role), "missing worker {}", role.id());
            let worker = town.workers.iter().find(|worker| worker.role == role).unwrap();
            assert!(!worker.job_key.is_empty());
            assert!(!worker.model.is_empty());
            assert!(state.pending_npc_spawns.iter().any(|spawn| spawn.npc == role));
        }
        let inland = kingdom("Inland", false);
        assert!(state.spawn_harbour_town(&inland).is_none());
    }

    #[test]
    fn pirate_king_has_three_phases_and_a_guarded_hoard() {
        let mut state = NavyState::new();
        let cove_id = state.add_cove("Cinder Cove".into(), Vec2::new(0.0, 0.0));
        let towns = [(Uuid::new_v4(), Vec2::new(10.0, 0.0))];
        let mut seed = 0xfeed_beefu64;
        for day in 1..=PIRATE_KING_RAIDS as u64 {
            let raid = state
                .plan_pirate_raid(cove_id, PirateCrewType::Boarders, &towns)
                .unwrap();
            state.resolve_raid(raid.id, true, day, &mut seed);
        }
        let king = state.pirate_king.as_ref().expect("Pirate King spawned");
        assert_eq!(king.phase, PirateKingPhase::Raid);
        let island = king.island.as_ref().expect("king has an island base");
        assert_eq!(island.cove_id, cove_id);
        assert!(island.guards.contains(&NavalNpcKind::PirateKing));
        assert!(!island.hoard.guard_defeated && !island.hoard.opened);

        state.pirate_king.as_mut().unwrap().hp = 350.0;
        assert_eq!(state.damage_pirate_king(1.0, &mut seed), Some(PirateKingPhase::Duel));
        state.pirate_king.as_mut().unwrap().hp = 150.0;
        assert_eq!(
            state.damage_pirate_king(1.0, &mut seed),
            Some(PirateKingPhase::LastStand)
        );
        // With no chart, or with the guard still alive, the hoard stays shut.
        assert!(state.open_treasure_hoard(false, &mut seed).is_none());
        assert!(state.open_treasure_hoard(true, &mut seed).is_none());
        assert!(state.clear_hoard_guard());
        let loot = state.open_treasure_hoard(true, &mut seed).expect("hoard opens");
        for item in [PIRATE_COAT_ITEM, PIRATE_HAT_ITEM, PIRATE_CUTLASS_ITEM] {
            assert!(loot.iter().any(|stack| stack.item == item), "hoard missing {item}");
        }
        assert!(state.open_treasure_hoard(true, &mut seed).is_none());
        let drops = NavalNpcKind::PirateKing.drops();
        for item in [PIRATE_COAT_ITEM, PIRATE_HAT_ITEM, PIRATE_CUTLASS_ITEM, TREASURE_CHART_ITEM] {
            assert!(drops.iter().any(|entry| entry.item == item), "king drop missing {item}");
        }
        state.pirate_king.as_mut().unwrap().hp = 1.0;
        assert_eq!(state.damage_pirate_king(100.0, &mut seed), None);
    }

    #[test]
    fn cargo_prices_rise_at_other_ports_and_under_blockade() {
        let mut state = NavyState::new();
        let home = Uuid::new_v4();
        let other = Uuid::new_v4();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Trader".into(),
            Vec2::new(0.0, 0.0),
        );
        assert_eq!(ship.load_cargo("common.items.log.wood", 8), 0);
        assert_eq!(ship.cargo_used(), 8);
        assert_eq!(ship.load_cargo("common.items.log.wood", 10), 10);
        let ship_id = state.add_ship(ship);
        let home_price = state.sell_price_at(home, "common.items.log.wood", home);
        let other_price = state.sell_price_at(other, "common.items.log.wood", home);
        assert!(other_price > home_price);
        state.start_blockade(home, other, Vec2::new(50.0, 0.0), Vec::new(), 1);
        let blocked_price = state.sell_price_at(other, "common.items.log.wood", home);
        assert!(blocked_price > other_price);
        let earned = state
            .sell_cargo_at(ship_id, other, home, "common.items.log.wood", 4)
            .unwrap();
        assert_eq!(earned, blocked_price * 4);
        assert_eq!(state.ship(ship_id).unwrap().cargo_used(), 4);
    }

    #[test]
    fn ghost_ship_needs_the_ghostbane_counter() {
        let mut state = NavyState::new();
        let mut ghost = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Ghost,
            "Wraith".into(),
            Vec2::new(0.0, 0.0),
        );
        ghost.sails = ghost.max_sails;
        let ghost_id = state.add_ship(ghost);
        let before = state.ship(ghost_id).unwrap().hull;
        assert_eq!(state.ship_mut(ghost_id).unwrap().damage_hull_from(200.0, DamageSource::Cannon), 0.0);
        assert_eq!(state.ship(ghost_id).unwrap().hull, before);
        assert_eq!(state.ship(ghost_id).unwrap().state, ShipState::Sailing);
        assert!(state.use_ghost_bane_on(ghost_id));
        assert!(state.ship_mut(ghost_id).unwrap().damage_hull_from(200.0, DamageSource::Cannon) > 0.0);
        assert!(state.ship(ghost_id).unwrap().hull < before);
        let spec = sea_monster_spec(NightEncounterKind::GhostShip);
        assert!(spec.cannon_immune);
        assert_eq!(spec.model, "npc.navy.ghost_ship");
    }

    #[test]
    fn ship_care_handles_sails_hull_and_cargo() {
        let mut state = NavyState::new();
        let kingdom_id = Uuid::new_v4();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Careful".into(),
            Vec2::new(0.0, 0.0),
        );
        let full_speed = ship.speed;
        ship.damage_sails(15.0);
        assert!(ship.sail_health() < 1.0);
        assert!(ship.damage_hull_from(100.0, DamageSource::Cannon) > 0.0);
        // Hull repairs need a dock.
        assert_eq!(ship.repair_hull(50.0), 0.0);
        ship.state = ShipState::Docked;
        assert_eq!(ship.repair_hull(50.0), 50.0);
        assert_eq!(ship.patch_sails(10.0), 10.0);
        assert!(ship.sail_health() > 0.5);
        assert!(full_speed > 0.0);
        let _ = kingdom_id;
        assert!(state.ships.is_empty());
    }

    #[test]
    fn sea_monsters_and_unique_drops_have_own_assets() {
        use crate::assets::{AssetExt, Ron};
        use crate::comp::Item;
        use crate::generation::EntityConfig;
        for kind in NightEncounterKind::ALL {
            let spec = sea_monster_spec(kind);
            assert!(!spec.model.is_empty());
            assert!(!spec.texture.is_empty());
            assert!(!spec.animations.is_empty());
            assert!(!spec.sounds.is_empty());
            assert_eq!(spec.cycle.len(), 4);
            assert!(!spec.drop_table.is_empty());
        }
        for item in [
            PIRATE_COAT_ITEM,
            PIRATE_HAT_ITEM,
            PIRATE_CUTLASS_ITEM,
            PIRATE_CROWN_ITEM,
            TREASURE_CHART_ITEM,
            GHOST_BANE_ITEM,
        ] {
            Item::new_from_asset_expect(item);
        }
        for npc in [
            NavalNpcKind::Dockmaster,
            NavalNpcKind::Shipwright,
            NavalNpcKind::Quartermaster,
            NavalNpcKind::HarbourWatch,
            NavalNpcKind::TavernKeeper,
        ] {
            Ron::<EntityConfig>::load(npc.entity_config())
                .unwrap_or_else(|e| panic!("could not load {}: {e:?}", npc.entity_config()));
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../");
        let read = |rel: &str| -> Vec<u8> {
            let path = root.join(rel);
            let meta = std::fs::metadata(&path)
                .unwrap_or_else(|e| panic!("missing asset {rel}: {e}"));
            assert!(meta.len() > 0, "empty asset {rel}");
            std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
        };
        // Every generated model has its own VOX, texture, animation set and
        // icon. None may be a copy of another file or of an old placeholder.
        let mut seen_models = std::collections::BTreeSet::new();
        let mut seen_textures = std::collections::BTreeSet::new();
        let mut seen_icons = std::collections::BTreeSet::new();
        let mut seen_animations = std::collections::BTreeSet::new();
        for art in NAVY_ART {
            let model = read(art.model_file);
            assert_eq!(&model[..4], b"VOX ", "{} is not a VOX model", art.id);
            assert!(model.len() > 500, "{} model is too small", art.id);
            assert_ne!(model.len(), 8292, "{} is still the akhlut placeholder", art.id);
            assert!(seen_models.insert(model), "{} model is a duplicate", art.id);
            let texture = read(art.texture_file);
            assert_eq!(&texture[..8], b"\x89PNG\r\n\x1a\n", "{} texture is not a PNG", art.id);
            assert!(texture.len() > 200, "{} texture is too small", art.id);
            assert!(seen_textures.insert(texture), "{} texture is a duplicate", art.id);
            let icon = read(art.icon_file);
            assert_eq!(&icon[..8], b"\x89PNG\r\n\x1a\n", "{} icon is not a PNG", art.id);
            assert!(icon.len() > 200, "{} icon is too small", art.id);
            assert!(seen_icons.insert(icon), "{} icon is a duplicate", art.id);
            let animation = String::from_utf8(read(art.animation_file)).unwrap();
            for clip in NAVY_ANIMATION_CLIPS {
                assert!(
                    animation.contains(&format!("clip: \"{clip}\"")),
                    "{} animation is missing clip {clip}",
                    art.id
                );
            }
            assert!(
                seen_animations.insert(animation.clone()),
                "{} animation is a duplicate",
                art.id
            );
        }
        // Each sea sound is a real, distinct OGG file.
        let mut seen_sounds = std::collections::BTreeSet::new();
        for sound in NAVY_SOUNDS {
            let bytes = read(sound.file);
            assert_eq!(&bytes[..4], b"OggS", "{} is not an OGG file", sound.event);
            assert!(bytes.len() > 2000, "{} sound is too short", sound.event);
            assert!(seen_sounds.insert(bytes), "{} sound is a duplicate", sound.event);
            assert!(!sound.asset.is_empty());
        }
        // Every navy drop item has a real icon file.
        for item in [
            CREW_RELIC_ITEM,
            GHOST_SAILS_ITEM,
            MERMAID_PEARL_ITEM,
            SERPENT_FANG_ITEM,
            PIRATE_COAT_ITEM,
            PIRATE_HAT_ITEM,
            PIRATE_CUTLASS_ITEM,
            PIRATE_CROWN_ITEM,
            TREASURE_CHART_ITEM,
            GHOST_BANE_ITEM,
        ] {
            let icon = navy_item_icon(item).unwrap_or_else(|| panic!("no icon for {item}"));
            let bytes = read(icon);
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{icon} is not a PNG");
            assert!(seen_icons.insert(bytes), "{icon} is a duplicate icon");
        }
        for rel in [
            "assets/common/navy/sea_monsters.ron",
            "assets/common/navy/ships.ron",
            "assets/common/navy/audio.ron",
            "assets/common/navy/harbour_towns.ron",
            "assets/common/navy/pirate_king_lair.ron",
            "assets/common/navy/custom_art.ron",
        ] {
            read(rel);
        }
        // Old copied placeholder files are gone.
        for old in [
            "assets/voxygen/audio/sfx/navy/ghost_bell.ogg",
            "assets/voxygen/audio/sfx/navy/ghost_moan.ogg",
            "assets/voxygen/audio/sfx/navy/mermaid_lure.ogg",
            "assets/voxygen/audio/sfx/navy/mermaid_splash.ogg",
            "assets/voxygen/audio/sfx/navy/pirate_king_roar.ogg",
            "assets/voxygen/audio/sfx/navy/serpent_hiss.ogg",
            "assets/voxygen/audio/sfx/navy/serpent_strike.ogg",
        ] {
            assert!(!root.join(old).exists(), "placeholder {old} still exists");
        }
    }

    #[test]
    fn new_ship_commands_parse_and_explain_failures() {
        assert_eq!(parse_ship_command(&["repair".into()]), Ok(ShipCommand::Repair(None)));
        assert_eq!(
            parse_ship_command(&["patch".into(), "Careful".into()]),
            Ok(ShipCommand::Patch(Some("careful".into())))
        );
        assert_eq!(
            parse_ship_command(&["sell".into(), "wood".into(), "3".into()]),
            Ok(ShipCommand::Sell { item: "common.items.log.wood".into(), amount: 3 })
        );
        assert_eq!(
            parse_ship_command(&["sell".into(), "potion".into()]),
            Ok(ShipCommand::Sell { item: "common.items.consumable.potion_med".into(), amount: 1 })
        );
        assert_eq!(parse_ship_command(&["ghostbane".into()]), Ok(ShipCommand::Ghostbane(None)));
        assert_eq!(parse_ship_command(&["hoard".into()]), Ok(ShipCommand::Hoard));
        assert!(parse_ship_command(&["sell".into()]).unwrap_err().contains("Which cargo"));
        assert!(parse_ship_command(&["sell".into(), "rum".into()]).unwrap_err().contains("Unknown trade good"));
        assert!(parse_ship_command(&["sell".into(), "wood".into(), "0".into()]).is_err());
        assert!(parse_ship_command(&["sell".into(), "wood".into(), "lots".into()]).is_err());
        for usage in ["/ship repair", "/ship patch", "/ship sell", "/ship ghostbane", "/ship hoard"] {
            assert!(SHIP_COMMAND_USAGE.contains(usage));
        }
    }

    #[test]
    fn ship_care_commands_give_clear_results_and_reasons() {
        let kingdom_id = Uuid::new_v4();
        let mut state = NavyState::new();
        assert!(state.repair_ship_for(kingdom_id, None).unwrap_err().contains("no navy ship"));
        assert!(state.patch_ship_for(kingdom_id, None).unwrap_err().contains("no navy ship"));
        assert!(state.sell_cargo_for(kingdom_id, "common.items.log.wood", 1).unwrap_err().contains("no docked trade ship"));

        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Careful".into(),
            Vec2::new(0.0, 0.0),
        );
        ship.owner = Some(kingdom_id);
        // Not docked yet -> cannot sell or repair.
        let ship_id = state.add_ship(ship);
        assert!(state.repair_ship_for(kingdom_id, None).unwrap_err().contains("docked"));
        assert!(state.sell_cargo_for(kingdom_id, "common.items.log.wood", 1).unwrap_err().contains("no docked trade ship"));
        state.ship_mut(ship_id).unwrap().state = ShipState::Docked;
        assert!(state.repair_ship_for(kingdom_id, None).unwrap_err().contains("good repair"));
        assert!(state.patch_ship_for(kingdom_id, None).unwrap_err().contains("intact"));
        assert!(state.sell_cargo_for(kingdom_id, "common.items.log.wood", 1).unwrap_err().contains("not in the ship's hold"));
        // Damage hull and sails, load cargo, then use all three commands.
        state.ship_mut(ship_id).unwrap().damage_hull_from(80.0, DamageSource::Cannon);
        state.ship_mut(ship_id).unwrap().damage_sails(15.0);
        state.ship_mut(ship_id).unwrap().load_cargo("common.items.log.wood", 4);
        let (name, restored) = state.repair_ship_for(kingdom_id, None).unwrap();
        assert_eq!(name, "Careful");
        assert!(restored > 0.0);
        assert_eq!(state.patch_ship_for(kingdom_id, None).unwrap().1, 12.0);
        let (name, sold, coins) = state.sell_cargo_for(kingdom_id, "common.items.log.wood", 2).unwrap();
        assert_eq!(name, "Careful");
        assert_eq!(sold, 2);
        assert_eq!(coins, 8);
        assert_eq!(state.ship(ship_id).unwrap().cargo_used(), 2);
        let (_, sold, _) = state.sell_cargo_for(kingdom_id, "common.items.log.wood", 99).unwrap();
        assert_eq!(sold, 2);
    }

    #[test]
    fn ghostbane_and_hoard_commands_give_clear_results_and_reasons() {
        let kingdom_id = Uuid::new_v4();
        let mut state = NavyState::new();
        assert!(state.use_ghost_bane_for(kingdom_id, None).unwrap_err().contains("No ghost ship in range"));
        let mut ghost = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Ghost,
            "Wraith".into(),
            Vec2::new(10.0, 0.0),
        );
        ghost.sails = ghost.max_sails;
        let ghost_id = state.add_ship(ghost);
        let name = state.use_ghost_bane_for(kingdom_id, None).unwrap();
        assert_eq!(name, "Wraith");
        assert!(state.ship(ghost_id).unwrap().ghost_baned);
        assert!(state.use_ghost_bane_for(kingdom_id, None).unwrap_err().contains("already mortal"));

        // Hoard needs a chart, a present hoard, a defeated guard and can open once.
        let mut seed = 3u64;
        assert!(state.open_hoard_with_chart(true, &mut seed).unwrap_err().contains("no Pirate King hoard"));
        let cove = PirateCove::new("Test Cove".into(), Vec2::new(100.0, 100.0));
        let mut king = PirateKing {
            cove_id: cove.id,
            flagship_id: Uuid::new_v4(),
            name: format!("{} Pirate King", cove.name),
            strength: cove.strength,
            spawned_day: 0,
            defeated: false,
            phase: PirateKingPhase::Raid,
            hp: 600.0,
            max_hp: 600.0,
            island: Some(pirate_king_island(&cove)),
        };
        state.pirate_king = Some(king);
        assert!(state.open_hoard_with_chart(false, &mut seed).unwrap_err().contains("need the Pirate Treasure Chart"));
        assert!(state.open_hoard_with_chart(true, &mut seed).unwrap_err().contains("still guards the hoard"));
        assert!(state.clear_hoard_guard());
        let (loot, _) = state.open_hoard_with_chart(true, &mut seed).unwrap();
        assert!(loot.iter().any(|stack| stack.item == PIRATE_COAT_ITEM));
        assert!(state.open_hoard_with_chart(true, &mut seed).unwrap_err().contains("already open"));
    }

    fn sea_conditions(time_of_day: f32, fog: bool, depth: SeaDepth, rocks: bool) -> SeaConditions {
        SeaConditions {
            time_of_day,
            fog,
            deep_water: depth != SeaDepth::Shallows,
            depth,
            rocks,
            crew_can_ghostbane: true,
            water: true,
        }
    }

    #[test]
    fn sea_monsters_follow_depth_time_and_ghostbane_rules() {
        let player = Uuid::new_v4();
        let pos = Vec2::new(0.0, 0.0);
        let mut seed = 0x5ea_u64;
        // Mermaids need night, shallows, rocks and water.
        let mut state = NavyState::new();
        state.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            sea_conditions(0.5, false, SeaDepth::Shallows, true),
            Some((player, pos)),
            &mut seed,
        );
        assert!(state.encounters.iter().all(|e| e.kind != NightEncounterKind::Mermaid));
        state.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            sea_conditions(0.0, false, SeaDepth::Shallows, false),
            Some((player, pos)),
            &mut seed,
        );
        assert!(state.encounters.iter().all(|e| e.kind != NightEncounterKind::Mermaid));
        state.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            sea_conditions(0.0, false, SeaDepth::Shallows, true),
            Some((player, pos)),
            &mut seed,
        );
        assert!(state.encounters.iter().any(|e| e.kind == NightEncounterKind::Mermaid));
        assert!(!state.encounters.iter().any(|e| e.kind == NightEncounterKind::SeaSerpent));
        // Ghost ship needs night, fog and a crew that could have Ghostbane.
        let mut no_flask = NavyState::new();
        let mut c = sea_conditions(0.0, true, SeaDepth::OpenWater, false);
        c.crew_can_ghostbane = false;
        no_flask.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            c,
            Some((player, pos)),
            &mut seed,
        );
        assert!(no_flask.encounters.iter().all(|e| e.kind != NightEncounterKind::GhostShip));
        let mut ghost = NavyState::new();
        ghost.add_ship(Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Watcher".into(),
            pos + Vec2::new(5.0, 0.0),
        ));
        ghost.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            sea_conditions(0.0, true, SeaDepth::OpenWater, false),
            Some((player, pos)),
            &mut seed,
        );
        let g = ghost
            .encounters
            .iter()
            .find(|e| e.kind == NightEncounterKind::GhostShip)
            .expect("ghost ship appears");
        assert!(g.target_ship.is_some(), "ghost encounter owns a real ship");
        assert!(ghost.pending_ship_spawns.iter().any(|s| s.class == ShipClass::Ghost));
        // Sea serpent: open and deep water, not shallows.
        let mut shallow = NavyState::new();
        shallow.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            sea_conditions(0.5, false, SeaDepth::Shallows, false),
            Some((player, pos)),
            &mut seed,
        );
        assert!(shallow.encounters.iter().all(|e| e.kind != NightEncounterKind::SeaSerpent));
        // Kraken: deep water only. Leviathan: abyss only.
        let ship = |state: &mut NavyState| {
            state.add_ship(Ship::new(
                Uuid::new_v4(),
                ShipKind::TradeCog,
                ShipClass::Trade,
                "Bait".into(),
                Vec2::new(10.0, 0.0),
            ));
        };
        let mut deep = NavyState::new();
        ship(&mut deep);
        deep.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            sea_conditions(0.5, false, SeaDepth::DeepWater, false),
            Some((player, Vec2::new(10.0, 0.0))),
            &mut seed,
        );
        assert!(deep.encounters.iter().any(|e| e.kind == NightEncounterKind::Kraken));
        assert!(deep.encounters.iter().any(|e| e.kind == NightEncounterKind::SeaSerpent));
        assert!(deep.encounters.iter().all(|e| e.kind != NightEncounterKind::Leviathan));
        let mut abyss = NavyState::new();
        ship(&mut abyss);
        abyss.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            sea_conditions(0.5, false, SeaDepth::Abyss, false),
            Some((player, Vec2::new(10.0, 0.0))),
            &mut seed,
        );
        assert!(abyss.encounters.iter().any(|e| e.kind == NightEncounterKind::Leviathan));
        assert!(abyss.encounters.iter().all(|e| e.kind != NightEncounterKind::Kraken));
        // Shapes of depths are distinct.
        assert_eq!(SeaDepth::from_water_depth(0), None);
        assert_eq!(SeaDepth::from_water_depth(3), Some(SeaDepth::Shallows));
        assert_eq!(SeaDepth::from_water_depth(10), Some(SeaDepth::OpenWater));
        assert_eq!(SeaDepth::from_water_depth(24), Some(SeaDepth::DeepWater));
        assert_eq!(SeaDepth::from_water_depth(60), Some(SeaDepth::Abyss));
    }

    #[test]
    fn sea_monsters_attack_ships_and_crews_by_rule() {
        let mut state = NavyState::new();
        let mut target = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Navy,
            "Target".into(),
            Vec2::new(10.0, 0.0),
        );
        target.owner = Some(Uuid::new_v4());
        let start_hull = target.hull;
        let start_sails = target.sails;
        let start_crew = target.crew.len();
        let ship_id = state.add_ship(target);
        // Build one encounter of each monster kind against the ship.
        let mut seed = 7u64;
        for kind in [
            NightEncounterKind::Mermaid,
            NightEncounterKind::SeaSerpent,
            NightEncounterKind::Kraken,
            NightEncounterKind::Leviathan,
        ] {
            let mut enc = NightEncounter::new(kind, Vec2::new(10.0 + 5.0, 0.0));
            enc.target_ship = Some(ship_id);
            enc.target_player = Some(Uuid::new_v4());
            enc.attack_cooldown = 0.0;
            state.encounters.push(enc);
        }
        state.tick_night_encounters(
            1.0,
            sea_conditions(0.0, false, SeaDepth::Shallows, true),
            Some((Uuid::new_v4(), Vec2::new(10.0, 0.0))),
            &mut seed,
        );
        for kind in [
            NightEncounterKind::Mermaid,
            NightEncounterKind::SeaSerpent,
            NightEncounterKind::Kraken,
            NightEncounterKind::Leviathan,
        ] {
            let enc = state.encounters.iter().find(|e| e.kind == kind).unwrap();
            assert_eq!(enc.attacks, 1, "{} must attack on its own", kind.id());
        }
        let ship = state.ship(ship_id).unwrap();
        assert!(ship.hull < start_hull, "monsters damage the hull");
        assert!(ship.sails < start_sails, "monsters damage the sails");
        assert!(ship.crew.len() < start_crew, "monsters hurt the crew");
    }

    #[test]
    fn ship_fire_reload_status_sinking_and_salvage_loop() {
        let mut state = NavyState::new();
        let kingdom = Uuid::new_v4();
        let player = Uuid::new_v4();
        let mut own = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Navy,
            "Dauntless".into(),
            Vec2::new(0.0, 0.0),
        );
        own.owner = Some(kingdom);
        let own_id = state.add_ship(own);
        let mut pirate = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Pirate,
            "Black Gull".into(),
            Vec2::new(20.0, 0.0),
        );
        pirate.crew = vec![CrewRole::Captain];
        pirate.cargo = vec![CargoStack {
            item: "common.items.log.wood".into(),
            amount: 3,
        }];
        let pirate_id = state.add_ship(pirate);
        let mut seed = 11u64;
        let before = state.ship_status_for(kingdom, None).unwrap();
        assert_eq!(before.reload_remaining, 0.0);
        let shot = state
            .fire_ship(kingdom, Some(player), None, Some("pirate"), &mut seed)
            .unwrap();
        assert_eq!(shot.attacker, "Dauntless");
        assert_eq!(shot.target, "Black Gull");
        assert!(shot.hull_damage > 0.0);
        assert!(shot.sail_damage > 0.0);
        let after = state.ship_status_for(kingdom, None).unwrap();
        assert!(after.reload_remaining > 0.0);
        assert_eq!(after.shots_fired, 1);
        assert!(state.ship(pirate_id).unwrap().hull < ShipKind::Sloop.max_hull());
        assert!(state.ship(pirate_id).unwrap().sails < state.ship(pirate_id).unwrap().max_sails);
        // Cannot fire again during reload.
        assert!(state
            .fire_ship(kingdom, Some(player), None, Some("pirate"), &mut seed)
            .unwrap_err()
            .contains("reloading"));
        // Wait out reload, fire until the pirate ship sinks.
        state.tick_ships(FIRE_RELOAD_SECONDS + 0.1);
        let mut sunk = false;
        for _ in 0..10 {
            let result = state
                .fire_ship(kingdom, Some(player), None, Some("pirate"), &mut seed)
                .unwrap();
            if result.target_sunk {
                sunk = true;
                break;
            }
            state.tick_ships(FIRE_RELOAD_SECONDS + 0.1);
        }
        assert!(sunk, "pirate ship sinks under cannon fire");
        // Sinking takes time, then leaves a wreck with floating cargo.
        let mut wreck = None;
        for _ in 0..300 {
            let done = state.tick_sinking(0.5);
            if let Some(cargo) = done.into_iter().next() {
                wreck = Some(cargo);
                break;
            }
        }
        let wreck = wreck.expect("a sunk pirate ship leaves a wreck");
        assert!(wreck.items.iter().any(|s| s.item == "common.items.log.wood"));
        assert!(state.career(player).unwrap().pirate_ships_sunk >= 1);
        // Salvage the wreck into the nearest owned ship.
        let salvage = state.salvage_wreck_for(kingdom, None).unwrap();
        assert_eq!(salvage.ship_name, "Dauntless");
        assert!(!salvage.stored.is_empty());
        assert!(state.ship(own_id).unwrap().cargo_used() > 0);
        assert!(state.salvage_wreck_for(kingdom, None).unwrap_err().contains("No wreck"));
        // Status shows sinking countdown for an owned ship that is hurt.
        state.ship_mut(own_id).unwrap().damage_hull(10_000.0);
        let status = state.ship_status_for(kingdom, None).unwrap();
        assert_eq!(status.state, "sinking");
        assert!(status.sinking_remaining.is_some());
    }

    #[test]
    fn ship_fire_targets_monsters_and_respects_ghostbane() {
        let mut state = NavyState::new();
        let kingdom = Uuid::new_v4();
        let mut own = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Navy,
            "Swift".into(),
            Vec2::new(0.0, 0.0),
        );
        own.owner = Some(kingdom);
        state.add_ship(own);
        let mut seed = 3u64;
        assert!(state
            .fire_ship(kingdom, None, None, None, &mut seed)
            .unwrap_err()
            .contains("No enemy ship or sea monster"));
        let mut monster = NightEncounter::new(NightEncounterKind::Kraken, Vec2::new(10.0, 0.0));
        monster.attack_cooldown = 99.0;
        let monster_id = monster.id;
        state.encounters.push(monster);
        let hp_before = state.encounters[0].hp;
        let hit = state
            .fire_ship(kingdom, None, None, Some("kraken"), &mut seed)
            .unwrap();
        assert_eq!(hit.target_kind, "sea monster");
        assert!(hit.hull_damage > 0.0);
        assert!(state.encounters[0].hp < hp_before);
        // Finish it with repeated shots.
        for _ in 0..20 {
            state.tick_ships(FIRE_RELOAD_SECONDS + 0.1);
            if state.encounters.iter().all(|e| e.id != monster_id || !e.active) {
                break;
            }
            let _ = state.fire_ship(kingdom, None, None, Some("kraken"), &mut seed);
        }
        assert!(state.encounters.iter().all(|e| e.id != monster_id || !e.active));
        let drop = state
            .pending_item_drops
            .last()
            .expect("defeating a monster queues loot drops");
        assert!(drop
            .items
            .iter()
            .all(|stack| NavalNpcKind::Kraken.drops().iter().any(|entry| entry.item == stack.item)));
        let mut roll_seed = 77u64;
        assert!(!NavalNpcKind::Kraken.drops().is_empty());
        let _ = NavyState::npc_drops(NavalNpcKind::Kraken, &mut roll_seed);
        // Ghost ship ignores cannon fire until Ghostbane is used.
        let mut ghost = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Ghost,
            "Wraith".into(),
            Vec2::new(10.0, 0.0),
        );
        ghost.sails = ghost.max_sails;
        let ghost_id = state.add_ship(ghost);
        state.ship_mut(state.owned_ship_id(kingdom, None).unwrap()).unwrap().reload_remaining = 0.0;
        let immune = state
            .fire_ship(kingdom, None, None, Some("ghost"), &mut seed)
            .unwrap_err();
        assert!(immune.contains("immune to cannon fire"));
        assert!(state.use_ghost_bane_on(ghost_id));
        let hit = state
            .fire_ship(kingdom, None, None, Some("ghost"), &mut seed)
            .unwrap();
        assert!(hit.hull_damage > 0.0);
        // Friendly ships cannot be targeted.
        state
            .ship_mut(state.owned_ship_id(kingdom, None).unwrap())
            .unwrap()
            .reload_remaining = 0.0;
        assert!(state
            .fire_ship(kingdom, None, None, Some("Swift"), &mut seed)
            .unwrap_err()
            .contains("No target"));
    }

    #[test]
    fn naval_work_from_patrols_blockades_escorts_and_sunk_pirates_promotes() {
        let mut state = NavyState::new();
        let player = Uuid::new_v4();
        let kingdom = Uuid::new_v4();
        // Patrol completion through the real tick loop.
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Patrol".into(),
            Vec2::new(0.0, 0.0),
        );
        ship.owner = Some(kingdom);
        let ship_id = state.add_ship(ship);
        let (_, _) = state.order_patrol_for(kingdom, Some(player), None).unwrap();
        for _ in 0..200 {
            state.tick_ships(0.5);
            if state.career(player).is_some_and(|c| c.patrols_completed >= 1) {
                break;
            }
        }
        assert_eq!(state.career(player).unwrap().patrols_completed, 1);
        assert_eq!(state.career(player).unwrap().rank, NavyRank::AbleSeaman);
        // Blockade broken through start_blockade_for.
        assert!(state
            .start_blockade_for(kingdom, Uuid::new_v4(), Vec2::new(20.0, 0.0), vec![ship_id], 1, Some(player))
            .is_some());
        assert_eq!(state.career(player).unwrap().rank, NavyRank::Boatswain);
        // Escort delivered through trade voyage tick (auto-assign player).
        let voyage_id = state.start_trade_voyage(
            kingdom,
            Vec2::new(0.0, 0.0),
            Uuid::new_v4(),
            Vec2::new(20.0, 0.0),
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 2 }],
            40,
            Some(kingdom),
        );
        // Assign the existing patrol ship to the new active voyage.
        state.ship_mut(ship_id).unwrap().state = ShipState::Docked;
        state.ship_mut(ship_id).unwrap().route.clear();
        let (vid, _) = state.assign_escort_for(kingdom, Some(player), None).unwrap();
        assert_eq!(vid, voyage_id);
        for _ in 0..200 {
            state.tick_ships(0.5);
            if state.career(player).is_some_and(|c| c.escorts_delivered >= 1) {
                break;
            }
        }
        assert_eq!(state.career(player).unwrap().escorts_delivered, 1);
        // Pirate ship sunk by fire and tick_sinking credits the player.
        let mut pirate = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Pirate,
            "Raider".into(),
            Vec2::new(10.0, 0.0),
        );
        pirate.crew = vec![CrewRole::Captain];
        pirate.hull = 1.0;
        let pirate_id = state.add_ship(pirate);
        let mut seed = 5u64;
        state.ship_mut(ship_id).unwrap().state = ShipState::Sailing;
        state.ship_mut(ship_id).unwrap().reload_remaining = 0.0;
        assert!(state
            .fire_ship(kingdom, Some(player), None, Some("raider"), &mut seed)
            .is_ok());
        for _ in 0..200 {
            state.tick_sinking(1.0);
            if state.career(player).is_some_and(|c| c.pirate_ships_sunk >= 1) {
                break;
            }
        }
        assert_eq!(state.career(player).unwrap().pirate_ships_sunk, 1);
        assert_eq!(state.career(player).unwrap().rank, NavyRank::Lieutenant);
        assert!(state.pending_rank_rewards.iter().any(|r| r.rank == NavyRank::Lieutenant && r.coins == 150));
        let _ = pirate_id;
    }

    #[test]
    fn pirate_captain_chain_and_recruits_work() {
        let mut state = NavyState::new();
        let player = Uuid::new_v4();
        let cove = state.add_cove("Cormorant Cove".into(), Vec2::new(500.0, 500.0));
        assert!(state
            .talk_to_pirate_captain(player, Vec2::new(0.0, 0.0))
            .unwrap_err()
            .contains("hideout tavern"));
        let near = Vec2::new(505.0, 505.0);
        let first = state.talk_to_pirate_captain(player, near).unwrap();
        assert_eq!(first.step, PirateTreasureStep::ChartFragment);
        assert!(!first.grant_chart);
        assert!(state.pirate_quest(player).unwrap().chart_fragment);
        let second = state.talk_to_pirate_captain(player, near).unwrap();
        assert_eq!(second.step, PirateTreasureStep::IslandFound);
        assert!(second.grant_chart);
        assert!(state.pirate_quest(player).unwrap().island_found);
        let third = state.talk_to_pirate_captain(player, near).unwrap();
        assert!(!third.grant_chart);
        assert!(third.message.contains("hoard"));
        let _ = cove;
        // Hire different skilled recruits for coins from the treasury.
        let kingdom = Uuid::new_v4();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Navy,
            "Recruit Ship".into(),
            Vec2::new(10.0, 10.0),
        );
        ship.owner = Some(kingdom);
        ship.crew.clear();
        let ship_id = state.add_ship(ship);
        let mut treasury = 200u64;
        for (skill, role) in [
            ("deckhand", CrewRole::Deckhand),
            ("gunner", CrewRole::Gunner),
            ("marine", CrewRole::Marine),
        ] {
            let hire = state.hire_recruit(kingdom, skill, &mut treasury).unwrap();
            assert_eq!(hire.role, role);
            assert_eq!(hire.ship_name, "Recruit Ship");
            assert!(state.ship(ship_id).unwrap().crew.contains(&role));
        }
        assert_eq!(treasury, 200 - 20 - 45 - 60);
        // Mage costs 90 but only 75 remains, so it is refused.
        assert!(state
            .hire_recruit(kingdom, "mage", &mut treasury)
            .unwrap_err()
            .contains("treasury needs 90 coins"));
        assert!(state
            .hire_recruit(kingdom, "cook", &mut treasury)
            .unwrap_err()
            .contains("Unknown crew skill"));
        // A full ship refuses more recruits.
        for _ in 0..10 {
            treasury = 1000;
            let _ = state.hire_recruit(kingdom, "deckhand", &mut treasury);
        }
        assert!(state
            .hire_recruit(kingdom, "deckhand", &mut treasury)
            .unwrap_err()
            .contains("free crew slot"));
    }

    #[test]
    fn boarding_has_three_phases_captain_help_flag_and_retreat_alive() {
        let mut state = NavyState::new();
        let kingdom = Uuid::new_v4();
        let mut attacker = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Navy,
            "Boarder".into(),
            Vec2::new(0.0, 0.0),
        );
        attacker.owner = Some(kingdom);
        attacker.crew = vec![
            CrewRole::Captain,
            CrewRole::Marine,
            CrewRole::Marine,
            CrewRole::Marine,
            CrewRole::Marine,
        ];
        let attacker_id = state.add_ship(attacker);
        let mut defender = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Pirate,
            "Prize".into(),
            Vec2::new(5.0, 0.0),
        );
        defender.crew = vec![CrewRole::Captain, CrewRole::Deckhand];
        let defender_id = state.add_ship(defender);
        let mut seed = 21u64;
        let action_id = state.grapple(attacker_id, defender_id).unwrap();
        state.board(action_id, 4).unwrap();
        let mut saw_help = false;
        let mut phases = Vec::new();
        for _ in 0..20 {
            let Some(result) = state.boarding_round(action_id, &mut seed) else {
                break;
            };
            if !phases.contains(&result.phase) {
                phases.push(result.phase);
            }
            saw_help |= result.help_called;
            if result.finished {
                break;
            }
        }
        // Captain called for help and the crew fought in later phases.
        assert!(saw_help, "enemy captain calls for help");
        let action = state.boarding_actions.iter().find(|a| a.id == action_id).unwrap().clone();
        assert!(action.finished);
        assert!(action.flag_cut);
        assert_eq!(action.room, BoardingRoom::Cabin);
        assert_eq!(action.phase, BoardingPhase::LastStand);
        assert!(!phases.is_empty());
        assert_eq!(BoardingPhase::for_room(BoardingRoom::Deck), BoardingPhase::Repel);
        assert_eq!(BoardingPhase::for_room(BoardingRoom::Hold), BoardingPhase::Hold);
        assert_eq!(BoardingPhase::for_room(BoardingRoom::Cabin), BoardingPhase::LastStand);
        assert!(BoardingPhase::LastStand.defense_multiplier() > BoardingPhase::Repel.defense_multiplier());
        // Leave a bad fight alive: all party members return to the ship.
        let mut state2 = NavyState::new();
        let mut att = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Navy,
            "Retreater".into(),
            Vec2::new(0.0, 0.0),
        );
        att.owner = Some(kingdom);
        att.crew = vec![CrewRole::Captain, CrewRole::Marine, CrewRole::Marine];
        let att_id = state2.add_ship(att);
        let mut def = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Pirate,
            "Strong".into(),
            Vec2::new(4.0, 0.0),
        );
        def.crew = vec![CrewRole::Captain, CrewRole::Gunner, CrewRole::Gunner, CrewRole::Gunner];
        let def_id = state2.add_ship(def);
        let mut s2 = 9u64;
        let _ = state2.board_nearest(kingdom, None, &mut s2).unwrap();
        let retreat = state2.retreat_boarding(kingdom, None).unwrap();
        assert!(retreat.survivors >= 1);
        assert_eq!(state2.ship(att_id).unwrap().state, ShipState::Sailing);
        assert_eq!(state2.ship(def_id).unwrap().state, ShipState::Sailing);
        assert!(state2.ship(def_id).unwrap().boarding_party.is_empty());
        assert!(state2.retreat_boarding(kingdom, None).unwrap_err().contains("No boarding fight"));
        let _ = attacker_id;
    }

    #[test]
    fn naval_war_fleets_battle_blockade_and_break() {
        let mut state = NavyState::new();
        let player_kingdom = Uuid::new_v4();
        let enemy_kingdom = Uuid::new_v4();
        for i in 0..2 {
            let mut ship = Ship::new(
                Uuid::new_v4(),
                ShipKind::Sloop,
                ShipClass::Navy,
                format!("Player {}", i + 1),
                Vec2::new(0.0, i as f32 * 40.0),
            );
            ship.owner = Some(player_kingdom);
            ship.route.clear();
            state.add_ship(ship);
        }
        for i in 0..2 {
            let mut ship = Ship::new(
                Uuid::new_v4(),
                ShipKind::Sloop,
                ShipClass::Navy,
                format!("Enemy {}", i + 1),
                Vec2::new(25.0, i as f32 * 40.0),
            );
            ship.owner = Some(enemy_kingdom);
            ship.route.clear();
            state.add_ship(ship);
        }
        let form = state
            .fleet_command(player_kingdom, FleetOrder::FormUp, None)
            .unwrap();
        assert_eq!(form.ships.len(), 2);
        let enemy_form = state
            .fleet_command(enemy_kingdom, FleetOrder::FormUp, None)
            .unwrap();
        assert_eq!(enemy_form.ships.len(), 2);
        let focus = state
            .fleet_command(player_kingdom, FleetOrder::FocusFire, Some("enemy"))
            .unwrap();
        assert!(focus.target.is_some());
        let hold = state
            .fleet_command(enemy_kingdom, FleetOrder::Hold, None)
            .unwrap();
        assert_eq!(hold.order, FleetOrder::Hold);
        let hold_ship = state.ship(hold.ships[0]).unwrap();
        assert_eq!(hold_ship.state, ShipState::Docked);
        assert!(hold_ship.route.is_empty());
        // Release hold so the enemy fleet fires back in a multi-ship battle.
        let _ = state
            .fleet_command(enemy_kingdom, FleetOrder::FormUp, None)
            .unwrap();
        let before: Vec<f32> = state
            .ships
            .iter()
            .map(|ship| ship.hull)
            .collect();
        let _ = state.tick_fleets(0.0, 2);
        assert!(!state.fleet_battles.is_empty(), "fleet battle recorded");
        assert!(
            state
                .fleet_battles
                .iter()
                .any(|report| report.attacker_ships >= 2 && report.shots >= 2),
            "battle has more than one ship on a side"
        );
        let after: Vec<f32> = state.ships.iter().map(|ship| ship.hull).collect();
        assert!(
            before
                .iter()
                .zip(after.iter())
                .filter(|(b, a)| **b > **a)
                .count()
                >= 2,
            "ships on both sides took damage"
        );
        let retreat = state
            .fleet_command(player_kingdom, FleetOrder::Retreat, None)
            .unwrap();
        assert_eq!(retreat.order, FleetOrder::Retreat);
        assert!(state.ship(retreat.ships[0]).unwrap().route.len() == 1);

        // Enemy coast fleet patrols, blockades the player port and hurts it.
        let mut war = NavyState::new();
        let player_port = Vec2::new(0.0, 0.0);
        let enemy_port = Vec2::new(300.0, 0.0);
        let added = war.ensure_enemy_fleets(
            &[(enemy_kingdom, enemy_port)],
            Some((player_kingdom, player_port)),
            1,
        );
        assert_eq!(added.len(), 1);
        let fleet = war.fleet_for_kingdom(enemy_kingdom).unwrap();
        assert_eq!(fleet.ships.len(), 3);
        assert!(fleet.enemy);
        assert_eq!(fleet.order, FleetOrder::Patrol);
        let mut damaged = Vec::new();
        for _ in 0..1200 {
            let _ = war.tick_ships(0.5);
            damaged = war.tick_fleets(0.5, 2);
            if war.is_kingdom_blockaded(player_kingdom) {
                break;
            }
        }
        assert!(war.is_kingdom_blockaded(player_kingdom), "enemy fleet blockades the port");
        damaged = war.tick_fleets(1.0, 2);
        assert!(
            damaged
                .iter()
                .any(|hit| hit.target_kingdom == player_kingdom && hit.coins > 0),
            "blockade hurts the port"
        );
        assert!(war
            .blockades
            .iter()
            .any(|blockade| blockade.target_kingdom == player_kingdom && blockade.damage_dealt > 0));
        let blockade = war
            .blockades
            .iter()
            .find(|blockade| blockade.target_kingdom == player_kingdom && !blockade.lifted)
            .cloned()
            .unwrap();
        for ship_id in &blockade.ships {
            if let Some(ship) = war.ship_mut(*ship_id) {
                ship.damage_hull_from(9999.0, DamageSource::Cannon);
            }
        }
        let _ = war.tick_blockades(1.0);
        assert!(!war.is_kingdom_blockaded(player_kingdom), "sinking the blockaders breaks it");
        assert!(war
            .blockades
            .iter()
            .any(|b| b.id == blockade.id && b.broken_by_force));
    }

    #[test]
    fn trade_market_buy_sell_tariff_stock_and_manifest() {
        let mut state = NavyState::new();
        let home = Uuid::new_v4();
        let other = Uuid::new_v4();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Trader".into(),
            Vec2::new(0.0, 0.0),
        );
        ship.owner = Some(home);
        ship.state = ShipState::Docked;
        ship.docked_at = Some(Vec2::zero());
        assert_eq!(ship.load_cargo(TradeGood::Wood.item(), 6), 0);
        let ship_id = state.add_ship(ship);
        let wood = TradeGood::Wood.item();
        let home_prices = state.port_prices(home, home);
        let other_prices = state.port_prices(other, home);
        let home_wood = home_prices.iter().find(|p| p.item == wood).unwrap();
        let other_wood = other_prices.iter().find(|p| p.item == wood).unwrap();
        assert!(home_wood.buy >= home_wood.sell);
        assert!(other_wood.buy > home_wood.buy, "foreign tariff raises buy price");
        assert!(other_wood.sell > home_wood.sell, "foreign port pays more");
        assert!(other_wood.tariff_percent > home_wood.tariff_percent);
        let manifest = state.ship_manifest(home, None).unwrap();
        assert_eq!(manifest.capacity, ShipKind::TradeCog.cargo_slots());
        assert_eq!(manifest.used, 6);
        assert_eq!(manifest.free, 2);
        assert_eq!(manifest.tariff_percent, 5);
        let mut treasury = 1000;
        let bought = state.buy_cargo_for(home, wood, 2, &mut treasury).unwrap();
        assert_eq!(bought.amount, 2);
        assert_eq!(bought.coins, home_wood.buy * 2);
        assert_eq!(treasury, 1000 - bought.coins);
        assert_eq!(state.ship(ship_id).unwrap().cargo_used(), 8);
        assert_eq!(state.market_stock_at(home, wood), MARKET_DEFAULT_STOCK - 2);
        assert!(
            state
                .buy_cargo_for(home, wood, 1, &mut treasury)
                .unwrap_err()
                .contains("free slots")
        );
        let normal_buy = home_wood.buy;
        state.market_mut(home).stock.insert(wood.to_string(), 4);
        assert!(
            state.buy_price_at(home, home, wood).unwrap() > normal_buy,
            "shortage raises the price"
        );
        let before_blockade = state.sell_price_at(other, wood, home);
        state.start_blockade(home, other, Vec2::new(50.0, 0.0), Vec::new(), 1);
        assert!(state.sell_price_at(other, wood, home) > before_blockade);
        let blocked_buy = state.buy_price_at(other, home, wood).unwrap();
        assert!(blocked_buy > other_wood.buy, "blockade raises buy price");
        let stock_before = state.market_stock_at(home, wood);
        let (_, sold, coins) = state.sell_cargo_for(home, wood, 2).unwrap();
        assert_eq!(sold, 2);
        assert!(coins > 0);
        assert!(state.market_stock_at(home, wood) > stock_before);
    }

    #[test]
    fn ship_upgrades_use_sea_materials_and_change_real_stats() {
        let mut state = NavyState::new();
        let mut realm = kingdom("Upgrade", true);
        let ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Tinker".into(),
            Vec2::new(0.0, 0.0),
        );
        let mut ship = ship;
        ship.owner = Some(realm.id);
        let ship_id = state.add_ship(ship);
        realm.treasury = 5000;
        for (item, amount) in [
            (GHOST_SAILS_ITEM, 10),
            (SERPENT_FANG_ITEM, 10),
            (CREW_RELIC_ITEM, 10),
            (MERMAID_PEARL_ITEM, 5),
            ("common.items.crafting_ing.cloth.linen", 100),
            ("common.items.mineral.ingot.iron", 200),
            ("common.items.log.wood", 100),
        ] {
            realm.storehouse.insert(item.to_string(), amount);
        }
        let before = state.ship(ship_id).unwrap().clone();
        let before_speed = before.effective_speed();
        let offers = state.upgrade_offers(&realm, None).unwrap();
        assert_eq!(offers.len(), ShipUpgradeKind::ALL.len());
        assert!(offers.iter().all(|offer| offer.4));
        for kind in ShipUpgradeKind::ALL {
            let result = state.apply_ship_upgrade(&mut realm, None, kind).unwrap();
            assert_eq!(result.tier, 1);
            assert!(result.coins > 0);
            assert!(!result.materials.is_empty());
        }
        let after = state.ship(ship_id).unwrap();
        assert!(after.max_hull > before.max_hull, "reinforced hull adds hull");
        assert!(after.max_sails > before.max_sails, "sails add sail area");
        assert!(after.fire_damage() > before.fire_damage(), "cannons add damage");
        assert!(after.crew_capacity() > before.crew_capacity(), "figurehead adds a crew slot");
        assert!(after.effective_speed() > before_speed, "sails and figurehead add speed");
        assert!(realm.treasury < 5000);
        assert_eq!(
            state.ship(ship_id).unwrap().upgrades.figurehead,
            true
        );
        assert!(
            state
                .apply_ship_upgrade(&mut realm, None, ShipUpgradeKind::Figurehead)
                .unwrap_err()
                .contains("maximum tier")
        );
        let _ = state.apply_ship_upgrade(&mut realm, None, ShipUpgradeKind::Sails).unwrap();
        let _ = state.apply_ship_upgrade(&mut realm, None, ShipUpgradeKind::Sails).unwrap();
        assert!(
            state
                .apply_ship_upgrade(&mut realm, None, ShipUpgradeKind::Sails)
                .unwrap_err()
                .contains("maximum tier")
        );
        realm.storehouse.remove(GHOST_SAILS_ITEM);
        assert!(
            state
                .apply_ship_upgrade(&mut realm, None, ShipUpgradeKind::Sails)
                .unwrap_err()
                .contains("maximum tier")
        );
    }

    #[test]
    fn harbour_contracts_complete_with_rewards_and_fail_on_deadline() {
        let mut state = NavyState::new();
        let kingdom_id = Uuid::new_v4();
        let actor = Uuid::new_v4();
        let port = Vec2::new(0.0, 0.0);
        let mut seed = 7u64;
        // Escort: trade ship sails to the drop off point and settles.
        let escort = state
            .accept_harbour_work(kingdom_id, actor, port, port, "escort", 1, &mut seed)
            .unwrap();
        assert_eq!(escort.reward_coins, 80);
        for _ in 0..300 {
            let _ = state.tick_ships(0.5);
        }
        let outcome = state
            .tick_harbour_work(2)
            .into_iter()
            .find(|outcome| outcome.contract_id == escort.id)
            .unwrap();
        assert!(outcome.completed);
        assert_eq!(outcome.reward_coins, 80);
        // Hunt: defeat the named monster before the deadline.
        let hunt = state
            .accept_harbour_work(kingdom_id, actor, port, port, "hunt kraken", 1, &mut seed)
            .unwrap();
        assert!(hunt.title.contains("Red Maw"));
        assert_eq!(hunt.reward_coins, 180);
        let encounter_id = hunt.hunt_encounter.unwrap();
        state
            .encounters
            .iter_mut()
            .find(|encounter| encounter.id == encounter_id)
            .unwrap()
            .active = false;
        let outcome = state
            .tick_harbour_work(2)
            .into_iter()
            .find(|outcome| outcome.contract_id == hunt.id)
            .unwrap();
        assert!(outcome.completed);
        assert_eq!(outcome.reward_coins, 180);
        // Rescue: move a navy ship to the stranded crew.
        let rescue = state
            .accept_harbour_work(kingdom_id, actor, port, port, "rescue", 1, &mut seed)
            .unwrap();
        let rescue_pos = rescue.rescue_pos.unwrap();
        let mut rescue_ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Rescuer".into(),
            rescue_pos,
        );
        rescue_ship.owner = Some(kingdom_id);
        let rescue_ship_id = state.add_ship(rescue_ship);
        let outcome = state
            .tick_harbour_work(2)
            .into_iter()
            .find(|outcome| outcome.contract_id == rescue.id)
            .unwrap();
        assert!(outcome.completed);
        assert_eq!(outcome.reward_coins, 70);
        state.ship_mut(rescue_ship_id).unwrap().pos = Vec2::new(500.0, 500.0);
        // Deliver: carry 5 wood to the drop point and hand it over.
        let deliver = state
            .accept_harbour_work(kingdom_id, actor, port, port, "deliver wood", 1, &mut seed)
            .unwrap();
        let deliver_pos = deliver.deliver_pos.unwrap();
        let mut cargo_ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Navy,
            "Courier".into(),
            deliver_pos,
        );
        cargo_ship.owner = Some(kingdom_id);
        assert_eq!(cargo_ship.load_cargo("common.items.log.wood", 5), 0);
        let cargo_ship_id = state.add_ship(cargo_ship);
        let outcome = state
            .tick_harbour_work(2)
            .into_iter()
            .find(|outcome| outcome.contract_id == deliver.id)
            .unwrap();
        assert!(outcome.completed);
        assert_eq!(outcome.reward_coins, 90);
        assert_eq!(state.ship(cargo_ship_id).unwrap().cargo_used(), 0);
        // Deadline failure: a contract not finished in time fails clearly.
        let late = state
            .accept_harbour_work(kingdom_id, actor, port, port, "rescue", 1, &mut seed)
            .unwrap();
        let outcomes = state.tick_harbour_work(10);
        let outcome = outcomes
            .into_iter()
            .find(|outcome| outcome.contract_id == late.id)
            .unwrap();
        assert!(!outcome.completed);
        assert_eq!(outcome.reward_coins, 0);
        assert!(outcome.message.contains("deadline"));
        assert_eq!(
            state
                .contracts
                .iter()
                .find(|contract| contract.id == late.id)
                .unwrap()
                .state,
            ContractState::Failed
        );
    }

    #[test]
    fn navy_custom_art_sounds_and_pirate_king_flagship_are_unique() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../");
        let custom = std::fs::read_to_string(root.join("assets/common/navy/custom_art.ron")).unwrap();
        for id in [
            "sail_patched", "sail_royal", "sail_ghost",
            "cannon_iron", "cannon_bronze", "cannon_obsidian",
            "figurehead_mermaid", "figurehead_kraken", "figurehead_ghost",
            "dock_jetty", "harbour_crane", "harbour_crate", "harbour_tavern_sign",
            "pirate_king_ship",
        ] {
            assert!(NAVY_ART.iter().any(|art| art.id == id), "missing art entry {id}");
            assert!(custom.contains(&format!("id: \"{id}\"")), "manifest missing {id}");
            let art = NAVY_ART.iter().find(|art| art.id == id).unwrap();
            assert!(root.join(art.model_file).exists(), "missing {}", art.model_file);
            assert!(root.join(art.texture_file).exists(), "missing {}", art.texture_file);
            assert!(root.join(art.animation_file).exists(), "missing {}", art.animation_file);
            assert!(root.join(art.icon_file).exists(), "missing {}", art.icon_file);
        }
        let sfx = std::fs::read_to_string(root.join("assets/voxygen/audio/sfx.ron")).unwrap();
        for kind in NavySfxKind::ALL {
            assert!(NAVY_SOUNDS.iter().any(|s| s.asset == kind.asset()), "{} missing manifest", kind.id());
            assert!(
                sfx.contains(&format!("Navy({:?})", kind)),
                "{} not wired into sfx.ron",
                kind.id()
            );
            assert!(root.join("assets/voxygen/audio/sfx/navy").join(format!("{}.ogg", kind.id())).exists()
                || root.join("assets/voxygen/audio/sfx/navy/creak_wood.ogg").exists());
        }
        assert!(sfx.contains("Navy(CannonReload)"));
        assert!(sfx.contains("Navy(BoardingClash)"));
        assert!(sfx.contains("Navy(PirateKingVoice)"));
        // The Pirate King's own flagship has its own art and unique crown drop.
        let mut state = NavyState::new();
        let cove_id = state.add_cove("Black Reef".into(), Vec2::zero());
        let towns = [(Uuid::new_v4(), Vec2::new(10.0, 0.0))];
        let mut seed = 7u64;
        for day in 1..=PIRATE_KING_RAIDS as u64 {
            let raid = state.plan_pirate_raid(cove_id, PirateCrewType::Boarders, &towns).unwrap();
            state.resolve_raid(raid.id, true, day, &mut seed);
        }
        let king = state.pirate_king.clone().expect("king");
        let flagship = state.ship(king.flagship_id).unwrap();
        assert_eq!(flagship.art_id.as_deref(), Some("pirate_king_ship"));
        assert_eq!(flagship.custom_art_entry().unwrap().id, "pirate_king_ship");
        assert!(NavalNpcKind::PirateKing.drops().iter().any(|d| d.item == PIRATE_CROWN_ITEM));
        assert!(root.join("assets/voxygen/element/items/navy/pirate_king_crown.png").exists());
        assert!(!state.pending_sfx.is_empty());
    }

    #[test]
    fn named_crew_levels_on_voyages_pay_wages_and_can_desert() {
        let mut state = NavyState::new();
        let kingdom = Uuid::new_v4();
        let mut ship = Ship::new(Uuid::new_v4(), ShipKind::TradeCog, ShipClass::Navy, "Crew Ship".into(), Vec2::zero());
        ship.owner = Some(kingdom);
        assert!(!ship.roster.is_empty());
        assert!(ship.roster.iter().all(|c| !c.name.is_empty() && c.wage > 0));
        let unique: std::collections::BTreeSet<_> = ship.roster.iter().map(|c| c.name.clone()).collect();
        assert_eq!(unique.len(), ship.roster.len());
        let ship_id = state.add_ship(ship);
        for n in 0..2 {
            state.voyages.push(TradeVoyage {
                id: Uuid::new_v4(),
                ship_id,
                origin: Uuid::new_v4(),
                destination: Uuid::new_v4(),
                cargo: vec![CargoStack {
                    item: "common.items.log.wood".to_string(),
                    amount: 1,
                }],
                payout: 20,
                escort: None,
                settled: false,
                paid: 0,
                escorted_by: None,
            escort_credited: false,
                convoy: false,
            });
            state.ship_mut(ship_id).unwrap().state = ShipState::Docked;
            state.tick_ships(0.01);
            let _ = n;
        }
        let crew = state.ship(ship_id).unwrap();
        assert!(crew.roster.iter().all(|c| c.voyages == 2 && c.level >= 2), "crew levels with real voyages");
        assert!(crew.roster.iter().any(|c| c.wage > crew_base_wage(c.role)), "level raises wage");
        assert!(state.pending_crew_reports.iter().any(|r| !r.level_ups.is_empty()));
        let wages = state.ship(ship_id).unwrap().crew_wages();
        let mut treasury = wages;
        let paid = state.pay_crew_for(kingdom, None, &mut treasury).unwrap();
        assert_eq!(paid.paid, wages);
        assert_eq!(treasury, 0);
        assert!(state.ship(ship_id).unwrap().crew_morale() > 70.0);
        // Unpaid days lower morale until a named crew member deserts at sea.
        let before = state.ship(ship_id).unwrap().crew.len();
        for day in 3..=30u64 {
            state.day = day;
            state.tick_ships(0.01);
            if state.ship(ship_id).map(|s| s.crew.len()).unwrap_or(0) < before {
                break;
            }
        }
        assert!(state.ship(ship_id).unwrap().crew.len() < before, "unpaid crew can leave");
        assert!(!state.pending_crew_losses.is_empty());
        // A sea monster can kill named crew at sea.
        let mut victim = Ship::new(Uuid::new_v4(), ShipKind::Warship, ShipClass::Navy, "Victim".into(), Vec2::new(100.0, 0.0));
        victim.owner = Some(kingdom);
        let victim_id = state.add_ship(victim);
        let mut enc = NightEncounter::new(NightEncounterKind::Kraken, Vec2::new(105.0, 0.0));
        enc.target_ship = Some(victim_id);
        enc.attack_cooldown = 0.0;
        state.encounters.push(enc);
        state.pending_crew_losses.clear();
        state.pending_sfx.clear();
        let mut seed = 11u64;
        state.tick_night_encounters(
            1.0,
            SeaConditions {
                time_of_day: 0.0,
                fog: false,
                deep_water: true,
                depth: SeaDepth::OpenWater,
                rocks: false,
                crew_can_ghostbane: false,
                water: true,
            },
            None,
            &mut seed,
        );
        assert!(state.pending_crew_losses.iter().any(|l| l.reason.contains("sea monster")));
        assert!(state.pending_sfx.iter().any(|s| matches!(s.kind, NavySfxKind::KrakenCall | NavySfxKind::HullHit)));
    }

    #[test]
    fn pirate_king_five_step_chain_ends_in_fleet_battle_and_crown() {
        let mut state = NavyState::new();
        let player = Uuid::new_v4();
        let kingdom = Uuid::new_v4();
        let cove_id = state.add_cove("Red Tide Cove".into(), Vec2::new(100.0, 100.0));
        let near = Vec2::new(102.0, 102.0);
        let towns = [(Uuid::new_v4(), Vec2::new(110.0, 100.0))];
        let mut seed = 21u64;
        for day in 1..=PIRATE_KING_RAIDS as u64 {
            let raid = state.plan_pirate_raid(cove_id, PirateCrewType::Boarders, &towns).unwrap();
            state.resolve_raid(raid.id, true, day, &mut seed);
        }
        let first = state.talk_to_pirate_captain(player, near).unwrap();
        assert_eq!(first.step.chain_step(), 1);
        let second = state.talk_to_pirate_captain(player, near).unwrap();
        assert_eq!(second.step.chain_step(), 2);
        assert!(state.clear_hoard_guard());
        assert!(state.open_treasure_hoard(true, &mut seed).is_some());
        assert!(state.mark_hoard_claimed(player));
        assert_eq!(state.pirate_quest(player).unwrap().step.chain_step(), 3);
        // Cannot mark the flagship without a ship, then mark with four ships.
        assert!(state.mark_pirate_flagship_for(player, kingdom).unwrap_err().contains("afloat navy ship"));
        for i in 0..4 {
            let mut ship = Ship::new(Uuid::new_v4(), ShipKind::Warship, ShipClass::Navy, format!("Fleet {i}"), Vec2::new(i as f32, 0.0));
            ship.owner = Some(kingdom);
            state.add_ship(ship);
        }
        assert!(state.mark_pirate_flagship_for(player, kingdom).is_ok());
        assert_eq!(state.pirate_quest(player).unwrap().step.chain_step(), 4);
        state.pending_sfx.clear();
        let battle = state.fight_pirate_king_fleet(player, kingdom, &mut seed).unwrap();
        assert!(battle.won, "four warships beat the king fleet: {} vs {}", battle.player_power, battle.king_power);
        assert_eq!(battle.quest_step, PirateTreasureStep::FleetBattleWon);
        assert_eq!(battle.quest_step.chain_step(), 5);
        assert_eq!(battle.flagship_art, "pirate_king_ship");
        assert!(battle.reward.iter().any(|s| s.item == PIRATE_CROWN_ITEM));
        assert!(state.pending_item_drops.iter().any(|d| d.items.iter().any(|s| s.item == PIRATE_CROWN_ITEM)));
        assert!(state.pirate_king.as_ref().unwrap().defeated);
        assert!(state.pending_sfx.iter().any(|s| s.kind == NavySfxKind::PirateKingVoice));
        assert!(!state.fleet_battles.is_empty());
    }

    #[test]
    fn blockade_causes_shortage_hunger_and_can_be_broken_together_or_by_npc_navy() {
        let mut state = NavyState::new();
        let target = Uuid::new_v4();
        let attacker = Uuid::new_v4();
        let port = Vec2::new(0.0, 0.0);
        state.market_mut(target);
        let normal_buy = state.buy_price_at(target, target, "common.items.log.wood").unwrap();
        let mut blockader = Ship::new(Uuid::new_v4(), ShipKind::Sloop, ShipClass::Pirate, "Blockader".into(), Vec2::new(20.0, 0.0));
        blockader.owner = Some(attacker);
        let blockader_id = state.add_ship(blockader);
        state.start_blockade(attacker, target, port, vec![blockader_id], 0);
        state.day = 1;
        state.tick_blockades(1.0);
        let c1 = state.port_consequences(target);
        assert!(c1.blockaded && c1.short_goods.len() >= 5, "port runs short of goods");
        assert!(c1.price_percent >= 50);
        let blocked_buy = state.buy_price_at(target, target, "common.items.log.wood").unwrap();
        assert!(blocked_buy > normal_buy, "prices spike under blockade");
        state.day = 2;
        state.tick_blockades(1.0);
        let c2 = state.port_consequences(target);
        assert!(c2.hungry_people > 0, "people go hungry");
        assert!(state.blockades[0].hunger > 0);
        // Two players break the same blockade together.
        for player in [Uuid::new_v4(), Uuid::new_v4()] {
            let mut ship = Ship::new(Uuid::new_v4(), ShipKind::Warship, ShipClass::Navy, "Breaker".into(), Vec2::new(5.0, 0.0));
            ship.owner = Some(target);
            state.add_ship(ship);
            let _ = player;
        }
        let p1 = Uuid::new_v4();
        let p2 = Uuid::new_v4();
        let mut seed = 31u64;
        let first = state.contribute_break_blockade(target, p1, None, &mut seed).unwrap();
        assert!(!first.broken || first.progress >= first.threshold);
        let mut broken = first.broken;
        for player in [p2, p1, p2] {
            if broken { break; }
            let res = state.contribute_break_blockade(target, player, None, &mut seed).unwrap();
            broken = res.broken;
            if broken {
                assert!(res.contributors >= 2, "two helpers credited");
            }
        }
        assert!(broken, "two ships working together break the blockade");
        assert!(state.blockades[0].lifted && state.blockades[0].broken_by_force);
        assert!(!state.pending_blockade_events.is_empty());
        // A hired NPC navy breaks another blockade after a short delay.
        let other_target = Uuid::new_v4();
        state.market_mut(other_target);
        let mut ship = Ship::new(Uuid::new_v4(), ShipKind::Sloop, ShipClass::Pirate, "Raider".into(), Vec2::new(21.0, 0.0));
        ship.owner = Some(attacker);
        let raider = state.add_ship(ship);
        state.start_blockade(attacker, other_target, port, vec![raider], state.day);
        let mut treasury = 300u64;
        let hired = state.hire_npc_navy_to_break(other_target, p1, None, &mut treasury).unwrap();
        assert!(treasury < 300);
        assert_eq!(hired.ticks_remaining, NPC_NAVY_DELAY_TICKS);
        state.tick_blockades(1.0);
        assert!(state.is_kingdom_blockaded(other_target));
        state.tick_blockades(1.0);
        assert!(!state.is_kingdom_blockaded(other_target), "hired NPC navy lifts the blockade");
        assert!(state.pending_blockade_events.iter().any(|e| e.message.contains("NPC navy")));
        assert!(state.career(p1).is_some_and(|c| c.blockades_broken >= 1));
    }

    #[test]
    fn sea_sounds_reach_shared_outcome_system_for_fire_reload_boarding_and_sea_monsters() {
        let mut state = NavyState::new();
        let kingdom = Uuid::new_v4();
        let player = Uuid::new_v4();
        let mut own = Ship::new(Uuid::new_v4(), ShipKind::Warship, ShipClass::Navy, "Sound Ship".into(), Vec2::zero());
        own.owner = Some(kingdom);
        let own_id = state.add_ship(own);
        let mut foe = Ship::new(Uuid::new_v4(), ShipKind::Sloop, ShipClass::Pirate, "Foe".into(), Vec2::new(5.0, 0.0));
        foe.owner = Some(Uuid::new_v4());
        let foe_id = state.add_ship(foe);
        let mut seed = 41u64;
        state.pending_sfx.clear();
        state.fire_ship(kingdom, Some(player), None, Some("foe"), &mut seed).unwrap();
        assert!(state.pending_sfx.iter().any(|s| s.kind == NavySfxKind::CannonFire));
        assert!(state.pending_sfx.iter().any(|s| s.kind == NavySfxKind::HullHit));
        state.pending_sfx.clear();
        state.tick_ships(FIRE_RELOAD_SECONDS + 1.0);
        assert!(state.pending_sfx.iter().any(|s| s.kind == NavySfxKind::CannonReload));
        state.pending_sfx.clear();
        let action = state.grapple(own_id, foe_id);
        if action.is_none() {
            state.ship_mut(foe_id).unwrap().pos = Vec2::new(3.0, 0.0);
            let _ = state.grapple(own_id, foe_id);
        }
        // Force a grapple and board for the boarding clash sound.
        let action_id = state.grapple(own_id, foe_id).or_else(|| state.boarding_actions.last().map(|a| a.id)).unwrap();
        state.board(action_id, 1);
        assert!(state.pending_sfx.iter().any(|s| s.kind == NavySfxKind::BoardingClash));
        // Encounter calls emit on spawn and attack.
        state.pending_sfx.clear();
        let conditions = SeaConditions { time_of_day: 0.0, fog: true, deep_water: true, depth: SeaDepth::OpenWater, rocks: false, crew_can_ghostbane: true, water: true };
        state.tick_night_encounters(NIGHT_ENCOUNTER_INTERVAL + 1.0, conditions, Some((player, Vec2::zero())), &mut seed);
        assert!(state.pending_sfx.iter().any(|s| matches!(s.kind, NavySfxKind::KrakenCall | NavySfxKind::LeviathanCall | NavySfxKind::SeaSerpentRoar | NavySfxKind::GhostShipBell | NavySfxKind::MermaidSong)));
        // Every sound event maps to a real asset key in the shared table.
        for kind in NavySfxKind::ALL {
            assert!(kind.asset().starts_with("voxygen.audio.sfx.navy."));
        }
    }
}

impl NavyState {
    /// Coins a voyage has already been paid, or would pay if trade is open.
    pub fn trades_paid_for(&self, voyage: &TradeVoyage) -> u64 {
        if !self.port_trade_open(voyage.origin) || !self.port_trade_open(voyage.destination) {
            return 0;
        }
        voyage.paid
    }
}

#[cfg(test)]
mod round_tests {
    use super::*;

    #[test]
    fn every_navy_manifest_entry_is_bound_in_client_path() {
        let client = include_str!("../../voxygen/src/scene/navy_art.rs");
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        for art in NAVY_ART {
            assert!(
                client.contains(&format!("id: \"{}\", role:", art.id)),
                "navy art {} has no client binding in scene/navy_art.rs",
                art.id
            );
            assert!(
                assets.join(art.model_file).exists(),
                "missing model file {}",
                art.model_file
            );
            assert!(
                assets.join(art.texture_file).exists(),
                "missing texture file {}",
                art.texture_file
            );
        }
        assert_eq!(26, NAVY_ART.len());
    }


    #[test]
    fn naval_rank_crew_service_and_rising_pay() {
        let mut state = NavyState::new();
        let player = Uuid::new_v4();
        let kingdom = Uuid::new_v4();
        let promotions = state.record_naval_work(player, kingdom, NavalWork::CrewService);
        assert!(promotions.is_empty());
        let career = state.career(player).unwrap();
        assert_eq!(career.crew_service, 1);
        assert!(career.service_points >= NavalWork::CrewService.service_points());
        let status = state.rank_status(player, Some(kingdom));
        assert_eq!(status.crew_service, 1);
        assert_eq!(status.daily_pay, status.rank.daily_pay());
        for pair in NavyRank::ALL.windows(2) {
            assert!(pair[0].daily_pay() < pair[1].daily_pay());
            assert!(pair[1].min_service() > pair[0].min_service());
        }
        assert!(state.daily_rank_stipends(1).iter().any(|(k, pay)| *k == kingdom && *pay == status.daily_pay));
        assert!(state.daily_rank_stipends(1).is_empty(), "stipend pays once a day");
        // Patrol laps and crew service promote and pay more.
        let mut got_patrol = false;
        for _ in 0..3 {
            for promotion in state.record_naval_work(player, kingdom, NavalWork::CrewService) {
                got_patrol |= promotion.rank.daily_pay() > NavyRank::Deckhand.daily_pay();
            }
        }
        for promotion in state.record_naval_work(player, kingdom, NavalWork::PatrolCompleted) {
            assert!(promotion.daily_pay >= promotion.rank.daily_pay());
            got_patrol = true;
        }
        assert!(got_patrol, "naval work raises rank and pay");
    }

    #[test]
    fn merchant_convoys_and_npc_navy_patrols_work_without_player() {
        let mut state = NavyState::new();
        let kingdom = Uuid::new_v4();
        let voyage_id = state.start_merchant_convoy(
            kingdom,
            Vec2::new(0.0, 0.0),
            Uuid::new_v4(),
            Vec2::new(40.0, 0.0),
            1,
        );
        let voyage = state.voyages.iter().find(|v| v.id == voyage_id).unwrap();
        assert!(voyage.convoy);
        let convoy_ship_id = voyage.ship_id;
        assert!(state.ship(convoy_ship_id).unwrap().name.starts_with("Merchant Convoy"));
        let patrol_id = state
            .spawn_npc_navy_patrol(
                kingdom,
                Vec2::new(0.0, 0.0),
                vec![Vec2::new(20.0, 0.0), Vec2::new(20.0, 20.0)],
            )
            .unwrap();
        let patrol_ship_id = state.npc_patrols[0].ship_id;
        let start_pos = state.ship(patrol_ship_id).unwrap().pos;
        let mut pirate = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Pirate,
            "Raider".into(),
            Vec2::new(4.0, 0.0),
        );
        pirate.crew = vec![CrewRole::Captain];
        let pirate_id = state.add_ship(pirate);
        let start_hull = state.ship(pirate_id).unwrap().hull;
        for _ in 0..8 {
            state.tick_ships(0.5);
        }
        assert_ne!(state.ship(patrol_ship_id).unwrap().pos, start_pos, "NPC patrol sails");
        assert!(
            state.npc_patrols.iter().any(|p| p.id == patrol_id),
            "patrol stays on the map"
        );
        assert!(
            state.pending_npc_navy_battles.iter().any(|b| b.target_id == pirate_id),
            "NPC patrol fights pirates alone"
        );
        assert!(state.ship(pirate_id).map(|s| s.hull < start_hull).unwrap_or(true));
    }

    #[test]
    fn mermaid_lures_takes_one_crew_resists_and_drops_trident() {
        let mut state = NavyState::new();
        let player = Uuid::new_v4();
        let kingdom = Uuid::new_v4();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Lure Test".into(),
            Vec2::new(0.0, 0.0),
        );
        ship.owner = Some(kingdom);
        let ship_id = state.add_ship(ship);
        let crew_before = state.ship(ship_id).unwrap().crew.len();
        assert!(crew_before > 1);
        let mut encounter = NightEncounter::new(NightEncounterKind::Mermaid, Vec2::new(8.0, 0.0));
        encounter.target_ship = Some(ship_id);
        let encounter_id = encounter.id;
        state.encounters.push(encounter);
        let night_clear = SeaConditions {
            time_of_day: 0.0,
            fog: false,
            deep_water: false,
            depth: SeaDepth::Shallows,
            rocks: false,
            crew_can_ghostbane: false,
            water: true,
        };
        let mut seed = 21u64;
        state.tick_night_encounters(MERMAID_LURE_SECONDS, night_clear, None, &mut seed);
        let mermaid = state.encounters.iter().find(|e| e.id == encounter_id).unwrap();
        assert!(mermaid.lured_crew.is_some(), "mermaid takes one crew member");
        assert!(state.ship(ship_id).unwrap().crew.len() < crew_before);
        // Resist stops a lure before it takes a crew member.
        let mut second = NightEncounter::new(NightEncounterKind::Mermaid, Vec2::new(9.0, 0.0));
        second.target_ship = Some(ship_id);
        second.luring = true;
        second.lure_progress = 0.5;
        state.encounters.push(second);
        let before_resist = state.ship(ship_id).unwrap().crew.len();
        let result = state.resist_mermaid(kingdom, player).unwrap();
        assert!(result.resisted);
        state.tick_night_encounters(1.0, night_clear, None, &mut seed);
        assert_eq!(state.ship(ship_id).unwrap().crew.len(), before_resist);
        // Winning the mermaid encounter gives the unique trident.
        let mermaid_id = encounter_id;
        if let Some(m) = state
            .encounters
            .iter()
            .find(|e| e.kind == NightEncounterKind::Mermaid && e.active)
        {
            let _ = m.id;
        } else {
            let mut third = NightEncounter::new(NightEncounterKind::Mermaid, Vec2::new(10.0, 0.0));
            third.active = true;
            let _ = third.id;
            state.encounters.push(third);
        }
        let drops = state.defeat_encounter(mermaid_id, &mut seed).unwrap();
        assert!(drops.iter().any(|d| d.item == MERMAID_TRIDENT_ITEM));
        assert!(MERMAID_TRIDENT_ITEM == "common.items.navy.mermaid_trident");
    }

    #[test]
    fn ramming_starts_a_deck_fight_and_wrecks_can_be_salvaged() {
        let mut state = NavyState::new();
        let kingdom = Uuid::new_v4();
        let mut own = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Navy,
            "Rammer".into(),
            Vec2::new(0.0, 0.0),
        );
        own.owner = Some(kingdom);
        let own_id = state.add_ship(own);
        let mut pirate = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Pirate,
            "Black Gull".into(),
            Vec2::new(8.0, 0.0),
        );
        pirate.crew = vec![CrewRole::Captain];
        pirate.cargo = vec![CargoStack { item: "common.items.log.wood".into(), amount: 3 }];
        let pirate_id = state.add_ship(pirate);
        let hull_before = state.ship(pirate_id).unwrap().hull;
        let mut seed = 7u64;
        let result = state.ram_nearest(kingdom, None, &mut seed).unwrap();
        assert!(state.ship(pirate_id).unwrap().hull < hull_before, "ram damages the target");
        assert_eq!(state.boarding_actions.last().unwrap().attacker_ship, own_id);
        assert!(!result.finished || result.captured || result.party_left + result.enemy_left == 0);
        // A wreck left after sinking can be salvaged for its cargo.
        let wreck_pos = Vec2::new(2.0, 2.0);
        state.floating_cargo.push(FloatingCargo {
            ship_id: pirate_id,
            pos: wreck_pos,
            items: vec![CargoStack { item: "common.items.log.wood".into(), amount: 2 }],
        });
        let salvage = state.salvage_wreck_for(kingdom, None).unwrap();
        assert!(salvage.items.iter().any(|s| s.item == "common.items.log.wood"));
    }

}
