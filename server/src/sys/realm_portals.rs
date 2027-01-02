//! Player-built realm portals: frame discovery, shard turn-in, paired return
//! portals, persistence and the low hum while open.

use common::{
    bosses::realm_by_id,
    comp::{ChatType, Content, Inventory, Object, Pos, Teleporting, misc::PortalData},
    consts::TELEPORTER_RADIUS,
    event::{ChatEvent, CreateSpecialEntityEvent, EventBus, StartTeleportingEvent},
    generation::SpecialEntity,
    outcome::Outcome,
    realm_portals::{
        self, PlayerPortalRecord, PlayerPortalSave, PortalFrame, PortalUseOutcome,
    },
    resources::{Secs, Time},
    terrain::TerrainGrid,
    uid::Uid,
    vol::ReadVol,
};
use common_ecs::{Origin, Phase, System};
use hashbrown::{HashMap, HashSet};
use specs::{Entities, Entity as EcsEntity, Join, Read, ReadExpect, ReadStorage, WriteExpect, WriteStorage};
use std::{fs, path::PathBuf, sync::Arc};
use tracing::warn;
use vek::{Vec2, Vec3};

/// File-backed player-built portal links.
pub struct PlayerPortalState {
    path: PathBuf,
    save: PlayerPortalSave,
    frames: HashMap<String, RegisteredFrame>,
    last_attempt: HashMap<(Uid, i32, i32, i32), f64>,
    /// Last time each player traveled through a player-built portal.
    last_travel: HashMap<Uid, f64>,
    last_scan: f64,
    last_hum: f64,
    initialized: bool,
    pending_rituals: HashMap<Uid, PendingRitual>,
    #[cfg(test)]
    loaded_path: PathBuf,
}

#[derive(Clone, Debug)]
pub struct PendingRitual {
    pub frame: PortalFrame,
    pub exit: Vec3<f32>,
    pub started_at: f64,
}

#[derive(Clone, Debug)]
pub struct RegisteredFrame {
    pub frame: PortalFrame,
    pub exit: Vec3<f32>,
}

