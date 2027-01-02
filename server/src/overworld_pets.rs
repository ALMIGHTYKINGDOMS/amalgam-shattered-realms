//! Round 6 overworld pets on the server: wild pet spawning helpers, taming
//! target selection and item consumption, follow-sound throttling, and a
//! save/reload helper for tamed pets. The live behaviour runs in `sys::pets`.

use common::{
    comp::{
        Agent, Alignment, Content, Health, Inventory, Stats,
        inventory::slot::InvSlotId,
        item::{MaterialStatManifest, tool::AbilityMap},
        pet::is_tameable,
    },
    event::{CreateNpcEvent, EventBus, NpcBuilder},
    lottery::LootSpec,
    outcome::Outcome,
    overworld_round5,
    overworld_round6_pets::{self, FollowStep, MIN_OWNER_DISTANCE, TamedPetSave},
};
use specs::Entity;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io,
    num::NonZeroU32,
    path::Path,
    sync::{LazyLock, Mutex},
};
use tracing::warn;
use vek::Vec3;
use world::layer::overworld_places::PlacesPlan;
use world::layer::overworld_pets::{PetSpawn, pet_spawns};

/// Players must be within this horizontal distance of a pet's home place for
/// the wild pet to spawn.
pub const PET_SPAWN_RADIUS: f32 = 96.0;
/// A taming item only reaches a pet within this many blocks.
pub const TAME_RANGE: f32 = 4.5;
/// Maximum pets one player can own.
pub const MAX_OWNED_PETS: usize = 3;

/// Build the wild NPC for one Round 5 pet. The pet carries its Round 5 id in
/// `Stats::overworld_art`, which taming and follow logic use.
pub fn wild_pet_builder(pet_id: &str, pos: Vec3<f32>) -> Option<NpcBuilder> {
    let def = overworld_round5::pet(pet_id)?;
    let body = overworld_round6_pets::pet_body(pet_id)?;
    if !is_tameable(&body) {
        warn!("Pet body for {pet_id} is not tameable");
        return None;
    }
    let mut stats = Stats::new(Content::Plain(def.name.clone()), body.clone());
    stats.overworld_art = Some(pet_id.to_string());

    let mut agent = Agent::from_body(&body);
    agent.psyche.idle_wander_factor = 0.15;
    agent.psyche.aggro_range_multiplier = 0.0;
    agent.patrol_origin = Some(pos);

    let health = Health::new(body.clone());
    Some(
        NpcBuilder::new(stats, body, Alignment::Wild)
            .with_health(health)
            .with_agent(agent)
            .with_loot(LootSpec::LootTable(def.drop_table.clone())),
    )
}

/// Spawn wild pets at their real places when a player is near and no pet with
/// the same Round 5 id is already alive in the world. Returns the spawns sent.
pub fn spawn_missing_wild_pets(
    plan: &PlacesPlan,
    existing_pet_ids: &HashSet<String>,
    players: &[Vec3<f32>],
    npc_bus: &EventBus<CreateNpcEvent>,
) -> Vec<PetSpawn> {
    let mut spawned = Vec::new();
    for spawn in pet_spawns(plan) {
        if existing_pet_ids.contains(&spawn.pet_id) {
            continue;
        }
        if !players.iter().any(|player| {
            let dx = player.x - spawn.pos.x;
            let dy = player.y - spawn.pos.y;
            dx * dx + dy * dy <= PET_SPAWN_RADIUS * PET_SPAWN_RADIUS
        }) {
            continue;
        }
        let Some(npc) = wild_pet_builder(&spawn.pet_id, spawn.pos) else {
            continue;
        };
        npc_bus.emit_now(CreateNpcEvent {
            pos: common::comp::Pos(spawn.pos),
            ori: common::comp::Ori::default(),
            npc,
        });
        spawned.push(spawn);
    }
    spawned
}

/// Candidate entity for taming with a food item.
#[derive(Clone, Debug)]
pub struct TameCandidate {
    pub entity: Entity,
    pub pos: Vec3<f32>,
    pub alignment: Alignment,
    pub overworld_art: Option<String>,
}

