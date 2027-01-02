//! Slow living-world clock: daily wages, production, shop restock, food sales,
//! ageing, marriage, births, deaths and inheritance.

use crate::data::{Data, actor::{Actor, Presence}};
use common::{
    comp,
    living::{
        ADULT_AGE_DAYS, LIFE_SEED, MemoryKind, Sex, Storehouse, age_one_day,
        apply_mood_reason, arrive_caravan, birth_allowed, can_marry_pair, death_chance_for_age,
        dispatch_caravan, event_due, life_roll, npc_life_data, push_memory, store_add, store_take,
        text_salt,
    },
    rtsim::{ActorId, Profession, Role},
};
use hashbrown::{HashMap, HashSet};
use rand::prelude::*;
use rand_chacha::ChaChaRng;
use vek::Vec3;

#[derive(Clone, Debug, Default)]
pub struct DayReport {
    pub day: u32,
    pub wages_paid: u32,
    pub wages_unpaid: u32,
    pub food_sold: u32,
    pub produced_goods: u32,
    pub restock_moved: u32,
    pub shortfall_shops: u32,
    pub marriages: u32,
    pub births: u32,
    pub deaths: u32,
    pub mourning: u32,
    pub caravans: u32,
}

impl DayReport {
    pub fn add(&mut self, other: &DayReport) {
        self.wages_paid += other.wages_paid;
        self.wages_unpaid += other.wages_unpaid;
        self.food_sold += other.food_sold;
        self.produced_goods += other.produced_goods;
        self.restock_moved += other.restock_moved;
        self.shortfall_shops += other.shortfall_shops;
        self.marriages += other.marriages;
        self.births += other.births;
        self.deaths += other.deaths;
        self.mourning += other.mourning;
        self.caravans += other.caravans;
    }
}

fn day_rng(day: u32) -> ChaChaRng {
    ChaChaRng::seed_from_u64(0x9e37_79b9_7f4a_7c15u64 ^ day as u64)
}

fn first_food(store: &Storehouse) -> Option<String> {
    store
        .iter()
        .find(|(item, amount)| **amount > 0 && item.starts_with("common.items.food."))
        .map(|(item, _)| item.clone())
}

fn alive_civilised(data: &Data) -> Vec<ActorId> {
    data.actors
        .actors
        .iter()
        .filter_map(|(id, actor)| {
            (actor.is_present_and_alive()
                && actor.npc().is_some()
                && matches!(&actor.role, Role::Civilised(_)))
            .then_some(id)
        })
        .collect()
}

