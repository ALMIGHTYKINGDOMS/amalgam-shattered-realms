use crate::data::{Data, actor::default_job_id_for_role};
use common::{
    living::{
        ADULT_AGE_DAYS, DAYS_PER_YEAR, MemoryKind, MemoryLine, Sex, Storehouse, job_def,
        store_add, store_take,
    },
    rtsim::{ActorId, Role, SiteId},
};
use hashbrown::HashSet;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use vek::Vec3;

pub type HouseholdId = u32;
pub type Household = common::living::Household<ActorId>;
pub use common::living::SaleError;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Households {
    #[serde(default)]
    pub next_id: HouseholdId,
    #[serde(default)]
    pub households: BTreeMap<HouseholdId, Household>,
}

impl Default for Households {
    fn default() -> Self {
        Self {
            next_id: 1,
            households: BTreeMap::new(),
        }
    }
}

impl Households {
    pub fn get(&self, id: HouseholdId) -> Option<&Household> { self.households.get(&id) }

    pub fn get_mut(&mut self, id: HouseholdId) -> Option<&mut Household> {
        self.households.get_mut(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&HouseholdId, &Household)> {
        self.households.iter()
    }

    pub fn len(&self) -> usize { self.households.len() }

    pub fn is_empty(&self) -> bool { self.households.is_empty() }
}

fn seed_for_job(job_id: &str) -> (Storehouse, Storehouse, u32) {
    let mut store = Storehouse::new();
    let coins = match job_id {
        "farmer" => {
            store_add(&mut store, "common.items.food.carrot", 20);
            store_add(&mut store, "common.items.food.tomato", 16);
            80
        },
        "miner" => {
            store_add(&mut store, "common.items.mineral.ore.iron", 24);
            store_add(&mut store, "common.items.mineral.ingot.iron", 8);
            60
        },
        "lumberjack" => {
            store_add(&mut store, "common.items.log.wood", 30);
            store_add(&mut store, "common.items.log.hardwood", 12);
            60
        },
        "smith" => {
            store_add(&mut store, "common.items.mineral.ingot.iron", 24);
            store_add(&mut store, "common.items.weapons.sword.iron_sword", 4);
            store_add(&mut store, "common.items.mineral.ore.iron", 30);
            180
        },
        "trader" => {
            store_add(&mut store, "common.items.food.cheese", 16);
            store_add(&mut store, "common.items.log.wood", 20);
            store_add(&mut store, "common.items.consumable.potion_minor", 8);
            store_add(&mut store, "common.items.weapons.sword.iron_sword", 3);
            300
        },
        "guard" => 20,
        "noble" => 120,
        "king" => 300,
        _ => 20,
    };
    let shop_stock = job_def(job_id)
        .map(|job| job.shop_target())
        .unwrap_or_default();
    (store, shop_stock, coins)
}

impl Data {
    pub fn create_household(&mut self, site: Option<SiteId>, home_pos: Vec3<f32>) -> HouseholdId {
        let id = self.households.next_id.max(1);
        self.households.next_id = id + 1;
        let (storehouse, shop_stock, coins) = seed_for_job("");
        self.households.households.insert(id, Household {
            id,
            place_id: site.map(|site| format!("{site:?}")).unwrap_or_default(),
            home_pos,
            members: Vec::new(),
            storehouse,
            shop_stock,
            shop_target: Storehouse::new(),
            coins,
            owner: None,
        });
        id
    }

    /// Create a household without seeding any coins or goods.
    pub fn create_empty_household(&mut self, home_pos: Vec3<f32>) -> HouseholdId {
        let id = self.households.next_id.max(1);
        self.households.next_id = id + 1;
        self.households.households.insert(id, Household {
            id,
            place_id: String::new(),
            home_pos,
            members: Vec::new(),
            storehouse: Storehouse::new(),
            shop_stock: Storehouse::new(),
            shop_target: Storehouse::new(),
            coins: 0,
            owner: None,
        });
        id
    }