/// Pick the nearest wild Round 5 pet within [`TAME_RANGE`] whose exact taming
/// item matches `item_id`. Owned pets, other mobs and wrong items are ignored.
pub fn pick_tame_target(
    owner_pos: Vec3<f32>,
    item_id: &str,
    candidates: &[TameCandidate],
) -> Option<(Entity, &'static str)> {
    let mut best: Option<(f32, Entity, &'static str)> = None;
    for candidate in candidates {
        if !matches!(candidate.alignment, Alignment::Wild) {
            continue;
        }
        let Some(def) =
            overworld_round6_pets::round5_pet_def(candidate.overworld_art.as_deref())
        else {
            continue;
        };
        if !overworld_round6_pets::can_tame_with_item(Some(&def.id), item_id) {
            continue;
        }
        let dist_sq = candidate.pos.distance_squared(owner_pos);
        if dist_sq > TAME_RANGE * TAME_RANGE {
            continue;
        }
        if best.is_none_or(|(best_dist, _, _)| dist_sq < best_dist) {
            best = Some((dist_sq, candidate.entity, def.id.as_str()));
        }
    }
    best.map(|(_, entity, pet_id)| (entity, pet_id))
}

/// Consume one item from `slot` if it is `item_id`. Returns true when exactly
/// one taming item was taken.
pub fn consume_taming_item(
    inventory: &mut Inventory,
    slot: InvSlotId,
    item_id: &str,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> bool {
    let matches = inventory
        .get(slot)
        .is_some_and(|item| item.item_definition_id().itemdef_id() == Some(item_id));
    if !matches {
        return false;
    }
    inventory
        .take_amount(slot, NonZeroU32::new(1).unwrap(), ability_map, msm)
        .is_some()
}

/// Emit the tame or follow sound for a pet through the Outcome bus.
pub fn emit_pet_sound(
    outcomes: &EventBus<Outcome>,
    pet_id: &str,
    tame: bool,
    pos: Vec3<f32>,
) -> bool {
    let asset = if tame {
        overworld_round6_pets::tame_sound_asset(pet_id)
    } else {
        overworld_round6_pets::follow_sound_asset(pet_id)
    };
    let Some(file) = asset else {
        return false;
    };
    outcomes.emit_now(Outcome::OverworldSfx {
        pos,
        file,
        volume: 1.0,
    });
    true
}

static FOLLOW_SOUND_TIMES: LazyLock<Mutex<HashMap<String, f64>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Check and record the last follow sound time for a pet. Returns true when
/// the follow sound should play now (at most once per 8 seconds per pet).
pub fn follow_sound_due(pet_id: &str, owner_uid: u64, now: f64) -> bool {
    let key = format!("{pet_id}:{owner_uid}");
    let mut times = FOLLOW_SOUND_TIMES.lock().expect("follow sound state");
    let last = times.get(&key).copied();
    if overworld_round6_pets::should_emit_follow_sound(last, now, true, false) {
        times.insert(key, now);
        true
    } else {
        false
    }
}

/// Clear follow sound throttle state (used between tests).
pub fn reset_follow_sound_state() {
    FOLLOW_SOUND_TIMES
        .lock()
        .expect("follow sound state")
        .clear();
}

/// Save a tamed pet record to disk. The live server persistence stores the
/// same body and Pet component in SQLite; this helper keeps the Round 5 pet id
/// next to it for save/reload tests.
pub fn save_tamed_pet(path: &Path, save: &TamedPetSave) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(save)
        .map_err(|error| io::Error::other(error.to_string()))?;
    fs::write(path, text)
}

/// Load a tamed pet record from disk.
pub fn load_tamed_pet(path: &Path) -> io::Result<TamedPetSave> {
    let text = fs::read_to_string(path)?;
    serde_json::from_str(&text).map_err(|error| io::Error::other(error.to_string()))
}

/// Follow step wrapper used by the server system; re-exported here so tests
/// can exercise the exact function the system calls.
pub fn step_pet_follow(
    def: &overworld_round5::PetDef,
    owner_pos: Vec3<f32>,
    pet_pos: Vec3<f32>,
    staying: bool,
    dt: f32,
    ground_at: impl Fn(f32, f32) -> Option<f32>,
    walkable_at: impl Fn(f32, f32) -> bool,
) -> FollowStep {
    overworld_round6_pets::follow_step(def, owner_pos, pet_pos, staying, dt, ground_at, walkable_at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{
        comp::{
            Group, MapMarker, Pet,
            anchor::Anchor as AnchorComp,
            group::GroupManager,
        },
        uid::IdMaps,
    };
    use specs::{Builder, ReadStorage, World as SpecsWorld};
    use std::{
        num::NonZeroU64,
        time::{SystemTime, UNIX_EPOCH},
    };
    use world::layer::overworld_places::{Place, PlaceKind};

    use crate::client::Client;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("veloren_round6_{name}_{}_{nanos}.json", std::process::id()))
    }

    fn make_plan() -> PlacesPlan {
        let place = |kind: PlaceKind, x: i32, name: &str| Place {
            kind,
            center: vek::Vec2::new(x, 100),
            radius: kind.radius(),
            base_z: 40,
            layout: 0,
            facing: vek::Vec2::new(1, 0),
            name: name.to_string(),
            buildings: Vec::new(),
        };
        PlacesPlan {
            seed: 11,
            places: vec![
                place(PlaceKind::Town, 100, "Bramford"),
                place(PlaceKind::Farmstead, 300, "Oakfield"),
                place(PlaceKind::Dock, 500, "Westport"),
                place(PlaceKind::Watchtower, 700, "Highwatch"),
                place(PlaceKind::RuinSmall, 900, "Old Ruin"),
                place(PlaceKind::RuinSmall, 1000, "Sunken Chapel"),
                place(PlaceKind::RuinSmall, 1100, "Mossy Shrine"),
                place(PlaceKind::RuinSmall, 1200, "Tumbled Arch"),
                place(PlaceKind::RuinSmall, 1300, "Old Mill"),
                place(PlaceKind::RuinSmall, 1400, "Militia Barracks"),
                place(PlaceKind::RuinSmall, 1500, "Well Court"),
                place(PlaceKind::RuinSmall, 1600, "Signal Tower"),
            ],
        }
    }

    #[test]
    fn spawn_sends_one_wild_pet_per_pet_at_real_places() {
        let plan = make_plan();
        let spawns = pet_spawns(&plan);
        assert_eq!(spawns.len(), 6);
        for spawn in &spawns {
            let npc = wild_pet_builder(&spawn.pet_id, spawn.pos).expect("wild pet npc");
            assert_eq!(npc.alignment, Alignment::Wild);
            assert_eq!(npc.stats.overworld_art.as_deref(), Some(spawn.pet_id.as_str()));
            assert!(is_tameable(&npc.body));
            assert!(npc.agent.is_some());
            assert!(npc.health.is_some());
            assert!(matches!(npc.loot, LootSpec::LootTable(ref t) if t == &overworld_round5::pet(&spawn.pet_id).unwrap().drop_table));
        }

        let bus: EventBus<CreateNpcEvent> = EventBus::default();
        let players: Vec<Vec3<f32>> = spawns.iter().map(|spawn| spawn.pos).collect();
        let spawned = spawn_missing_wild_pets(&plan, &HashSet::new(), &players, &bus);
        assert_eq!(spawned.len(), 6, "spawn one wild individual per pet");
        let events: Vec<CreateNpcEvent> = bus.recv_all().collect();
        assert_eq!(events.len(), 6);
        let mut ids: Vec<String> = events
            .iter()
            .filter_map(|event| event.npc.stats.overworld_art.clone())
            .collect();
        ids.sort();
        let mut expected: Vec<String> = overworld_round5::pets()
            .iter()
            .map(|pet| pet.id.clone())
            .collect();
        expected.sort();
        assert_eq!(ids, expected);

        // No pet near any player -> no spawn.
        let far_bus: EventBus<CreateNpcEvent> = EventBus::default();
        let far = spawn_missing_wild_pets(&plan, &HashSet::new(), &[Vec3::new(-5000.0, -5000.0, 40.0)], &far_bus);
        assert!(far.is_empty());

        // Already spawned ids are not spawned twice.
        let existing: HashSet<String> = ids.into_iter().collect();
        let second = spawn_missing_wild_pets(&plan, &existing, &players, &bus);
        assert!(second.is_empty());
    }

    #[test]
    fn taming_uses_exact_item_and_consumes_one() {
        let owner_pos = Vec3::new(0.0, 0.0, 10.0);
        let mut entities = SpecsWorld::new();
        let e0 = entities.create_entity().build();
        let e1 = entities.create_entity().build();
        let e2 = entities.create_entity().build();
        let e3 = entities.create_entity().build();
        let e4 = entities.create_entity().build();
        let e5 = entities.create_entity().build();
        let candidates = vec![
            TameCandidate {
                entity: e0,
                pos: Vec3::new(1.0, 0.0, 10.0),
                alignment: Alignment::Wild,
                overworld_art: Some("hearth_pup".to_string()),
            },
            TameCandidate {
                entity: e1,
                pos: Vec3::new(1.5, 0.0, 10.0),
                alignment: Alignment::Wild,
                overworld_art: Some("moss_cat".to_string()),
            },
            TameCandidate {
                entity: e2,
                pos: Vec3::new(0.5, 0.0, 10.0),
                alignment: Alignment::Owned(common::uid::Uid(NonZeroU64::new(77).unwrap())),
                overworld_art: Some("hearth_pup".to_string()),
            },
            TameCandidate {
                entity: e3,
                pos: Vec3::new(20.0, 0.0, 10.0),
                alignment: Alignment::Wild,
                overworld_art: Some("hearth_pup".to_string()),
            },
            TameCandidate {
                entity: e4,
                pos: Vec3::new(1.0, 0.0, 10.0),
                alignment: Alignment::Wild,
                overworld_art: Some("griffin".to_string()),
            },
        ];
        let pup_item = overworld_round5::pet("hearth_pup").unwrap().taming_item.clone();
        let cat_item = overworld_round5::pet("moss_cat").unwrap().taming_item.clone();

        let (target, pet_id) = pick_tame_target(owner_pos, &pup_item, &candidates).expect("pup target");
        assert_eq!(target, e0);
        assert_eq!(pet_id, "hearth_pup");

        // Wrong item must not pick a pet, even though it is the right item for
        // a different pet nearby.
        assert!(pick_tame_target(owner_pos, "common.items.food.apple", &candidates).is_none());
        assert!(pick_tame_target(owner_pos, &cat_item, &candidates).is_some());
        // Distant pet is out of range.
        let far = vec![TameCandidate {
            entity: e5,
            pos: Vec3::new(50.0, 0.0, 10.0),
            alignment: Alignment::Wild,
            overworld_art: Some("hearth_pup".to_string()),
        }];
        assert!(pick_tame_target(owner_pos, &pup_item, &far).is_none());

        // Exact item check per pet.
        for pet in overworld_round5::pets() {
            assert!(overworld_round6_pets::can_tame_with_item(Some(&pet.id), &pet.taming_item));
            assert!(!overworld_round6_pets::can_tame_with_item(
                Some(&pet.id),
                "common.items.food.apple"
            ));
        }

        // Inventory: using the taming item removes exactly one, a wrong item
        // is refused.
        let ability_map = AbilityMap::load().read();
        let msm = MaterialStatManifest::load().read();
        let mut inv = Inventory::with_empty();
        let mut carrots = common::comp::Item::new_from_asset_expect("common.items.food.carrot");
        carrots.set_amount(2).unwrap();
        inv.push(carrots).unwrap();
        let carrot_slot = inv
            .slots_with_id()
            .find_map(|(slot, item)| {
                let item = item.as_ref()?;
                (item.item_definition_id().itemdef_id() == Some("common.items.food.carrot"))
                    .then_some(slot)
            })
            .expect("carrot slot");
        assert!(!consume_taming_item(
            &mut inv,
            carrot_slot,
            "common.items.food.apple",
            &ability_map,
            &msm
        ));
        assert_eq!(
            inv.get(carrot_slot).map(|item| item.amount()),
            Some(2),
            "wrong item must not consume"
        );
        assert!(consume_taming_item(
            &mut inv,
            carrot_slot,
            "common.items.food.carrot",
            &ability_map,
            &msm
        ));
        assert_eq!(
            inv.get(carrot_slot).map(|item| item.amount()),
            Some(1),
            "taming consumes one item"
        );
    }

    #[test]
    fn tame_changes_alignment_anchor_and_agent() {
        let mut world = SpecsWorld::new();
        world.insert(IdMaps::new());
        world.insert(GroupManager::default());
        world.register::<common::uid::Uid>();
        world.register::<Alignment>();
        world.register::<AnchorComp>();
        world.register::<Pet>();
        world.register::<Body>();
        world.register::<Agent>();
        world.register::<Group>();
        world.register::<MapMarker>();
        world.register::<Client>();
        world.register::<Stats>();

        let body = overworld_round6_pets::pet_body("dusk_owl").unwrap();
        let mut stats = Stats::new(Content::Plain("Dusk Owl".to_string()), body.clone());
        stats.overworld_art = Some("dusk_owl".to_string());

        let owner = world
            .create_entity()
            .with(Alignment::Npc)
            .build();
        let pet = world
            .create_entity()
            .with(Alignment::Wild)
            .with(body.clone())
            .with(stats)
            .build();
        let (owner_uid, pet_uid) = {
            let mut id_maps = world.write_resource::<IdMaps>();
            let owner_uid = id_maps.allocate(owner);
            let pet_uid = id_maps.allocate(pet);
            let mut uids = world.write_storage::<common::uid::Uid>();
            uids.insert(owner, owner_uid).unwrap();
            uids.insert(pet, pet_uid).unwrap();
            (owner_uid, pet_uid)
        };

        crate::pet::tame_pet(&world, pet, owner);

        let alignments = world.read_storage::<Alignment>();
        assert_eq!(alignments.get(pet), Some(&Alignment::Owned(owner_uid)));
        let anchors = world.read_storage::<AnchorComp>();
        assert!(matches!(anchors.get(pet), Some(AnchorComp::Entity(entity)) if *entity == owner));
        assert!(world.read_storage::<Pet>().get(pet).is_some());
        assert!(world.read_storage::<Agent>().get(pet).is_some());
        let stats = world.read_storage::<Stats>();
        assert_eq!(stats.get(pet).unwrap().overworld_art.as_deref(), Some("dusk_owl"));
        assert_ne!(owner_uid, pet_uid);
    }

    #[test]
    fn save_reload_tamed_pet_and_it_follows_owner() {
        let body = overworld_round6_pets::pet_body("moss_cat").unwrap();
        let save = TamedPetSave {
            pet_id: "moss_cat".to_string(),
            owner_uid: 42,
            name: "Moss Cat".to_string(),
            body: body.clone(),
            pos: [10.0, 4.0, 61.0],
        };
        let path = temp_path("tamed_pet");
        save_tamed_pet(&path, &save).expect("save tamed pet");
        let loaded = load_tamed_pet(&path).expect("load tamed pet");
        let _ = fs::remove_file(&path);
        assert_eq!(loaded, save);
        assert_eq!(loaded.pet_id, "moss_cat");
        assert_eq!(loaded.owner_uid, 42);
        assert_eq!(loaded.body, body);
        let stats = loaded.to_stats();
        assert_eq!(stats.overworld_art.as_deref(), Some("moss_cat"));
        let def = overworld_round6_pets::round5_pet_def(stats.overworld_art.as_deref())
            .expect("restored pet definition");

        // Restored pet follows its owner and stays within a few blocks.
        let mut pet_pos = Vec3::new(loaded.pos[0], loaded.pos[1], loaded.pos[2]);
        let owner_pos = Vec3::new(0.0, 0.0, 60.0);
        let ground = |_: f32, _: f32| Some(60.0_f32);
        let walk = |_: f32, _: f32| true;
        let first = step_pet_follow(def, owner_pos, pet_pos, false, 0.1, ground, walk);
        assert!(first.moved && !first.teleported);
        pet_pos = first.pos;
        for _ in 0..300 {
            pet_pos = step_pet_follow(def, owner_pos, pet_pos, false, 0.1, ground, walk).pos;
        }
        let dist = (pet_pos.xy() - owner_pos.xy()).magnitude();
        assert!(dist <= def.stay_distance + 0.05);
        assert!(dist >= MIN_OWNER_DISTANCE);
    }

    #[test]
    fn follow_sound_is_throttled_per_pet() {
        reset_follow_sound_state();
        let bus: EventBus<Outcome> = EventBus::default();
        assert!(emit_pet_sound(&bus, "hearth_pup", true, Vec3::zero()));
        assert!(emit_pet_sound(&bus, "hearth_pup", false, Vec3::zero()));
        let events: Vec<Outcome> = bus.recv_all().collect();
        assert_eq!(events.len(), 2);
        assert!(matches!(&events[0], Outcome::OverworldSfx { file, .. } if file.contains("hearth_pup_tame")));
        assert!(matches!(&events[1], Outcome::OverworldSfx { file, .. } if file.contains("hearth_pup_follow")));
        assert!(follow_sound_due("hearth_pup", 1, 100.0));
        assert!(!follow_sound_due("hearth_pup", 1, 101.0));
        assert!(follow_sound_due("hearth_pup", 1, 109.0));
        assert!(follow_sound_due("moss_cat", 1, 109.0));
        reset_follow_sound_state();
        assert!(!emit_pet_sound(&bus, "not_a_pet", false, Vec3::zero()));
    }
}
