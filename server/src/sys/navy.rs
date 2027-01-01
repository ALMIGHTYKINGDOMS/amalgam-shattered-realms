//! Turns the navy simulation into real ships, NPCs and floating cargo.
//!
//! Ships use the existing ship body and mount system, crew and night-sea
//! creatures use existing NPC configs and loot tables, and sunken ships drop
//! real pickup items.

use common::{
    comp::{Inventory, Item, Ori, PickupItem, Player, Pos, object, ship::Body as ShipBody, agent::Alignment},
    event::{CreateItemDropEvent, CreateNpcEvent, CreateObjectEvent, CreateShipEvent, EventBus},
    navy::{GHOST_BANE_ITEM, NavalNpcKind, SeaDepth, SeaScout},
    outcome::Outcome,
    resources::{ProgramTime, Time, TimeOfDay},
    terrain::{BlockKind, TerrainGrid},
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Join, Read, ReadExpect, ReadStorage, WriteExpect};
use vek::{Vec2, Vec3};

use crate::{
    kingdom::KingdomManager,
    navy::{NavyManager, crew_npc_builder, ship_spawn_event},
};

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Read<'a, Time>,
        ReadExpect<'a, TimeOfDay>,
        ReadExpect<'a, ProgramTime>,
        WriteExpect<'a, NavyManager>,
        WriteExpect<'a, KingdomManager>,
        ReadExpect<'a, TerrainGrid>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Inventory>,
        Read<'a, EventBus<CreateNpcEvent>>,
        Read<'a, EventBus<CreateShipEvent>>,
        Read<'a, EventBus<CreateItemDropEvent>>,
        Read<'a, EventBus<CreateObjectEvent>>,
        Read<'a, EventBus<Outcome>>,
    );

    const NAME: &'static str = "navy";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            time,
            time_of_day,
            program_time,
            mut navy,
            mut kingdoms,
            terrain,
            players,
            positions,
            inventories,
            npc_bus,
            ship_bus,
            drop_bus,
            object_bus,
            outcome_bus,
        ): Self::SystemData,
    ) {
        // Fixed step keeps ship sailing deterministic per server tick.
        let step = 0.25_f32;
        // Nearest player sets the sea level and encounter anchor.
        let player = (&players, &positions)
            .join()
            .next()
            .map(|(player, pos)| (player.uuid(), pos.0));
        let ghostbane_in_inventory = (&players, &inventories).join().any(|(_, inventory)| {
            inventory.slots().flatten().any(|item| {
                item.item_definition_id().itemdef_id() == Some(GHOST_BANE_ITEM)
            })
        });
        let player_has_ship = player.is_some_and(|(uuid, _)| {
            kingdoms.kingdom_of(uuid).is_some_and(|kingdom| {
                navy.state.ships.iter().any(|ship| {
                    ship.owner == Some(kingdom.id) && ship.is_afloat()
                })
            })
        });
        let crew_can_ghostbane = ghostbane_in_inventory || player_has_ship;
        let sea = match player {
            Some((_, pos)) => sea_scout(&terrain, pos, crew_can_ghostbane),
            None => SeaScout {
                crew_can_ghostbane,
                ..Default::default()
            },
        };
        let time_of_day = time_of_day.0.clamp(0.0, 1.0) as f32;
        navy.tick(
            step,
            time.0,
            time_of_day,
            &mut kingdoms,
            player.map(|(uuid, pos)| (uuid, pos.xy())),
            sea,
        );

        let base_z = player.map(|(_, pos)| pos.z).unwrap_or(64.0);
        for sfx in std::mem::take(&mut navy.state.pending_sfx) {
            outcome_bus.emit_now(Outcome::NavySfx {
                pos: Vec3::new(sfx.pos.x, sfx.pos.y, base_z),
                kind: sfx.kind,
            });
        }
        for spawn in std::mem::take(&mut navy.state.pending_ship_spawns) {
            let ev = ship_spawn_event(
                spawn.kind,
                spawn.class,
                spawn.name,
                spawn.pos,
                base_z,
            );
            ship_bus.emit_now(ev);
        }
        for spawn in std::mem::take(&mut navy.state.pending_npc_spawns) {
            let Some(npc) = crew_npc_builder(spawn.npc) else {
                continue;
            };
            npc_bus.emit_now(CreateNpcEvent {
                pos: Pos(Vec3::new(spawn.pos.x, spawn.pos.y, base_z)),
                ori: Ori::default(),
                npc,
            });
        }
        for drop in std::mem::take(&mut navy.state.pending_item_drops) {
            for stack in drop.items {
                let mut item = Item::new_from_asset_expect(&stack.item);
                let _ = item.set_amount(stack.amount.max(1));
                drop_bus.emit_now(CreateItemDropEvent {
                    pos: Pos(Vec3::new(drop.pos.x, drop.pos.y, base_z + 0.5)),
                    vel: common::comp::Vel(Vec3::zero()),
                    ori: Ori::default(),
                    item: PickupItem::new(item, *program_time, true),
                    loot_owner: None,
                });
            }
        }
        for prop in std::mem::take(&mut navy.state.pending_prop_spawns) {
            let Some(body) = object::navy_prop_body(prop.art_id) else {
                continue;
            };
            object_bus.emit_now(CreateObjectEvent {
                pos: Pos(Vec3::new(prop.pos.x, prop.pos.y, base_z)),
                vel: common::comp::Vel(Vec3::zero()),
                body,
                object: None,
                item: None,
                light_emitter: None,
                stats: None,
            });
        }
    }
}

/// Sample the sea water depth and nearby rocks around a player position.
fn sea_scout(terrain: &TerrainGrid, pos: Vec3<f32>, crew_can_ghostbane: bool) -> SeaScout {
    let base = pos.map(|v| v.floor() as i32);
    let mut run = 0i32;
    let mut top_water_z = None;
    for dz in (-120..=40).rev() {
        let sample = base + Vec3::new(0, 0, dz);
        match terrain.get(sample) {
            Ok(block) if block.kind() == BlockKind::Water => {
                if top_water_z.is_none() {
                    top_water_z = Some(sample.z);
                }
                run += 1;
            }
            Ok(_) => {
                if run > 0 {
                    break;
                }
            }
            Err(_) => {}
        }
    }
    let water = run > 0;
    let depth = SeaDepth::from_water_depth(run).unwrap_or(SeaDepth::Shallows);
    let mut rocks = false;
    if water && depth == SeaDepth::Shallows {
        if let Some(z) = top_water_z {
            'rock: for dx in -4..=4 {
                for dy in -4..=4 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let sample = Vec2::new(base.x + dx, base.y + dy).with_z(z);
                    if let Ok(block) = terrain.get(sample) {
                        if block.is_solid() && block.kind() != BlockKind::Water {
                            rocks = true;
                            break 'rock;
                        }
                    }
                }
            }
        }
    }
    SeaScout {
        depth,
        rocks,
        crew_can_ghostbane,
        water,
    }
}

/// Helper used by commands: spawn the Pirate King's flagship as a real ship.
pub fn king_flagship_body() -> ShipBody {
    ShipBody::PirateKingShip
}

/// Helper used by commands: hostile alignment for pirates and sea monsters.
pub fn hostile_alignment() -> Alignment {
    Alignment::Enemy
}

/// Helper used by commands: list of naval NPC kinds that drop loot.
pub fn loot_npc_kinds() -> &'static [NavalNpcKind] {
    &NavalNpcKind::ALL
}
