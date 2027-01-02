#![deny(unsafe_code)]
#![type_length_limit = "1664759"]
#![expect(clippy::option_map_unit_fn)]
#![deny(clippy::clone_on_ref_ptr)]
#![feature(
    fundamental,
    trait_alias,
    type_changing_struct_update,
    macro_metavar_expr
)]

pub use common_assets as assets;
pub use uuid;

// Modules

pub mod combat;
pub mod comp;
pub mod crafting;
pub mod crops_food;
pub mod fishing;
pub mod smithing;
pub mod survival;
pub mod consts;
pub mod resources;
pub mod shared_server_config;
pub mod uid;

pub mod astar;
pub mod boss_fight;
pub mod bosses;
pub mod delves;
pub mod realm_content;
pub mod sky_caves;
pub mod realm_hearthwake;
pub mod realm_blocks;
pub mod realm_buildings;
pub mod realm_combat;
pub mod realm_portals;
#[cfg(test)]
mod realm_content_tests;
pub mod brand;
pub mod calendar;
pub mod character;
pub mod clock;
pub mod cmd;
pub mod depot;
pub mod effect;
pub mod engine;
pub mod event;
pub mod explosion;
pub mod figure;
pub mod generation;
pub mod gear_tier;
pub mod grid;
pub mod mob_scaling;
pub mod mythic_beasts;
pub mod mythic_content;
pub mod mythic_round7;
pub mod hunt;
pub mod interaction;
pub mod kingdom;
pub mod link;
pub mod lod;
pub mod lottery;
pub mod map;
pub mod mining;
pub mod mods;
pub mod mounting;
pub mod navy;
pub mod npc;
pub mod outcome;
pub mod overworld_map;
pub mod animals;
pub mod overworld_art;
pub mod overworld_blocks;
pub mod overworld_round5;
pub mod overworld_round6_pets;
pub mod overworld_round6_voice;
pub mod overworld_round6_books;
pub mod overworld_round6_furniture;
pub mod overworld_trees;
pub mod ocean;
pub mod ocean_bosses;
pub mod ocean_depths;
pub mod ocean_fishing;
pub mod ocean_life;
pub mod ocean_round5;
pub mod ocean_round6;
pub mod ocean_round7;
pub mod ocean_trench;
pub mod ocean_villages;
pub mod ocean_weather;
pub mod tech_machines;
pub mod path;
pub mod player_storage;
pub mod player_comm;
pub mod ray;
pub mod recipe;
pub mod region;
pub mod rtsim;
pub mod character_creation;
pub mod class_path;
pub mod cosmetic;
pub mod race;
pub mod seamcraft;
pub mod skillset_builder;
pub mod tech_era;
pub mod slowjob;
pub mod spiral;
pub mod spot;
pub mod states;
pub mod store;
pub mod terrain;
pub mod tether;
pub mod time;
pub mod trade;
pub mod villagers;
pub mod building_plan;
pub mod building_use;
pub mod hearthwake_art;
pub mod hearthwake_audio;
pub mod hearthwake_story;
pub mod hearthwake_sidequests;
pub mod hearthwake_weather;
pub mod util;
pub mod vol;
pub mod volumes;
pub mod weather;

mod cached_spatial_grid;
mod view_distances;

// We declare a macro in this module so there are issues referring to it by path
// within this crate if typed module is declared in macro expansion.
pub mod typed;

pub use combat::{DamageKind, DamageSource};

pub use cached_spatial_grid::CachedSpatialGrid;
pub use combat::{Damage, GroupTarget, Knockback, KnockbackDir};
pub use comp::inventory::loadout_builder::LoadoutBuilder;
pub use explosion::{Explosion, RadiusEffect};
pub use skillset_builder::SkillSetBuilder;
pub use view_distances::ViewDistances;