/// Advance one in-game day of the slow living-world clock.
pub fn advance_life_day(data: &mut Data) -> DayReport {
    let day = data.life_day.saturating_add(1);
    data.life_day = day;
    let mut rng = day_rng(day);
    let life = npc_life_data();
    let events = life.life_events.clone();
    let mut report = DayReport {
        day,
        ..Default::default()
    };

    // Grow one day older and let grief fade.
    let alive = alive_civilised(data);
    for id in &alive {
        if let Some(npc) = data.actors.get_mut(*id).and_then(|a| a.npc_mut()) {
            age_one_day(&mut npc.age_days, &mut npc.mood, &life.mood_limits);
        }
    }

    // Daily wages from the household purse, then the town purse.
    for id in &alive {
        let Some((job_id, hh_id, age_days)) = data.actors.get(*id).and_then(|a| a.npc()).map(|n| {
            (n.job_id.clone(), n.household, n.age_days)
        }) else {
            continue;
        };
        let Some(job) = life.job(&job_id) else {
            continue;
        };
        if age_days < ADULT_AGE_DAYS || job.wage_coins_per_day == 0 {
            continue;
        }
        let wage = job.wage_coins_per_day;
        let mut paid = false;
        if let Some(hh) = hh_id.and_then(|hh| data.households.get_mut(hh)) {
            if hh.coins >= wage {
                hh.coins -= wage;
                paid = true;
            }
        }
        if !paid && data.kingdom_purse >= wage {
            data.kingdom_purse -= wage;
            paid = true;
        }
        if paid {
            report.wages_paid += 1;
            if let Some(npc) = data.actors.get_mut(*id).and_then(|a| a.npc_mut()) {
                npc.coins = npc.coins.saturating_add(wage);
                npc.mood.happiness += 5;
                npc.mood.clamp();
            }
        } else {
            report.wages_unpaid += 1;
            if let Some(npc) = data.actors.get_mut(*id).and_then(|a| a.npc_mut()) {
                npc.mood.happiness -= 20;
                npc.mood.safety -= 10;
                npc.mood.clamp();
                remember_day(npc, day, MemoryKind::TownEvent, None, "unpaid wage");
            }
        }
    }

    // Working villagers produce goods into their household storehouse.
    for id in &alive {
        let Some((job_id, hh_id, age_days)) = data.actors.get(*id).and_then(|a| a.npc()).map(|n| {
            (n.job_id.clone(), n.household, n.age_days)
        }) else {
            continue;
        };
        if age_days < ADULT_AGE_DAYS {
            continue;
        }
        let Some(job) = life.job(&job_id) else {
            continue;
        };
        let Some(hh) = hh_id.and_then(|hh| data.households.get_mut(hh)) else {
            continue;
        };
        for item in &job.produces {
            if item.amount > 0 {
                store_add(&mut hh.storehouse, &item.item, item.amount);
                report.produced_goods += item.amount;
            }
        }
    }

    // Restock each shop counter from that household's own storehouse.
    let mut targets: HashMap<u32, Storehouse> = HashMap::new();
    for id in &alive {
        let Some((job_id, Some(hh_id))) = data
            .actors
            .get(*id)
            .and_then(|a| a.npc())
            .map(|n| (n.job_id.clone(), n.household))
        else {
            continue;
        };
        let Some(job) = life.job(&job_id) else {
            continue;
        };
        let target = job.shop_target();
        if target.is_empty() {
            continue;
        }
        let entry = targets.entry(hh_id).or_default();
        for (item, amount) in target {
            let slot = entry.entry(item).or_insert(0);
            if amount > *slot {
                *slot = amount;
            }
        }
    }
    for (hh_id, target) in targets {
        let Some(hh) = data.households.get_mut(hh_id) else {
            continue;
        };
        let result = hh.restock_shop(&target);
        report.restock_moved += result.moved;
        if result.shortfall {
            report.shortfall_shops += 1;
        }
    }

    // Villagers buy one food item from another household's storehouse.
    let price = life.household.coins_per_food_purchase.max(1);
    let household_ids: Vec<u32> = data.households.households.keys().copied().collect();
    if !household_ids.is_empty() {
        for buyer in &alive {
            let Some((coins, buyer_hh, age_days)) = data
                .actors
                .get(*buyer)
                .and_then(|a| a.npc())
                .map(|n| (n.coins, n.household, n.age_days))
            else {
                continue;
            };
            if coins < price || age_days < ADULT_AGE_DAYS {
                continue;
            }
            let Some(buyer_hh) = buyer_hh.filter(|hh| data.households.get(*hh).is_some()) else {
                continue;
            };
            let start = rng.random_range(0..household_ids.len());
            let mut sale = None;
            for step in 0..household_ids.len() {
                let seller_hh = household_ids[(start + step) % household_ids.len()];
                if seller_hh == buyer_hh {
                    continue;
                }
                if let Some(hh) = data.households.get(seller_hh)
                    && let Some(item) = first_food(&hh.storehouse)
                {
                    sale = Some((seller_hh, item));
                    break;
                }
            }
            let Some((seller_hh, item)) = sale else {
                continue;
            };
            let taken = data
                .households
                .get_mut(seller_hh)
                .is_some_and(|hh| store_take(&mut hh.storehouse, &item, 1));
            if !taken {
                continue;
            }
            if let Some(hh) = data.households.get_mut(seller_hh) {
                hh.coins = hh.coins.saturating_add(price);
            }
            if let Some(hh) = data.households.get_mut(buyer_hh) {
                store_add(&mut hh.storehouse, &item, 1);
            }
            if let Some(npc) = data.actors.get_mut(*buyer).and_then(|a| a.npc_mut()) {
                if npc.coins >= price {
                    npc.coins -= price;
                    npc.mood.hunger = (npc.mood.hunger - 200).max(0);
                    npc.mood.clamp();
                    report.food_sold += 1;
                }
            }
        }
    }

    // Realm trade by caravan: a town with a smith sells tools to a town
    // without one. Goods leave the smith household and arrive with the buyer;
    // coins move from buyer household to seller household.
    if event_due(day, 7) {
        let ids: Vec<u32> = data.households.households.keys().copied().collect();
        let tool = "common.items.weapons.sword.iron_sword";
        let has_job = |hh_id: u32, job: &str| {
            data.households
                .get(hh_id)
                .is_some_and(|hh| {
                    hh.members.iter().any(|member| {
                        data.actors
                            .get(*member)
                            .and_then(|actor| actor.npc())
                            .is_some_and(|npc| npc.job_id == job)
                    })
                })
        };
        let source = ids
            .iter()
            .copied()
            .find(|hh_id| {
                has_job(*hh_id, "smith")
                    && data
                        .households
                        .get(*hh_id)
                        .is_some_and(|hh| hh.storehouse.get(tool).copied().unwrap_or(0) >= 1)
            });
        if let Some(source_id) = source {
            let price = data
                .households
                .get(source_id)
                .map(|hh| hh.price_for(tool))
                .unwrap_or(1);
            let target = ids
                .iter()
                .copied()
                .find(|hh_id| {
                    *hh_id != source_id
                        && !has_job(*hh_id, "smith")
                        && data.households.get(*hh_id).is_some_and(|hh| {
                            hh.coins >= price
                                && !hh.storehouse.contains_key(tool)
                                && !hh.shop_stock.contains_key(tool)
                        })
                });
            if let Some(target_id) = target {
                let target_clone = data.households.get(target_id).cloned();
                let caravan = target_clone.as_ref().and_then(|to| {
                    data.households
                        .get_mut(source_id)
                        .and_then(|from| {
                            dispatch_caravan(day / 7, from, to, tool, 1, price, day, 1)
                        })
                });
                if let Some(caravan) = caravan
                    && let Some(mut to) = data.households.households.remove(&target_id)
                {
                    let arrived = data
                        .households
                        .get_mut(source_id)
                        .is_some_and(|from| arrive_caravan(&caravan, from, &mut to));
                    data.households.households.insert(target_id, to);
                    if arrived {
                        report.caravans += 1;
                    }
                }
            }
        }
    }

    // Slow-clock life events.
    if event_due(day, events.marriage_interval_days) {
        let candidates: Vec<ActorId> = alive
            .iter()
            .copied()
            .filter(|id| {
                data.actors
                    .get(*id)
                    .and_then(|a| a.npc())
                    .is_some_and(|n| {
                        n.spouse.is_none()
                            && n.age_days >= ADULT_AGE_DAYS
                            && n.age_days <= 70 * common::living::DAYS_PER_YEAR
                    })
            })
            .collect();
        let mut used = HashSet::new();
        for i in 0..candidates.len() {
            let a = candidates[i];
            if used.contains(&a) {
                continue;
            }
            for j in (i + 1)..candidates.len() {
                let b = candidates[j];
                if used.contains(&b) {
                    continue;
                }
                let Some((a_sex, a_hh, a_age)) = data
                    .actors
                    .get(a)
                    .and_then(|actor| actor.npc().map(|n| (n.sex, n.household, n.age_days)))
                else {
                    continue;
                };
                let Some((b_sex, b_hh, b_age)) = data
                    .actors
                    .get(b)
                    .and_then(|actor| actor.npc().map(|n| (n.sex, n.household, n.age_days)))
                else {
                    continue;
                };
                if !can_marry_pair(
                    &events,
                    a_age,
                    a_sex,
                    b_age,
                    b_sex,
                    same_town(data, a_hh, b_hh),
                    are_close_kin(data, a, b),
                ) {
                    continue;
                }
                let salt = text_salt(&format!("marriage{a:?}{b:?}"));
                if life_roll(LIFE_SEED, day, salt) < events.marriage_chance_percent {
                    marry_couple(data, a, b, day);
                    used.insert(a);
                    used.insert(b);
                    report.marriages += 1;
                    break;
                }
            }
        }
    }

    if event_due(day, events.birth_interval_days) {
        let couples = living_couples(data);
        for (a, b) in couples {
            let Some((a_sex, a_age, a_hh, a_children)) = data
                .actors
                .get(a)
                .and_then(|actor| actor.npc().map(|n| (n.sex, n.age_days, n.household, n.children.len())))
            else {
                continue;
            };
            let Some((_b_sex, b_age, b_hh, b_children)) = data
                .actors
                .get(b)
                .and_then(|actor| actor.npc().map(|n| (n.sex, n.age_days, n.household, n.children.len())))
            else {
                continue;
            };
            let (mother, father, mother_age, father_age, hh_id, child_count) =
                if a_sex == Sex::Female {
                    (a, b, a_age, b_age, a_hh.or(b_hh), a_children.max(b_children))
                } else {
                    (b, a, b_age, a_age, b_hh.or(a_hh), b_children.max(a_children))
                };
            if !birth_allowed(&events, mother_age, father_age, child_count) {
                continue;
            }
            let Some(hh_id) = hh_id.filter(|hh| data.households.get(*hh).is_some()) else {
                continue;
            };
            let salt = text_salt(&format!("birth{a:?}{b:?}"));
            if life_roll(LIFE_SEED, day, salt) < events.birth_chance_percent {
                if birth_child(data, mother, father, hh_id, day, &mut rng).is_some() {
                    report.births += 1;
                }
            }
        }
    }

    if event_due(day, events.death_check_interval_days) {
        let death_ids: Vec<ActorId> = alive
            .iter()
            .copied()
            .filter(|id| {
                let Some(age_days) = data.actors.get(*id).and_then(|a| a.npc()).map(|n| n.age_days)
                else {
                    return false;
                };
                let chance = death_chance_for_age(age_days, &events);
                let salt = text_salt(&format!("death{id:?}"));
                chance > 0 && life_roll(LIFE_SEED, day, salt) < chance
            })
            .collect();
        for id in death_ids {
            if let Some(actor) = data.actors.get_mut(id) {
                actor.presence = Some(Presence {
                    health_fraction: 0.0,
                });
            }
            let _ = data.resolve_inheritance(id);
            report.deaths += 1;
        }
        if report.deaths > 0 {
            data.normalize_living();
        }
    }

    report.mourning = data
        .actors
        .actors
        .values()
        .filter(|actor| {
            actor.is_present_and_alive()
                && actor.npc().is_some_and(|npc| npc.mood.grief > 0)
        })
        .count() as u32;

    report
}

