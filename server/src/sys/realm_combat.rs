//! Server rules for realm mob combat: group calls, ranged keep-away, elite and
//! rare special attacks, damage type math, weapon effects and hit feedback.

use common::{
    combat::DamageContributor,
    comp::{
        Agent, Buffs, Controller, Health, HealthChange, Inventory, Mass, Player, Pos, Stats, Vel,
        agent::Target,
        buff::{Buff, BuffData, BuffKind, BuffSource, DestInfo},
        inventory::item::ItemDesc,
    },
    event::{BuffEvent, EmitExt, EventBus, HealthChangeEvent, KnockbackEvent},
    event_emitters,
    outcome::Outcome,
    realm_combat::{
        CombatVitals, GROUP_CALL_CHANCE, GROUP_CALL_RADIUS, apply_weapon_effect,
        damage_multiplier, mob_element_profile, nearby_allies, ranged_move_decision,
        ranged_tactic_for, realm_mob_by_content, special_attack_for, weapon_damage_type,
        weapon_effect, weapon_hit_sound, weapon_knockback,
        RangedMove,
    },
    realm_content::{REALM_WEAPONS, RealmMobRank, RealmWeaponDef, realm_mob_rank},
    resources::{Secs, Time},
    uid::{IdMaps, Uid},
};
use common_ecs::{Job, Origin, Phase, System};
use hashbrown::{HashMap, HashSet};
use rand::RngExt;
use specs::{
    Entities, Entity as EcsEntity, Join, Read, ReadStorage, Write, WriteStorage,
};
use std::collections::VecDeque;
use vek::{Vec2, Vec3};

#[derive(Default)]
pub struct RealmCombatRuntime {
    special_ready: HashMap<Uid, f64>,
    windups: VecDeque<SpecialWindup>,
    processed_hits: HashSet<(Uid, u64)>,
    processed_group_hits: HashSet<(Uid, u64)>,
}

struct SpecialWindup {
    caster: Uid,
    pos: Vec3<f32>,
    land_at: f64,
    radius: f32,
    damage: f32,
    name: String,
}

event_emitters! {
    struct Events[Emitters] {
        health: HealthChangeEvent,
        buff: BuffEvent,
        knockback: KnockbackEvent,
    }
}

fn controller_for_attack(
    controller: &mut Controller,
    pos: Vec3<f32>,
    target_pos: Vec3<f32>,
    decision: RangedMove,
    speed: f32,
) {
    let delta = target_pos - pos;
    let dir_xy = delta.xy().try_normalized().unwrap_or(Vec2::zero());
    match decision {
        RangedMove::Retreat => {
            controller.inputs.move_dir = -dir_xy * speed;
            controller.inputs.look_dir =
                common::util::Dir::from_unnormalized(delta).unwrap_or_default();
        },
        RangedMove::Advance => {
            controller.inputs.move_dir = dir_xy * speed.min(0.8);
            controller.inputs.look_dir =
                common::util::Dir::from_unnormalized(delta).unwrap_or_default();
        },
        RangedMove::HoldAndShoot => {
            controller.inputs.move_dir = Vec2::zero();
            controller.inputs.look_dir =
                common::util::Dir::from_unnormalized(delta).unwrap_or_default();
        },
    }
}

