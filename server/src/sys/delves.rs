//! Runs delve sites: entry and clear lines, room enemies, the chest reward,
//! the deepest-door shard lock and the cleared lockout timer.

use common::{
    realm_combat::mob_nameplate_content,
    comp::{
        Health, Inventory, Ori, PickupItem, Player, Pos, Stats, Teleporting, Vel,
        loot_owner::{LootOwner, LootOwnerKind, ONWERSHIP_TIMEOUT_SLOW},
    },
    delves::{
        DELVE_ROOM_COUNT, DELVES, DelveDef, DungeonLiftProgress, delve, delve_boss_def,
        delve_boss_for_content, delve_boss_name_content, delve_chest_pos, delve_deep_door_pos,
        delve_deep_door_unlocked, delve_inside, delve_mob_drops, delve_mobs, delve_room_spawns,
        dungeon_floor, dungeon_floor_count, dungeon_for_delve, dungeon_lift_unlocked,
        dungeon_loot_scaling, roll_dungeon_chest,
    },
    event::{
        CreateItemDropEvent, CreateNpcEvent, EventBus, TeleportToPositionEvent,
    },
    lottery::LootSpec,
    outcome::{BossEventKind, Outcome},
    resources::{ProgramTime, Time},
    uid::Uid,
};
use common_ecs::{Job, Origin, Phase, System};
use hashbrown::{HashMap, HashSet};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use specs::{Entities, Join, Read, ReadExpect, ReadStorage, WriteExpect, WriteStorage};
use std::path::PathBuf;
use tracing::warn;
use vek::Vec3;

use crate::sys::terrain::SpawnEntityData;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct DelveSave {
    cleared_at: HashMap<String, f64>,
    /// Deepest reached floor for each dungeon type. Used to resume at a lift.
    #[serde(default)]
    deepest_floor: HashMap<String, usize>,
}

struct ActiveDelve {
    boss_seen: bool,
}

/// File-backed delve lockouts and current run state.
pub struct DelveState {
    path: PathBuf,
    save: DelveSave,
    active: HashMap<String, ActiveDelve>,
    player_inside: HashMap<Uid, String>,
    last_locked_line: HashMap<Uid, f64>,
}

impl DelveState {
    pub fn load_from(path: PathBuf) -> Self {
        let save = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            path,
            save,
            active: HashMap::new(),
            player_inside: HashMap::new(),
            last_locked_line: HashMap::new(),
        }
    }

    pub fn is_locked(&self, def: &DelveDef, now: f64) -> bool {
        common::delves::delve_lockout(
            def,
            self.save.cleared_at.get(def.id).copied(),
            now,
        )
    }

    /// Drop an expired clear record. Returns true when the delve resets now.
    pub fn clear_expired(&mut self, def: &DelveDef, now: f64) -> bool {
        let expired = self
            .save
            .cleared_at
            .get(def.id)
            .is_some_and(|cleared| !common::delves::delve_lockout(
                def,
                Some(*cleared),
                now,
            ));
        if expired {
            self.save.cleared_at.remove(def.id);
            self.write();
        }
        expired
    }

    pub fn mark_cleared(&mut self, def: &DelveDef, now: f64) {
        self.save.cleared_at.insert(def.id.to_owned(), now);
        self.active.remove(def.id);
        self.write();
    }

    /// Deepest floor reached in this dungeon type.
    pub fn deepest_floor(&self, dungeon_id: &str) -> usize {
        self.save.deepest_floor.get(dungeon_id).copied().unwrap_or(0)
    }

    /// Record a reached floor for a dungeon type. Returns true when a new
    /// lift point (every tenth floor) opens.
    pub fn record_floor(&mut self, dungeon_id: &str, floor: usize) -> bool {
        let previous = self.deepest_floor(dungeon_id);
        if floor <= previous {
            return false;
        }
        self.save.deepest_floor.insert(dungeon_id.to_owned(), floor);
        self.write();
        dungeon_lift_unlocked(floor)
    }

    /// Resume floor from the highest unlocked lift. New runs start at 1.
    pub fn resume_floor(&self, dungeon_id: &str) -> usize {
        DungeonLiftProgress::from_deepest(self.deepest_floor(dungeon_id)).resume_floor()
    }

    /// Highest unlocked lift floor, or 0 when no lift is open.
    pub fn lift_floor(&self, dungeon_id: &str) -> usize {
        DungeonLiftProgress::from_deepest(self.deepest_floor(dungeon_id)).highest_lift()
    }

    fn write(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match serde_json::to_string_pretty(&self.save) {
            Ok(text) => {
                if let Err(error) = std::fs::write(&self.path, text) {
                    warn!(?error, "Could not save delve lockout state");
                }
            },
            Err(error) => warn!(?error, "Could not encode delve lockout state"),
        }
    }
}

