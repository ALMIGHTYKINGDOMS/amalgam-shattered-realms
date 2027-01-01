//! Heads-up: This system runs real realm bosses and their portal chain.
//!
//! World generation places fixed named landmarks and spawns the boss entities.
//! This system finds those entities by their table name, sets the table health,
//! keeps them chasing players, adds ranged and ground-slam strikes, enrages
//! them under half health, and drops loot plus a chat announce on death.
//!
//! Portal frames are real portal objects placed by world generation. The
//! `StartTeleportingEvent` handler calls `turn_in_shard` before a player can
//! use a locked frame. Open portal ids are saved to a small JSON file so they
//! stay open after a reload.

use common::{
    boss_fight::{BossFight, BossFightEvent, BossMarkerShape, overworld_boss_death_plan},
    bosses::{
        BOSSES, BossAttack, BossKind, REALM_PORTALS, REALMS, RealmPortalDef, SharedCreditTarget,
        arena_credit_radius, arena_hazard_for_boss, arena_hazard_inside, arena_hazard_pos,
        arena_hazard_pulse_due, arena_leash_radius, arena_overlap_radius, boss_add_wave_due,
        boss_attack_has_ground_mark, boss_for_content, boss_name_content, boss_party_scale,
        hazard_sheltered, inventory_holds_all_story_shards, phase_change_content, portal_for_shard,
        portal_requirements_met, realm_at_position, realm_def, realm_mob_name_content,
        shared_credit_recipients, shard_drop_message, world_boss_spawn_content,
        world_boss_spawn_def,
    },
    combat::{DamageContributor, DamageSource},
    comp::{
        Agent, Alignment, ChatType, Content, Group, Health, HealthChange, Inventory, Item,
        LocalizationArg, Ori, PickupItem, Pos, Stats, StatsModifier, TechEra, Vel,
        agent::Target,
        loot_owner::{LootOwner, LootOwnerKind, ONWERSHIP_TIMEOUT_SLOW},
    },
    event::{ChatEvent, CreateItemDropEvent, CreateNpcEvent, EmitExt, EventBus, HealthChangeEvent},
    event_emitters,
    outcome::{BossEventKind, Outcome},
    resources::{ProgramTime, Time},
    tech_era::tech_era_data,
    terrain::{Block, SpriteKind, TerrainGrid},
    uid::Uid,
    vol::ReadVol,
};
use common_state::BlockChange;
use common_ecs::{Job, Origin, Phase, System};
use common_net::msg::ServerGeneral;
use hashbrown::{HashMap, HashSet};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use specs::{
    Entities, Entity as EcsEntity, Join, Read, ReadExpect, ReadStorage, Write, WriteExpect,
    WriteStorage,
};
use std::{fs, path::PathBuf, sync::Arc};

use crate::client::Client;
use crate::sys::terrain::SpawnEntityData;
#[cfg(test)]
use std::path::Path;
use tracing::warn;
use vek::Vec3;

/// File-backed open state for the realm portal chain.
pub struct RealmPortalState {
    path: PathBuf,
    save: PortalSave,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct PortalSave {
    open: Vec<String>,
}

impl RealmPortalState {
    pub fn load_from(path: PathBuf) -> Self {
        let save = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self { path, save }
    }

    pub fn is_open(&self, portal_id: &str) -> bool {
        self.save.open.iter().any(|id| id == portal_id)
    }

    /// Mark a portal open and write the state file. Returns `true` if it was
    /// not open before.
    pub fn open(&mut self, portal_id: &str) -> bool {
        if self.is_open(portal_id) {
            return false;
        }
        self.save.open.push(portal_id.to_owned());
        if let Err(error) = self.write() {
            warn!(?error, ?portal_id, "Could not save realm portal state");
        }
        true
    }

    fn write(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.save)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        fs::write(&self.path, text)
    }

    #[cfg(test)]
    fn file_path(&self) -> &Path { &self.path }
}