impl PlayerPortalState {
    pub fn load_from(path: PathBuf) -> Self {
        let save = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<PlayerPortalSave>(&text).ok())
            .unwrap_or_default();
        Self {
            path: path.clone(),
            save,
            frames: HashMap::new(),
            last_attempt: HashMap::new(),
            last_travel: HashMap::new(),
            last_scan: -100.0,
            last_hum: -100.0,
            initialized: false,
            pending_rituals: HashMap::new(),
            #[cfg(test)]
            loaded_path: path,
        }
    }

    pub fn portals(&self) -> &[PlayerPortalRecord] {
        &self.save.portals
    }

    pub fn is_open(&self, frame_id: &str) -> bool {
        self.save.portals.iter().any(|p| p.id == frame_id && p.open)
    }

    pub fn record_by_id(&self, frame_id: &str) -> Option<&PlayerPortalRecord> {
        self.save.portals.iter().find(|p| p.id == frame_id && p.open)
    }

    pub fn open_portal(&mut self, record: PlayerPortalRecord) {
        if let Some(existing) = self.save.portals.iter_mut().find(|p| p.id == record.id) {
            *existing = record;
        } else {
            self.save.portals.push(record);
        }
        self.write();
    }

    pub fn register_frame(&mut self, frame: PortalFrame, exit: Vec3<f32>) {
        let id = frame.key();
        let exit = self
            .record_by_id(&id)
            .map(|record| Vec3::from(record.exit))
            .unwrap_or(exit);
        self.frames.insert(id, RegisteredFrame { frame, exit });
    }

    pub fn frame_at_entry(&self, pos: Vec3<f32>) -> Option<(PortalFrame, Vec3<f32>, bool)> {
        self.frames
            .values()
            .find(|registered| registered.frame.contains_point(pos))
            .map(|registered| {
                let open = self.is_open(&registered.frame.key());
                (registered.frame.clone(), registered.exit, open)
            })
    }

    pub fn record_at_entry(&self, pos: Vec3<f32>) -> Option<PlayerPortalRecord> {
        self.save
            .portals
            .iter()
            .find(|record| record.open && near_entry(record, pos))
            .cloned()
    }

    pub fn record_at_exit(&self, pos: Vec3<f32>) -> Option<PlayerPortalRecord> {
        self.save
            .portals
            .iter()
            .find(|record| record.open && near_exit(record, pos))
            .cloned()
    }

    /// Start the portal ritual for a player standing in a complete frame with
    /// the realm shard. The shard is only consumed when the ritual completes.
    pub fn begin_frame_ritual(
        &mut self,
        uid: Uid,
        frame: &PortalFrame,
        exit: Vec3<f32>,
        inventory: &mut Inventory,
        now: f64,
    ) -> PortalUseOutcome {
        if let Some(record) = self.record_by_id(&frame.key()) {
            return PortalUseOutcome::Opened {
                message: realm_portals::open_message(&record.realm),
                record: record.clone(),
            };
        }
        if !realm_portals::realm_has_content(&frame.realm) {
            return PortalUseOutcome::Locked {
                realm: frame.realm.clone(),
                message: realm_portals::locked_message(&frame.realm),
            };
        }
        let Some(shard) = realm_portals::shard_item_for_realm(&frame.realm) else {
            return PortalUseOutcome::Locked {
                realm: frame.realm.clone(),
                message: realm_portals::locked_message(&frame.realm),
            };
        };
        if !realm_portals::inventory_has_shard(inventory, shard) {
            return PortalUseOutcome::MissingShard {
                realm: frame.realm.clone(),
                shard: shard.to_owned(),
                message: realm_portals::missing_shard_message(&frame.realm, shard),
            };
        }
        let remaining = self
            .pending_rituals
            .get(&uid)
            .filter(|ritual| ritual.frame.key() == frame.key())
            .map(|ritual| {
                (realm_portals::PORTAL_RITUAL_SECS as f64 - (now - ritual.started_at))
                    .clamp(0.1, realm_portals::PORTAL_RITUAL_SECS as f64) as f32
            })
            .unwrap_or(realm_portals::PORTAL_RITUAL_SECS);
        self.pending_rituals.entry(uid).or_insert(PendingRitual {
            frame: frame.clone(),
            exit,
            started_at: now,
        });
        PortalUseOutcome::RitualStarted {
            realm: frame.realm.clone(),
            message: realm_portals::ritual_start_message(&frame.realm),
            remaining,
        }
    }

    /// True while a player has a ritual in progress.
    pub fn ritual_pending(&self, uid: Uid) -> bool { self.pending_rituals.contains_key(&uid) }

    /// Complete a pending ritual now, consuming the shard and opening the pair.
    pub fn finish_ritual(
        &mut self,
        uid: Uid,
        inventory: &mut Inventory,
    ) -> Option<PortalUseOutcome> {
        let ritual = self.pending_rituals.remove(&uid)?;
        Some(use_frame(
            &ritual.frame,
            ritual.exit,
            inventory,
            self,
        ))
    }

    pub fn cancel_ritual(&mut self, uid: Uid) -> bool { self.pending_rituals.remove(&uid).is_some() }

    fn write(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        match serde_json::to_string_pretty(&self.save) {
            Ok(text) => {
                if let Err(error) = fs::write(&self.path, text) {
                    warn!(?error, path = ?self.path, "Could not save player realm portals");
                }
            },
            Err(error) => warn!(?error, "Could not serialize player realm portals"),
        }
    }

    #[cfg(test)]
    pub fn file_path(&self) -> &PathBuf {
        &self.loaded_path
    }
}

fn near_entry(record: &PlayerPortalRecord, pos: Vec3<f32>) -> bool {
    let dx = pos.x - record.entry[0];
    let dy = pos.y - record.entry[1];
    let dz = pos.z - record.entry[2];
    dx * dx + dy * dy <= 9.0f32 && dz.abs() <= 3.0f32
}

fn near_exit(record: &PlayerPortalRecord, pos: Vec3<f32>) -> bool {
    let dx = pos.x - record.exit[0];
    let dy = pos.y - record.exit[1];
    let dz = pos.z - record.exit[2];
    dx * dx + dy * dy <= 9.0f32 && dz.abs() <= 3.0f32
}

