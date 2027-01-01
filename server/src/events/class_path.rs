//! Handles class skill casts, rank unlocks and cast-key assignment.

use crate::client::Client;
use common::{
    class_path::{
        CLASS_SKILL_SLOTS, ClassPath, SkillDef, SkillEffect,
    },
    combat::{DamageContributor, DamageSource},
    comp::{
        Alignment, Buff, BuffData, BuffKind, BuffSource, Buffs, CharacterCreation, ChatType,
        Content, Energy, Group, Health, HealthChange, Mass, Pos, Race, Stats,
        buff::DestInfo,
        item::Reagent,
    },
    event::{
        AssignClassSkillEvent, CastClassSkillEvent, EventBus, PickClassEvent, UnlockClassSkillEvent,
    },
    outcome::Outcome,
    resources::{Secs, Time},
    uid::Uid,
};
use common_net::msg::ServerGeneral;
use specs::{
    DispatcherBuilder, Entities, Entity, Join, Read, ReadStorage, WriteStorage,
};

use super::{ServerEvent, event_dispatch};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<CastClassSkillEvent>(builder, &[]);
    event_dispatch::<PickClassEvent>(builder, &[]);
    event_dispatch::<UnlockClassSkillEvent>(builder, &[]);
    event_dispatch::<AssignClassSkillEvent>(builder, &[]);
}

fn send_msg(clients: &ReadStorage<'_, Client>, entity: Entity, msg: String) {
    if let Some(client) = clients.get(entity) {
        client.send_fallible(ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(msg),
        ));
    }
}

fn slot_key_name(slot: usize) -> &'static str {
    match slot {
        0 => "Z",
        1 => "X",
        _ => "C",
    }
}

impl ServerEvent for CastClassSkillEvent {
    type SystemData<'a> = (
        Entities<'a>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Alignment>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Group>,
        ReadStorage<'a, Stats>,
        ReadStorage<'a, Mass>,
        WriteStorage<'a, ClassPath>,
        WriteStorage<'a, Energy>,
        WriteStorage<'a, Health>,
        WriteStorage<'a, Buffs>,
        ReadStorage<'a, Client>,
        Read<'a, Time>,
        Read<'a, EventBus<Outcome>>,
    );

    fn handle(events: impl ExactSizeIterator<Item = Self>, data: Self::SystemData<'_>) {
        let (
            entities,
            positions,
            alignments,
            uids,
            groups,
            stats,
            masses,
            mut class_paths,
            mut energies,
            mut healths,
            mut buffs_all,
            clients,
            time,
            outcomes,
        ) = data;
        let now = time.0;
        let mut outcome_emitter = outcomes.emitter();

        for CastClassSkillEvent { entity, slot } in events {
            let slot = slot as usize;
            if slot >= CLASS_SKILL_SLOTS {
                continue;
            }

            enum Check {
                Ready {
                    skill: &'static SkillDef,
                    rank: u8,
                },
                Reject(String),
            }

            let check = {
                let Some(class_path) = class_paths.get(entity) else {
                    send_msg(
                        &clients,
                        entity,
                        "Pick a class path first with /class warrior, ranger, mage or rogue."
                            .to_string(),
                    );
                    continue;
                };
                let Some(def) = class_path.def() else {
                    send_msg(
                        &clients,
                        entity,
                        "Pick a class path first with /class warrior, ranger, mage or rogue."
                            .to_string(),
                    );
                    continue;
                };
                let Some((skill, rank)) = class_path.slot_skill(slot) else {
                    send_msg(
                        &clients,
                        entity,
                        format!(
                            "No skill assigned to key {}. Open the class skill tree (U) and unlock or assign an active skill.",
                            slot_key_name(slot)
                        ),
                    );
                    continue;
                };
                if !class_path.is_slot_ready(slot, now) {
                    Check::Reject(format!(
                        "{} on key {} is on cooldown for {:.1}s.",
                        skill.name,
                        slot_key_name(slot),
                        class_path.remaining_cooldown(slot, now)
                    ))
                } else {
                    let current = energies.get(entity).map(|e| e.current()).unwrap_or(0.0);
                    if current + Energy::ENERGY_EPSILON < skill.cost {
                        Check::Reject(format!(
                            "Not enough energy for {}: need {:.0}, have {:.0}.",
                            skill.name, skill.cost, current
                        ))
                    } else {
                        let _ = def;
                        Check::Ready { skill, rank }
                    }
                }
            };

            match check {
                Check::Reject(msg) => send_msg(&clients, entity, msg),
                Check::Ready { skill, rank } => {
                    if let Some(mut energy) = energies.get_mut(entity) {
                        energy.change_by(-skill.cost);
                    }
                    if let Some(mut class_path) = class_paths.get_mut(entity) {
                        class_path.set_cooldown(slot, now, skill.cooldown);
                    }
                    apply_skill(
                        entity,
                        skill,
                        rank,
                        &entities,
                        &positions,
                        &alignments,
                        &uids,
                        &groups,
                        &stats,
                        &masses,
                        &mut healths,
                        &mut buffs_all,
                        *time,
                    );
                    if let Some(pos) = positions.get(entity).map(|p| p.0) {
                        let (reagent, is_attack) = match &skill.effect {
                            SkillEffect::Damage { .. } => (Some(Reagent::Red), true),
                            SkillEffect::Spell { .. } => (Some(Reagent::Purple), true),
                            SkillEffect::Healing { .. } => (Some(Reagent::Green), false),
                            SkillEffect::Defence { .. } => (Some(Reagent::Blue), false),
                            SkillEffect::Speed { .. } => (Some(Reagent::Blue), false),
                        };
                        outcome_emitter.emit(Outcome::Explosion {
                            pos,
                            power: 1.0,
                            radius: 1.5,
                            is_attack,
                            reagent,
                        });
                    }
                },
            }
        }
    }
}