    fn create_household_for(&mut self, job_id: &str, site: Option<SiteId>, home_pos: Vec3<f32>) -> HouseholdId {
        let id = self.households.next_id.max(1);
        self.households.next_id = id + 1;
        let (storehouse, shop_stock, coins) = seed_for_job(job_id);
        let shop_target = job_def(job_id).map(|job| job.shop_target()).unwrap_or_default();
        self.households.households.insert(id, Household {
            id,
            place_id: site.map(|site| format!("{site:?}")).unwrap_or_default(),
            home_pos,
            members: Vec::new(),
            storehouse,
            shop_stock,
            shop_target,
            coins,
            owner: None,
        });
        id
    }

    /// A shopkeeper sells stock out of the shared household storehouse. The
    /// household gets the coins and the shopkeeper records the sale in memory.
    pub fn sell_from_household(
        &mut self,
        household: HouseholdId,
        shopkeeper: Option<ActorId>,
        item: &str,
        qty: u32,
        price: u32,
    ) -> Result<u32, SaleError> {
        if qty == 0 {
            return Ok(self.households.get(household).map_or(0, |h| h.coins));
        }
        let Some(hh) = self.households.get_mut(household) else {
            return Err(SaleError::NoSuchHousehold);
        };
        if !store_take(&mut hh.shop_stock, item, qty)
            && !store_take(&mut hh.storehouse, item, qty)
        {
            return Err(SaleError::NotEnoughStock);
        }
        let Some(total) = qty.checked_mul(price) else {
            return Err(SaleError::Overflow);
        };
        hh.coins = hh.coins.saturating_add(total);
        let day = (self.tick / 86_400) as u32;
        if let Some(shopkeeper) = shopkeeper
            && let Some(npc) = self.actors.get_mut(shopkeeper).and_then(|a| a.npc_mut())
        {
            remember(npc, day, MemoryLine {
                day,
                kind: MemoryKind::SoldGood,
                other: None,
                note: format!("{item} x{qty}"),
            });
        }
        Ok(total)
    }

    /// Resolve inheritance for a dead NPC. Returns the heir that received the
    /// coins and home.
    pub fn resolve_inheritance(&mut self, deceased: ActorId) -> Option<ActorId> {
        let (deceased_alive, spouse, children, parents, dead_hh, dead_coins) = {
            let actor = self.actors.get(deceased)?;
            let npc = actor.npc()?;
            (
                actor.is_present_and_alive(),
                npc.spouse,
                npc.children.clone(),
                npc.parents.clone(),
                npc.household,
                npc.coins,
            )
        };
        if deceased_alive {
            return None;
        }
        let is_alive = |data: &Data, id: ActorId| {
            data.actors
                .get(id)
                .is_some_and(|a| a.is_present_and_alive() && a.npc().is_some())
        };
        let heir = spouse
            .filter(|id| is_alive(self, *id))
            .or_else(|| children.into_iter().find(|id| is_alive(self, *id)))
            .or_else(|| parents.into_iter().find(|id| is_alive(self, *id)))?;

        let dead_home_site = self.actors.get(deceased).and_then(|a| a.home);
        let dead_wpos = self
            .actors
            .get(deceased)
            .map(|a| a.wpos)
            .unwrap_or_else(Vec3::zero);
        let (dead_store, old_hh_coins) = dead_hh
            .and_then(|id| self.households.get(id))
            .map(|h| (h.storehouse.clone(), h.coins))
            .unwrap_or_default();

        // Transfer personal coins to the heir.
        if let Some(dead_npc) = self.actors.get_mut(deceased).and_then(|a| a.npc_mut()) {
            dead_npc.coins = 0;
            dead_npc.spouse = None;
        }
        let heir_old_hh = self
            .actors
            .get(heir)
            .and_then(|a| a.npc())
            .and_then(|n| n.household);

        // The heir takes over the deceased's home and household.
        let new_hh = if let Some(hh_id) = dead_hh.filter(|id| self.households.get(*id).is_some()) {
            if let Some(old) = heir_old_hh.filter(|old| *old != hh_id) {
                if let Some(old_hh) = self.households.get_mut(old) {
                    old_hh.members.retain(|m| *m != heir);
                }
            }
            if let Some(hh) = self.households.get_mut(hh_id) {
                hh.members.retain(|m| *m != deceased);
                if !hh.members.contains(&heir) {
                    hh.members.push(heir);
                }
                hh.owner = Some(heir);
            }
            hh_id
        } else {
            let hh_id = self.create_empty_household(dead_wpos);
            if let Some(hh) = self.households.get_mut(hh_id) {
                hh.place_id = dead_home_site
                    .map(|site| format!("{site:?}"))
                    .unwrap_or_default();
                hh.members.push(heir);
                hh.storehouse.extend(dead_store);
                hh.coins = old_hh_coins;
                hh.owner = Some(heir);
            }
            hh_id
        };
        if let Some(old) = heir_old_hh.filter(|old| *old != new_hh)
            && let Some(old_hh) = self.households.get_mut(old)
        {
            old_hh.members.retain(|m| *m != heir);
        }
        let day = (self.tick / 86_400) as u32;
        if let Some(heir_npc) = self.actors.get_mut(heir).and_then(|a| a.npc_mut()) {
            heir_npc.household = Some(new_hh);
            heir_npc.coins = heir_npc.coins.saturating_add(dead_coins);
            heir_npc.parents.retain(|p| *p != deceased);
            heir_npc.children.retain(|c| *c != deceased);
            remember(heir_npc, day, MemoryLine {
                day,
                kind: MemoryKind::Inherited,
                other: Some(deceased),
                note: "inherited home and coins".to_string(),
            });
        }
        Some(heir)
    }