/// Find a walkable ground height for a realm exit point. The base terrain
/// height comes from the world sim, plus the Hearthwake land surface height.
/// When the chunk is loaded, the real terrain surface near that height wins.
/// Probing stops below floating islands and roofs, so the return portal lands
/// on the realm ground rather than on a sky island.
pub fn realm_exit_pos(terrain: &TerrainGrid, world: &world::World, realm_id: &str) -> Vec3<f32> {
    let Some(realm) = realm_by_id(realm_id) else {
        return Vec3::new(0.0, 0.0, 80.0);
    };
    let [x, y] = realm.center;
    let center = Vec2::new(x, y);
    let land = world::land::Land::from_sim(world.sim());
    let approx = land.get_surface_alt_approx(center).floor() as i32;
    let offset = if realm_id == "hearthwake_reach" {
        common::realm_hearthwake::world::hearthwake_surface_offset(center)
    } else {
        0
    };
    let expected = approx + 1 + offset;
    let mut z = expected;
    for probe in (expected - 8..=expected + 8).rev() {
        if let Ok(block) = terrain.get(Vec3::new(x, y, probe))
            && block.kind().is_filled()
        {
            z = probe + 1;
            break;
        }
    }
    Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32)
}

fn portal_entity_present(portal_entities: &[(EcsEntity, Vec3<f32>)], target: Vec3<f32>) -> bool {
    portal_entities.iter().any(|(_, pos)| {
        let dx = pos.x - target.x;
        let dy = pos.y - target.y;
        dx * dx + dy * dy <= 1.0 && (pos.z - target.z).abs() <= 2.0
    })
}

fn spawn_portal(
    mut emit: impl FnMut(CreateSpecialEntityEvent),
    pos: Vec3<f32>,
    target: Vec3<f32>,
) {
    emit(CreateSpecialEntityEvent {
        pos,
        entity: SpecialEntity::Teleporter(PortalData {
            target,
            requires_no_aggro: false,
            buildup_time: Secs(0.6),
        }),
    });
}