fn spawn_room_enemies(
    def: &DelveDef,
    floor_z: f32,
    rng: &mut impl RngExt,
    npc_bus: &EventBus<CreateNpcEvent>,
) {
    let mob_table = delve_mobs(def);
    let boss_row = delve_boss_def(def);
    for room_index in 0..DELVE_ROOM_COUNT {
        for spawn in delve_room_spawns(def, room_index) {
            let pos = Vec3::new(
                spawn.pos[0] as f32 + 0.5,
                spawn.pos[1] as f32 + 0.5,
                floor_z + 0.1,
            );
            let mut entity =
                common::generation::EntityInfo::at(pos).with_asset_expect(
                    spawn.entity_config,
                    rng,
                    None,
                );
            if spawn.is_boss {
                entity.name = Some(delve_boss_name_content(def));
                // Use the realm mini-boss loot table but not its story shard.
                entity.loot = LootSpec::LootTable(boss_row.loot_table.to_owned());
                entity.no_flee = true;
            } else if let Some(mob) = mob_table.iter().find(|mob| mob.id == spawn.mob_id) {
                entity.name = Some(mob_nameplate_content(mob));
                let drops = delve_mob_drops(mob);
                if !drops.is_empty() {
                    entity.loot = LootSpec::All(
                        drops
                            .iter()
                            .map(|item| LootSpec::Item((*item).to_owned()))
                            .collect(),
                    );
                }
                entity.idle_wander_factor = (mob.roam_radius / 80.0).clamp(0.15, 3.0);
                entity.aggro_range_multiplier =
                    (mob.aggro_radius / 16.0).clamp(0.25, 4.0);
            }
            entity.scale = spawn.scale;
            if let SpawnEntityData::Npc(data) = SpawnEntityData::from_entity_info(entity) {
                let (npc, pos) = data.to_npc_builder();
                npc_bus.emit_now(CreateNpcEvent {
                    pos,
                    ori: Ori::default(),
                    npc,
                });
            }
        }
    }
}