    /// Fill living fields for an old save and repair missing household/kin
    /// links. Idempotent.
    pub fn normalize_living(&mut self) {
        let ids: Vec<ActorId> = self.actors.actors.keys().collect();
        let alive: HashSet<ActorId> = ids
            .iter()
            .copied()
            .filter(|id| {
                self.actors
                    .get(*id)
                    .is_some_and(|a| a.is_present_and_alive() && a.npc().is_some())
            })
            .collect();
        let exists: HashSet<ActorId> = ids.iter().copied().collect();
        let valid_hh: HashSet<HouseholdId> = self.households.households.keys().copied().collect();
        let day = (self.tick / 86_400) as u32;

        // Clean up dead or dangling links on living NPCs.
        for &id in &ids {
            let Some(actor) = self.actors.get_mut(id) else {
                continue;
            };
            let civilised = matches!(&actor.role, Role::Civilised(_));
            let role = actor.role.clone();
            let Some(npc) = actor.npc_mut() else {
                continue;
            };
            if !alive.contains(&id) {
                npc.household = None;
                continue;
            }
            if !civilised {
                continue;
            }

            if npc.age_days == 0 {
                npc.age_days = ADULT_AGE_DAYS;
            }
            if npc.job_id.is_empty() {
                npc.job_id = default_job_id_for_role(&role).to_string();
            }

            let lost_spouse = npc.spouse.filter(|s| *s == id || !alive.contains(s));
            if let Some(spouse) = lost_spouse {
                npc.spouse = None;
                npc.mood.grief += 200;
                npc.mood.happiness -= 60;
                npc.mood.clamp();
                remember(npc, day, MemoryLine {
                    day,
                    kind: MemoryKind::SpouseDied,
                    other: Some(spouse),
                    note: "spouse died".to_string(),
                });
            }

            let mut lost_parent = None;
            npc.parents.retain(|p| {
                if alive.contains(p) {
                    true
                } else {
                    if exists.contains(p) {
                        lost_parent = Some(*p);
                    }
                    false
                }
            });
            if let Some(parent) = lost_parent {
                npc.mood.grief += 100;
                npc.mood.happiness -= 40;
                npc.mood.clamp();
                remember(npc, day, MemoryLine {
                    day,
                    kind: MemoryKind::ParentDied,
                    other: Some(parent),
                    note: "parent died".to_string(),
                });
            }
            let mut lost_child = None;
            npc.children.retain(|c| {
                if alive.contains(c) {
                    true
                } else {
                    if exists.contains(c) {
                        lost_child = Some(*c);
                    }
                    false
                }
            });
            if let Some(child) = lost_child {
                npc.mood.grief += 250;
                npc.mood.happiness -= 80;
                npc.mood.clamp();
                remember(npc, day, MemoryLine {
                    day,
                    kind: MemoryKind::ChildDied,
                    other: Some(child),
                    note: "child died".to_string(),
                });
            }

            if npc.household.is_some_and(|h| !valid_hh.contains(&h)) {
                npc.household = None;
            }
        }

        // Remove dead members and empty/dangling households.
        for hh in self.households.households.values_mut() {
            let mut seen = HashSet::new();
            hh.members
                .retain(|member| alive.contains(member) && seen.insert(*member));
        }

        // Give every living civilised NPC a household, preferring kin.
        let living_ids: Vec<ActorId> = ids
            .iter()
            .copied()
            .filter(|id| alive.contains(id))
            .collect();
        for id in living_ids {
            let info = self.actors.get(id).and_then(|actor| {
                if !matches!(&actor.role, Role::Civilised(_)) {
                    return None;
                }
                let npc = actor.npc()?;
                let current_hh = npc.household.filter(|h| self.households.get(*h).is_some());
                let kin_hh = npc
                    .spouse
                    .into_iter()
                    .chain(npc.parents.iter().copied())
                    .chain(npc.children.iter().copied())
                    .filter_map(|kin| self.actors.get(kin).and_then(|a| a.npc()).and_then(|n| n.household))
                    .find(|h| self.households.get(*h).is_some());
                let job_id = if npc.job_id.is_empty() {
                    default_job_id_for_role(&actor.role).to_string()
                } else {
                    npc.job_id.clone()
                };
                Some((current_hh.or(kin_hh), job_id, actor.home, actor.wpos))
            });
            let Some((target_hh, job_id, site, home_pos)) = info else {
                continue;
            };
            let hh_id = match target_hh {
                Some(hh) => hh,
                None => self.create_household_for(&job_id, site, home_pos),
            };
            if let Some(actor) = self.actors.get_mut(id)
                && let Some(npc) = actor.npc_mut()
            {
                npc.household = Some(hh_id);
            }
        }

        // Ensure household membership matches NPC household ids.
        for id in alive.iter().copied().collect::<Vec<_>>() {
            let hh_id = self
                .actors
                .get(id)
                .and_then(|a| a.npc())
                .and_then(|n| n.household);
            if let Some(hh_id) = hh_id
                && let Some(hh) = self.households.get_mut(hh_id)
                && !hh.members.contains(&id)
            {
                hh.members.push(id);
            }
        }

        for hh in self.households.households.values_mut() {
            let mut seen = HashSet::new();
            hh.members
                .retain(|member| alive.contains(member) && seen.insert(*member));
            if hh.owner.is_none_or(|owner| !alive.contains(&owner)) {
                hh.owner = hh.members.first().copied();
            }
        }
        self.households.households.retain(|_, hh| {
            !hh.members.is_empty()
                || hh.coins > 0
                || !hh.storehouse.is_empty()
                || !hh.shop_stock.is_empty()
        });
    }