impl ServerEvent for PickClassEvent {
    type SystemData<'a> = (
        WriteStorage<'a, ClassPath>,
        ReadStorage<'a, Race>,
        ReadStorage<'a, CharacterCreation>,
        WriteStorage<'a, Stats>,
        ReadStorage<'a, Client>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (mut class_paths, races, creations, mut stats, clients): Self::SystemData<'_>,
    ) {
        let default_creation = CharacterCreation::default();
        for PickClassEvent { entity, path_id } in events {
            let Some(def) = common::class_path::path_def(&path_id) else {
                send_msg(&clients, entity, format!("Unknown class path '{path_id}'."));
                continue;
            };
            let Some(mut class_path) = class_paths.get_mut(entity) else {
                continue;
            };
            if class_path.path.is_some() {
                send_msg(
                    &clients,
                    entity,
                    "You already have a class path. Visit a class shrine (magical seal) to change it."
                        .to_string(),
                );
                continue;
            }
            let race = races.get(entity);
            let creation = creations.get(entity).unwrap_or(&default_creation);
            let old_mods = common::character_creation::saved_passive_modifiers(
                race.and_then(Race::race_id),
                &class_path,
                creation,
            );
            *class_path = ClassPath::new(def.id.clone());
            let new_mods = common::character_creation::saved_passive_modifiers(
                race.and_then(Race::race_id),
                &class_path,
                creation,
            );
            if let Some(mut stat) = stats.get_mut(entity) {
                common::character_creation::apply_passive_change_to_stats(
                    &mut stat, old_mods, new_mods,
                );
            }
            let active = def
                .first_active()
                .map(|s| format!(" Your opening skill {} is on key Z.", s.name))
                .unwrap_or_default();
            send_msg(
                &clients,
                entity,
                format!(
                    "Class path set to {}: {}.{}",
                    def.name, def.description, active
                ),
            );
        }
    }
}

impl ServerEvent for UnlockClassSkillEvent {
    type SystemData<'a> = (
        WriteStorage<'a, ClassPath>,
        ReadStorage<'a, Race>,
        ReadStorage<'a, CharacterCreation>,
        WriteStorage<'a, Stats>,
        ReadStorage<'a, Client>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (mut class_paths, races, creations, mut stats, clients): Self::SystemData<'_>,
    ) {
        let default_creation = CharacterCreation::default();
        for UnlockClassSkillEvent { entity, skill_id } in events {
            let Some(mut class_path) = class_paths.get_mut(entity) else {
                continue;
            };
            let Some(def) = class_path.def() else {
                send_msg(
                    &clients,
                    entity,
                    "Pick a class path first with /class warrior, ranger, mage or rogue."
                        .to_string(),
                );
                continue;
            };
            let race_id = races.get(entity).and_then(Race::race_id).map(str::to_owned);
            let creation = creations.get(entity).unwrap_or(&default_creation).clone();
            let old_mods = common::character_creation::saved_passive_modifiers(
                race_id.as_deref(),
                &class_path,
                &creation,
            );
            let skill_name = def
                .skill(&skill_id)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| skill_id.clone());
            let max_rank = def.skill(&skill_id).map(|s| s.ranks).unwrap_or(0);
            let result = match class_path.unlock_skill(def, &skill_id) {
                Ok(rank) => {
                    let new_mods = common::character_creation::saved_passive_modifiers(
                        race_id.as_deref(),
                        &class_path,
                        &creation,
                    );
                    if let Some(mut stat) = stats.get_mut(entity) {
                        common::character_creation::apply_passive_change_to_stats(
                            &mut stat, old_mods, new_mods,
                        );
                    }
                    format!(
                        "Unlocked {} rank {}/{}. Class points left: {}.",
                        skill_name, rank, max_rank, class_path.points
                    )
                },
                Err(err) => format!("Cannot unlock {}: {}", skill_name, err),
            };
            send_msg(&clients, entity, result);
        }
    }
}

