//! Runs the Create-style machine simulation in live play.
//!
//! Each server tick pass scans loaded blocks in a small box around active
//! players, builds a `MachineWorld` layer for the machine blocks it finds,
//! ticks the same shared rules the unit tests cover, and writes the results
//! back to the real world: terrain blocks, real item storage, real item drops
//! and light emitters for the on/off look.

use std::collections::{HashMap, HashSet};

use common::{
    comp::{self, LightEmitter, Ori, PickupItem, Player, Pos, Vel},
    event::{CreateItemDropEvent, EventBus},
    overworld_blocks,
    player_storage::{StorageStore, StorageTier},
    resources::ProgramTime,
    tech_machines::{
        self, Direction, ItemStack, LiveAccess, MachineRole, MachineWorld, Pos as GridPos,
        role_for_id,
    },
    terrain::{Block, BlockKind, SpriteKind, TerrainGrid},
    uid::{IdMaps, Uid},
    uuid::Uuid,
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use common_state::BlockChange;
use specs::{Entities, Entity as EcsEntity, Join, Read, ReadExpect, ReadStorage, Write, WriteExpect, WriteStorage};
use vek::Vec3;

use crate::{Tick, client::Client};

/// Horizontal scan radius in blocks around each active player.
const SCAN_RADIUS: i32 = 20;
/// Vertical scan range in blocks around each active player.
const SCAN_Z: i32 = 4;
/// Run the machine simulation every this many server ticks.
const TICK_INTERVAL: u64 = 6;

#[derive(Default)]
pub struct MachineRuntime {
    layers: HashMap<i32, MachineWorld>,
    lights: HashMap<Vec3<i32>, EcsEntity>,
    active: HashMap<Vec3<i32>, bool>,
}

#[derive(Default)]
pub struct Sys;

fn neighbors4(pos: GridPos) -> [GridPos; 4] {
    [
        (pos.0 + 1, pos.1),
        (pos.0 - 1, pos.1),
        (pos.0, pos.1 + 1),
        (pos.0, pos.1 - 1),
    ]
}

struct ScanLayer {
    cells: HashMap<GridPos, String>,
    water: HashSet<GridPos>,
    has_machine: bool,
}

struct ServerLiveAccess<'a> {
    z: i32,
    block_change: &'a mut BlockChange,
    storage: &'a mut StorageStore,
    drop_bus: &'a EventBus<CreateItemDropEvent>,
    program_time: ProgramTime,
    active: &'a mut HashMap<Vec3<i32>, bool>,
}

impl ServerLiveAccess<'_> {
    fn world_pos(&self, pos: GridPos) -> Vec3<i32> { Vec3::new(pos.0, pos.1, self.z) }
}