    pub(crate) fn migrate_living_from_legacy(&mut self) {
        let ids: Vec<ActorId> = self.actors.actors.keys().collect();
        for id in ids {
            let Some(actor) = self.actors.get_mut(id) else {
                continue;
            };
            let seed = actor.seed;
            let role = actor.role.clone();
            let Some(npc) = actor.npc_mut() else {
                continue;
            };
            if npc.age_days == 0 {
                npc.age_days = 24 * DAYS_PER_YEAR + (seed % 20) * DAYS_PER_YEAR;
            }
            npc.sex = if seed % 2 == 0 { Sex::Female } else { Sex::Male };
            if npc.job_id.is_empty() {
                npc.job_id = default_job_id_for_role(&role).to_string();
            }
            if npc.coins == 0 {
                npc.coins = 20 + seed % 80;
            }
            npc.mood.clamp();
        }
    }

    pub fn shop_shortfall(&self, household: HouseholdId) -> Option<&'static str> {
        self.households
            .get(household)
            .filter(|hh| hh.shop_shortfall())
            .map(|_| common::living::SHOP_SHORTFALL)
    }
}

pub(crate) fn remember(npc: &mut crate::data::actor::Npc, day: u32, line: MemoryLine) {
    if npc.memory.len() >= common::living::MAX_MEMORY_LINES {
        npc.memory.remove(0);
    }
    let _ = day;
    npc.memory.push(line);
}