fn remember_day(
    npc: &mut crate::data::actor::Npc,
    day: u32,
    kind: MemoryKind,
    other: Option<ActorId>,
    note: &str,
) {
    push_memory(&mut npc.memory, day, kind, other, note);
}

fn same_town(data: &Data, a_hh: Option<u32>, b_hh: Option<u32>) -> bool {
    let Some(a) = a_hh.and_then(|hh| data.households.get(hh)) else {
        return false;
    };
    let Some(b) = b_hh.and_then(|hh| data.households.get(hh)) else {
        return false;
    };
    (a.home_pos - b.home_pos).magnitude_squared() <= 250.0f32.powi(2)
}

fn are_close_kin(data: &Data, a: ActorId, b: ActorId) -> bool {
    let Some(an) = data.actors.get(a).and_then(|actor| actor.npc()) else {
        return true;
    };
    let Some(bn) = data.actors.get(b).and_then(|actor| actor.npc()) else {
        return true;
    };
    an.parents.contains(&b)
        || bn.parents.contains(&a)
        || an.children.contains(&b)
        || bn.children.contains(&a)
        || an.spouse == Some(b)
        || bn.spouse == Some(a)
}

fn living_couples(data: &Data) -> Vec<(ActorId, ActorId)> {
    let mut used = HashSet::new();
    let mut out = Vec::new();
    for (id, actor) in data.actors.actors.iter() {
        if !actor.is_present_and_alive() || used.contains(&id) {
            continue;
        }
        let Some(npc) = actor.npc() else {
            continue;
        };
        let Some(spouse) = npc.spouse else {
            continue;
        };
        if spouse == id || used.contains(&spouse) {
            continue;
        }
        let Some(spouse_npc) = data
            .actors
            .get(spouse)
            .filter(|a| a.is_present_and_alive())
            .and_then(|a| a.npc())
        else {
            continue;
        };
        if spouse_npc.spouse != Some(id) {
            continue;
        }
        used.insert(id);
        used.insert(spouse);
        out.push((id, spouse));
    }
    out
}