fn realm_weapon_for_inventory(inv: &Inventory) -> Option<&'static RealmWeaponDef> {
    let item = inv
        .equipped(common::comp::inventory::slot::EquipSlot::ActiveMainhand)
        .or_else(|| inv.equipped(common::comp::inventory::slot::EquipSlot::ActiveOffhand))?;
    let item_def_id = item.item_definition_id();
    let id = item_def_id.itemdef_id();
    if let Some(weapon) = id.and_then(|id| REALM_WEAPONS.iter().find(|weapon| weapon.id == id)) {
        return Some(weapon);
    }
    if let common::comp::item::ItemKind::Tool(tool) = &*item.kind() {
        return REALM_WEAPONS.iter().find(|weapon| weapon.kind == tool.kind);
    }
    None
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Events<'a>,
        Read<'a, Time>,
        Read<'a, EventBus<Outcome>>,
        Read<'a, IdMaps>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Stats>,
        ReadStorage<'a, Health>,
        ReadStorage<'a, Inventory>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Mass>,
        WriteStorage<'a, Agent>,
        WriteStorage<'a, Controller>,
        WriteStorage<'a, Buffs>,
        WriteStorage<'a, Vel>,
        Write<'a, RealmCombatRuntime>,
    );

    const NAME: &'static str = "realm_combat";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            events,
            time,
            outcome_bus,
            id_maps,
            uids,
            positions,
            stats,
            healths,
            inventories,
            players,
            masses,
            mut agents,
            mut controllers,
            mut buffs_storage,
            _velocities,
            mut runtime,
        ): Self::SystemData,
    ) {
        let now = time.0;
        let mut emitters = events.get_emitters();
        let mut rng = rand::rng();

        // Index realm mobs and player targets once per tick.
        let realm_entities: Vec<(EcsEntity, Uid, common::bosses::RealmMobDef, Vec3<f32>)> = (
            &entities,
            &uids,
            &positions,
            &stats,
        )
            .join()
            .filter_map(|(entity, uid, pos, stats)| {
                realm_mob_by_content(&stats.name).map(|mob| (entity, *uid, *mob, pos.0))
            })
            .collect();
        let positions_by_entity: HashMap<EcsEntity, Vec3<f32>> = (&entities, &positions)
            .join()
            .map(|(entity, pos)| (entity, pos.0))
            .collect();
        let uid_by_entity: HashMap<EcsEntity, Uid> = (&entities, &uids)
            .join()
            .map(|(entity, uid)| (entity, *uid))
            .collect();

        // Ranged keep-away and stop-to-shoot.
        for (entity, _, mob, mob_pos) in &realm_entities {
            let Some(tactic) = ranged_tactic_for(mob) else {
                continue;
            };
            let Some(agent) = agents.get(*entity) else {
                continue;
            };
            let Some(target_entity) = agent.target.as_ref().map(|target| target.target) else {
                continue;
            };
            let Some(target_pos) = positions_by_entity.get(&target_entity).copied() else {
                continue;
            };
            let distance = mob_pos.distance(target_pos);
            let decision = ranged_move_decision(tactic, distance);
            if let Some(controller) = controllers.get_mut(*entity) {
                controller_for_attack(controller, *mob_pos, target_pos, decision, tactic.retreat_speed);
            }
        }

        // Group call: when a realm mob is damaged, nearby realm mobs join in.
        let group_positions: Vec<Vec3<f32>> =
            realm_entities.iter().map(|(_, _, _, pos)| *pos).collect();
        let mut calls: Vec<(usize, EcsEntity)> = Vec::new();
        for (index, (entity, uid, _, pos)) in realm_entities.iter().enumerate() {
            let Some(health) = healths.get(*entity) else {
                continue;
            };
            let change = health.last_change;
            if change.amount >= -0.1 || now - change.time.0 > 0.6 {
                continue;
            }
            let Some(by) = change.damage_by() else {
                continue;
            };
            if !runtime.processed_group_hits.insert((*uid, change.instance)) {
                continue;
            }
            let Some(attacker) = id_maps.uid_entity(by.uid()) else {
                continue;
            };
            let roll: f32 = rng.random();
            let mut allies = if roll < GROUP_CALL_CHANCE {
                nearby_allies(index, &group_positions, GROUP_CALL_RADIUS)
            } else {
                Vec::new()
            };
            allies.truncate(3);
            for ally in allies {
                if let Some(agent) = agents.get_mut(realm_entities[ally].0) {
                    agent.target = Some(Target::new(
                        attacker,
                        true,
                        now,
                        true,
                        positions_by_entity.get(&attacker).copied(),
                    ));
                    agent.awareness.set_maximally_aware();
                }
                calls.push((ally, attacker));
            }
            let _ = pos;
        }
        let _ = calls;

        // Player hit feedback, weakness math, weapon effect and knockback.
        for (entity, target_uid, mob, mob_pos) in &realm_entities {
            let Some(health) = healths.get(*entity) else {
                continue;
            };
            let change = health.last_change;
            if change.amount >= -0.1 || now - change.time.0 > 0.6 {
                continue;
            }
            let Some(by) = change.damage_by() else {
                continue;
            };
            let Some(attacker) = id_maps.uid_entity(by.uid()) else {
                continue;
            };
            let Some(attacker_uid) = uid_by_entity.get(&attacker).copied() else {
                continue;
            };
            let Some(inventory) = inventories.get(attacker) else {
                continue;
            };
            let Some(weapon) = realm_weapon_for_inventory(inventory) else {
                continue;
            };
            if !runtime.processed_hits.insert((*target_uid, change.instance)) {
                continue;
            }
            let base = -change.amount;
            let profile = mob_element_profile(mob);
            let mult = damage_multiplier(weapon_damage_type(weapon), profile);
            if (mult - 1.0).abs() > 0.01 && base > 0.0 {
                EmitExt::<HealthChangeEvent>::emit(
                    &mut emitters,
                    HealthChangeEvent {
                        entity: *entity,
                        change: HealthChange {
                            amount: -(base * (mult - 1.0)),
                            by: Some(DamageContributor::Solo(attacker_uid)),
                            cause: Some(common::DamageSource::Other),
                            time: Time(now),
                            precise: false,
                            instance: rng.random(),
                        },
                    },
                );
            }
            let effect = weapon_effect(weapon);
            let mut vitals = CombatVitals::default();
            apply_weapon_effect(effect, &mut vitals);
            let (buff_kind, strength, duration) = match effect {
                common::realm_combat::WeaponEffect::Bleed => (BuffKind::Bleeding, 1.0, 4.0),
                common::realm_combat::WeaponEffect::Burn => (BuffKind::Burning, 1.0, 4.0),
                common::realm_combat::WeaponEffect::Slow => (BuffKind::Crippled, 0.8, 3.0),
                common::realm_combat::WeaponEffect::Stagger => (BuffKind::Parried, 1.0, 2.0),
            };
            if let Some(mut target_buffs) = buffs_storage.get_mut(*entity) {
                let buff = Buff::new(
                    buff_kind,
                    BuffData::new(strength, Some(Secs(duration))),
                    Vec::new(),
                    BuffSource::Character {
                        by: attacker_uid,
                        tool_kind: Some(weapon.kind),
                    },
                    Time(now),
                    DestInfo {
                        stats: stats.get(*entity),
                        mass: masses.get(*entity),
                    },
                    None,
                    Some(*target_uid),
                );
                target_buffs.insert(buff, Time(now));
            }
            if let Some(attacker_pos) = positions_by_entity.get(&attacker).copied() {
                EmitExt::<KnockbackEvent>::emit(
                    &mut emitters,
                    KnockbackEvent {
                        entity: *entity,
                        impulse: weapon_knockback(weapon, *mob_pos - attacker_pos) * 6.0,
                    },
                );
            }
            outcome_bus.emit_now(Outcome::HitFeedback {
                pos: *mob_pos,
                target: *target_uid,
                sound: weapon_hit_sound(weapon).to_owned(),
                effect: Some(effect.label().to_owned()),
            });
        }

        // Elite and rare special attacks: clear wind up, sound, short cooldown.
        for (entity, caster_uid, mob, mob_pos) in &realm_entities {
            let rank = realm_mob_rank(mob);
            if matches!(rank, RealmMobRank::Normal) {
                continue;
            }
            let Some(special) = special_attack_for(mob) else {
                continue;
            };
            let Some(agent) = agents.get(*entity) else {
                continue;
            };
            let Some(target_entity) = agent.target.as_ref().map(|target| target.target) else {
                continue;
            };
            let Some(target_pos) = positions_by_entity.get(&target_entity).copied() else {
                continue;
            };
            if mob_pos.distance(target_pos) > special.radius + 8.0 {
                continue;
            }
            if runtime.windups.iter().any(|windup| windup.caster == *caster_uid) {
                continue;
            }
            if runtime.special_ready.get(caster_uid).copied().unwrap_or(f64::NEG_INFINITY) > now {
                continue;
            }
            let land_at = now + special.wind_up_secs as f64;
            runtime
                .special_ready
                .insert(*caster_uid, land_at + special.cooldown_secs as f64);
            runtime.windups.push_back(SpecialWindup {
                caster: *caster_uid,
                pos: *mob_pos,
                land_at,
                radius: special.radius,
                damage: (10.0 + mob.level as f32 * 0.4) * special.damage_mult,
                name: special.name.to_owned(),
            });
            outcome_bus.emit_now(Outcome::RealmSpecialWindup {
                pos: *mob_pos,
                name: special.name.to_owned(),
                sound: special.sound.to_owned(),
            });
            if let Some(controller) = controllers.get_mut(*entity) {
                controller.inputs.move_dir = Vec2::zero();
            }
        }
        let mut landed = Vec::new();
        while runtime.windups.front().is_some_and(|windup| windup.land_at <= now) {
            landed.push(runtime.windups.pop_front().unwrap());
        }
        for windup in landed {
            for (player_entity, player_uid, player_pos) in
                (&entities, &uids, &positions, &players)
                    .join()
                    .filter_map(|(entity, uid, pos, _)| Some((entity, *uid, pos.0)))
            {
                if player_pos.distance(windup.pos) <= windup.radius {
                    EmitExt::<HealthChangeEvent>::emit(
                        &mut emitters,
                        HealthChangeEvent {
                            entity: player_entity,
                            change: HealthChange {
                                amount: -windup.damage,
                                by: uid_by_entity
                                    .iter()
                                    .find(|(_, uid)| **uid == windup.caster)
                                    .map(|(_, uid)| DamageContributor::Solo(*uid)),
                                cause: Some(common::DamageSource::Other),
                                time: Time(now),
                                precise: false,
                                instance: rng.random(),
                            },
                        },
                    );
                    EmitExt::<KnockbackEvent>::emit(
                        &mut emitters,
                        KnockbackEvent {
                            entity: player_entity,
                            impulse: (player_pos - windup.pos).try_normalized().unwrap_or(Vec3::zero())
                                * 6.0,
                        },
                    );
                    outcome_bus.emit_now(Outcome::HitFeedback {
                        pos: player_pos,
                        target: player_uid,
                        sound: "hit_blunt".to_owned(),
                        effect: None,
                    });
                }
            }
            outcome_bus.emit_now(Outcome::RealmSpecialHit {
                pos: windup.pos,
                name: windup.name,
            });
        }

        // Keep the processed set bounded.
        if runtime.processed_hits.len() > 4096 {
            runtime.processed_hits.clear();
        }
        if runtime.processed_group_hits.len() > 4096 {
            runtime.processed_group_hits.clear();
        }
    }
}