fn drop_chest_reward(
    def: &DelveDef,
    trigger: Uid,
    floor_z: f32,
    program_time: &ProgramTime,
    drop_bus: &EventBus<CreateItemDropEvent>,
) {
    let chest = delve_chest_pos(def);
    let base = Vec3::new(chest[0] as f32 + 0.5, chest[1] as f32 + 0.5, floor_z + 0.1);
    let mut rng = rand::rng();
    let floor = dungeon_for_delve(def.id).map_or(1, dungeon_floor_count);
    let reward = roll_dungeon_chest(def, floor, rng.random::<f32>(), rng.random::<f32>());
    let mut entries: Vec<(&'static str, u32)> = reward.items;
    if let Some(node) = reward.node_item {
        entries.push(node);
    }
    if reward.coins > 0 {
        entries.push((common::delves::DELVE_COIN_ITEM, reward.coins));
    }
    for (index, (item_id, amount)) in entries.into_iter().enumerate() {
        let mut item = common::comp::Item::new_from_asset_expect(item_id);
        let _ = item.set_amount(amount.max(1));
        let offset = Vec3::new((index % 3) as f32 * 0.7 - 0.7, (index / 3) as f32 * 0.7, 0.0);
        drop_bus.emit_now(CreateItemDropEvent {
            pos: Pos(base + offset),
            vel: Vel(Vec3::zero()),
            ori: Ori::default(),
            item: PickupItem::new(item, *program_time, true),
            loot_owner: Some(LootOwner::new(
                LootOwnerKind::Player(trigger),
                false,
                ONWERSHIP_TIMEOUT_SLOW,
            )),
        });
    }
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Read<'a, Time>,
        ReadExpect<'a, ProgramTime>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Health>,
        ReadStorage<'a, Stats>,
        ReadStorage<'a, Inventory>,
        WriteStorage<'a, Teleporting>,
        WriteExpect<'a, DelveState>,
        Read<'a, EventBus<CreateNpcEvent>>,
        Read<'a, EventBus<CreateItemDropEvent>>,
        Read<'a, EventBus<TeleportToPositionEvent>>,
        Read<'a, EventBus<Outcome>>,
    );

    const NAME: &'static str = "delves";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            time,
            program_time,
            uids,
            positions,
            players,
            healths,
            stats,
            inventories,
            mut teleportings,
            mut state,
            npc_bus,
            drop_bus,
            teleport_bus,
            outcome_bus,
        ): Self::SystemData,
    ) {
        let now = time.0;
        let players_now: Vec<(specs::Entity, Uid, Vec3<f32>)> = (
            &entities,
            &players,
            &uids,
            &positions,
            &healths,
        )
            .join()
            .filter(|(_, _, _, _, health)| !health.is_dead && health.current() > 0.0)
            .map(|(entity, _, uid, pos, _)| (entity, *uid, pos.0))
            .collect();

        // Entry lines, enemy spawns and lockout messages.
        let mut entering = Vec::new();
        for &(entity, uid, pos) in &players_now {
            let inside = delve_inside(pos.xy());
            let previous = state.player_inside.get(&uid).cloned();
            match (previous, inside) {
                (Some(old), Some(def)) if old == def.id => {},
                (_, Some(def)) => {
                    state.player_inside.insert(uid, def.id.to_owned());
                    entering.push((entity, uid, pos, def));
                },
                (Some(_), None) => {
                    state.player_inside.remove(&uid);
                },
                (None, None) => {},
            }
        }
        for (entity, _uid, pos, def) in entering {
            let reset = state.clear_expired(def, now);
            if reset {
                outcome_bus.emit_now(Outcome::BossEvent {
                    pos,
                    kind: BossEventKind::DelveReset {
                        delve: def.id.to_owned(),
                    },
                });
            }
            outcome_bus.emit_now(Outcome::BossEvent {
                pos,
                kind: BossEventKind::DelveEntered {
                    delve: def.id.to_owned(),
                },
            });
            if let Some(dungeon_def) = dungeon_for_delve(def.id) {
                let total = dungeon_floor_count(dungeon_def);
                let floor = state.resume_floor(dungeon_def.id).min(total);
                let floor_def = dungeon_floor(dungeon_def, floor);
                let tier = dungeon_loot_scaling(dungeon_def, floor).tier;
                outcome_bus.emit_now(Outcome::BossEvent {
                    pos,
                    kind: BossEventKind::DelveFloor {
                        delve: def.id.to_owned(),
                        floor: floor as u32,
                        total: total as u32,
                        tier,
                        mini_boss: if floor_def.is_some_and(|f| f.has_mini_boss) {
                            def.boss_name.to_owned()
                        } else {
                            String::new()
                        },
                        boss_floor: floor_def.is_some_and(|f| f.is_boss_floor),
                        lift_unlocked: state.lift_floor(dungeon_def.id) >= floor && floor % 10 == 0,
                        way_down: floor_def.is_some_and(|f| f.has_stairs_down),
                    },
                });
            }
            if !state.is_locked(def, now) && !state.active.contains_key(def.id) {
                let mut rng = rand::rng();
                spawn_room_enemies(def, pos.z, &mut rng, &npc_bus);
                state
                    .active
                    .insert(def.id.to_owned(), ActiveDelve { boss_seen: false });
            }
            let _ = entity;
        }

        // Locked deepest door: push an unqualified player back to room 2 and
        // cancel any door teleport buildup. Players with the shard pass.
        for &(entity, uid, pos) in &players_now {
            for def in DELVES {
                let deep = delve_deep_door_pos(def);
                let dx = pos.x - deep[0] as f32;
                let dy = pos.y - deep[1] as f32;
                if dx * dx + dy * dy > 2.5 * 2.5 {
                    continue;
                }
                let unlocked = inventories.get(entity).is_some_and(|inventory| {
                    delve_deep_door_unlocked(def, inventory)
                });
                if unlocked {
                    continue;
                }
                let _ = teleportings.remove(entity);
                let ready = state
                    .last_locked_line
                    .get(&uid)
                    .is_none_or(|last| now - *last >= 2.5);
                if ready {
                    state.last_locked_line.insert(uid, now);
                    outcome_bus.emit_now(Outcome::BossEvent {
                        pos,
                        kind: BossEventKind::DelveLocked {
                            delve: def.id.to_owned(),
                        },
                    });
                }
                teleport_bus.emit_now(TeleportToPositionEvent {
                    entity,
                    position: Vec3::new(deep[0] as f32 - 3.5, deep[1] as f32 + 0.5, pos.z),
                });
                break;
            }
        }

        // Find live delve mini-bosses by their unique name.
        let bosses_alive: HashSet<&'static str> = (&entities, &stats, &healths)
            .join()
            .filter(|(_, _, health)| !health.is_dead && health.current() > 0.0)
            .filter_map(|(_, stats, _)| delve_boss_for_content(&stats.name).map(|def| def.id))
            .collect();

        let active_ids: Vec<String> = state.active.keys().cloned().collect();
        for delve_id in active_ids {
            let Some(def) = delve(&delve_id) else {
                state.active.remove(&delve_id);
                continue;
            };
            if bosses_alive.contains(def.id) {
                if let Some(run) = state.active.get_mut(def.id) {
                    run.boss_seen = true;
                }
                continue;
            }
            let Some(run) = state.active.get(def.id) else {
                continue;
            };
            if !run.boss_seen {
                continue;
            }
            let Some(&(_, trigger_uid, trigger_pos)) = players_now
                .iter()
                .find(|(_, _, pos)| delve_inside(pos.xy()).is_some_and(|d| d.id == def.id))
            else {
                continue;
            };
            state.mark_cleared(def, now);
            if let Some(dungeon_def) = dungeon_for_delve(def.id) {
                let total = dungeon_floor_count(dungeon_def);
                let unlocked_lift = state.record_floor(dungeon_def.id, total);
                outcome_bus.emit_now(Outcome::BossEvent {
                    pos: trigger_pos,
                    kind: BossEventKind::DelveFloor {
                        delve: def.id.to_owned(),
                        floor: total as u32,
                        total: total as u32,
                        tier: dungeon_loot_scaling(dungeon_def, total).tier,
                        mini_boss: def.boss_name.to_owned(),
                        boss_floor: true,
                        lift_unlocked: unlocked_lift,
                        way_down: false,
                    },
                });
            }
            drop_chest_reward(
                def,
                trigger_uid,
                trigger_pos.z,
                &program_time,
                &drop_bus,
            );
            outcome_bus.emit_now(Outcome::BossEvent {
                pos: trigger_pos,
                kind: BossEventKind::DelveCleared {
                    delve: def.id.to_owned(),
                },
            });
        }
    }
}