fn merge_households(data: &mut Data, from: u32, into: u32) {
    if from == into {
        return;
    }
    let Some(from_hh) = data.households.get(from).cloned() else {
        return;
    };
    let members = from_hh.members.clone();
    if let Some(target) = data.households.get_mut(into) {
        target.merge_from(&from_hh);
    }
    data.households.households.remove(&from);
    for member in members {
        if let Some(npc) = data.actors.get_mut(member).and_then(|a| a.npc_mut()) {
            npc.household = Some(into);
        }
    }
}

fn marry_couple(data: &mut Data, a: ActorId, b: ActorId, day: u32) {
    let a_hh = data
        .actors
        .get(a)
        .and_then(|actor| actor.npc())
        .and_then(|npc| npc.household);
    let b_hh = data
        .actors
        .get(b)
        .and_then(|actor| actor.npc())
        .and_then(|npc| npc.household);
    let home_pos = a_hh
        .and_then(|hh| data.households.get(hh))
        .or_else(|| b_hh.and_then(|hh| data.households.get(hh)))
        .map(|hh| hh.home_pos)
        .unwrap_or_else(|| {
            data.actors
                .get(a)
                .map(|actor| actor.wpos)
                .unwrap_or_else(Vec3::zero)
        });
    let target_hh = match (a_hh, b_hh) {
        (Some(a_hh), Some(b_hh)) if a_hh != b_hh => {
            merge_households(data, b_hh, a_hh);
            a_hh
        },
        (Some(a_hh), _) => a_hh,
        (None, Some(b_hh)) => b_hh,
        (None, None) => data.create_empty_household(home_pos),
    };
    let a_children = data
        .actors
        .get(a)
        .and_then(|actor| actor.npc())
        .map(|npc| npc.children.clone())
        .unwrap_or_default();
    let b_children = data
        .actors
        .get(b)
        .and_then(|actor| actor.npc())
        .map(|npc| npc.children.clone())
        .unwrap_or_default();
    for id in [a, b] {
        if let Some(actor) = data.actors.get_mut(id)
            && let Some(npc) = actor.npc_mut()
        {
            npc.household = Some(target_hh);
            npc.spouse = Some(if id == a { b } else { a });
            apply_mood_reason(&mut npc.mood, "married", npc_life_data());
            remember_day(npc, day, MemoryKind::Married, Some(if id == a { b } else { a }), "married");
        }
    }
    if let Some(hh) = data.households.get_mut(target_hh) {
        for id in [a, b] {
            if !hh.members.contains(&id) {
                hh.members.push(id);
            }
        }
        if hh.owner.is_none() {
            hh.owner = Some(a);
        }
    }
    let children: HashSet<ActorId> = a_children.into_iter().chain(b_children).collect();
    for child in children {
        if child == a || child == b {
            continue;
        }
        if let Some(npc) = data.actors.get_mut(child).and_then(|a| a.npc_mut()) {
            for parent in [a, b] {
                if !npc.parents.contains(&parent) {
                    npc.parents.push(parent);
                }
            }
        }
    }
}

