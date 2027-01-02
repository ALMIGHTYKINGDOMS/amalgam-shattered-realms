//! Tick logic for the living-world NPC routine state machine.

use crate::data::{Data, actor::SimulationMode};
use common::{
    living::{RoutinePlace, npc_life_data},
    rtsim::ActorId,
};
use vek::Vec3;

/// Advance routines for every simulated NPC to `hour` and keep them walking to
/// the current activity place. Walking without pathfinding polish is enough.
pub fn tick_living(data: &mut Data, hour: f32) {
    let life = npc_life_data();
    let ids: Vec<ActorId> = data.actors.actors.keys().collect();
    for id in ids {
        let Some(actor) = data.actors.get(id) else {
            continue;
        };
        if !actor.is_present_and_alive() || !matches!(actor.mode, SimulationMode::Simulated) {
            continue;
        }
        let Some(npc) = actor.npc() else {
            continue;
        };
        let job_id = if npc.job_id.is_empty() {
            "farmer".to_string()
        } else {
            npc.job_id.clone()
        };
        let Some(routine) = life
            .routine_for_job(&job_id)
            .or_else(|| life.fallback_routine())
        else {
            continue;
        };
        let old_state = npc.routine;
        let mut new_state = old_state;
        routine.advance(hour, &mut new_state);

        let household = npc.household;
        let workplace = npc.workplace;
        let home_site = actor.home;
        let wpos = actor.wpos;

        let home_pos = household
            .and_then(|id| data.households.get(id))
            .map(|h| h.home_pos)
            .unwrap_or(wpos);
        let site_pos = || {
            home_site
                .and_then(|site| data.sites.get(site))
                .map(|site| Vec3::new(site.wpos.x as f32, site.wpos.y as f32, wpos.z))
                .unwrap_or(home_pos)
        };
        let target = match new_state.place {
            RoutinePlace::Home => home_pos,
            RoutinePlace::Work => workplace.unwrap_or(home_pos),
            RoutinePlace::Market | RoutinePlace::Tavern | RoutinePlace::TownHall
            | RoutinePlace::Shrine => site_pos(),
        };

        let changed = new_state != old_state;
        if let Some(actor) = data.actors.get_mut(id)
            && let Some(npc) = actor.npc_mut()
        {
            if changed {
                npc.routine = new_state;
            }
            let dist2 = (target.xy() - wpos.xy()).magnitude_squared();
            if dist2 > 4.0f32.powi(2) {
                npc.controller.do_goto(target, 0.4);
            } else if changed
                && matches!(
                    npc.controller.activity,
                    Some(common::rtsim::NpcActivity::Goto(_, _))
                )
            {
                npc.controller.activity = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{
        CURRENT_VERSION, Data, Nature, Sentiments,
        actor::{Actor, ActorLink, Job, MountId, Presence},
        household::SaleError,
        nature::Chunk,
    };
    use common::{
        comp,
        grid::Grid,
        living::{
            ADULT_AGE_DAYS, MemoryKind, RoutineActivity, Sex, npc_life_data,
        },
        rtsim::{NpcActivity, Personality, Profession, Role},
    };
    use serde::Serialize;
    use slotmap::DenseSlotMap;
    use vek::{Vec2, Vec3};

    fn empty_nature() -> Nature {
        Nature {
            chunks: Grid::new(Vec2::zero(), Chunk {
                res: Default::default(),
            }),
        }
    }

    fn test_data() -> Data {
        Data {
            version: CURRENT_VERSION,
            nature: empty_nature(),
            actors: Default::default(),
            sites: Default::default(),
            factions: Default::default(),
            reports: Default::default(),
            architect: Default::default(),
            quests: Default::default(),
            tick: 0,
            time_of_day: common::resources::TimeOfDay(0.0),
            should_purge: false,
            households: Default::default(),
            life_day: 0,
            kingdom_purse: 1000,
            airship_sim: Default::default(),
        }
    }

    fn humanoid(seed: u32) -> comp::Body {
        let mut rng = rand::rng();
        let species = comp::humanoid::ALL_SPECIES[(seed as usize) % comp::humanoid::ALL_SPECIES.len()];
        comp::Body::Humanoid(comp::humanoid::Body::random_with(&mut rng, &species))
    }

    fn test_actor(seed: u32, job_id: &str) -> Actor {
        let mut actor = Actor::new_npc(
            seed,
            Vec3::new(10.0, 20.0, 3.0),
            humanoid(seed),
            Role::Civilised(Some(Profession::Farmer)),
        );
        if let Some(npc) = actor.npc_mut() {
            npc.job_id = job_id.to_string();
            npc.age_days = ADULT_AGE_DAYS;
        }
        actor
    }

    #[derive(Serialize)]
    struct LegacyNpc {
        known_reports: hashbrown::HashSet<common::rtsim::ReportId>,
        personality: Personality,
        sentiments: Sentiments,
        job: Option<Job>,
    }

    #[derive(Serialize)]
    enum LegacyActorKind {
        Npc(LegacyNpc),
    }

    #[derive(Serialize)]
    struct LegacyActor {
        kind: LegacyActorKind,
        seed: u32,
        wpos: Vec3<f32>,
        dir: Vec2<f32>,
        body: comp::Body,
        role: Role,
        home: Option<common::rtsim::SiteId>,
        faction: Option<common::rtsim::FactionId>,
        presence: Option<Presence>,
    }

    #[derive(Serialize)]
    struct LegacyActors {
        actors: DenseSlotMap<ActorId, LegacyActor>,
        mounts: DenseSlotMap<MountId, ActorLink>,
    }

    #[derive(Serialize)]
    struct LegacyData {
        version: u32,
        nature: Nature,
        actors: LegacyActors,
    }

    #[test]
    fn old_v11_save_loads_and_migrates_living_fields() {
        let actor = test_actor(7, "farmer");
        let npc = actor.npc().unwrap();
        let legacy_actor = LegacyActor {
            kind: LegacyActorKind::Npc(LegacyNpc {
                known_reports: npc.known_reports.clone(),
                personality: npc.personality,
                sentiments: npc.sentiments.clone(),
                job: npc.job.clone(),
            }),
            seed: actor.seed,
            wpos: actor.wpos,
            dir: actor.dir,
            body: actor.body,
            role: actor.role.clone(),
            home: actor.home,
            faction: actor.faction,
            presence: actor.presence.clone(),
        };
        let mut actors: DenseSlotMap<ActorId, LegacyActor> = DenseSlotMap::with_key();
        actors.insert(legacy_actor);
        let legacy = LegacyData {
            version: 11,
            nature: empty_nature(),
            actors: LegacyActors {
                actors,
                mounts: DenseSlotMap::<MountId, ActorLink>::with_key(),
            },
        };
        let bytes = rmp_serde::to_vec_named(&legacy).unwrap();
        let migrated = Data::from_reader(bytes.as_slice()).expect("old save should load");

        assert_eq!(migrated.version, CURRENT_VERSION);
        assert_eq!(CURRENT_VERSION, 13);
        assert_eq!(migrated.actors.len(), 1);
        let (actor_id, actor) = migrated.actors.actors.iter().next().unwrap();
        let npc = actor.npc().unwrap();
        assert!(npc.age_days >= ADULT_AGE_DAYS);
        assert!(matches!(npc.sex, Sex::Female | Sex::Male));
        assert_eq!(npc.job_id, "farmer");
        assert!(npc.coins > 0);
        let hh_id = npc.household.expect("migrated NPC should get a household");
        let hh = migrated.households.get(hh_id).expect("household should exist");
        assert!(hh.members.contains(&actor_id));
        assert!(!hh.storehouse.is_empty());
        assert!(hh.coins > 0);
    }

    #[test]
    fn missing_household_is_repaired() {
        let mut data = test_data();
        let id = data.spawn_actor(test_actor(2, "farmer"));
        if let Some(npc) = data.actors.get_mut(id).and_then(|a| a.npc_mut()) {
            npc.household = Some(9999);
        }
        data.normalize_living();
        let actor = data.actors.get(id).unwrap();
        let npc = actor.npc().unwrap();
        let hh_id = npc.household.expect("household should be assigned");
        assert_ne!(hh_id, 9999);
        let hh = data.households.get(hh_id).expect("household should exist");
        assert!(hh.members.contains(&id));
        assert!((hh.home_pos - actor.wpos).magnitude_squared() < 0.01);
    }

    #[test]
    fn dead_spouse_link_is_cleared_with_grief() {
        let mut data = test_data();
        let widow_id = data.spawn_actor(test_actor(3, "farmer"));
        let spouse_id = data.spawn_actor(test_actor(4, "farmer"));
        if let Some(npc) = data.actors.get_mut(widow_id).and_then(|a| a.npc_mut()) {
            npc.spouse = Some(spouse_id);
        }
        if let Some(spouse) = data.actors.get_mut(spouse_id) {
            spouse.presence = Some(Presence {
                health_fraction: 0.0,
            });
        }
        data.normalize_living();
        let npc = data.actors.get(widow_id).unwrap().npc().unwrap();
        assert_eq!(npc.spouse, None);
        assert!(npc.mood.grief > 0);
        assert!(npc.memory.iter().any(|m| m.kind == MemoryKind::SpouseDied));
    }

    #[test]
    fn orphan_child_gets_household_and_loses_dead_parents() {
        let mut data = test_data();
        let parent_id = data.spawn_actor(test_actor(5, "farmer"));
        let child_id = data.spawn_actor(test_actor(6, "farmer"));
        if let Some(parent) = data.actors.get_mut(parent_id) {
            parent.presence = Some(Presence {
                health_fraction: 0.0,
            });
        }
        if let Some(npc) = data.actors.get_mut(child_id).and_then(|a| a.npc_mut()) {
            npc.age_days = 200;
            npc.parents = vec![parent_id];
            npc.household = None;
        }
        data.normalize_living();
        let actor = data.actors.get(child_id).unwrap();
        let npc = actor.npc().unwrap();
        assert!(npc.parents.is_empty());
        assert!(npc.mood.grief > 0);
        assert!(npc.memory.iter().any(|m| m.kind == MemoryKind::ParentDied));
        let hh_id = npc.household.expect("orphan should get a household");
        let hh = data.households.get(hh_id).unwrap();
        assert!(hh.members.contains(&child_id));
        assert!((hh.home_pos - actor.wpos).magnitude_squared() < 0.01);
    }

    #[test]
    fn household_stock_drops_when_shopkeeper_sells() {
        let mut data = test_data();
        let shopkeeper = data.spawn_actor(test_actor(9, "farmer"));
        let hh_id = data.create_household(None, Vec3::new(10.0, 20.0, 3.0));
        {
            let hh = data.households.get_mut(hh_id).unwrap();
            hh.members.push(shopkeeper);
            hh.storehouse.clear();
            hh.storehouse.insert("common.items.food.carrot".to_string(), 10);
            hh.coins = 5;
        }
        if let Some(npc) = data.actors.get_mut(shopkeeper).and_then(|a| a.npc_mut()) {
            npc.household = Some(hh_id);
        }
        let total = data
            .sell_from_household(
                hh_id,
                Some(shopkeeper),
                "common.items.food.carrot",
                3,
                5,
            )
            .unwrap();
        assert_eq!(total, 15);
        let hh = data.households.get(hh_id).unwrap();
        assert_eq!(hh.storehouse.get("common.items.food.carrot"), Some(&7));
        assert_eq!(hh.coins, 20);
        let npc = data.actors.get(shopkeeper).unwrap().npc().unwrap();
        assert!(npc.memory.iter().any(|m| m.kind == MemoryKind::SoldGood));
        assert_eq!(
            data.sell_from_household(
                hh_id,
                Some(shopkeeper),
                "common.items.food.carrot",
                100,
                5
            ),
            Err(SaleError::NotEnoughStock)
        );
    }

    #[test]
    fn inheritance_passes_coins_and_home_to_heir() {
        let mut data = test_data();
        let dead_id = data.spawn_actor(test_actor(11, "farmer"));
        let heir_id = data.spawn_actor(test_actor(12, "farmer"));
        let home = Vec3::new(111.0, 222.0, 5.0);
        let hh_id = data.create_household(None, home);
        {
            let hh = data.households.get_mut(hh_id).unwrap();
            hh.members = vec![dead_id];
            hh.coins = 55;
            hh.storehouse.clear();
            hh.storehouse.insert("common.items.log.wood".to_string(), 10);
        }
        {
            let dead = data.actors.get_mut(dead_id).unwrap();
            dead.presence = Some(Presence {
                health_fraction: 0.0,
            });
            let npc = dead.npc_mut().unwrap();
            npc.household = Some(hh_id);
            npc.coins = 33;
            npc.children = vec![heir_id];
        }
        {
            let npc = data.actors.get_mut(heir_id).unwrap().npc_mut().unwrap();
            npc.parents = vec![dead_id];
            npc.household = None;
            npc.coins = 0;
        }
        let heir = data.resolve_inheritance(dead_id);
        assert_eq!(heir, Some(heir_id));
        let npc = data.actors.get(heir_id).unwrap().npc().unwrap();
        assert_eq!(npc.household, Some(hh_id));
        assert_eq!(npc.coins, 33);
        assert!(npc.memory.iter().any(|m| m.kind == MemoryKind::Inherited));
        let hh = data.households.get(hh_id).unwrap();
        assert_eq!(hh.home_pos, home);
        assert_eq!(hh.coins, 55);
        assert!(hh.members.contains(&heir_id));
        assert!(!hh.members.contains(&dead_id));
        assert_eq!(hh.storehouse.get("common.items.log.wood"), Some(&10));
    }

    #[test]
    fn routine_states_change_across_an_in_game_day() {
        let mut data = test_data();
        let id = data.spawn_actor(test_actor(15, "farmer"));
        let hh_id = data.create_household(None, Vec3::new(30.0, 20.0, 3.0));
        {
            let hh = data.households.get_mut(hh_id).unwrap();
            hh.members.push(id);
        }
        if let Some(npc) = data.actors.get_mut(id).and_then(|a| a.npc_mut()) {
            npc.household = Some(hh_id);
            npc.workplace = Some(Vec3::new(80.0, 80.0, 3.0));
        }

        let mut seen = Vec::new();
        for hour in [23.0, 5.5, 9.0, 12.5, 17.5, 20.0] {
            tick_living(&mut data, hour);
            let npc = data.actors.get(id).unwrap().npc().unwrap();
            seen.push(npc.routine.activity);
        }
        assert_eq!(
            seen,
            vec![
                RoutineActivity::Bed,
                RoutineActivity::Wake,
                RoutineActivity::Work,
                RoutineActivity::Meal,
                RoutineActivity::Market,
                RoutineActivity::Evening,
            ]
        );
        // At 20:00 the farmer should be walking to the evening place.
        tick_living(&mut data, 20.0);
        let npc = data.actors.get(id).unwrap().npc().unwrap();
        assert!(matches!(
            npc.controller.activity,
            Some(NpcActivity::Goto(_, _))
        ));

        // All eight required jobs have a job definition and routine.
        let life = npc_life_data();
        for job in ["farmer", "miner", "lumberjack", "smith", "trader", "guard", "noble", "king"] {
            let def = life.job(job).unwrap_or_else(|| panic!("missing job {job}"));
            let routine = life.routine(&def.routine).expect("job routine exists");
            assert!(!routine.blocks.is_empty());
            for hour in 0..24 {
                assert!(
                    routine.state_at(hour as f32).is_some(),
                    "{job} has a routine gap at hour {hour}"
                );
            }
            assert_eq!(routine.blocks.iter().filter(|b| b.start_hour > b.end_hour).count(), 1);
        }
    }
}