pub fn use_frame(
    frame: &PortalFrame,
    exit: Vec3<f32>,
    inventory: &mut Inventory,
    state: &mut PlayerPortalState,
) -> PortalUseOutcome {
    if let Some(record) = state.record_by_id(&frame.key()) {
        return PortalUseOutcome::Opened {
            message: realm_portals::open_message(&record.realm),
            record: record.clone(),
        };
    }
    if !realm_portals::realm_has_content(&frame.realm) {
        return PortalUseOutcome::Locked {
            realm: frame.realm.clone(),
            message: realm_portals::locked_message(&frame.realm),
        };
    }
    let Some(shard) = realm_portals::shard_item_for_realm(&frame.realm) else {
        return PortalUseOutcome::Locked {
            realm: frame.realm.clone(),
            message: realm_portals::locked_message(&frame.realm),
        };
    };
    if !realm_portals::consume_shard(inventory, shard) {
        return PortalUseOutcome::MissingShard {
            realm: frame.realm.clone(),
            shard: shard.to_owned(),
            message: realm_portals::missing_shard_message(&frame.realm, shard),
        };
    }
    let entry = frame.entry();
    let record = PlayerPortalRecord {
        id: frame.key(),
        realm: frame.realm.clone(),
        frame: frame.clone(),
        open: true,
        entry: [entry.x, entry.y, entry.z],
        exit: [exit.x, exit.y, exit.z],
    };
    state.open_portal(record.clone());
    PortalUseOutcome::Opened {
        message: realm_portals::open_message(&record.realm),
        record,
    }
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Read<'a, Time>,
        ReadExpect<'a, TerrainGrid>,
        ReadExpect<'a, Arc<world::World>>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Object>,
        ReadStorage<'a, Teleporting>,
        ReadStorage<'a, common::comp::Player>,
        WriteStorage<'a, Inventory>,
        WriteExpect<'a, PlayerPortalState>,
        Read<'a, EventBus<CreateSpecialEntityEvent>>,
        Read<'a, EventBus<StartTeleportingEvent>>,
        Read<'a, EventBus<Outcome>>,
        Read<'a, EventBus<ChatEvent>>,
    );

    const NAME: &'static str = "realm_portals";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut common_ecs::Job<Self>,
        (
            entities,
            time,
            terrain,
            world,
            positions,
            uids,
            objects,
            teleportings,
            players,
            mut inventories,
            mut state,
            special_events,
            teleport_events,
            outcome_bus,
            chat_events,
        ): Self::SystemData,
    ) {
        let mut special_emitter = special_events.emitter();
        let mut teleport_emitter = teleport_events.emitter();
        let now = time.0;

        if !state.initialized {
            state.initialized = true;
            for record in state.save.portals.clone() {
                let entry = Vec3::from(record.entry);
                let exit = Vec3::from(record.exit);
                spawn_portal(|ev| special_emitter.emit(ev), entry, exit);
                spawn_portal(|ev| special_emitter.emit(ev), exit, entry);
            }
            state.last_scan = now - 1.0;
            state.last_hum = now;
        }

        let portal_entities: Vec<(EcsEntity, Vec3<f32>)> = (&entities, &positions, &objects)
            .join()
            .filter_map(|(entity, pos, object)| {
                matches!(object, Object::Portal { .. }).then_some((entity, pos.0))
            })
            .collect();

        let player_positions: Vec<(EcsEntity, Uid, Vec3<f32>)> = (&entities, &positions, &uids, &players)
            .join()
            .map(|(entity, pos, uid, _)| (entity, *uid, pos.0))
            .collect();

        // Finish player-built portal rituals after the player holds their place
        // in the complete frame for PORTAL_RITUAL_SECS. Leaving the frame
        // cancels the ritual and never consumes the shard.
        if !state.pending_rituals.is_empty() {
            let by_uid: HashMap<Uid, Vec3<f32>> = player_positions
                .iter()
                .map(|(_, uid, pos)| (*uid, *pos))
                .collect();
            let due: Vec<Uid> = state
                .pending_rituals
                .iter()
                .filter_map(|(uid, ritual)| {
                    let pos = by_uid.get(uid)?;
                    let near = pos.distance_squared(ritual.frame.entry()) <= 16.0;
                    if !near {
                        return None;
                    }
                    (now - ritual.started_at >= f64::from(realm_portals::PORTAL_RITUAL_SECS))
                        .then_some(*uid)
                })
                .collect();
            for uid in due {
                let opened = inventories
                    .get_mut(
                        player_positions
                            .iter()
                            .find(|(_, player_uid, _)| player_uid == &uid)
                            .map(|(entity, _, _)| *entity)
                            .expect("ritual player entity"),
                    )
                    .and_then(|mut inventory| state.finish_ritual(uid, &mut inventory));
                if let Some(PortalUseOutcome::Opened { record, .. }) = opened {
                    let entry = Vec3::from(record.entry);
                    let exit = Vec3::from(record.exit);
                    spawn_portal(|ev| special_emitter.emit(ev), entry, exit);
                    spawn_portal(|ev| special_emitter.emit(ev), exit, entry);
                    let message = realm_portals::ritual_complete_message(&record.realm);
                    chat_events.emitter().emit(ChatEvent {
                        msg: ChatType::Meta.into_msg(Content::Plain(message)),
                        from_client: false,
                    });
                }
            }
            let stray: Vec<Uid> = state
                .pending_rituals
                .iter()
                .filter_map(|(uid, ritual)| {
                    let pos = by_uid.get(uid)?;
                    (pos.distance_squared(ritual.frame.entry()) > 256.0).then_some(*uid)
                })
                .collect();
            for uid in stray {
                state.cancel_ritual(uid);
            }
        }

        if now - state.last_scan >= 0.5 {
            state.last_scan = now;
            let mut seen_frames = HashSet::new();
            for (_, _, player_pos) in &player_positions {
                let center = player_pos.map(|e| e.floor() as i32);
                for frame in realm_portals::detect_frames_near(&*terrain, center, 6) {
                    if seen_frames.insert(frame.key()) && !state.frames.contains_key(&frame.key()) {
                        let exit = state
                            .record_by_id(&frame.key())
                            .map(|record| Vec3::from(record.exit))
                            .unwrap_or_else(|| realm_exit_pos(&terrain, &world, &frame.realm));
                        state.register_frame(frame, exit);
                    }
                }
            }
        }

        // Ensure every complete frame has a portal object and every open pair
        // has its return portal on the realm side.
        for registered in state.frames.values() {
            let frame_id = registered.frame.key();
            if let Some(record) = state.record_by_id(&frame_id) {
                let entry = Vec3::from(record.entry);
                let exit = Vec3::from(record.exit);
                if !portal_entity_present(&portal_entities, entry) {
                    spawn_portal(|ev| special_emitter.emit(ev), entry, exit);
                }
                if !portal_entity_present(&portal_entities, exit) {
                    spawn_portal(|ev| special_emitter.emit(ev), exit, entry);
                }
            } else {
                let entry = registered.frame.entry();
                if !portal_entity_present(&portal_entities, entry) {
                    spawn_portal(|ev| special_emitter.emit(ev), entry, registered.exit);
                }
            }
        }

        // Stepping into a complete frame (or its open portal) uses the portal.
        for (entity, uid, player_pos) in &player_positions {
            if teleportings.contains(*entity) {
                continue;
            }
            let near_built_portal = portal_entities.iter().any(|(_, portal_pos)| {
                if player_pos.distance_squared(*portal_pos) > TELEPORTER_RADIUS.powi(2) {
                    return false;
                }
                state.frame_at_entry(*portal_pos).is_some()
                    || state.record_at_entry(*portal_pos).is_some()
                    || state.record_at_exit(*portal_pos).is_some()
            });
            if !near_built_portal {
                continue;
            }
            let key = (
                *uid,
                player_pos.x.floor() as i32,
                player_pos.y.floor() as i32,
                player_pos.z.floor() as i32,
            );
            let ready = state
                .last_attempt
                .get(&key)
                .is_none_or(|last| now - *last >= 2.5);
            if !ready {
                continue;
            }
            state.last_attempt.insert(key, now);
            for (portal_entity, portal_pos) in &portal_entities {
                if player_pos.distance_squared(*portal_pos) > TELEPORTER_RADIUS.powi(2) {
                    continue;
                }
                let entry_record = state.record_at_entry(*portal_pos);
                let exit_record = state.record_at_exit(*portal_pos);
                let Some((record, from_entry)) = entry_record
                    .map(|record| (record, true))
                    .or_else(|| exit_record.map(|record| (record, false)))
                else {
                    continue;
                };
                // On the frame side the built frame must still be whole. The
                // return portal inside the realm has no built frame, so only
                // the cooldown applies there.
                let frame_intact = !from_entry || record.frame.is_valid_in(&*terrain);
                let last = state.last_travel.get(uid).copied();
                match realm_portals::travel_check(&record, frame_intact, last, now) {
                    realm_portals::PortalTravelOutcome::Allowed { destination } => {
                        state.last_travel.insert(*uid, now);
                        let message = realm_portals::travel_message(&destination);
                        chat_events.emitter().emit(ChatEvent {
                            msg: ChatType::Meta.into_msg(Content::Plain(message)),
                            from_client: false,
                        });
                        teleport_emitter.emit(StartTeleportingEvent {
                            entity: *entity,
                            portal: *portal_entity,
                        });
                    }
                    realm_portals::PortalTravelOutcome::FrameBroken { message, .. } => {
                        chat_events.emitter().emit(ChatEvent {
                            msg: ChatType::Meta.into_msg(Content::Plain(message)),
                            from_client: false,
                        });
                    }
                    realm_portals::PortalTravelOutcome::Cooldown { .. } => {}
                }
                break;
            }
        }

        // Low positional hum while portals stay open.
        if now - state.last_hum >= 2.5 {
            state.last_hum = now;
            for record in state.save.portals.iter().filter(|record| record.open) {
                let entry = Vec3::from(record.entry);
                let exit = Vec3::from(record.exit);
                outcome_bus.emit_now(Outcome::PortalHum { pos: entry });
                outcome_bus.emit_now(Outcome::PortalHum { pos: exit });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{
        comp::Item,
        realm_portals::{FrameAxis, ReadBlockVol},
        terrain::Block,
    };

    fn temp_path(tag: &str) -> PathBuf {
        // Use a workspace-relative temp folder so the save round-trip works
        // under Git Bash where TEMP is the POSIX /tmp path.
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("target")
            .join("test_tmp")
            .join(format!(
                "amalgam_player_portals_{}_{}.json",
                tag,
                std::process::id()
            ))
    }

    #[derive(Default)]
    struct TestVol {
        blocks: HashMap<Vec3<i32>, Block>,
    }

    impl ReadBlockVol for TestVol {
        fn block_at(&self, pos: Vec3<i32>) -> Block {
            self.blocks.get(&pos).copied().unwrap_or_else(Block::empty)
        }
    }

    fn build_frame(vol: &mut TestVol, realm: &str, axis: FrameAxis, origin: [i32; 3], width: i32, height: i32) -> PortalFrame {
        let frame = PortalFrame {
            realm: realm.to_owned(),
            axis,
            origin,
            width,
            height,
        };
        let block = realm_portals::portal_frame_block(realm).unwrap();
        let [ox, oy, oz] = origin;
        match axis {
            FrameAxis::X => {
                for x in ox..ox + width {
                    vol.blocks.insert(Vec3::new(x, oy, oz), block);
                    vol.blocks.insert(Vec3::new(x, oy, oz + height - 1), block);
                }
                for z in oz + 1..oz + height - 1 {
                    vol.blocks.insert(Vec3::new(ox, oy, z), block);
                    vol.blocks.insert(Vec3::new(ox + width - 1, oy, z), block);
                }
            },
            FrameAxis::Y => {
                for y in oy..oy + width {
                    vol.blocks.insert(Vec3::new(ox, y, oz), block);
                    vol.blocks.insert(Vec3::new(ox, y, oz + height - 1), block);
                }
                for z in oz + 1..oz + height - 1 {
                    vol.blocks.insert(Vec3::new(ox, oy, z), block);
                    vol.blocks.insert(Vec3::new(ox, oy + width - 1, z), block);
                }
            },
        }
        vol.blocks.insert(
            frame.keystone_pos(),
            realm_portals::keystone_block(realm).unwrap(),
        );
        frame
    }

    #[test]
    fn incomplete_frame_does_nothing() {
        let mut vol = TestVol::default();
        let block = realm_portals::portal_frame_block("hearthwake_reach").unwrap();
        for x in 10..13 {
            vol.blocks.insert(Vec3::new(x, 5, 10), block);
        }
        for z in 11..13 {
            vol.blocks.insert(Vec3::new(10, 5, z), block);
            vol.blocks.insert(Vec3::new(12, 5, z), block);
        }
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let before = inv.slots_with_id().count();
        assert!(realm_portals::detect_complete_frame(&vol, Vec3::new(10, 5, 10)).is_none());
        let path = temp_path("incomplete");
        let _ = fs::remove_file(&path);
        let mut state = PlayerPortalState::load_from(path.clone());
        let outcome = realm_portals::use_portal_at(
            &vol,
            Vec3::new(10, 5, 10),
            &mut inv,
            Vec3::new(0.0, 0.0, 70.0),
        );
        assert_eq!(outcome, PortalUseOutcome::Incomplete);
        assert_eq!(inv.slots_with_id().count(), before);
        assert!(state.portals().is_empty());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn complete_frame_with_shard_opens() {
        let mut vol = TestVol::default();
        let frame = build_frame(&mut vol, "hearthwake_reach", FrameAxis::X, [10, 5, 10], 4, 4);
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let path = temp_path("open");
        let _ = fs::remove_file(&path);
        let mut state = PlayerPortalState::load_from(path.clone());
        let exit = Vec3::new(104.5, 96.5, 70.0);
        let outcome = use_frame(&frame, exit, &mut inv, &mut state);
        let PortalUseOutcome::Opened { record, message } = outcome else {
            panic!("complete frame with shard must open, got {outcome:?}");
        };
        assert!(record.open);
        assert!(message.contains("opens"));
        assert!(state.is_open(&frame.key()));
        assert!(!realm_portals::inventory_has_shard(
            &inv,
            "common.items.boss_drops.realm_shard_ember"
        ));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn portal_ritual_waits_then_consumes_shard_and_opens() {
        use common::uid::Uid;
        use std::num::NonZeroU64;
        let mut vol = TestVol::default();
        let frame = build_frame(&mut vol, "hearthwake_reach", FrameAxis::X, [12, 6, 10], 4, 4);
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let path = temp_path("ritual");
        let _ = fs::remove_file(&path);
        let mut state = PlayerPortalState::load_from(path.clone());
        let uid = Uid(NonZeroU64::new(7).expect("nonzero"));
        let exit = Vec3::new(104.5, 96.5, 70.0);
        let started = state.begin_frame_ritual(uid, &frame, exit, &mut inv, 10.0);
        assert!(matches!(
            started,
            PortalUseOutcome::RitualStarted {
                remaining,
                ..
            } if (remaining - realm_portals::PORTAL_RITUAL_SECS).abs() < 0.01
        ));
        assert!(state.ritual_pending(uid));
        assert!(!state.is_open(&frame.key()));
        assert!(realm_portals::inventory_has_shard(
            &inv,
            "common.items.boss_drops.realm_shard_ember"
        ));
        // A partial ritual does not open or consume the shard.
        assert!(matches!(
            state.begin_frame_ritual(uid, &frame, exit, &mut inv, 11.0),
            PortalUseOutcome::RitualStarted { .. }
        ));
        let finished = state.finish_ritual(uid, &mut inv).expect("ritual finishes");
        let PortalUseOutcome::Opened { record, message } = finished else {
            panic!("ritual must open portal, got {finished:?}");
        };
        assert!(record.open);
        assert!(message.contains("opens"));
        assert!(state.is_open(&frame.key()));
        assert!(!state.ritual_pending(uid));
        assert!(!realm_portals::inventory_has_shard(
            &inv,
            "common.items.boss_drops.realm_shard_ember"
        ));
        // Leaving cancels a ritual and keeps the shard.
        let mut inv2 = Inventory::with_empty();
        inv2.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let frame2 = build_frame(&mut vol, "hearthwake_reach", FrameAxis::Y, [20, 20, 10], 3, 3);
        assert!(matches!(
            state.begin_frame_ritual(uid, &frame2, exit, &mut inv2, 20.0),
            PortalUseOutcome::RitualStarted { .. }
        ));
        assert!(state.cancel_ritual(uid));
        assert!(realm_portals::inventory_has_shard(
            &inv2,
            "common.items.boss_drops.realm_shard_ember"
        ));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn locked_realm_shows_coming_soon_message() {
        let mut vol = TestVol::default();
        let frame = build_frame(&mut vol, "drowned_meridian", FrameAxis::Y, [20, 20, 10], 3, 4);
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_tide"))
            .unwrap();
        let before = inv.slots_with_id().count();
        let path = temp_path("locked");
        let _ = fs::remove_file(&path);
        let mut state = PlayerPortalState::load_from(path.clone());
        let outcome = use_frame(&frame, Vec3::new(512.5, 376.5, 70.0), &mut inv, &mut state);
        match outcome {
            PortalUseOutcome::Locked { message, realm } => {
                assert_eq!(realm, "drowned_meridian");
                assert!(message.contains("Coming soon"), "message was {message}");
            },
            other => panic!("locked realm must not open: {other:?}"),
        }
        assert_eq!(inv.slots_with_id().count(), before);
        assert!(state.portals().is_empty());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn portal_pair_survives_save_and_reload() {
        let mut vol = TestVol::default();
        let frame = build_frame(&mut vol, "hearthwake_reach", FrameAxis::X, [10, 5, 10], 4, 5);
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let path = temp_path("pair");
        let _ = fs::remove_file(&path);
        let exit = Vec3::new(104.5, 96.5, 70.0);
        let mut state = PlayerPortalState::load_from(path.clone());
        let PortalUseOutcome::Opened { record, .. } = use_frame(&frame, exit, &mut inv, &mut state)
        else {
            panic!("portal should open");
        };
        let entry = Vec3::from(record.entry);
        assert!(state.record_at_entry(entry).is_some());
        assert!(state.record_at_exit(exit).is_some());

        // Reload from the same save file: the pair link is intact.
        let reloaded = PlayerPortalState::load_from(path.clone());
        assert_eq!(reloaded.portals().len(), 1);
        let pair = reloaded.portals().first().unwrap();
        assert_eq!(pair.id, frame.key());
        assert_eq!(pair.frame, frame);
        assert_eq!(pair.entry, record.entry);
        assert_eq!(pair.exit, record.exit);
        assert!(pair.open);
        assert_eq!(pair.exit, [exit.x, exit.y, exit.z]);
        assert!(near_entry(pair, entry));
        assert!(near_exit(pair, exit));
        assert_eq!(reloaded.file_path(), &path);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn portal_round_trip_destination_cooldown_and_broken_frame() {
        use common::realm_portals::{
            PortalTravelOutcome, PORTAL_TRAVEL_COOLDOWN_SECS, travel_check,
        };
        let mut vol = TestVol::default();
        let frame = build_frame(
            &mut vol,
            "hearthwake_reach",
            FrameAxis::X,
            [14, 7, 10],
            4,
            4,
        );
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect("common.items.boss_drops.realm_shard_ember"))
            .unwrap();
        let path = temp_path("travel");
        let _ = fs::remove_file(&path);
        let mut state = PlayerPortalState::load_from(path.clone());
        let exit = Vec3::new(104.5, 96.5, 70.0);
        let PortalUseOutcome::Opened { record, .. } =
            use_frame(&frame, exit, &mut inv, &mut state)
        else {
            panic!("portal should open");
        };
        // The destination name is visible, and the exit links back to the entry.
        assert_eq!(record.destination_name(), "Hearthwake Reach");
        assert_eq!(record.destination_label(), "Portal to Hearthwake Reach");
        let entry = Vec3::from(record.entry);
        assert!(state.record_at_entry(entry).is_some());
        let back = state.record_at_exit(exit).expect("return portal link");
        assert_eq!(back.id, record.id);
        assert_eq!(back.realm, "hearthwake_reach");
        assert!(frame.is_valid_in(&vol));

        // A second trip inside the cooldown is blocked.
        let last = Some(50.0);
        match travel_check(&record, frame.is_valid_in(&vol), last, 51.0) {
            PortalTravelOutcome::Cooldown {
                destination,
                remaining,
            } => {
                assert_eq!(destination, "Hearthwake Reach");
                assert!(remaining > 0.0 && remaining < PORTAL_TRAVEL_COOLDOWN_SECS);
            }
            other => panic!("cooldown must block travel, got {other:?}"),
        }
        // After the cooldown, travel is allowed again.
        assert!(matches!(
            travel_check(
                &record,
                true,
                last,
                50.0 + f64::from(PORTAL_TRAVEL_COOLDOWN_SECS) + 0.1
            ),
            PortalTravelOutcome::Allowed { .. }
        ));

        // Mining the keystone breaks the frame and blocks travel.
        vol.blocks.insert(frame.keystone_pos(), Block::empty());
        assert!(!frame.is_valid_in(&vol));
        match travel_check(&record, frame.is_valid_in(&vol), None, 70.0) {
            PortalTravelOutcome::FrameBroken { realm, message } => {
                assert_eq!(realm, "hearthwake_reach");
                assert!(message.contains("broken"), "message was {message}");
            }
            other => panic!("broken frame must block travel, got {other:?}"),
        }
        // Rebuilding the keystone makes the frame whole again.
        vol.blocks.insert(
            frame.keystone_pos(),
            realm_portals::keystone_block("hearthwake_reach").unwrap(),
        );
        assert!(matches!(
            travel_check(&record, frame.is_valid_in(&vol), None, 90.0),
            PortalTravelOutcome::Allowed { .. }
        ));
        let _ = fs::remove_file(&path);
    }
}