impl ServerEvent for AssignClassSkillEvent {
    type SystemData<'a> = (WriteStorage<'a, ClassPath>, ReadStorage<'a, Client>);

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (mut class_paths, clients): Self::SystemData<'_>,
    ) {
        for AssignClassSkillEvent {
            entity,
            slot,
            skill_id,
        } in events
        {
            let slot_idx = slot as usize;
            let Some(mut class_path) = class_paths.get_mut(entity) else {
                continue;
            };
            let Some(def) = class_path.def() else {
                continue;
            };
            let msg = match class_path.assign_slot(def, slot_idx, &skill_id) {
                Ok(()) => {
                    let name = def
                        .skill(&skill_id)
                        .map(|s| s.name.clone())
                        .unwrap_or_else(|| skill_id.clone());
                    format!("Assigned {} to key {}.", name, slot_key_name(slot_idx))
                },
                Err(err) => format!("Cannot assign skill: {err}"),
            };
            send_msg(&clients, entity, msg);
        }
    }
}

#[expect(clippy::too_many_arguments)]
fn apply_skill(
    caster: Entity,
    skill: &SkillDef,
    rank: u8,
    entities: &Entities<'_>,
    positions: &ReadStorage<'_, Pos>,
    alignments: &ReadStorage<'_, Alignment>,
    uids: &ReadStorage<'_, Uid>,
    groups: &ReadStorage<'_, Group>,
    stats: &ReadStorage<'_, Stats>,
    masses: &ReadStorage<'_, Mass>,
    healths: &mut WriteStorage<'_, Health>,
    buffs_all: &mut WriteStorage<'_, Buffs>,
    time: Time,
) {
    let amount = ClassPath::effective_amount(skill, rank);
    match &skill.effect {
        SkillEffect::Damage { radius, .. } | SkillEffect::Spell { radius, .. } => {
            let Some(caster_pos) = positions.get(caster).map(|p| p.0) else {
                return;
            };
            let Some(caster_alignment) = alignments.get(caster).copied() else {
                return;
            };
            let by = uids
                .get(caster)
                .map(|uid| DamageContributor::new(*uid, groups.get(caster).copied()));
            let targets: Vec<Entity> = (entities, positions, alignments, uids)
                .join()
                .filter(|(e, pos, alignment, _)| {
                    *e != caster
                        && pos.0.distance_squared(caster_pos) <= radius * radius
                        && caster_alignment.hostile_towards(**alignment)
                })
                .map(|(e, _, _, _)| e)
                .collect();
            let scale = stats
                .get(caster)
                .map(|s| s.attack_damage_modifier.max(0.1))
                .unwrap_or(1.0);
            for target in targets {
                if let Some(mut health) = healths.get_mut(target) {
                    health.change_by(HealthChange {
                        amount: -(amount * scale),
                        by,
                        cause: Some(DamageSource::Other),
                        time,
                        precise: false,
                        instance: rand::random(),
                    });
                }
            }
        },
        SkillEffect::Healing { .. } => {
            if let Some(mut health) = healths.get_mut(caster) {
                health.change_by(HealthChange {
                    amount,
                    by: None,
                    cause: None,
                    time,
                    precise: false,
                    instance: rand::random(),
                });
            }
        },
        SkillEffect::Speed { duration, .. } => {
            apply_buff(
                caster,
                BuffKind::Hastened,
                BuffData::new(amount, Some(Secs(*duration as f64))),
                stats,
                masses,
                buffs_all,
                time,
            );
        },
        SkillEffect::Defence { duration, .. } => {
            apply_buff(
                caster,
                BuffKind::ProtectingWard,
                BuffData::new(amount, Some(Secs(*duration as f64))),
                stats,
                masses,
                buffs_all,
                time,
            );
        },
    }
}

fn apply_buff(
    caster: Entity,
    kind: BuffKind,
    data: BuffData,
    stats: &ReadStorage<'_, Stats>,
    masses: &ReadStorage<'_, Mass>,
    buffs_all: &mut WriteStorage<'_, Buffs>,
    time: Time,
) {
    if let Some(mut buffs) = buffs_all.get_mut(caster) {
        let dest_info = DestInfo {
            stats: stats.get(caster),
            mass: masses.get(caster),
        };
        buffs.insert(
            Buff::new(
                kind,
                data,
                Vec::new(),
                BuffSource::Command,
                time,
                dest_info,
                None,
                None,
            ),
            time,
        );
    }
}