fn birth_child(
    data: &mut Data,
    mother: ActorId,
    father: ActorId,
    hh_id: u32,
    day: u32,
    rng: &mut ChaChaRng,
) -> Option<ActorId> {
    let (home_pos, home_site) = data.actors.get(mother).map(|actor| {
        let home_pos = data
            .households
            .get(hh_id)
            .map(|hh| hh.home_pos)
            .unwrap_or(actor.wpos);
        (home_pos, actor.home)
    })?;
    let seed: u32 = rng.random();
    let species = comp::humanoid::ALL_SPECIES[(seed as usize) % comp::humanoid::ALL_SPECIES.len()];
    let body = comp::Body::Humanoid(comp::humanoid::Body::random_with(rng, &species));
    let mut actor = Actor::new_npc(
        seed,
        home_pos,
        body,
        Role::Civilised(Some(Profession::Farmer)),
    );
    actor.home = home_site;
    if let Some(npc) = actor.npc_mut() {
        npc.age_days = 0;
        npc.sex = if rng.random_range(0..2) == 0 {
            Sex::Female
        } else {
            Sex::Male
        };
        npc.job_id = "farmer".to_string();
        npc.household = Some(hh_id);
        npc.parents = vec![mother, father];
        npc.coins = 0;
        npc.mood.happiness = 100;
    }
    let child_id = data.spawn_actor(actor);
    for parent in [mother, father] {
        if let Some(npc) = data.actors.get_mut(parent).and_then(|a| a.npc_mut()) {
            if !npc.children.contains(&child_id) {
                npc.children.push(child_id);
            }
            apply_mood_reason(&mut npc.mood, "child_born", npc_life_data());
            remember_day(npc, day, MemoryKind::ChildBorn, Some(child_id), "child born");
        }
    }
    if let Some(hh) = data.households.get_mut(hh_id) {
        if !hh.members.contains(&child_id) {
            hh.members.push(child_id);
        }
        if hh.owner.is_none() {
            hh.owner = Some(child_id);
        }
    }
    Some(child_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{
        CURRENT_VERSION, Data, Nature,
        actor::{ActorId, Profession},
        nature::Chunk,
    };
    use common::{
        grid::Grid,
        living::{MemoryKind, Storehouse, job_def},
    };
    use serde::Serialize;
    use std::collections::BTreeMap;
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
            kingdom_purse: 2000,
            airship_sim: Default::default(),
        }
    }

    fn humanoid(seed: u32) -> comp::Body {
        let mut rng = rand::rng();
        let species =
            comp::humanoid::ALL_SPECIES[(seed as usize) % comp::humanoid::ALL_SPECIES.len()];
        comp::Body::Humanoid(comp::humanoid::Body::random_with(&mut rng, &species))
    }

    fn actor_for(seed: u32, pos: Vec3<f32>, job_id: &str) -> Actor {
        let mut actor = Actor::new_npc(
            seed,
            pos,
            humanoid(seed),
            Role::Civilised(Some(Profession::Farmer)),
        );
        if let Some(npc) = actor.npc_mut() {
            npc.job_id = job_id.to_string();
            npc.sex = if seed % 2 == 0 { Sex::Female } else { Sex::Male };
            npc.coins = 25;
        }
        actor
    }

    fn seed_store_for_household(data: &mut Data, hh_id: u32, job_id: &str) {
        let Some(job) = job_def(job_id) else {
            return;
        };
        let target = job.shop_target();
        let Some(hh) = data.households.get_mut(hh_id) else {
            return;
        };
        hh.shop_target = target.clone();
        for (item, amount) in &target {
            store_add(&mut hh.storehouse, item, amount.saturating_mul(3));
            store_add(&mut hh.shop_stock, item, *amount);
        }
        for item in &job.produces {
            store_add(&mut hh.storehouse, &item.item, item.amount.saturating_mul(2));
        }
    }

    fn seed_town(data: &mut Data) {
        let jobs = [
            "farmer", "trader", "miner", "lumberjack", "smith", "guard", "farmer", "trader",
        ];
        let days = common::living::DAYS_PER_YEAR;
        for h in 0..8u32 {
            let pos = Vec3::new(100.0 + (h as f32) * 7.0, 100.0 + (h as f32) * 3.0, 40.0);
            let hh_id = data.create_empty_household(pos);
            let job_id = jobs[h as usize % jobs.len()];
            if let Some(hh) = data.households.get_mut(hh_id) {
                hh.place_id = "town".to_string();
                hh.coins = 200 + h * 10;
                hh.owner = None;
            }
            let seeds = [1000 + h * 10, 1001 + h * 10, 1002 + h * 10, 1003 + h * 10];
            let sex_a = if h % 2 == 0 { Sex::Female } else { Sex::Male };
            let sex_b = if sex_a == Sex::Female { Sex::Male } else { Sex::Female };
            let mut ids = Vec::new();
            for (j, seed) in seeds.iter().enumerate() {
                let mut actor = actor_for(*seed, pos, job_id);
                if let Some(npc) = actor.npc_mut() {
                    npc.age_days = match j {
                        0 | 1 => 30 * days,
                        2 => 10 * days,
                        _ => 67 * days,
                    };
                    npc.sex = match j {
                        0 => sex_a,
                        1 => sex_b,
                        2 => if h % 2 == 0 { Sex::Male } else { Sex::Female },
                        _ => if h % 2 == 0 { Sex::Female } else { Sex::Male },
                    };
                    npc.household = Some(hh_id);
                    npc.children = match j {
                        0 | 1 => Vec::new(),
                        2 => Vec::new(),
                        _ => Vec::new(),
                    };
                    npc.parents = match j {
                        0 => vec![],
                        _ => vec![],
                    };
                }
                let id = data.spawn_actor(actor);
                ids.push(id);
            }
            // Spouses, child and parent links.
            {
                let a = ids[0];
                let b = ids[1];
                let child = ids[2];
                let elder = ids[3];
                if let Some(npc) = data.actors.get_mut(a).and_then(|a| a.npc_mut()) {
                    npc.spouse = Some(b);
                    npc.children = vec![child];
                    npc.parents = vec![elder];
                }
                if let Some(npc) = data.actors.get_mut(b).and_then(|a| a.npc_mut()) {
                    npc.spouse = Some(a);
                    npc.children = vec![child];
                }
                if let Some(npc) = data.actors.get_mut(child).and_then(|a| a.npc_mut()) {
                    npc.parents = vec![a, b];
                }
                if let Some(npc) = data.actors.get_mut(elder).and_then(|a| a.npc_mut()) {
                    npc.children = vec![a];
                }
            }
            if let Some(hh) = data.households.get_mut(hh_id) {
                hh.members = ids.clone();
                hh.owner = Some(ids[0]);
            }
            seed_store_for_household(data, hh_id, job_id);
            let _ = &mut ids;
        }
    }

    fn total_coins(data: &Data) -> u64 {
        let mut total = data.kingdom_purse as u64;
        for hh in data.households.households.values() {
            total += hh.coins as u64;
        }
        for actor in data.actors.actors.values() {
            if let Some(npc) = actor.npc() {
                total += npc.coins as u64;
            }
        }
        total
    }

    #[test]
    fn ninety_day_town_simulation_conserves_coins_and_has_births_and_deaths() {
        let mut data = test_data();
        seed_town(&mut data);
        let before = total_coins(&data);
        let start_population = alive_civilised(&data).len();
        let mut totals = DayReport::default();
        for _ in 0..90 {
            let report = advance_life_day(&mut data);
            totals.add(&report);
        }
        let after = total_coins(&data);
        assert_eq!(
            before, after,
            "coins must be conserved across the town: before {before}, after {after}, totals {totals:?}"
        );
        assert!(totals.births > 0, "expected births in 90 days: {totals:?}");
        assert!(totals.deaths > 0, "expected deaths in 90 days: {totals:?}");
        for (id, actor) in data.actors.actors.iter() {
            if actor.is_present_and_alive()
                && actor.npc().is_some()
                && matches!(&actor.role, Role::Civilised(_))
            {
                let npc = actor.npc().unwrap();
                let hh_id = npc
                    .household
                    .unwrap_or_else(|| panic!("living villager {id:?} has no household"));
                let hh = data
                    .households
                    .get(hh_id)
                    .unwrap_or_else(|| panic!("missing household {hh_id} for {id:?}"));
                assert!(hh.members.contains(&id));
            }
        }
        for hh in data.households.households.values() {
            assert!(hh.storehouse.values().all(|amount| *amount > 0));
            assert!(hh.shop_stock.values().all(|amount| *amount > 0));
        }
        let end_population = alive_civilised(&data).len();
        let memory_deaths = data
            .actors
            .actors
            .values()
            .filter_map(|actor| actor.npc())
            .filter(|npc| {
                npc.memory.iter().any(|line| {
                    matches!(
                        line.kind,
                        MemoryKind::SpouseDied | MemoryKind::ParentDied | MemoryKind::ChildDied
                    )
                })
            })
            .count();
        println!(
            "NINETY_DAY_REPORT start_population={start_population} end_population={end_population} \
             households={} coins_before={before} coins_after={after} wages_paid={} wages_unpaid={} \
             produced_goods={} restock_moved={} food_sold={} marriages={} births={} deaths={} \
             shortfall_shops={} mourning={} death_memory_holders={memory_deaths} caravans={}",
            data.households.len(),
            totals.wages_paid,
            totals.wages_unpaid,
            totals.produced_goods,
            totals.restock_moved,
            totals.food_sold,
            totals.marriages,
            totals.births,
            totals.deaths,
            totals.shortfall_shops,
            totals.mourning,
            totals.caravans,
        );
        assert!(totals.wages_paid > 0);
        assert!(totals.caravans > 0, "expected caravan trade in 90 days: {totals:?}");
        assert!(totals.food_sold > 0);
        assert!(totals.restock_moved > 0 || totals.produced_goods > 0);
        assert!(totals.mourning > 0);
    }

    #[derive(Serialize)]
    struct LegacyV12Household {
        id: u32,
        site: Option<common::rtsim::SiteId>,
        home_pos: Vec3<f32>,
        members: Vec<ActorId>,
        storehouse: Storehouse,
        coins: u32,
    }

    #[derive(Serialize)]
    struct LegacyV12Households {
        next_id: u32,
        households: BTreeMap<u32, LegacyV12Household>,
    }

    #[derive(Serialize)]
    struct LegacyV12Data {
        version: u32,
        nature: Nature,
        actors: crate::data::Actors,
        households: LegacyV12Households,
        tick: u64,
        time_of_day: common::resources::TimeOfDay,
        should_purge: bool,
    }

    #[test]
    fn version_12_save_loads_and_migrates_to_version_13() {
        let mut data = test_data();
        let id = data.spawn_actor(actor_for(42, Vec3::new(1.0, 2.0, 3.0), "farmer"));
        let hh_id = data.create_empty_household(Vec3::new(1.0, 2.0, 3.0));
        if let Some(npc) = data.actors.get_mut(id).and_then(|a| a.npc_mut()) {
            npc.age_days = 1234;
            npc.household = Some(hh_id);
            npc.coins = 17;
        }
        if let Some(hh) = data.households.get_mut(hh_id) {
            hh.members = vec![id];
            hh.coins = 45;
            hh.storehouse.insert("common.items.food.carrot".to_string(), 5);
        }
        let legacy = LegacyV12Data {
            version: 12,
            nature: empty_nature(),
            actors: data.actors.clone(),
            households: LegacyV12Households {
                next_id: hh_id + 1,
                households: BTreeMap::from([(
                    hh_id,
                    LegacyV12Household {
                        id: hh_id,
                        site: None,
                        home_pos: Vec3::new(1.0, 2.0, 3.0),
                        members: vec![id],
                        storehouse: Storehouse::from([(
                            "common.items.food.carrot".to_string(),
                            5,
                        )]),
                        coins: 45,
                    },
                )]),
            },
            tick: 0,
            time_of_day: common::resources::TimeOfDay(0.0),
            should_purge: false,
        };
        let bytes = rmp_serde::to_vec_named(&legacy).unwrap();
        let loaded = Data::from_reader(bytes.as_slice()).expect("version 12 save should load");
        assert_eq!(loaded.version, 13);
        assert!(loaded.kingdom_purse > 0);
        assert_eq!(loaded.life_day, 0);
        let (actor_id, actor) = loaded.actors.actors.iter().next().unwrap();
        let npc = actor.npc().unwrap();
        assert_eq!(npc.age_days, 1234);
        assert_eq!(npc.coins, 17);
        let hh = loaded.households.get(npc.household.unwrap()).unwrap();
        assert_eq!(hh.coins, 45);
        assert!(hh.members.contains(&actor_id));
        assert_eq!(hh.storehouse.get("common.items.food.carrot"), Some(&5));
        assert_eq!(hh.owner, Some(actor_id));
    }
}