/// Test helpers kept near the state rules.
#[cfg(test)]
mod tests {
    use super::*;
    use common::delves::{DELVE_LOCKOUT_SECS, delve_for_realm, delve_lockout};

    /// Keep test saves in a sub folder of the temp directory. Some Windows
    /// setups refuse direct file writes in the shared temp root.
    fn temp_path(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("amalgam-delves-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        dir.join(format!("amalgam_delve_{tag}.json"))
    }

    #[test]
    fn lift_floor_state_unlocks_every_ten_floors_and_survives_reload() {
        let path = temp_path("lifts");
        let _ = std::fs::remove_file(&path);
        let mut state = DelveState::load_from(path.clone());
        let dungeon = "hearthwake_first_flame_vault";
        assert_eq!(state.deepest_floor(dungeon), 0);
        assert_eq!(state.resume_floor(dungeon), 1);
        assert!(!state.record_floor(dungeon, 9));
        assert_eq!(state.lift_floor(dungeon), 0);
        assert!(state.record_floor(dungeon, 10));
        assert_eq!(state.deepest_floor(dungeon), 10);
        assert_eq!(state.lift_floor(dungeon), 10);
        assert_eq!(state.resume_floor(dungeon), 10);
        assert!(!state.record_floor(dungeon, 15));
        assert_eq!(state.resume_floor(dungeon), 10);
        let reloaded = DelveState::load_from(path.clone());
        assert_eq!(reloaded.deepest_floor(dungeon), 15);
        assert_eq!(reloaded.resume_floor(dungeon), 10);
        let mut resumed = reloaded;
        assert!(resumed.record_floor(dungeon, 20));
        assert_eq!(resumed.resume_floor(dungeon), 20);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn lockout_state_locks_and_resets_after_the_timer() {
        let path = temp_path("lockout");
        let _ = std::fs::remove_file(&path);
        let def = &DELVES[0];
        let mut state = DelveState::load_from(path.clone());
        assert!(!state.is_locked(def, 100.0));
        state.mark_cleared(def, 100.0);
        assert!(state.is_locked(def, 100.0 + DELVE_LOCKOUT_SECS - 1.0));
        assert!(delve_lockout(def, Some(100.0), 200.0));
        assert!(!state.clear_expired(def, 100.0 + DELVE_LOCKOUT_SECS - 1.0));
        assert!(state.clear_expired(def, 100.0 + DELVE_LOCKOUT_SECS));
        assert!(!state.is_locked(def, 100.0 + DELVE_LOCKOUT_SECS));
        let reloaded = DelveState::load_from(path.clone());
        assert!(!reloaded.is_locked(def, 5000.0));
        let _ = std::fs::remove_file(&path);
        assert!(delve_for_realm(def.realm).is_some());
    }
}