/// A portal frame near a world position, if any.
pub fn portal_at_pos(pos: Vec3<f32>) -> Option<&'static RealmPortalDef> {
    REALM_PORTALS.iter().find(|portal| {
        let dx = pos.x - portal.frame_pos[0] as f32;
        let dy = pos.y - portal.frame_pos[1] as f32;
        dx * dx + dy * dy <= 9.0
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalTurnIn {
    AlreadyOpen,
    Opened,
    MissingShard,
    /// The realm beyond the gate has no playable content yet.
    Locked,
}

/// Turn in one shard from the player's inventory at a portal frame.
/// A refused turn-in leaves the inventory unchanged.
pub fn turn_in_shard(
    portal: &RealmPortalDef,
    inventory: &mut Inventory,
    state: &mut RealmPortalState,
) -> PortalTurnIn {
    if state.is_open(portal.id) {
        return PortalTurnIn::AlreadyOpen;
    }
    if !common::realm_portals::portal_opens_playable_realm(portal) {
        return PortalTurnIn::Locked;
    }
    if portal.requires_all_shards {
        if !portal_requirements_met(portal, inventory) {
            return PortalTurnIn::MissingShard;
        }
        state.open(portal.id);
        return PortalTurnIn::Opened;
    }
    let slot = inventory.slots_with_id().find_map(|(slot_id, slot)| {
        let item = slot.as_ref()?;
        (item.item_definition_id().itemdef_id() == Some(portal.requires_shard)).then_some(slot_id)
    });
    let Some(slot_id) = slot else {
        return PortalTurnIn::MissingShard;
    };
    let empty = {
        let Some(slot) = inventory.slot_mut(slot_id) else {
            return PortalTurnIn::MissingShard;
        };
        let Some(item) = slot.as_mut() else {
            return PortalTurnIn::MissingShard;
        };
        if item.amount() > 1 {
            if item.decrease_amount(1).is_err() {
                return PortalTurnIn::MissingShard;
            }
            false
        } else {
            true
        }
    };
    if empty {
        inventory.remove(slot_id);
    }
    state.open(portal.id);
    PortalTurnIn::Opened
}

pub fn portal_open_message(portal: &RealmPortalDef) -> String {
    if portal.requires_all_shards {
        "The Final Gate opens. The Last Arena awaits.".to_owned()
    } else {
        format!(
            "{} opens. {} is now reachable.",
            portal.name, portal.opens_realm
        )
    }
}

pub fn portal_closed_message(portal: &RealmPortalDef) -> String {
    if portal.requires_all_shards {
        "The Final Gate is sealed. Hold all ten story shards to open it.".to_owned()
    } else {
        format!(
            "{} is closed. Turn in the realm shard from this realm's story boss.",
            portal.name
        )
    }
}

#[derive(Clone, Debug)]
struct BossRuntime {
    entity: EcsEntity,
    boss_idx: usize,
    last_pos: Vec3<f32>,
    /// Arena centre. An idle boss stays inside its arena leash around this.
    anchor: Vec3<f32>,
    /// Multi-phase state machine with telegraphed attacks.
    fight: BossFight,
    /// Current party size multiplier for health and damage.
    party_scale: f32,
    /// Add waves already called, by wave index.
    adds_called: [bool; 2],
    /// Next time the realm arena hazard pulses.
    hazard_next: f64,
}

#[derive(Default)]
pub struct BossManager {
    bosses: HashMap<Uid, BossRuntime>,
    /// Players already revived once during the current fight with a boss.
    revived: HashMap<Uid, HashSet<Uid>>,
    /// Next hazard damage time for each player inside a realm hazard.
    hazard_next: HashMap<Uid, f64>,
    /// World boss entities already announced server-wide once.
    world_announced: HashSet<Uid>,
}

impl BossManager {
    /// Find an active boss fight that covers this world position.
    pub fn active_boss_at(&self, pos: Vec3<f32>) -> Option<Uid> {
        self.bosses.iter().find_map(|(uid, runtime)| {
            let def = &BOSSES[runtime.boss_idx];
            let radius = arena_overlap_radius(def.kind) as f32 + 8.0;
            ((pos - runtime.anchor).xy().magnitude_squared() <= radius * radius).then_some(*uid)
        })
    }

    pub fn was_revived(&self, boss_uid: Uid, player_uid: Uid) -> bool {
        self.revived
            .get(&boss_uid)
            .is_some_and(|revived| revived.contains(&player_uid))
    }

    pub fn mark_revived(&mut self, boss_uid: Uid, player_uid: Uid) {
        self.revived.entry(boss_uid).or_default().insert(player_uid);
    }
}

/// Pick the party or solo player that earned credit for a boss kill from the
/// damage contributors recorded on the boss health.
fn credit_target_from_health(health: &Health) -> Option<SharedCreditTarget<Uid, Group>> {
    let mut best: Option<(SharedCreditTarget<Uid, Group>, u64)> = None;
    for (contributor, _) in health.damage_contributions() {
        let target = match contributor {
            DamageContributor::Group { group, .. } => SharedCreditTarget::Party(*group),
            DamageContributor::Solo(uid) => SharedCreditTarget::Solo(*uid),
        };
        let total: u64 = health
            .damage_contributions()
            .filter(|(other, _)| match (other, &target) {
                (DamageContributor::Group { group, .. }, SharedCreditTarget::Party(party)) => {
                    group == party
                },
                (DamageContributor::Solo(uid), SharedCreditTarget::Solo(solo)) => uid == solo,
                _ => false,
            })
            .map(|(_, damage)| *damage)
            .sum();
        if best
            .as_ref()
            .is_none_or(|(_, best_damage)| total > *best_damage)
        {
            best = Some((target, total));
        }
    }
    best.map(|(target, _)| target)
}

/// Largest party with members inside the arena at the boss anchor.
fn engagement_party_size(
    anchor: Vec3<f32>,
    kind: BossKind,
    players: &[(EcsEntity, Uid, Vec3<f32>)],
    groups: &ReadStorage<Group>,
) -> u32 {
    let radius = arena_credit_radius(kind) as f32;
    let radius_sq = radius * radius;
    let mut party_counts: Vec<(Group, u32)> = Vec::new();
    let mut largest = 1u32;
    for (entity, _, pos) in players {
        if pos.distance_squared(anchor) > radius_sq {
            continue;
        }
        let Some(group) = groups.get(*entity).copied() else {
            continue;
        };
        if let Some((_, count)) = party_counts.iter_mut().find(|(g, _)| *g == group) {
            *count += 1;
            largest = largest.max(*count);
        } else {
            party_counts.push((group, 1));
            largest = largest.max(1);
        }
    }
    largest
}

event_emitters! {
    struct Events[Emitters] {
        health: HealthChangeEvent,
        item_drop: CreateItemDropEvent,
        chat: ChatEvent,
    }
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Events<'a>,
        Read<'a, Time>,
        ReadExpect<'a, ProgramTime>,
        ReadExpect<'a, TerrainGrid>,
        ReadExpect<'a, Arc<world::World>>,
        Read<'a, EventBus<Outcome>>,
        Read<'a, EventBus<CreateNpcEvent>>,
        ReadStorage<'a, Uid>,
        WriteStorage<'a, Pos>,
        ReadStorage<'a, Alignment>,
        ReadStorage<'a, common::comp::Player>,
        ReadStorage<'a, common::comp::Presence>,
        WriteStorage<'a, Health>,
        WriteStorage<'a, Stats>,
        WriteStorage<'a, Agent>,
        WriteStorage<'a, Vel>,
        ReadStorage<'a, Group>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, Inventory>,
        WriteStorage<'a, TechEra>,
        Write<'a, BossManager>,
        WriteExpect<'a, RealmPortalState>,
        WriteExpect<'a, BlockChange>,
        WriteExpect<'a, crate::sys::hearthwake_story::HearthwakeStoryStore>,
    );

    const NAME: &'static str = "boss";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            events,
            time,
            program_time,
            terrain,
            world,
            outcome_bus,
            npc_bus,
            uids,
            mut positions,
            _alignments,
            players,
            _presences,
            mut healths,
            mut stats,
            mut agent_writes,
            mut velocities,
            groups,
            clients,
            mut inventories,
            mut tech_eras,
            mut manager,
            mut portal_state,
            mut block_change,
            mut hearthwake_story,
        ): Self::SystemData,
    ) {
        let now = time.0;
        let mut emitters = events.get_emitters(        );

        let players_now: Vec<(EcsEntity, Uid, Vec3<f32>)> = (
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

        // Find new boss entities created by world generation.
        let new_bosses: Vec<(EcsEntity, Uid, usize, Vec3<f32>)> = (
            &entities,
            &uids,
            &stats,
            &positions,
        )
            .join()
            .filter_map(|(entity, uid, stats, pos)| {
                let def = boss_for_content(&stats.name)?;
                let boss_idx = BOSSES.iter().position(|b| b.id == def.id)?;
                if manager.bosses.contains_key(uid) {
                    None
                } else {
                    Some((entity, *uid, boss_idx, pos.0))
                }
            })
            .collect();

        for (entity, uid, boss_idx, pos) in new_bosses {
            let def = &BOSSES[boss_idx];
            // Set table health as the maximum while keeping the body visuals.
            if let Some(mut health) = healths.get_mut(entity) {
                let base = health.maximum();
                let modifiers = StatsModifier {
                    add_mod: def.health - base,
                    mult_mod: 1.0,
                };
                if let Some(new_max) = health.needs_maximum_update(modifiers) {
                    health.update_internal_integer_maximum(new_max);
                }
                health.set_amount(def.health);
            }
            if let Some(mut entity_stats) = stats.get_mut(entity) {
                entity_stats.attack_damage_modifier = 1.0;
            }
            warn!(
                "Spawned realm boss {} (level {}, {:.0} health) at {:.0},{:.0}",
                def.name, def.level, def.health, pos.x, pos.y
            );
            if world_boss_spawn_def(def.id).is_some() && manager.world_announced.insert(uid) {
                let realm = realm_at_position(pos.xy())
                    .or_else(|| realm_def(def.realm))
                    .expect("boss realm exists");
                emitters.emit(ChatEvent {
                    msg: ChatType::Meta.into_msg(world_boss_spawn_content(def, realm)),
                    from_client: false,
                });
            }
            if let Some(agent) = agent_writes.get_mut(entity) {
                agent.patrol_origin = Some(pos);
            }
            // A newly found boss is in phase 1, with its full fight data.
            manager.bosses.insert(uid, BossRuntime {
                entity,
                boss_idx,
                last_pos: pos,
                anchor: pos,
                fight: BossFight::new(def),
                party_scale: 0.0,
                adds_called: [false; 2],
                hazard_next: 0.0,
            });
        }

        let tracked: Vec<Uid> = manager.bosses.keys().copied().collect();
        for uid in tracked {
            let Some((entity, boss_idx, last_pos, anchor)) = manager.bosses.get(&uid).map(|runtime| {
                (runtime.entity, runtime.boss_idx, runtime.last_pos, runtime.anchor)
            }) else {
                continue;
            };
            let def = &BOSSES[boss_idx];
            let alive = entities.is_alive(entity);
            let pos = positions.get(entity).map(|p| p.0).unwrap_or(last_pos);
            let dead = !alive
                || healths
                    .get(entity)
                    .is_some_and(|health| health.is_dead || health.current() <= 0.0);

            // Overworld bosses carry their arena boss id in overworld_art;
            // a dungeon boss does not, so its death uses the dungeon plan.
            let overworld_marked = stats
                .get(entity)
                .and_then(|entity_stats| entity_stats.overworld_art.as_deref())
                .is_some();
            // Leave loot and an announce only if a player was near the boss.
            let player_near = players_now
                .iter()
                .any(|(_, _, player_pos)| player_pos.distance_squared(pos) <= 60.0 * 60.0);
            if dead {
                manager.bosses.remove(&uid);
                manager.revived.remove(&uid);
                if player_near {
                    let credit_radius = arena_credit_radius(def.kind) as f32;
                    let credit_radius_sq = credit_radius * credit_radius;
                    let credit_target = healths
                        .get(entity)
                        .and_then(credit_target_from_health)
                        .or_else(|| {
                            players_now
                                .iter()
                                .filter(|(_, _, player_pos)| {
                                    player_pos.distance_squared(anchor) <= credit_radius_sq
                                })
                                .min_by(|(_, _, a), (_, _, b)| {
                                    a.distance_squared(anchor)
                                        .partial_cmp(&b.distance_squared(anchor))
                                        .unwrap_or(std::cmp::Ordering::Equal)
                                })
                                .map(|(entity, player_uid, _)| {
                                    match groups.get(*entity).copied() {
                                        Some(group) => SharedCreditTarget::Party(group),
                                        None => SharedCreditTarget::Solo(*player_uid),
                                    }
                                })
                        });
                    let arena_players: Vec<(Uid, Option<Group>, bool)> = players_now
                        .iter()
                        .map(|(entity, player_uid, player_pos)| {
                            (
                                *player_uid,
                                groups.get(*entity).copied(),
                                player_pos.distance_squared(anchor) <= credit_radius_sq,
                            )
                        })
                        .collect();
                    let recipients = credit_target
                        .map(|target| shared_credit_recipients(target, &arena_players))
                        .unwrap_or_default();
                    let era = tech_era_data()
                        .eras
                        .iter()
                        .find(|era| {
                            era.boss_id.as_deref() == Some(def.id)
                                || era.boss_name.as_deref() == Some(def.name)
                        })
                        .map(|era| {
                            (
                                era.boss_id
                                    .clone()
                                    .unwrap_or_else(|| def.id.to_owned()),
                                era.id.name().to_owned(),
                            )
                        });

                    // Shared credit: every party member in the arena gets the
                    // loot roll and shard directly, plus the era line.
                    for recipient in recipients {
                        let Some((player_entity, player_uid, player_pos)) = players_now
                            .iter()
                            .find(|(_, player_uid, _)| *player_uid == recipient)
                            .copied()
                        else {
                            continue;
                        };
                        let items: Vec<_> = common::bosses::boss_loot_items(def)
                            .into_iter()
                            .filter(|item| {
                                def.shard_item.is_none_or(|shard| {
                                    item.item_definition_id().itemdef_id() != Some(shard)
                                })
                            })
                            .collect();
                        let item_count = items.len();
                        // The boss loot table drops at the body. Each party
                        // member gets ownership of their own rolls.
                        let _ = player_pos;
                        for (drop_index, item) in items.into_iter().enumerate() {
                            let offset = Vec3::new(
                                (drop_index % 3) as f32 * 0.6 - 0.6,
                                (drop_index / 3) as f32 * 0.6,
                                0.0,
                            );
                            emitters.emit(CreateItemDropEvent {
                                pos: Pos(pos + Vec3::unit_z() * 0.5 + offset),
                                vel: Vel(Vec3::zero()),
                                ori: Ori::default(),
                                item: PickupItem::new(item, *program_time, true),
                                loot_owner: Some(LootOwner::new(
                                    LootOwnerKind::Player(player_uid),
                                    false,
                                    ONWERSHIP_TIMEOUT_SLOW,
                                )),
                            });
                        }
                        if let Some(client) = clients.get(player_entity) {
                            let _ = client.send_fallible(ServerGeneral::server_msg(
                                ChatType::CommandInfo,
                                Content::WithFallback(
                                    Box::new(Content::localized_with_args(
                                        "hud-boss-party-loot",
                                        [
                                            ("name", LocalizationArg::Content(boss_name_content(def))),
                                            ("count", LocalizationArg::from(item_count as u64)),
                                        ],
                                    )),
                                    Box::new(Content::Plain(format!(
                                        "{} shared party loot: {} items.",
                                        def.name, item_count
                                    ))),
                                ),
                            ));
                            if let Some((boss_id, era_name)) = &era
                                && let Some(mut tech_era) = tech_eras.get_mut(player_entity)
                                && tech_era.record_breakthrough(boss_id)
                            {
                                let _ = client.send_fallible(ServerGeneral::server_msg(
                                    ChatType::CommandInfo,
                                    Content::WithFallback(
                                        Box::new(Content::localized_with_args(
                                            "hud-boss-era-breakthrough",
                                            [
                                                ("boss", LocalizationArg::Content(boss_name_content(def))),
                                                ("era", LocalizationArg::from(era_name.clone())),
                                            ],
                                        )),
                                        Box::new(Content::Plain(format!(
                                            "Breakthrough! Defeating {} opens the {} era.",
                                            def.name, era_name
                                        ))),
                                    ),
                                ));
                            }
                            if let Some(result) =
                                hearthwake_story.boss_slain(player_uid, def.id)
                            {
                                let _ = client.send_fallible(ServerGeneral::server_msg(
                                    ChatType::CommandInfo,
                                    Content::Plain(result.message),
                                ));
                            }
                            if let Some(notice) =
                                hearthwake_story.side_boss_slain(player_uid, def.id)
                            {
                                let _ = client.send_fallible(ServerGeneral::server_msg(
                                    ChatType::CommandInfo,
                                    Content::Plain(notice),
                                ));
                            }
                        }
                    }
                    // The realm shard drops where the boss plan says, with a
                    // burst and a clear line. The next realm portal opens when
                    // the shard falls.
                    let dungeon_plan = (!overworld_marked)
                        .then(|| world.dungeons().boss_death_at(pos))
                        .flatten();
                    let overworld_plan =
                        overworld_marked.then(|| overworld_boss_death_plan(def, pos));
                    let special_item = overworld_plan
                        .as_ref()
                        .and_then(|plan| plan.special_item)
                        .or_else(|| dungeon_plan.as_ref().map(|plan| plan.key_item));
                    let special_pos = overworld_plan
                        .as_ref()
                        .and_then(|plan| plan.special_drop_pos)
                        .or_else(|| dungeon_plan.as_ref().map(|plan| plan.key_drop_pos))
                        .unwrap_or(pos);
                    // A boss drops its shard (overworld) or dungeon key where
                    // the death plan says, with a burst and a clear line.
                    if let Some(item_id) = special_item {
                        emitters.emit(CreateItemDropEvent {
                            pos: Pos(special_pos + Vec3::unit_z() * 1.0),
                            vel: Vel(Vec3::zero()),
                            ori: Ori::default(),
                            item: PickupItem::new(
                                Item::new_from_asset_expect(item_id),
                                *program_time,
                                true,
                            ),
                            loot_owner: None,
                        });
                        outcome_bus.emit_now(Outcome::Transformation { pos: special_pos });
                        let line = if overworld_plan.is_some() {
                            shard_drop_message(def)
                        } else {
                            format!("{} drops its dungeon key.", def.name)
                        };
                        emitters.emit(ChatEvent {
                            msg: ChatType::Meta.into_msg(Content::Plain(line)),
                            from_client: false,
                        });
                        if overworld_plan.is_some()
                            && let Some(portal) = portal_for_shard(item_id)
                        {
                            let portal_ready = !portal.requires_all_shards
                                || players_now.iter().any(|(player_entity, _, _)| {
                                    inventories.get(*player_entity).is_some_and(|inventory| {
                                        inventory_holds_all_story_shards(inventory)
                                    })
                                });
                            if portal_ready
                                && common::realm_portals::portal_opens_playable_realm(portal)
                                && portal_state.open(portal.id)
                            {
                                emitters.emit(ChatEvent {
                                    msg: ChatType::Meta
                                        .into_msg(Content::Plain(portal_open_message(portal))),
                                    from_client: false,
                                });
                                outcome_bus.emit_now(Outcome::BossEvent {
                                    pos,
                                    kind: BossEventKind::PortalOpened {
                                        portal: portal.id.to_owned(),
                                        realm: portal.opens_realm.to_owned(),
                                    },
                                });
                            }
                        }
                    }
                    // The last dungeon floor's big chest opens when its boss
                    // dies, and drops depth-scaled chest loot at the chest.
                    if let Some(plan) = &dungeon_plan
                        && plan.big_chest_opens
                        && let Some(chest_pos) = plan.big_chest_pos
                    {
                        block_change.set(
                            chest_pos,
                            Block::air(SpriteKind::DungeonChest5).into_collected(),
                        );
                        outcome_bus.emit_now(Outcome::SpriteUnlocked { pos: chest_pos });
                        if let Some(delve_def) = common::delves::delve(plan.delve_id) {
                            let mut rng = rand::rng();
                            let reward = common::delves::roll_dungeon_chest(
                                delve_def,
                                plan.floor,
                                rng.random::<f32>(),
                                rng.random::<f32>(),
                            );
                            let mut entries: Vec<(&'static str, u32)> = reward.items;
                            if let Some(node) = reward.node_item {
                                entries.push(node);
                            }
                            if reward.coins > 0 {
                                entries.push((common::delves::DELVE_COIN_ITEM, reward.coins));
                            }
                            let center = Vec3::new(
                                chest_pos.x as f32 + 0.5,
                                chest_pos.y as f32 + 0.5,
                                chest_pos.z as f32 + 0.2,
                            );
                            let owner = players_now.first().map(|(_, uid, _)| *uid);
                            for (index, (item_id, amount)) in entries.into_iter().enumerate() {
                                let mut item = Item::new_from_asset_expect(item_id);
                                let _ = item.set_amount(amount.max(1));
                                let offset = Vec3::new(
                                    (index % 3) as f32 * 0.6 - 0.6,
                                    (index / 3) as f32 * 0.6,
                                    0.0,
                                );
                                emitters.emit(CreateItemDropEvent {
                                    pos: Pos(center + offset),
                                    vel: Vel(Vec3::zero()),
                                    ori: Ori::default(),
                                    item: PickupItem::new(item, *program_time, true),
                                    loot_owner: owner.map(|uid| {
                                        LootOwner::new(
                                            LootOwnerKind::Player(uid),
                                            false,
                                            ONWERSHIP_TIMEOUT_SLOW,
                                        )
                                    }),
                                });
                            }
                        }
                        emitters.emit(ChatEvent {
                            msg: ChatType::Meta.into_msg(Content::Plain(format!(
                                "The big chest of {} opens.",
                                def.name
                            ))),
                            from_client: false,
                        });
                    }
                    emitters.emit(ChatEvent {
                        msg: ChatType::Meta.into_msg(Content::WithFallback(
                            Box::new(Content::localized_with_args(
                                "hud-boss-defeated",
                                [("name", boss_name_content(def))],
                            )),
                            Box::new(Content::Plain(format!(
                                "{} has been defeated!",
                                def.name
                            ))),
                        )),
                        from_client: false,
                    });
                    outcome_bus.emit_now(Outcome::BossEvent {
                        pos,
                        kind: BossEventKind::Defeated {
                            name: def.name.to_owned(),
                        },
                    });
                }
                continue;
            }

            // Party size scales boss health and damage. Apply the new maximum
            // while keeping the same health percentage.
            let desired_scale = boss_party_scale(engagement_party_size(
                anchor,
                def.kind,
                &players_now,
                &groups,
            ));
            let scale_changed = manager
                .bosses
                .get(&uid)
                .is_some_and(|runtime| (runtime.party_scale - desired_scale).abs() > 0.001);
            if scale_changed {
                if let Some(mut health) = healths.get_mut(entity) {
                    let fraction = health.fraction();
                    let target_max = def.health * desired_scale;
                    let modifiers = StatsModifier {
                        add_mod: target_max - health.base_max(),
                        mult_mod: 1.0,
                    };
                    if let Some(new_max) = health.needs_maximum_update(modifiers) {
                        health.update_internal_integer_maximum(new_max);
                        health.set_fraction(fraction);
                    }
                }
                if let Some(runtime) = manager.bosses.get_mut(&uid) {
                    runtime.party_scale = desired_scale;
                }
                outcome_bus.emit_now(Outcome::BossEvent {
                    pos,
                    kind: BossEventKind::Scale {
                        name: def.name.to_owned(),
                        factor: desired_scale,
                    },
                });
            }

            let Some(health) = healths.get(entity) else {
                continue;
            };
            let health_fraction = health.fraction();
            let (fight_events, speed_multiplier, is_enraged) = {
                let Some(runtime) = manager.bosses.get_mut(&uid) else {
                    continue;
                };
                runtime.last_pos = pos;
                let fight_events = runtime.fight.observe_health(health_fraction, now, pos);
                (
                    fight_events,
                    runtime.fight.current_speed_multiplier(),
                    runtime.fight.enraged(),
                )
            };
            // Phase and enrage change speed and normal melee damage.
            if let Some(mut entity_stats) = stats.get_mut(entity) {
                entity_stats.move_speed_modifier = speed_multiplier;
                entity_stats.attack_damage_modifier = if is_enraged { 1.30 } else { 1.0 };
            }
            for event in fight_events {
                match event {
                    BossFightEvent::PhaseChanged {
                        phase, roar_sound, ..
                    } => {
                        let _ = roar_sound;
                        emitters.emit(ChatEvent {
                            msg: ChatType::Meta.into_msg(phase_change_content(def, phase)),
                            from_client: false,
                        });
                        outcome_bus.emit_now(Outcome::BossEvent {
                            pos,
                            kind: BossEventKind::PhaseChange {
                                name: def.name.to_owned(),
                                phase,
                            },
                        });
                    }
                    BossFightEvent::Enraged { roar_sound, .. } => {
                        let _ = roar_sound;
                        emitters.emit(ChatEvent {
                            msg: ChatType::Meta.into_msg(Content::WithFallback(
                                Box::new(Content::localized_with_args(
                                    "hud-boss-enraged",
                                    [("name", boss_name_content(def))],
                                )),
                                Box::new(Content::Plain(format!(
                                    "{} is enraged!",
                                    def.name
                                ))),
                            )),
                            from_client: false,
                        });
                        outcome_bus.emit_now(Outcome::BossEvent {
                            pos,
                            kind: BossEventKind::Enraged {
                                name: def.name.to_owned(),
                            },
                        });
                    }
                    _ => {},
                }
            }
            let Some(runtime) = manager.bosses.get_mut(&uid) else {
                continue;
            };

            let target = players_now
                .iter()
                .filter(|(_, _, player_pos)| {
                    player_pos.distance_squared(pos) <= 45.0 * 45.0
                })
                .min_by(|(_, _, a), (_, _, b)| {
                    a.distance_squared(pos)
                        .partial_cmp(&b.distance_squared(pos))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .copied();
            let Some((target_entity, _, target_pos)) = target else {
                // No player to chase: drop the target and hold the arena leash.
                if let Some(agent) = agent_writes.get_mut(entity) {
                    agent.target = None;
                }
                let leash = arena_leash_radius(def.kind) as f32;
                if (pos - runtime.anchor).xy().magnitude_squared() > leash * leash
                    && let Some(boss_pos) = positions.get_mut(entity)
                {
                    boss_pos.0 = runtime.anchor;
                    if let Some(vel) = velocities.get_mut(entity) {
                        vel.0 = Vec3::zero();
                    }
                }
                continue;
            };

            // Point the normal NPC AI at the nearest player so it chases and
            // uses its normal melee attacks.
            if let Some(agent) = agent_writes.get_mut(entity) {
                let needs_target = agent
                    .target
                    .as_ref()
                    .is_none_or(|target| target.target != target_entity || !target.aggro_on);
                if needs_target {
                    agent.target = Some(Target::new(
                        target_entity,
                        true,
                        now,
                        true,
                        Some(target_pos),
                    ));
                }
            }

            // Add waves: 2 to 4 realm mobs at 75% and 50% health. No adds
            // are called once the boss is at or below 20% health.
            let health_fraction = healths
                .get(entity)
                .map_or(0.0, |health| health.fraction());
            if let Some((wave, count)) =
                boss_add_wave_due(health_fraction, &runtime.adds_called, boss_idx)
            {
                runtime.adds_called[wave] = true;
                if let Some(realm) = realm_def(def.realm) {
                    let mut rng = rand::rng();
                    for i in 0..count {
                        let mob = &realm.mobs[(boss_idx + wave * 3 + i) % realm.mobs.len()];
                        let angle = std::f32::consts::TAU * (i as f32 / count as f32);
                        let spawn = pos
                            + Vec3::new(angle.cos() * 6.0, angle.sin() * 6.0, 0.5);
                        let mut entity_info = common::generation::EntityInfo::at(spawn)
                            .with_asset_expect(mob.entity_config, &mut rng, None);
                        entity_info.name = Some(realm_mob_name_content(mob));
                        if let SpawnEntityData::Npc(data) =
                            SpawnEntityData::from_entity_info(entity_info)
                        {
                            let (npc, npc_pos) = data.to_npc_builder();
                            npc_bus.emit_now(CreateNpcEvent {
                                pos: npc_pos,
                                ori: Ori::default(),
                                npc,
                            });
                        }
                    }
                    emitters.emit(ChatEvent {
                        msg: ChatType::Meta.into_msg(Content::Plain(format!(
                            "{} calls {} realm adds!",
                            def.name, count
                        ))),
                        from_client: false,
                    });
                }
            }

            let party_scale = runtime.party_scale.max(1.0);
            let boss_uid = *uids.get(entity).unwrap_or(&uid);
            let by = Some(DamageContributor::Solo(boss_uid));

            let hit = |target: EcsEntity, amount: f32, emitters: &mut Emitters<'_>| {
                EmitExt::<HealthChangeEvent>::emit(emitters, HealthChangeEvent {
                    entity: target,
                    change: HealthChange {
                        amount: -amount,
                        by,
                        cause: Some(DamageSource::Other),
                        time: Time(now),
                        precise: false,
                        instance: rand::random(),
                    },
                });
            };

            // Advance the multi-phase fight: resolve a landed telegraphed hit
            // or start the next wind-up by range and phase.
            let target_positions: Vec<Vec3<f32>> =
                players_now.iter().map(|(_, _, p)| *p).collect();
            let mut line_of_sight = |from: Vec3<f32>, to: Vec3<f32>| -> bool {
                let (distance, hit) = terrain
                    .ray(from, to)
                    .until(|block: &common::terrain::Block| block.is_solid())
                    .cast();
                match hit {
                    Ok(Some(_)) => distance >= from.distance(to) - 1.0,
                    _ => true,
                }
            };
            let fight_events =
                runtime
                    .fight
                    .tick(now, pos, &target_positions, &mut line_of_sight);
            for event in fight_events {
                match event {
                    BossFightEvent::Telegraph {
                        name,
                        sound,
                        marker_visual,
                        marker_shape,
                        origin,
                        marker,
                        marker_end,
                        volley_points,
                        radius,
                        windup_secs,
                        land_at,
                        ..
                    } => {
                        let _ = (marker_visual, windup_secs, land_at);
                        // Visible ground warning(s) first, then the sound, so
                        // the player can read and hear the wind-up.
                        if !volley_points.is_empty() {
                            for point in volley_points {
                                outcome_bus.emit_now(Outcome::FirePillarIndicator {
                                    pos: point,
                                    radius,
                                });
                            }
                        } else if matches!(marker_shape, BossMarkerShape::Lane) {
                            outcome_bus.emit_now(Outcome::FirePillarIndicator {
                                pos: (origin + marker) * 0.5,
                                radius,
                            });
                            outcome_bus.emit_now(Outcome::FirePillarIndicator {
                                pos: marker_end,
                                radius,
                            });
                        } else {
                            outcome_bus.emit_now(Outcome::FirePillarIndicator {
                                pos: marker,
                                radius,
                            });
                        }
                        outcome_bus.emit_now(Outcome::RealmSpecialWindup {
                            pos,
                            name: format!("{}: {}", def.name, name),
                            sound,
                        });
                    }
                    BossFightEvent::AttackLanded {
                        kind,
                        name,
                        marker,
                        marker_end,
                        radius,
                        damage_multiplier,
                        shockwave,
                        hit_players,
                        blocked_players,
                        dodged,
                    } => {
                        let _ = (kind, name, marker_end, radius, blocked_players, dodged);
                        let amount = def.damage * damage_multiplier * party_scale;
                        for index in hit_players {
                            if let Some((player_entity, _, _)) = players_now.get(index) {
                                hit(*player_entity, amount, &mut emitters);
                            }
                        }
                        if shockwave {
                            outcome_bus.emit_now(Outcome::GroundSlam { pos: marker });
                        }
                    }
                    _ => {},
                }
            }

            // Realm arena hazard: one hazard for each boss. It pulses in a
            // circle and hurts both the players and the boss inside it.
            if let Some(hazard) = arena_hazard_for_boss(def.id)
                && arena_hazard_pulse_due(now, runtime.hazard_next)
            {
                runtime.hazard_next = now + hazard.tick_secs;
                let hazard_pos = arena_hazard_pos(hazard, runtime.anchor);
                if boss_attack_has_ground_mark(BossAttack::GroundSlam) {
                    outcome_bus.emit_now(Outcome::FirePillarIndicator {
                        pos: hazard_pos,
                        radius: hazard.radius,
                    });
                }
                for (player_entity, _, player_pos) in &players_now {
                    if arena_hazard_inside(hazard, runtime.anchor, *player_pos) {
                        hit(*player_entity, hazard.damage_per_tick, &mut emitters);
                    }
                }
                if arena_hazard_inside(hazard, runtime.anchor, pos) {
                    let boss_hazard_damage = def.health * 0.012 + hazard.damage_per_tick;
                    hit(entity, boss_hazard_damage, &mut emitters);
                }
            }

        }

        // Native realm hazards: heat, freeze, drown, or shock damage over time
        // while a player stays inside the realm biome.
        for realm in REALMS {
            let Some(hazard) = realm.hazard.as_ref() else {
                continue;
            };
            if realm.biome_radius <= 0 {
                continue;
            }
            let cx = realm.center[0] as f32;
            let cy = realm.center[1] as f32;
            let radius = realm.biome_radius as f32;
            let radius_sq = radius * radius;
            for (player_entity, player_uid, player_pos) in &players_now {
                let dx = player_pos.x - cx;
                let dy = player_pos.y - cy;
                if dx * dx + dy * dy <= radius_sq {
                    // Prepared players avoid the hazard: carry the ward item,
                    // or stand in the realm shelter or near a realm gate.
                    let warded = inventories.get(*player_entity).is_some_and(|inventory| {
                        inventory.slots_with_id().any(|(_, slot)| {
                            slot.as_ref().is_some_and(|item| {
                                item.item_definition_id().itemdef_id() == Some(hazard.ward_item)
                            })
                        })
                    });
                    let sheltered = hazard_sheltered(hazard, player_pos.xy())
                        || REALM_PORTALS.iter().any(|portal| {
                            portal.realm == realm.name
                                && Vec3::new(
                                    portal.frame_pos[0] as f32,
                                    portal.frame_pos[1] as f32,
                                    0.0,
                                )
                                .xy()
                                .distance_squared(player_pos.xy())
                                    <= hazard.shelter_radius * hazard.shelter_radius
                        });
                    if warded || sheltered {
                        manager.hazard_next.remove(player_uid);
                        continue;
                    }
                    let ready = manager
                        .hazard_next
                        .get(player_uid)
                        .copied()
                        .is_none_or(|next| now >= next);
                    if ready {
                        manager
                            .hazard_next
                            .insert(*player_uid, now + hazard.tick_secs);
                        EmitExt::<HealthChangeEvent>::emit(
                            &mut emitters,
                            HealthChangeEvent {
                                entity: *player_entity,
                                change: HealthChange {
                                    amount: -hazard.damage_per_tick,
                                    by: None,
                                    cause: Some(DamageSource::Other),
                                    time: Time(now),
                                    precise: false,
                                    instance: rand::random(),
                                },
                            },
                        );
                    }
                } else {
                    manager.hazard_next.remove(player_uid);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{
        bosses::{REALM_PORTALS, final_gate_portal, real_portal, story_shard_items},
        comp::Item,
    };

    fn temp_path(tag: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-temp");
        let _ = fs::create_dir_all(&dir);
        dir.join(format!(
            "amalgam_realm_portals_{}_{}.json",
            tag,
            std::process::id()
        ))
    }

    fn playable_test_portal(shard: &'static str) -> RealmPortalDef {
        RealmPortalDef {
            id: "test_hearthwake_gate",
            name: "Test Hearthwake Gate",
            realm: "Hearthwake Reach",
            frame_pos: [0, 0],
            target_pos: [0, 0],
            requires_shard: shard,
            requires_all_shards: false,
            opens_realm: "Hearthwake Reach",
        }
    }

    #[test]
    fn shard_turn_in_opens_gate_saves_and_survives_reload() {
        let path = temp_path("turn_in");
        let _ = fs::remove_file(&path);
        let portal = playable_test_portal("common.items.boss_drops.realm_shard_ember");
        let shard = portal.requires_shard;
        let mut inv = Inventory::with_empty();
        inv.push(Item::new_from_asset_expect(shard))
            .expect("shard fits");
        let mut state = RealmPortalState::load_from(path.clone());
        assert!(!state.is_open(portal.id));
        assert_eq!(turn_in_shard(&portal, &mut inv, &mut state), PortalTurnIn::Opened);
        assert!(state.is_open(portal.id));
        assert!(
            inv.slots_with_id()
                .all(|(_, slot)| slot.as_ref().is_none_or(|i| i.item_definition_id().itemdef_id()
                    != Some(shard)))
        );
        assert_eq!(
            turn_in_shard(&portal, &mut inv, &mut state),
            PortalTurnIn::AlreadyOpen
        );

        // Reload from the same save file: the portal is still open.
        let reloaded = RealmPortalState::load_from(path.clone());
        assert!(reloaded.is_open(portal.id));
        assert_eq!(reloaded.file_path(), path.as_path());

        // Another portal starts closed in the same save.
        let next = real_portal("cinder_gate").expect("cinder gate row");
        assert!(!reloaded.is_open(next.id));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn locked_gate_without_shard_keeps_state_and_inventory() {
        let path = temp_path("missing");
        let _ = fs::remove_file(&path);
        let portal = playable_test_portal("common.items.boss_drops.realm_shard_ember");
        let mut inv = Inventory::with_empty();
        let before = inv.slots_with_id().count();
        let mut state = RealmPortalState::load_from(path.clone());
        assert_eq!(
            turn_in_shard(&portal, &mut inv, &mut state),
            PortalTurnIn::MissingShard
        );
        assert!(!state.is_open(portal.id));
        assert_eq!(inv.slots_with_id().count(), before);
        // Fixed gates to unfinished realms stay locked, shard or not.
        let locked = real_portal("cinder_gate").expect("cinder gate row");
        let shard = locked.requires_shard;
        inv.push(Item::new_from_asset_expect(shard)).expect("shard fits");
        let before = inv.slots_with_id().count();
        assert_eq!(
            turn_in_shard(locked, &mut inv, &mut state),
            PortalTurnIn::Locked
        );
        assert!(!state.is_open(locked.id));
        assert_eq!(inv.slots_with_id().count(), before);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn final_gate_stays_coming_soon_with_all_ten_story_shards() {
        let path = temp_path("final_gate");
        let _ = fs::remove_file(&path);
        let portal = final_gate_portal().expect("final gate row");
        let shards = story_shard_items();
        assert_eq!(shards.len(), 10);
        let mut inv = Inventory::with_empty();
        let mut state = RealmPortalState::load_from(path.clone());
        for shard in shards {
            inv.push(Item::new_from_asset_expect(shard))
                .expect("shard fits");
        }
        assert_eq!(
            turn_in_shard(portal, &mut inv, &mut state),
            PortalTurnIn::Locked
        );
        assert!(!state.is_open(portal.id));
        inv.push(Item::new_from_asset_expect(shards[9]))
            .expect("last shard fits");
        assert_eq!(turn_in_shard(portal, &mut inv, &mut state), PortalTurnIn::Opened);
        assert!(state.is_open(portal.id));
        assert_eq!(
            inv.slots_with_id()
                .filter(|(_, slot)| slot.is_some())
                .count(),
            10
        );
        assert_eq!(
            turn_in_shard(portal, &mut inv, &mut state),
            PortalTurnIn::AlreadyOpen
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn portal_frames_are_matched_by_fixed_position() {
        for portal in REALM_PORTALS {
            let pos = Vec3::new(portal.frame_pos[0] as f32 + 0.5, portal.frame_pos[1] as f32 + 0.5, 10.0);
            assert_eq!(portal_at_pos(pos).map(|p| p.id), Some(portal.id));
        }
        assert!(portal_at_pos(Vec3::new(-5000.0, -5000.0, 0.0)).is_none());
    }
}