impl LiveAccess for ServerLiveAccess<'_> {
    fn load_container(&mut self, pos: GridPos) -> Option<Vec<ItemStack>> {
        let wpos = self.world_pos(pos);
        let placed = self.storage.get(wpos)?;
        let mut stacks: Vec<ItemStack> = Vec::new();
        for slot in &placed.slots {
            let Some(item) = slot else { continue };
            let definition = item.item_definition_id();
            let Some(id) = definition.itemdef_id() else {
                continue;
            };
            let count = item.amount();
            if let Some(stack) = stacks.iter_mut().find(|stack| stack.item == id) {
                stack.count += count;
            } else {
                stacks.push(ItemStack::new(id, count));
            }
        }
        Some(stacks)
    }

    fn store_container(&mut self, pos: GridPos, items: Vec<ItemStack>) {
        let wpos = self.world_pos(pos);
        if self.storage.get(wpos).is_none() {
            self.storage.place(
                wpos,
                StorageTier::Vault,
                Uuid::nil(),
                "machine vault".to_string(),
            );
        }
        let Some(placed) = self.storage.get_mut(wpos) else {
            return;
        };
        for slot in placed.slots.iter_mut() {
            *slot = None;
        }
        let mut slot_index = 0usize;
        for stack in items {
            if stack.count == 0 {
                continue;
            }
            let Ok(mut item) = comp::Item::new_from_asset(&stack.item) else {
                continue;
            };
            let max_amount = item.max_amount().max(1);
            let mut left = stack.count;
            while left > 0 && slot_index < placed.slots.len() {
                let put = left.min(max_amount);
                if item.set_amount(put).is_err() {
                    break;
                }
                placed.slots[slot_index] = Some(item.clone());
                slot_index += 1;
                left -= put;
            }
        }
        self.storage.mark_dirty();
    }

    fn set_world_block(&mut self, pos: GridPos, id: Option<&str>) {
        let wpos = self.world_pos(pos);
        if !self.block_change.can_set_block(wpos) {
            return;
        }
        let block = match id {
            Some(id) => overworld_blocks::block_by_id(id)
                .map(overworld_blocks::block_from_def)
                .unwrap_or_else(|| Block::air(SpriteKind::Empty)),
            None => Block::air(SpriteKind::Empty),
        };
        self.block_change.set(wpos, block);
    }

    fn drop_world_item(&mut self, pos: GridPos, item_id: &str, count: u32) {
        let Ok(mut item) = comp::Item::new_from_asset(item_id) else {
            return;
        };
        let _ = item.set_amount(count.max(1));
        self.drop_bus.emit_now(CreateItemDropEvent {
            pos: Pos(Vec3::new(
                pos.0 as f32 + 0.5,
                pos.1 as f32 + 0.5,
                self.z as f32 + 1.0,
            )),
            vel: Vel::zero(),
            ori: Ori::default(),
            item: PickupItem::new(item, self.program_time, true),
            loot_owner: None,
        });
    }

    fn set_active_look(&mut self, pos: GridPos, active: bool) {
        self.active.insert(self.world_pos(pos), active);
    }
}

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Read<'a, Tick>,
        ReadExpect<'a, TerrainGrid>,
        Write<'a, BlockChange>,
        WriteExpect<'a, StorageStore>,
        ReadExpect<'a, EventBus<CreateItemDropEvent>>,
        ReadExpect<'a, ProgramTime>,
        WriteExpect<'a, MachineRuntime>,
        WriteExpect<'a, IdMaps>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, Pos>,
        WriteStorage<'a, Vel>,
        WriteStorage<'a, Ori>,
        WriteStorage<'a, Uid>,
        WriteStorage<'a, LightEmitter>,
    );

    const NAME: &'static str = "machines";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            tick,
            terrain,
            mut block_change,
            mut storage,
            drop_bus,
            program_time,
            mut runtime,
            mut id_maps,
            players,
            clients,
            mut positions,
            mut velocities,
            mut orientations,
            mut uids,
            mut light_emitters,
        ): Self::SystemData,
    ) {
        if tick.0 % TICK_INTERVAL != 0 {
            return;
        }

        let player_positions: Vec<Vec3<f32>> = (&players, &clients, &positions)
            .join()
            .map(|(_, _, pos)| pos.0)
            .collect();
        if player_positions.is_empty() {
            return;
        }
        let centers: Vec<Vec3<i32>> = player_positions
            .iter()
            .map(|pos| pos.map(|e| e.floor() as i32))
            .collect();

        // Scan loaded blocks in a bounded box around active players only.
        let mut scanned: HashMap<i32, ScanLayer> = HashMap::new();
        let min_z = centers.iter().map(|c| c.z).min().unwrap_or(0) - SCAN_Z;
        let max_z = centers.iter().map(|c| c.z).max().unwrap_or(0) + SCAN_Z;
        for center in &centers {
            let z_lo = (center.z - SCAN_Z).max(min_z);
            let z_hi = (center.z + SCAN_Z).min(max_z);
            for z in z_lo..=z_hi {
                for x in (center.x - SCAN_RADIUS)..=(center.x + SCAN_RADIUS) {
                    for y in (center.y - SCAN_RADIUS)..=(center.y + SCAN_RADIUS) {
                        let Ok(block) = terrain.get(Vec3::new(x, y, z)) else {
                            continue;
                        };
                        if block.kind() == BlockKind::Air {
                            continue;
                        }
                        let pos = (x, y);
                        let layer = scanned.entry(z).or_insert_with(|| ScanLayer {
                            cells: HashMap::new(),
                            water: HashSet::new(),
                            has_machine: false,
                        });
                        if block.kind() == BlockKind::Water {
                            layer.water.insert(pos);
                            continue;
                        }
                        if let Some(id) = overworld_blocks::id_for_block(*block) {
                            layer.cells.insert(pos, id.to_string());
                            if role_for_id(id).is_some() {
                                layer.has_machine = true;
                            }
                        } else if block.is_solid() {
                            layer.cells.insert(pos, "__solid".to_string());
                        }
                    }
                }
            }
        }

        let MachineRuntime {
            layers,
            lights,
            active,
        } = &mut *runtime;
        let program_time = *program_time;

        for (z, layer) in scanned {
            if !layer.has_machine {
                continue;
            }
            let mut flowing_water = layer.water.clone();
            let mut open_air = HashSet::new();
            let mut heated = HashSet::new();
            let mut cranked = HashSet::new();
            let mut entity_present = HashSet::new();
            for (pos, id) in &layer.cells {
                let Some(role) = role_for_id(id) else {
                    continue;
                };
                let wpos = Vec3::new(pos.0, pos.1, z);
                let center = Vec3::new(pos.0 as f32 + 0.5, pos.1 as f32 + 0.5, z as f32 + 0.5);
                match role {
                    MachineRole::WaterWheel => {
                        if neighbors4(*pos).iter().any(|p| layer.water.contains(p)) {
                            flowing_water.insert(*pos);
                        }
                    }
                    MachineRole::WindmillSail => {
                        let open = terrain
                            .get(wpos + Vec3::unit_z())
                            .map_or(false, |block| !block.is_solid());
                        if open {
                            open_air.insert(*pos);
                        }
                    }
                    MachineRole::FurnaceHeater | MachineRole::Boiler => {
                        let hot = terrain
                            .get(wpos - Vec3::unit_z())
                            .map_or(false, |block| {
                                block.kind() == BlockKind::Lava || block.get_glow().is_some()
                            });
                        if hot {
                            heated.insert(*pos);
                        }
                    }
                    MachineRole::HandCrank => {
                        if player_positions.iter().any(|p| p.distance_squared(center) <= 3.0 * 3.0)
                        {
                            cranked.insert(*pos);
                        }
                    }
                    MachineRole::SignalPressurePlate => {
                        if player_positions
                            .iter()
                            .any(|p| p.distance_squared(center) <= 1.5 * 1.5)
                        {
                            entity_present.insert(*pos);
                        }
                    }
                    _ => {}
                }
            }

            let world = layers.entry(z).or_default();
            world.cells = layer.cells;
            let cell_set: HashSet<GridPos> = world.cells.keys().copied().collect();
            world.inventories.retain(|pos, _| cell_set.contains(pos));
            world.fluids.retain(|pos, _| cell_set.contains(pos));
            world.loose_items.retain(|pos, _| cell_set.contains(pos));
            world.progress.retain(|pos, _| cell_set.contains(pos));
            world.arm_buffer.retain(|pos, _| cell_set.contains(pos));
            let machine_cells: Vec<GridPos> = world
                .cells
                .iter()
                .filter(|(_, id)| role_for_id(id).is_some())
                .map(|(pos, _)| *pos)
                .collect();
            for pos in machine_cells {
                world.set_facing(pos, Direction::East);
            }
            world.env.flowing_water = flowing_water;
            world.env.open_air = open_air;
            world.env.heated = heated;
            world.env.cranked = cranked;
            world.env.entity_present = entity_present;

            let mut access = ServerLiveAccess {
                z,
                block_change: &mut block_change,
                storage: &mut storage,
                drop_bus: &drop_bus,
                program_time,
                active,
            };
            tech_machines::tick_live(world, &mut access);
        }

        // Freeze layers no player is near any more so the simulation stays bounded.
        layers.retain(|z, _| {
            centers
                .iter()
                .any(|center| (center.z - *z).abs() <= SCAN_Z)
        });

        // Apply on/off looks: one light entity per running machine or lit lamp.
        for (wpos, on) in active.drain() {
            if let Some(entity) = lights.get(&wpos).copied() {
                if let Some(mut emitter) = light_emitters.get_mut(entity) {
                    emitter.strength = if on { 4.0 } else { 0.0 };
                }
                continue;
            }
            if !on {
                continue;
            }
            let entity = entities.create();
            let uid = id_maps.allocate(entity);
            let _ = uids.insert(entity, uid);
            let _ = positions.insert(entity, Pos(wpos.map(|e| e as f32 + 0.5)));
            let _ = velocities.insert(entity, Vel::zero());
            let _ = orientations.insert(entity, Ori::default());
            let _ = light_emitters.insert(
                entity,
                LightEmitter {
                    col: vek::Rgb::new(1.0, 0.72, 0.35),
                    strength: 4.0,
                    flicker: 0.4,
                    animated: true,
                    dir: None,
                },
            );
            lights.insert(wpos, entity);
        }
    }
}
