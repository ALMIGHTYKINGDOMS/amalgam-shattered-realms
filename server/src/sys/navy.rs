//! Turns the navy simulation into real ships, NPCs and floating cargo.
//!
//! Ships use the existing ship body and mount system, crew and night-sea
//! creatures use existing NPC configs and loot tables, and sunken ships drop
//! real pickup items.

use common::{
    comp::{Item, Ori, PickupItem, Player, Pos, ship::Body as ShipBody, agent::Alignment},
    event::{CreateItemDropEvent, CreateNpcEvent, CreateShipEvent, EventBus},
    navy::NavalNpcKind,
    resources::{ProgramTime, Time, TimeOfDay},
};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Join, Read, ReadExpect, ReadStorage, WriteExpect};
use vek::Vec3;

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
        ReadStorage<'a, Player>,
        ReadStorage<'a, Pos>,
        Read<'a, EventBus<CreateNpcEvent>>,
        Read<'a, EventBus<CreateShipEvent>>,
        Read<'a, EventBus<CreateItemDropEvent>>,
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
            players,
            positions,
            npc_bus,
            ship_bus,
            drop_bus,
        ): Self::SystemData,
    ) {
        // Fixed step keeps ship sailing deterministic per server tick.
        let step = 0.25_f32;
        // Nearest player sets the sea level and encounter anchor.
        let player = (&players, &positions)
            .join()
            .next()
            .map(|(player, pos)| (player.uuid(), pos.0));
        let time_of_day = time_of_day.0.clamp(0.0, 1.0) as f32;
        navy.tick(
            step,
            time.0,
            time_of_day,
            &mut kingdoms,
            player.map(|(uuid, pos)| (uuid, pos.xy())),
        );

        let base_z = player.map(|(_, pos)| pos.z).unwrap_or(64.0);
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
    }
}

/// Helper used by commands: spawn the Pirate King's flagship as a real ship.
pub fn king_flagship_body() -> ShipBody {
    ShipBody::Galleon
}

/// Helper used by commands: hostile alignment for pirates and sea monsters.
pub fn hostile_alignment() -> Alignment {
    Alignment::Enemy
}

/// Helper used by commands: list of naval NPC kinds that drop loot.
pub fn loot_npc_kinds() -> &'static [NavalNpcKind] {
    &NavalNpcKind::ALL
}
