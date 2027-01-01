//! Player commands for ocean play until dedicated UI exists: `/fish`, `/net`,
//! `/dive`, `/trophy`, `/recipes`, `/cook`, `/use` and `/lever`.

use common::{
    comp::{
        self, ChatType, Content, Inventory, InventoryUpdateBuffer, InventoryUpdateEvent, Item,
        inventory::{
            item::{AbilityMap, MaterialStatManifest},
            slot::InvSlotId,
        },
    },
    event::{CreateNpcEvent, EventBus},
    generation::EntityInfo,
    ocean::{self, VaultOutcome},
    ocean_depths::{self, BaitKind, RodTier},
    ocean_fishing::{self, Catch, NetState, OCEAN_COOKING_RECIPES},
    ocean_round5::{self, CaveCell, PortRole},
    ocean_round6::{self, DepthTier, DivingGear},
    ocean_round7,
    ocean_trench,
    ocean_villages,
    ocean_weather,
    resources::ProgramTime,
    terrain::{Block, BlockKind, SpriteKind},
    uid::Uid,
    vol::ReadVol,
};
use common_net::msg::ServerGeneral;
use common_state::BlockChange;
use specs::{Join, WorldExt};
use std::num::NonZeroU32;
use vek::{Rgb, Vec2, Vec3};

use common::cmd::ServerChatCommand;
use rand::RngExt;
use crate::{
    Server,
    sys::ocean::{FreightState, OceanState, PendingCast},
};

type CmdResult<T> = Result<T, Content>;

fn reply(server: &mut Server, client: specs::Entity, msg: impl Into<String>) {
    server.notify_client(
        client,
        ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(msg.into())),
    );
}

fn current_storm(server: &Server) -> ocean_round7::StormEffects {
    use common::weather::{Weather, WeatherKind};
    let ecs = server.state.ecs();
    let weather = ecs.read_resource::<Weather>();
    let (sea, intensity) = match weather.get_kind() {
        WeatherKind::Storm => (ocean_weather::SeaWeather::Storm, weather.rain.max(weather.wind.magnitude() / 28.0)),
        WeatherKind::Rain => (ocean_weather::SeaWeather::Rain, weather.rain.max(weather.wind.magnitude() / 28.0)),
        WeatherKind::Cloudy => (ocean_weather::SeaWeather::Fog, weather.rain.max(weather.wind.magnitude() / 28.0)),
        WeatherKind::Clear => (ocean_weather::SeaWeather::Clear, 0.2),
    };
    ocean_round7::storm_effects(sea, intensity.clamp(0.2, 1.0))
}

fn uid_of(server: &Server, target: specs::Entity) -> CmdResult<Uid> {
    server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(target)
        .copied()
        .ok_or_else(|| Content::Plain("This command needs a player entity.".to_string()))
}

fn pos_of(server: &Server, target: specs::Entity) -> CmdResult<Vec3<f32>> {
    server
        .state
        .ecs()
        .read_storage::<comp::Pos>()
        .get(target)
        .map(|p| p.0)
        .ok_or_else(|| Content::Plain("This command needs a position.".to_string()))
}

fn has_item(inv: &Inventory, id: &str) -> bool {
    inv.slots()
        .flatten()
        .any(|item| item.item_definition_id().itemdef_id() == Some(id))
}

fn item_count(inv: &Inventory, id: &str) -> u32 {
    inv.slots()
        .flatten()
        .filter(|item| item.item_definition_id().itemdef_id() == Some(id))
        .map(|item| item.amount())
        .sum()
}

fn take_items(
    inv: &mut Inventory,
    id: &str,
    mut need: u32,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> bool {
    if item_count(inv, id) < need {
        return false;
    }
    let ids: Vec<InvSlotId> = inv
        .slots_with_id()
        .filter_map(|(sid, slot)| {
            slot.as_ref()
                .filter(|item| item.item_definition_id().itemdef_id() == Some(id))
                .map(|_| sid)
        })
        .collect();
    for sid in ids {
        if need == 0 {
            break;
        }
        let amount = inv
            .slots_with_id()
            .find_map(|(sid2, slot)| {
                (sid2 == sid)
                    .then(|| slot.as_ref().map(|item| item.amount()))
                    .flatten()
            })
            .unwrap_or(0);
        if amount == 0 {
            continue;
        }
        let take = need.min(amount);
        if let Some(nz) = NonZeroU32::new(take)
            && inv.take_amount(sid, nz, ability_map, msm).is_some()
        {
            need -= take;
        }
    }
    need == 0
}

fn give_item(server: &mut Server, target: specs::Entity, id: &str, amount: u32) -> bool {
    let Ok(mut item) = Item::new_from_asset(id) else {
        return false;
    };
    if item.set_amount(amount).is_err() {
        // Non-stackable item: push copies one at a time.
        let mut all = true;
        for _ in 0..amount {
            let Ok(copy) = Item::new_from_asset(id) else {
                return false;
            };
            let mut storages = server.state.ecs_mut().write_storage::<Inventory>();
            let Some(mut inv) = storages.get_mut(target) else {
                return false;
            };
            if inv.push(copy).is_err() {
                all = false;
                break;
            }
        }
        if all {
            if let Some(buf) = server
                .state
                .ecs_mut()
                .write_storage::<InventoryUpdateBuffer>()
                .get_mut(target)
            {
                buf.push(InventoryUpdateEvent::Craft);
            }
        }
        return all;
    }
    let ok = {
        let mut storages = server.state.ecs_mut().write_storage::<Inventory>();
        let Some(mut inv) = storages.get_mut(target) else {
            return false;
        };
        inv.push(item).is_ok()
    };
    if ok {
        if let Some(buf) = server
            .state
            .ecs_mut()
            .write_storage::<InventoryUpdateBuffer>()
            .get_mut(target)
        {
            buf.push(InventoryUpdateEvent::Craft);
        }
    }
    ok
}

fn consume_item(server: &mut Server, target: specs::Entity, id: &str, amount: u32) -> bool {
    let (ability_map, msm) = {
        let ecs = server.state.ecs();
        (
            (&*ecs.read_resource::<AbilityMap>()).clone(),
            (&*ecs.read_resource::<MaterialStatManifest>()).clone(),
        )
    };
    let mut storages = server.state.ecs_mut().write_storage::<Inventory>();
    let Some(mut inv) = storages.get_mut(target) else {
        return false;
    };
    take_items(&mut inv, id, amount, &ability_map, &msm)
}

fn best_rod(inv: &Inventory, level: u32) -> Option<RodTier> {
    RodTier::ALL
        .into_iter()
        .rev()
        .filter(|rod| ocean_round7::rod_unlocked(*rod, level))
        .find(|rod| has_item(inv, rod.item_id()))
        .or_else(|| {
            (level >= 1
                || has_item(inv, "common.items.weapons.tool.fishing_rod"))
                .then_some(RodTier::Basic)
        })
}

fn record_and_give(server: &mut Server, client: specs::Entity, target: specs::Entity, catch: Catch) {
    let uid = match uid_of(server, target) {
        Ok(uid) => uid,
        Err(_) => return,
    };
    if !give_item(server, target, &catch.item_id, 1) {
        reply(server, client, "Your inventory is full.".to_string());
        return;
    }
    let name = catch.species.replace('_', " ");
    let msg = if catch.trophy {
        format!("Caught {} {:.1} kg - TROPHY CATCH!", name, catch.weight_kg)
    } else {
        format!("Caught {} {:.1} kg", name, catch.weight_kg)
    };
    reply(server, client, msg);
    let (new_record, levels_gained, new_level) = {
        let mut state = server
            .state
            .ecs_mut()
            .write_resource::<OceanState>();
        let runtime = state.player_mut(uid);
        let new_record = runtime.trophies.record(&catch);
        let levels_gained = runtime.skill.add_xp(ocean_depths::catch_xp(&catch));
        let new_level = runtime.skill.level;
        state.save();
        (new_record, levels_gained, new_level)
    };
    if levels_gained > 0 {
        reply(
            server,
            client,
            format!("Fishing skill up! You are now level {}.", new_level),
        );
    }
    if new_record {
        reply(
            server,
            client,
            format!("New trophy record for {}: {:.1} kg", name, catch.weight_kg),
        );
    }
}

pub fn handle_fish(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let pos = pos_of(server, target)?;
    let now = server.state().get_program_time();
    {
        let state = server.state.ecs().read_resource::<OceanState>();
        if state.player(uid).is_some_and(|p| p.cast.is_some()) {
            return Err(Content::Plain("You already have a line in the water.".to_string()));
        }
    }
    let spot = {
        let terrain = server.state().terrain();
        ocean_fishing::nearby_sea_water(&terrain, pos)
    };
    let Some((water_pos, depth, zone)) = spot else {
        return Err(Content::Plain(
            "No sea water within reach. Stand near the coast, a dock or a boat.".to_string(),
        ));
    };
    if depth < 1.0 {
        return Err(Content::Plain("The water is too shallow to fish here.".to_string()));
    }
    let skill_level = {
        let state = server.state.ecs().read_resource::<OceanState>();
        state.player(uid).map(|p| p.skill.level).unwrap_or(1)
    };
    let (rod, bait) = {
        let ecs = server.state.ecs();
        let inventories = ecs.read_storage::<Inventory>();
        let inv = inventories
            .get(target)
            .ok_or_else(|| Content::Plain("No inventory.".to_string()))?;
        let rod = best_rod(inv, skill_level).ok_or_else(|| {
            Content::Plain("You need a fishing rod. Craft a basic rod or use a fishing rod.".to_string())
        })?;
        let requested = args.first().map(|s| s.to_ascii_lowercase());
        let bait = match requested.as_deref() {
            None | Some("none") => BaitKind::None,
            Some(name) => {
                let kind = match name {
                    "worm" => BaitKind::Worm,
                    "glow" => BaitKind::Glow,
                    "storm" => BaitKind::Storm,
                    _ => {
                        return Err(Content::Plain(format!(
                            "Unknown bait '{}'. Use worm, glow, storm or none.",
                            name
                        )));
                    }
                };
                if !has_item(inv, kind.item_id().unwrap_or("")) {
                    return Err(Content::Plain(format!(
                        "You have no {} in your inventory.",
                        kind.name()
                    )));
                }
                kind
            }
        };
        (rod, bait)
    };
    if let Some(bait_id) = bait.item_id() {
        consume_item(server, target, bait_id, 1);
    }
    {
        let mut state = server
            .state
            .ecs_mut()
            .write_resource::<OceanState>();
        state.player_mut(uid).cast = Some(PendingCast {
            ready_at: now + 2.0,
            zone,
            depth,
            rod,
            bait,
        });
    }
    reply(
        server,
        client,
        format!(
            "Cast your line into the {} water ({:.0} blocks deep at {}) with {} and {}. Wait for the bite...",
            zone.replace('_', " "),
            depth,
            water_pos,
            rod.name(),
            bait.name()
        ),
    );
    Ok(())
}

pub fn handle_net(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let action = args.first().map(|s| s.to_ascii_lowercase());
    let mode = action.as_deref().unwrap_or("toggle");
    let mut hauled = Vec::new();
    let mut deployed_state = None;
    {
        let mut state = server
            .state
            .ecs_mut()
            .write_resource::<OceanState>();
        let runtime = state.player_mut(uid);
        match mode {
            "haul" => {
                hauled = runtime.net.haul();
                deployed_state = Some(false);
            }
            "deploy" => {
                runtime.net = NetState::default();
                runtime.net.deploy();
                deployed_state = Some(true);
            }
            "status" => {
                deployed_state = Some(runtime.net.deployed);
            }
            _ => {
                if runtime.net.deployed {
                    hauled = runtime.net.haul();
                    deployed_state = Some(false);
                } else {
                    runtime.net = NetState::default();
                    runtime.net.deploy();
                    deployed_state = Some(true);
                }
            }
        }
    }
    if let Some(deployed) = deployed_state {
        let msg = if !hauled.is_empty() {
            format!("Hauled your net with {} catch(es).", hauled.len())
        } else if deployed {
            "Net deployed. Sail or move to fill it; it catches every 8 seconds.".to_string()
        } else {
            "Net hauled in and empty.".to_string()
        };
        reply(server, client, msg);
    }
    for catch in hauled {
        record_and_give(server, client, target, catch);
    }
    Ok(())
}

pub fn handle_dive(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let mut dive = false;
    {
        let mut state = server
            .state
            .ecs_mut()
            .write_resource::<OceanState>();
        let runtime = state.player_mut(uid);
        runtime.dive_mode = !runtime.dive_mode;
        dive = runtime.dive_mode;
    }
    let gear = {
        let ecs = server.state.ecs();
        let inventories = ecs.read_storage::<Inventory>();
        inventories
            .get(target)
            .map(|inv| DivingGear {
                mask: has_item(inv, ocean_round6::MASK_ITEM),
                fins: has_item(inv, ocean_round6::FINS_ITEM),
                lantern: has_item(inv, ocean_round6::LANTERN_ITEM),
                air_bladder: has_item(inv, ocean_round6::BLADDER_ITEM),
                pressure_suit: has_item(inv, ocean_round6::SUIT_ITEM),
                heat_suit: has_item(inv, ocean_round6::HEAT_ITEM),
                diving_bell: has_item(inv, ocean::DIVING_BELL_ITEM_ID),
            })
            .unwrap_or_default()
    };
    let (breath, max_breath, drowning) = {
        let state = server.state.ecs().read_resource::<OceanState>();
        state.dive_breath(uid).unwrap_or((
            ocean_round6::breath_capacity(&gear),
            ocean_round6::breath_capacity(&gear),
            false,
        ))
    };
    let pos = pos_of(server, target)?;
    let depth = {
        let terrain = server.state().terrain();
        ocean_fishing::nearby_sea_water(&terrain, pos)
            .map(|(_, depth, _)| depth)
            .unwrap_or(0.0)
    };
    let tier = ocean_round6::depth_tier(depth);
    let tide = ocean_weather::tide_offset(server.state().get_program_time() as f32);
    let safe = if gear.pressure_suit && gear.air_bladder {
        DepthTier::Abyss.max_safe_depth()
    } else if gear.pressure_suit {
        DepthTier::Deep.max_safe_depth()
    } else if gear.mask || gear.diving_bell {
        DepthTier::Reef.max_safe_depth()
    } else {
        DepthTier::Shallow.max_safe_depth()
    };
    reply(
        server,
        client,
        format!(
            "Dive mode {}. Breath {:.0}/{:.0}s{} (mask={}, fins={}, lantern={}, bladder={}, suit={}, bell={}). Depth {:.0} [{} tier], safe to {:.0}. Tide {:+.1}. Deep loot: {}.",
            if dive { "ON" } else { "OFF" },
            breath,
            max_breath,
            if drowning { " - DROWNING" } else { "" },
            gear.mask,
            gear.fins,
            gear.lantern,
            gear.air_bladder,
            gear.pressure_suit,
            gear.diving_bell,
            depth,
            tier.name(),
            safe,
            tide,
            ocean_round6::deep_loot(depth).unwrap_or("none at this depth (deep water only)")
        ),
    );
    Ok(())
}

pub fn handle_trophy(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let lines: Option<Vec<String>> = {
        let state = server.state.ecs().read_resource::<OceanState>();
        state.player(uid).map(|runtime| {
            let mut list: Vec<&Catch> = runtime.trophies.all();
            list.sort_by(|a, b| {
                b.weight_kg
                    .partial_cmp(&a.weight_kg)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            list.into_iter()
                .map(|c| {
                    format!(
                        "{} {:.1} kg{}",
                        c.species.replace('_', " "),
                        c.weight_kg,
                        if c.trophy { " [TROPHY]" } else { "" }
                    )
                })
                .collect()
        })
    };
    let Some(lines) = lines else {
        reply(server, client, "Trophy record: no catches yet.".to_string());
        return Ok(());
    };
    if lines.is_empty() {
        reply(
            server,
            client,
            "Trophy record: no catches yet. Use /fish near sea water or /net on a boat.",
        );
        return Ok(());
    }
    reply(
        server,
        client,
        format!(
            "Trophy record ({} species): {}",
            lines.len(),
            lines.join(", ")
        ),
    );
    Ok(())
}

pub fn handle_recipes(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let _ = target;
    let lines: Vec<String> = OCEAN_COOKING_RECIPES
        .iter()
        .map(|r| {
            let inputs = r
                .inputs
                .iter()
                .map(|(id, n)| {
                    format!("{}x{}", id.rsplit('.').next().unwrap_or(id), n)
                })
                .collect::<Vec<_>>()
                .join(" + ");
            format!("{} -> {}", r.id, inputs)
        })
        .collect();
    reply(
        server,
        client,
        format!("Ocean cooking recipes: {}", lines.join("; ")),
    );
    Ok(())
}

pub fn handle_cook(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let Some(recipe_id) = args.first() else {
        return handle_recipes(server, client, target, args, &ServerChatCommand::Recipes);
    };
    let recipe = ocean_fishing::ocean_recipe(recipe_id)
        .ok_or_else(|| Content::Plain(format!("Unknown ocean recipe '{}'. Use /recipes.", recipe_id)))?;
    let (ability_map, msm) = {
        let ecs = server.state.ecs();
        (
            (&*ecs.read_resource::<AbilityMap>()).clone(),
            (&*ecs.read_resource::<MaterialStatManifest>()).clone(),
        )
    };
    {
        let ecs = server.state.ecs();
        let inventories = ecs.read_storage::<Inventory>();
        let inv = inventories
            .get(target)
            .ok_or_else(|| Content::Plain("No inventory.".to_string()))?;
        for (id, need) in recipe.inputs {
            if item_count(inv, id) < *need {
                return Err(Content::Plain(format!(
                    "Missing {} x{} for {}.",
                    id.rsplit('.').next().unwrap_or(id),
                    need,
                    recipe.id
                )));
            }
        }
    }
    {
        let mut storages = server.state.ecs_mut().write_storage::<Inventory>();
        let mut inv = storages
            .get_mut(target)
            .ok_or_else(|| Content::Plain("No inventory.".to_string()))?;
        for (id, need) in recipe.inputs {
            if !take_items(&mut inv, id, *need, &ability_map, &msm) {
                return Err(Content::Plain(format!("Could not take {} from your inventory.", id)));
            }
        }
    }
    if !give_item(server, target, recipe.output, 1) {
        return Err(Content::Plain("Your inventory is full.".to_string()));
    }
    reply(
        server,
        client,
        format!(
            "Cooked {} ({}).",
            recipe.id,
            recipe.output.rsplit('.').next().unwrap_or(recipe.output)
        ),
    );
    Ok(())
}

fn city_base(city_id: &str, variant: u8, wpos: Vec2<i32>) -> Option<(ocean::SunkenCityLayout, Vec3<i32>)> {
    let layout = ocean::generate_city_variant(city_id, variant)?;
    let floor_z = world::config::CONFIG.sea_level as i32
        - ocean::city_by_id(city_id).map_or(16, |d| d.depth);
    let base = Vec3::new(
        wpos.x - layout.bounds.x / 2,
        wpos.y - layout.bounds.y / 2,
        floor_z,
    );
    Some((layout, base))
}

fn nearest_city_layout(
    server: &Server,
    pos: Vec3<f32>,
) -> Option<(String, ocean::SunkenCityLayout, Vec3<i32>, u8)> {
    let mut best: Option<(f32, String, ocean::SunkenCityLayout, Vec3<i32>, u8)> = None;
    for city in server.world().ocean_cities() {
        for variant in 0..ocean::CITY_VARIANTS {
            if let Some((layout, base)) = city_base(city.city_id, variant, city.wpos) {
                let center = base.map(|e| e as f32) + Vec3::new(layout.bounds.x as f32 / 2.0, layout.bounds.y as f32 / 2.0, 0.0);
                let dist = Vec2::new(pos.x - center.x, pos.y - center.y).magnitude();
                if best.as_ref().is_none_or(|(bd, _, _, _, _)| dist < *bd) {
                    best = Some((
                        dist,
                        format!("{}:v{}", city.city_id, variant),
                        layout,
                        base,
                        variant,
                    ));
                }
            }
        }
    }
    best.and_then(|(dist, key, layout, base, variant)| {
        (dist < 120.0).then_some((key, layout, base, variant))
    })
}

fn city_vault_state(server: &mut Server, city_key: &str, layout: &ocean::SunkenCityLayout) -> VaultOutcomeCheck {
    let Some(vault) = &layout.vault else {
        return VaultOutcomeCheck::None;
    };
    let mut state = server
        .state
        .ecs_mut()
        .write_resource::<OceanState>();
    let entry = state
        .vaults
        .entry(city_key.to_owned())
        .or_insert_with(|| ocean::VaultState::new(vault.sequence.clone()));
    VaultOutcomeCheck::Vault(entry.clone())
}

enum VaultOutcomeCheck {
    None,
    Vault(ocean::VaultState),
}

pub fn handle_lever(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = pos_of(server, target)?;
    let Some((city_key, layout, base, variant)) = nearest_city_layout(server, pos) else {
        return Err(Content::Plain("No drowned city vault within reach.".to_string()));
    };
    let Some(vault) = &layout.vault else {
        return Err(Content::Plain("This city has no sealed vault.".to_string()));
    };
    let lever_index = if let Some(index) = args.first().and_then(|s| s.parse::<usize>().ok()) {
        index
    } else {
        // Pick the lever nearest the player.
        vault
            .levers
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let pa = base + **a;
                let pb = base + **b;
                let da = Vec2::new(pos.x - pa.x as f32, pos.y - pa.y as f32).magnitude();
                let db = Vec2::new(pos.x - pb.x as f32, pos.y - pb.y as f32).magnitude();
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i)
            .unwrap_or(0)
    };
    if lever_index >= vault.levers.len() {
        return Err(Content::Plain(format!("Lever index must be 0..{}.", vault.levers.len() - 1)));
    }
    let lever_pos = base + vault.levers[lever_index];
    let dist = Vec2::new(pos.x - lever_pos.x as f32, pos.y - lever_pos.y as f32).magnitude();
    if dist > 12.0 {
        return Err(Content::Plain("Move closer to the vault levers.".to_string()));
    }
    let gear = {
        let ecs = server.state.ecs();
        let inventories = ecs.read_storage::<Inventory>();
        inventories
            .get(target)
            .map(|inv| DivingGear {
                mask: has_item(inv, ocean_round6::MASK_ITEM),
                fins: has_item(inv, ocean_round6::FINS_ITEM),
                lantern: has_item(inv, ocean_round6::LANTERN_ITEM),
                air_bladder: has_item(inv, ocean_round6::BLADDER_ITEM),
                pressure_suit: has_item(inv, ocean_round6::SUIT_ITEM),
                heat_suit: has_item(inv, ocean_round6::HEAT_ITEM),
                diving_bell: has_item(inv, ocean::DIVING_BELL_ITEM_ID),
            })
            .unwrap_or_default()
    };
    let missing = ocean_round7::missing_vault_gate_gear(&gear);
    if !missing.is_empty() {
        return Err(Content::Plain(format!(
            "The sanctum vault gate rejects you. Missing dive gear: {}.",
            missing.join(", ")
        )));
    }
    let outcome = {
        let mut state = server
            .state
            .ecs_mut()
            .write_resource::<OceanState>();
        let vault_state = state
            .vaults
            .entry(city_key.clone())
            .or_insert_with(|| ocean::VaultState::new(vault.sequence.clone()));
        vault_state.pull(lever_index)
    };
    let msg = match outcome {
        VaultOutcome::Progress => "The lever clicks. The vault mechanism moves.".to_string(),
        VaultOutcome::Open => {
            let door = base + vault.door_pos;
            server
                .state
                .ecs_mut()
                .write_resource::<BlockChange>()
                .set(door, common::terrain::Block::air(common::terrain::SpriteKind::Empty));
            server
                .state
                .ecs_mut()
                .write_resource::<BlockChange>()
                .set(door + Vec3::unit_z(), common::terrain::Block::air(common::terrain::SpriteKind::Empty));
            format!("The vault opens! Use /use at the treasury chest in this city ({variant}) to loot it.")
        }
        VaultOutcome::Reset => "The wrong lever resets the vault sequence.".to_string(),
    };
    reply(server, client, msg);
    Ok(())
}

pub fn handle_use(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = pos_of(server, target)?;
    // Carved cave chest check first.
    let cave_uid = uid_of(server, target)?;
    let cave = {
        let state = server.state.ecs().read_resource::<OceanState>();
        state.carved_caves.get(&cave_uid).cloned()
    };
    if let Some(plan) = cave {
        let chest = plan.chest_pos;
        let dist = Vec2::new(chest.x as f32 - pos.x, chest.y as f32 - pos.y).magnitude();
        if dist <= 10.0 && (chest.z - pos.z.floor() as i32).abs() <= 8 {
            let key = format!("cave:{}:{}:{}", cave_uid.0, plan.kind.id(), plan.seed);
            {
                let state = server.state.ecs().read_resource::<OceanState>();
                if state.opened_chests.contains(&key) {
                    return Err(Content::Plain("This cave chest is already empty.".to_string()));
                }
            }
            let loot = ocean_round5::cave_chest_loot(plan.kind, plan.seed);
            let mut given = Vec::new();
            for (id, amount) in loot {
                if give_item(server, target, id, amount) {
                    given.push(format!("{} x{}", id.rsplit('.').next().unwrap_or(id), amount));
                }
            }
            if given.is_empty() {
                return Err(Content::Plain("Your inventory is full.".to_string()));
            }
            {
                let mut state = server.state.ecs_mut().write_resource::<OceanState>();
                state.opened_chests.insert(key);
            }
            server
                .state
                .ecs_mut()
                .write_resource::<BlockChange>()
                .set(chest, Block::air(SpriteKind::Empty));
            reply(
                server,
                client,
                format!("Opened the {} cave chest: {}.", plan.kind.name(), given.join(", ")),
            );
            return Ok(());
        }
    }
    let Some((city_key, layout, base, _variant)) = nearest_city_layout(server, pos) else {
        return Err(Content::Plain("No drowned city feature within reach.".to_string()));
    };
    let p2 = Vec2::new(pos.x, pos.y);
    let dist2 = |p: Vec3<i32>| {
        Vec2::new(p.x as f32 - p2.x, p.y as f32 - p2.y).magnitude()
    };
    // Levers before chests, so standing at a lever pulls it.
    if let Some(vault) = &layout.vault {
        if let Some((idx, lever)) = vault
            .levers
            .iter()
            .enumerate()
            .map(|(i, l)| (i, base + *l))
            .filter(|(_, p)| dist2(*p) <= 8.0)
            .min_by(|(_, a), (_, b)| {
                dist2(*a)
                    .partial_cmp(&dist2(*b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            return handle_lever(
                server,
                client,
                target,
                vec![idx.to_string()],
                &ServerChatCommand::Lever,
            );
        }
    }
    // Prison cell / key.
    if let Some(cell) = layout
        .prison_cells
        .iter()
        .find(|c| dist2(base + c.pos) <= 8.0 || dist2(base + c.key_chest_pos) <= 8.0)
    {
        let has_key = {
            let ecs = server.state.ecs();
            ecs.read_storage::<Inventory>()
                .get(target)
                .is_some_and(|inv| has_item(inv, "common.items.ocean.dive_finds.cell_key"))
        };
        if !has_key {
            return Err(Content::Plain(
                "The cell is locked. Find a Drowned Cell Key in a prison key chest.".to_string(),
            ));
        }
        let (ability_map, msm) = {
            let ecs = server.state.ecs();
            (
                (&*ecs.read_resource::<AbilityMap>()).clone(),
                (&*ecs.read_resource::<MaterialStatManifest>()).clone(),
            )
        };
        {
            let mut storages = server.state.ecs_mut().write_storage::<Inventory>();
            if let Some(mut inv) = storages.get_mut(target) {
                take_items(&mut inv, "common.items.ocean.dive_finds.cell_key", 1, &ability_map, &msm);
            }
        }
        reply(server, client, "You unlock the prison cell with the Drowned Cell Key.");
        return Ok(());
    }
    // Chests.
    if let Some((chest, position)) = layout
        .chests
        .iter()
        .map(|c| (c, base + c.pos))
        .filter(|(_, p)| dist2(*p) <= 12.0)
        .min_by(|(_, a), (_, b)| {
            dist2(*a)
                .partial_cmp(&dist2(*b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    {
        let key = format!("{}:{}:{}:{}:{}", city_key, chest.pos.x, chest.pos.y, chest.pos.z, chest.loot_table);
        if chest.room_id.starts_with("treasury") {
            let open = {
                let state = server.state.ecs().read_resource::<OceanState>();
                state
                    .vaults
                    .get(&city_key)
                    .is_some_and(|v| v.open)
            };
            if !open {
                return Err(Content::Plain(
                    "The treasury chest is behind the sealed vault. Pull the three levers in the right order."
                        .to_string(),
                ));
            }
        }
        {
            let state = server.state.ecs().read_resource::<OceanState>();
            if state.opened_chests.contains(&key) {
                return Err(Content::Plain("This chest is already empty.".to_string()));
            }
        }
        let roll = {
            use rand::RngExt;
            rand::rng().random::<f32>()
        };
        let loot = ocean::roll_city_chest(&chest.loot_table, roll);
        let mut given = Vec::new();
        for (id, amount) in loot {
            if give_item(server, target, &id, amount) {
                given.push(format!("{} x{}", id.rsplit('.').next().unwrap_or(&id), amount));
            }
        }
        if given.is_empty() {
            return Err(Content::Plain("Your inventory is full.".to_string()));
        }
        {
            let mut state = server.state.ecs_mut().write_resource::<OceanState>();
            state.opened_chests.insert(key);
            state.save();
        }
        reply(
            server,
            client,
            format!("Opened the {} chest: {}.", chest.room_id, given.join(", ")),
        );
        return Ok(());
    }
    // Arena altar.
    if let Some(arena) = &layout.arena {
        let center = base + arena.center;
        if dist2(center) <= (arena.radius + 6) as f32 {
            reply(
                server,
                client,
                "The glow-coral altar hums. The Leviathan guardian rises in the sanctum arena - be ready to fight!"
                    .to_string(),
            );
            return Ok(());
        }
    }
    Err(Content::Plain(
        "Nothing to use here. Stand near a chest, prison cell, lever or altar in a drowned city."
            .to_string(),
    ))
}

// Keep the import used when the city layout has no vault.
#[allow(dead_code)]
fn _unused_vault_state(server: &mut Server, key: &str, layout: &ocean::SunkenCityLayout) {
    let _ = city_vault_state(server, key, layout);
}

fn game_day(server: &Server) -> u32 {
    ((server.state().get_program_time() / 600.0).floor() as u32).max(0) + 1
}

fn nearest_village(server: &Server, pos: Vec3<f32>) -> Option<(usize, Vec2<i32>)> {
    let p = Vec2::new(pos.x, pos.y);
    server
        .world()
        .fishing_villages()
        .into_iter()
        .map(|v| {
            (
                Vec2::new(v.wpos.x as f32, v.wpos.y as f32).distance(p),
                v.village_index,
                v.wpos,
            )
        })
        .filter(|(d, _, _)| *d <= 140.0)
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, idx, wpos)| (idx, wpos))
}

pub fn handle_skill(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let (skill, rod) = {
        let state = server.state.ecs().read_resource::<OceanState>();
        let skill = state.player(uid).map(|p| p.skill).unwrap_or_default();
        let ecs = server.state.ecs();
        let inventories = ecs.read_storage::<Inventory>();
        let rod = inventories.get(target).and_then(|inv| best_rod(inv, skill.level));
        (skill, rod)
    };
    let next = ocean_depths::FishingSkill::xp_for_next(skill.level);
    let rods: Vec<&str> = RodTier::ALL
        .iter()
        .filter(|r| skill.level >= r.level_req())
        .map(|r| r.name())
        .collect();
    let leg: Vec<&str> = ocean_depths::LEGENDARY_FISH
        .iter()
        .filter(|l| skill.level >= l.level_req)
        .map(|l| l.name)
        .collect();
    reply(
        server,
        client,
        format!(
            "Fishing level {} ({}), XP {}/{}. Rod in pack: {}. Rods unlocked: {}. Legendary fish unlocked: {}. Rare fish unlock at level 4, epic at level 7.",
            skill.level,
            skill.title(),
            skill.xp,
            next,
            rod.map(|r| r.name()).unwrap_or("none"),
            rods.join(", "),
            if leg.is_empty() { "none yet".to_string() } else { leg.join(", ") }
        ),
    );
    Ok(())
}

pub fn handle_village(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = pos_of(server, target)?;
    let Some((idx, _wpos)) = nearest_village(server, pos) else {
        return Err(Content::Plain("No fishing village within reach.".to_string()));
    };
    let day = game_day(server);
    let def = ocean_villages::villages()
        .get(idx)
        .ok_or_else(|| Content::Plain("Unknown fishing village.".to_string()))?;
    if let Some(query) = args.first() {
        let q = query.to_ascii_lowercase();
        let Some(worker) = def.workers.iter().find(|w| {
            w.id.to_ascii_lowercase().contains(&q)
                || w.job.label().to_ascii_lowercase().contains(&q)
                || w.name.to_ascii_lowercase().contains(&q)
        }) else {
            return Err(Content::Plain(format!(
                "No worker matching '{}' at {}.",
                query, def.name
            )));
        };
        reply(
            server,
            client,
            format!(
                "{}: {}",
                worker.name,
                ocean_depths::worker_dialogue(idx, worker.job, day)
            ),
        );
        return Ok(());
    }
    let workers: Vec<String> = def
        .workers
        .iter()
        .map(|w| format!("{} ({})", w.name, w.job.label()))
        .collect();
    let prices = ocean_depths::daily_price_report(idx, day)
        .into_iter()
        .map(|(fish, price)| format!("{} {}c", fish.replace('_', " "), price))
        .collect::<Vec<_>>()
        .join(", ");
    let offer = ocean_depths::village_boat_offer(idx, day);
    let raid = ocean_depths::raid_for_day(day)
        .filter(|r| r.village_index == idx)
        .map(|r| format!(" RAID ACTIVE: wave {} - use /defend to help!", r.wave))
        .unwrap_or_default();
    reply(
        server,
        client,
        format!(
            "{} (day {}). Workers: {}. Today's catch prices: {}. Boat for sale: {} coins (/boat buy).{}",
            def.name,
            day,
            workers.join(", "),
            prices,
            offer.map(|o| o.price_coins).unwrap_or(0),
            raid
        ),
    );
    Ok(())
}

pub fn handle_boat(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = pos_of(server, target)?;
    let Some((idx, _)) = nearest_village(server, pos) else {
        return Err(Content::Plain("No fishing village within reach.".to_string()));
    };
    let day = game_day(server);
    let offer = ocean_depths::village_boat_offer(idx, day)
        .ok_or_else(|| Content::Plain("No boat for sale here.".to_string()))?;
    let buy = args.first().is_some_and(|a| a.eq_ignore_ascii_case("buy"));
    if !buy {
        reply(
            server,
            client,
            format!(
                "The village sells a fishing boat for {} coins today. Use /boat buy to purchase it.",
                offer.price_coins
            ),
        );
        return Ok(());
    }
    let has_coins = {
        let ecs = server.state.ecs();
        let inventories = ecs.read_storage::<Inventory>();
        inventories
            .get(target)
            .is_some_and(|inv| item_count(inv, ocean_depths::COIN_ITEM_ID) >= offer.price_coins)
    };
    if !has_coins {
        return Err(Content::Plain(format!(
            "You need {} coins to buy the boat.",
            offer.price_coins
        )));
    }
    if !consume_item(server, target, ocean_depths::COIN_ITEM_ID, offer.price_coins) {
        return Err(Content::Plain("Could not take the coins.".to_string()));
    }
    if !give_item(server, target, offer.item_id, 1) {
        give_item(server, target, ocean_depths::COIN_ITEM_ID, offer.price_coins);
        return Err(Content::Plain("Your inventory is full.".to_string()));
    }
    reply(
        server,
        client,
        format!("Bought a fishing boat for {} coins.", offer.price_coins),
    );
    Ok(())
}

pub fn handle_quest(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let pos = pos_of(server, target)?;
    let stage = {
        let state = server.state.ecs().read_resource::<OceanState>();
        state.player(uid).map(|p| p.quest_stage).unwrap_or(0)
    };
    let Some(q) = ocean_depths::quest_def(stage) else {
        reply(server, client, "All three village fishing quests are complete.");
        return Ok(());
    };
    let Some((idx, _)) = nearest_village(server, pos) else {
        return Err(Content::Plain(format!(
            "Go to {} for quest '{}'.",
            ocean_villages::villages()
                .get(q.village_index)
                .map(|v| v.name.as_str())
                .unwrap_or("the village"),
            q.title
        )));
    };
    if idx != q.village_index {
        return Err(Content::Plain(format!(
            "Quest '{}' is given at {}, not here.",
            q.title,
            ocean_villages::villages()
                .get(q.village_index)
                .map(|v| v.name.as_str())
                .unwrap_or("the village")
        )));
    }
    let have = {
        let ecs = server.state.ecs();
        let inventories = ecs.read_storage::<Inventory>();
        inventories
            .get(target)
            .map(|inv| item_count(inv, q.goal_item))
            .unwrap_or(0)
    };
    match ocean_depths::turn_in_quest(stage, |_| have) {
        Ok(ocean_depths::QuestOutcome::InProgress { have, need }) => {
            reply(
                server,
                client,
                format!(
                    "Quest '{}': bring {} x{} (you have {}). Reward: {} coins{}.",
                    q.title,
                    q.goal_item.rsplit('.').next().unwrap_or(q.goal_item),
                    need,
                    have,
                    q.reward_coins,
                    q.reward_item
                        .map(|(id, n)| format!(" + {} x{}", id.rsplit('.').next().unwrap_or(id), n))
                        .unwrap_or_default()
                ),
            );
            Ok(())
        }
        Ok(ocean_depths::QuestOutcome::Completed { stage: next, finished, reward_coins }) => {
            if !consume_item(server, target, q.goal_item, q.goal_count) {
                return Err(Content::Plain("Could not take the quest catch.".to_string()));
            }
            give_item(server, target, ocean_depths::COIN_ITEM_ID, reward_coins);
            if let Some((id, n)) = q.reward_item {
                give_item(server, target, id, n);
            }
            {
                let mut state = server.state.ecs_mut().write_resource::<OceanState>();
                state.player_mut(uid).quest_stage = next;
                state.save();
            }
            reply(
                server,
                client,
                format!(
                    "Quest '{}' complete! Received {} coins{}.{}",
                    q.title,
                    reward_coins,
                    q.reward_item
                        .map(|(id, n)| format!(" and {} x{}", id.rsplit('.').next().unwrap_or(id), n))
                        .unwrap_or_default(),
                    if finished { " All three village quests are done." } else { " Speak to the next village for the next quest." }
                ),
            );
            Ok(())
        }
        Err(e) => Err(Content::Plain(e.to_string())),
    }
}

pub fn handle_defend(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let pos = pos_of(server, target)?;
    let day = game_day(server);
    let Some(raid) = ocean_depths::raid_for_day(day) else {
        return Err(Content::Plain("No village is being raided right now.".to_string()));
    };
    let Some((idx, _)) = nearest_village(server, pos) else {
        return Err(Content::Plain("No fishing village within reach.".to_string()));
    };
    if idx != raid.village_index {
        return Err(Content::Plain(format!(
            "Only {} is under raid today.",
            ocean_villages::villages()
                .get(raid.village_index)
                .map(|v| v.name.as_str())
                .unwrap_or("a village")
        )));
    }
    let (hits, done, payout) = {
        let mut state = server.state.ecs_mut().write_resource::<OceanState>();
        let runtime = state.player_mut(uid);
        if runtime.raid_day != day {
            runtime.raid_day = day;
            runtime.raid_hits = 0;
            runtime.raid_done = false;
        }
        let (next_hits, done) = ocean_depths::defend_raid(&raid, runtime.raid_hits);
        runtime.raid_hits = next_hits;
        if done && !runtime.raid_done {
            runtime.raid_done = true;
            (next_hits, done, raid.reward_coins)
        } else {
            (next_hits, done, 0)
        }
    };
    if payout > 0 {
        give_item(server, target, ocean_depths::COIN_ITEM_ID, payout);
        reply(
            server,
            client,
            format!("You drive off the raiders! The village rewards you with {} coins.", payout),
        );
    } else if !done {
        reply(
            server,
            client,
            format!(
                "You strike down a raider. Defense progress {}/{}. Keep fighting!",
                hits, raid.hits_needed
            ),
        );
    } else {
        reply(server, client, "The village raid is already beaten. Rest easy.");
    }
    Ok(())
}

pub fn handle_resist(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let now = server.state().get_program_time();
    {
        let mut state = server.state.ecs_mut().write_resource::<OceanState>();
        state.player_mut(uid).siren_resist_until = now + 12.0;
    }
    reply(
        server,
        client,
        "You cover your ears and resist the siren song for 12 seconds. Hold steady!",
    );
    Ok(())
}

pub fn handle_map(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let pos = pos_of(server, target)?;
    let now = server.state().get_program_time();
    let has_map = {
        let ecs = server.state.ecs();
        let inventories = ecs.read_storage::<Inventory>();
        inventories
            .get(target)
            .is_some_and(|inv| has_item(inv, "common.items.ocean.tools.treasure_map"))
    };
    if !has_map {
        return Err(Content::Plain(
            "You need a Buried Treasure Map in your inventory. Use /map to read it.".to_string(),
        ));
    }
    let (spot, fresh) = {
        let mut state = server.state.ecs_mut().write_resource::<OceanState>();
        let runtime = state.player_mut(uid);
        let fresh = runtime.treasure.is_none();
        if fresh {
            let seed = uid.0.get().wrapping_mul(0x9E37_79B9)
                ^ (now as u64).wrapping_mul(0x1000_0001);
            runtime.treasure = Some(ocean_depths::TreasureSpot::new(seed, pos));
        }
        (runtime.treasure.expect("treasure spot"), fresh)
    };
    reply(
        server,
        client,
        format!(
            "{} The map marks a dig spot at {} ({}). Use /dig when you reach it.",
            if fresh { "You read the salt-stained map." } else { "You check the map again." },
            spot.dig_pos(),
            spot.clue()
        ),
    );
    Ok(())
}

pub fn handle_dig(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let pos = pos_of(server, target)?;
    let spot = {
        let mut state = server.state.ecs_mut().write_resource::<OceanState>();
        let runtime = state.player_mut(uid);
        let Some(spot) = runtime.treasure else {
            return Err(Content::Plain(
                "You have no dig spot. Use /map with a Buried Treasure Map first.".to_string(),
            ));
        };
        let dig = spot.dig_pos();
        let dist = Vec2::new(dig.x as f32 - pos.x, dig.y as f32 - pos.y).magnitude();
        if dist > 6.0 || (dig.z - pos.z.floor() as i32).abs() > 6 {
            return Err(Content::Plain(format!(
                "Nothing to dig here. Move closer to the dig spot. {}",
                spot.clue()
            )));
        }
        runtime.treasure = None;
        spot
    };
    consume_item(server, target, "common.items.ocean.tools.treasure_map", 1);
    let loot = ocean_depths::treasure_loot(spot.seed);
    let mut given = Vec::new();
    for (id, amount) in loot {
        if give_item(server, target, id, amount) {
            given.push(format!("{} x{}", id.rsplit('.').next().unwrap_or(id), amount));
        }
    }
    if given.is_empty() {
        return Err(Content::Plain("Your inventory is full.".to_string()));
    }
    reply(
        server,
        client,
        format!("You dig up the buried chest and find: {}.", given.join(", ")),
    );
    Ok(())
}

pub fn handle_sky(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let _ = target;
    let now = server.state().get_program_time();
    let f = ocean_depths::storm_forecast(now as f32);
    let next = f
        .seconds_to_storm
        .map(|s| format!("{:.0}s", s))
        .unwrap_or_else(|| "now".to_string());
    reply(
        server,
        client,
        format!(
            "Sky read: {}. Weather now: {} (intensity {:.2}), phase changes in {:.0}s, next storm in {} (cycle {:.0}s). Storm hull damage rises with intensity; rogue waves can swamp a small boat. Cave mouths are {}.",
            f.sky_hint,
            f.weather.name(),
            f.intensity,
            f.seconds_left,
            next,
            ocean_depths::STORM_CYCLE_SECONDS,
            ocean_round5::cave_mouth_state(now as f32)
        ),
    );
    Ok(())
}

fn cave_block(cell: CaveCell) -> Block {
    let fallback = Block::new(BlockKind::Rock, Rgb::new(74, 106, 116));
    match cell {
        CaveCell::Air => Block::air(SpriteKind::Empty),
        CaveCell::Water => Block::water(SpriteKind::Empty),
        CaveCell::Wall(id) => ocean::block_for_id(id).unwrap_or(fallback),
        CaveCell::Ore(id) => ocean::block_for_id(id).unwrap_or(Block::new(BlockKind::Rock, Rgb::new(128, 96, 58))),
        CaveCell::Light => Block::new(BlockKind::GlowingRock, Rgb::new(255, 230, 150)),
        CaveCell::Chest => Block::air(SpriteKind::CoralChest),
    }
}

fn find_inland_entrance(server: &Server, pos: Vec3<f32>) -> Vec3<i32> {
    let px = pos.x.floor() as i32;
    let py = pos.y.floor() as i32;
    let pz = pos.z.floor() as i32;
    let terrain = server.state().terrain();
    for r in (4..=40).step_by(4) {
        let mut cands = Vec::new();
        for i in (-r..=r).step_by(4) {
            cands.push((i, -r));
            cands.push((i, r));
            cands.push((-r, i));
            cands.push((r, i));
        }
        for (dx, dy) in cands {
            let x = px + dx;
            let y = py + dy;
            for z in ((pz - 12)..=(pz + 28)).rev() {
                let Ok(block) = terrain.get(Vec3::new(x, y, z)) else {
                    continue;
                };
                let kind = block.kind();
                if kind == BlockKind::Water {
                    break;
                }
                if !kind.is_air() && !kind.is_fluid() {
                    let above = terrain
                        .get(Vec3::new(x, y, z + 1))
                        .map(|b| b.kind())
                        .unwrap_or(BlockKind::Air);
                    if above.is_air() {
                        return Vec3::new(x, y, z + 1);
                    }
                    break;
                }
            }
        }
    }
    Vec3::new(px, py, pz + 1)
}

pub fn handle_cave(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let pos = pos_of(server, target)?;
    let now = server.state().get_program_time();
    let (entrance, kind) = {
        let terrain = server.state().terrain();
        let zone = ocean_fishing::nearby_sea_water(&terrain, pos)
            .map(|(_, _, zone)| zone)
            .unwrap_or("temperate");
        let kind = match zone {
            "polar" => ocean_depths::CaveKind::FrozenCavern,
            "deep" => ocean_depths::CaveKind::VolcanicTube,
            _ => ocean_depths::CaveKind::SunkenGrotto,
        };
        (find_inland_entrance(server, pos), kind)
    };
    let seed = (entrance.x as i64 as u64).wrapping_mul(0x9E37_79B9)
        ^ (entrance.y as i64 as u64).wrapping_mul(0x1000_0001)
        ^ (now as u64);
    let plan = ocean_round5::cave_plan(kind, entrance, seed);
    let open = ocean_round5::cave_mouth_open(now as f32);
    let gate = ocean::block_for_id("reef_rock")
        .unwrap_or(Block::new(BlockKind::Rock, Rgb::new(84, 118, 128)));
    let city_link = server
        .world()
        .ocean_cities()
        .into_iter()
        .min_by(|a, b| {
            let da = (a.wpos.x - plan.underwater_entrance.x).pow(2)
                + (a.wpos.y - plan.underwater_entrance.y).pow(2);
            let db = (b.wpos.x - plan.underwater_entrance.x).pow(2)
                + (b.wpos.y - plan.underwater_entrance.y).pow(2);
            da.cmp(&db)
        });
    {
        let mut bc = server
            .state
            .ecs_mut()
            .write_resource::<BlockChange>();
        for b in &plan.blocks {
            bc.set(b.pos, cave_block(b.cell));
        }
        if !open {
            for pos in &plan.mouth_blocks {
                bc.set(*pos, gate);
            }
        }
        // A lit underwater passage heads from the cave mouth toward the nearest drowned city.
        if let Some(city) = city_link {
            let passage = ocean_round6::cave_to_city_passage(
                plan.underwater_entrance,
                Vec2::new(city.wpos.x as f32, city.wpos.y as f32),
                40,
            );
            let glow = Block::new(BlockKind::GlowingRock, Rgb::new(255, 230, 150));
            for (i, pos) in passage.iter().enumerate() {
                bc.set(*pos, Block::water(SpriteKind::Empty));
                if i % 6 == 0 {
                    bc.set(pos + Vec3::unit_z() * 2, glow);
                }
            }
        }
    }
    let first = {
        let mut state = server.state.ecs_mut().write_resource::<OceanState>();
        let first = !state.carved_caves.contains_key(&uid);
        state.carved_caves.insert(uid, plan.clone());
        state.cave_mouth_open.insert(uid, open);
        first
    };
    if first {
        for (life_id, life_pos) in &plan.life {
            let Some(def) = common::ocean_life::life_def(life_id) else {
                continue;
            };
            let mut rng = rand::rng();
            let out = Vec3::new(
                life_pos.x as f32 + 0.5,
                life_pos.y as f32 + 0.5,
                life_pos.z as f32 + 0.5,
            );
            let info = EntityInfo::at(out)
                .with_asset_expect(&def.entity, &mut rng, None)
                .with_scale(def.scale);
            if let crate::sys::terrain::SpawnEntityData::Npc(data) =
                crate::sys::terrain::SpawnEntityData::from_entity_info(info)
            {
                let (npc, p) = data.to_npc_builder();
                server
                    .state
                    .ecs()
                    .read_resource::<EventBus<CreateNpcEvent>>()
                    .emit_now(CreateNpcEvent {
                        pos: p,
                        ori: comp::Ori::default(),
                        npc,
                    });
            }
        }
    }
    {
        let mut positions = server.state.ecs_mut().write_storage::<comp::Pos>();
        if let Some(mut p) = positions.get_mut(target) {
            p.0 = Vec3::new(
                entrance.x as f32 + 0.5,
                entrance.y as f32 + 0.5,
                entrance.z as f32 + 0.2,
            );
        }
    }
    {
        let mut velocities = server.state.ecs_mut().write_storage::<comp::Vel>();
        if let Some(mut v) = velocities.get_mut(target) {
            v.0 = Vec3::zero();
        }
    }
    reply(
        server,
        client,
        format!(
            "Carved and entered the {} cave at inland entrance {} (center {}). Underwater mouth {} at {} with a lit passage toward the nearest drowned city (use /city enter there). Chest at {} - use /use near it. Life: {}. Ore: {}. Loot: {}.",
            plan.kind.name(),
            plan.inland_entrance,
            plan.center,
            ocean_round5::cave_mouth_state(now as f32),
            plan.underwater_entrance,
            plan.chest_pos,
            plan.kind.life().join(", "),
            plan.kind
                .ores()
                .iter()
                .map(|o| o.rsplit('.').next().unwrap_or(o))
                .collect::<Vec<_>>()
                .join(", "),
            plan.chest_loot_table.rsplit('.').next().unwrap_or(plan.chest_loot_table)
        ),
    );
    Ok(())
}

pub fn handle_port(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = pos_of(server, target)?;
    let Some((village_idx, _)) = nearest_village(server, pos) else {
        return Err(Content::Plain("No port city within reach.".to_string()));
    };
    let port_idx = village_idx % ocean_round5::PORT_COUNT;
    let port = &ocean_round5::PORTS[port_idx];
    let storm = current_storm(server);
    if storm.ports_closed {
        return Err(Content::Plain(format!(
            "Storm closes {} port. Waves are {:.1}x normal. Wait for the storm to pass.",
            port.name, storm.wave_scale
        )));
    }
    let day = game_day(server);
    let topic = args.first().map(|s| s.to_ascii_lowercase());
    match topic.as_deref() {
        None => {
            let roles: Vec<String> = PortRole::ALL
                .iter()
                .map(|r| format!("{} ({})", port.names[*r as usize % 4], r.label()))
                .collect();
            let prices = ocean_round5::port_price_report(port_idx, day)
                .into_iter()
                .take(3)
                .map(|(fish, p)| format!("{} {}c", fish.replace('_', " "), p))
                .collect::<Vec<_>>()
                .join(", ");
            reply(
                server,
                client,
                format!(
                    "{} port city (day {}). Staff: {}. Market: {}. Guild jobs (/port jobs). Boat price: {} coins (/port boat buy). Cave mouth: {}.",
                    port.name,
                    day,
                    roles.join(", "),
                    prices,
                    ocean_round5::port_boat_price(port_idx, day),
                    ocean_round5::cave_mouth_state(server.state().get_program_time() as f32)
                ),
            );
        }
        Some("prices") => {
            let list = ocean_round5::port_price_report(port_idx, day)
                .into_iter()
                .map(|(fish, p)| format!("{} {}c", fish.replace('_', " "), p))
                .collect::<Vec<_>>()
                .join(", ");
            reply(server, client, format!("{} market prices today: {}.", port.name, list));
        }
        Some("jobs") => {
            let list = ocean_round5::port_jobs(port_idx)
                .iter()
                .enumerate()
                .map(|(i, j)| format!("{}. {}: {} x{} -> {} coins", i + 1, j.title, j.goal_item.rsplit('.').next().unwrap_or(j.goal_item), j.goal_count, j.reward_coins))
                .collect::<Vec<_>>()
                .join(" | ");
            reply(server, client, format!("{} guild board: {}. Turn in with /port job <n>.", port.name, list));
        }
        Some("job") | Some("turnin") => {
            let Some(n) = args.get(1).and_then(|s| s.parse::<usize>().ok()) else {
                return Err(Content::Plain("Use /port job <1-3>.".to_string()));
            };
            let Some(job) = ocean_round5::port_jobs(port_idx).get(n.saturating_sub(1)).copied() else {
                return Err(Content::Plain("Unknown guild job.".to_string()));
            };
            let have = {
                let ecs = server.state.ecs();
                let inventories = ecs.read_storage::<Inventory>();
                inventories
                    .get(target)
                    .map(|inv| item_count(inv, job.goal_item))
                    .unwrap_or(0)
            };
            if have < job.goal_count {
                return Err(Content::Plain(format!(
                    "Job '{}' needs {} x{} (you have {}).",
                    job.title,
                    job.goal_count,
                    job.goal_item.rsplit('.').next().unwrap_or(job.goal_item),
                    have
                )));
            }
            let out = ocean_round5::port_job_turn_in(port_idx, n.saturating_sub(1), day, |_| have)
                .map_err(|e| Content::Plain(e.to_string()))?;
            if !consume_item(server, target, job.goal_item, job.goal_count) {
                return Err(Content::Plain("Could not take the job catch.".to_string()));
            }
            give_item(server, target, ocean_depths::COIN_ITEM_ID, out.0);
            let mut extra = String::new();
            if let Some((id, amt)) = out.1 {
                give_item(server, target, id, amt);
                extra = format!(" + {} x{}", id.rsplit('.').next().unwrap_or(id), amt);
            }
            reply(server, client, format!("Port job '{}' done! Received {} coins{}.", job.title, out.0, extra));
        }
        Some("boat") => {
            let price = ocean_round5::port_boat_price(port_idx, day);
            let buy = args.get(1).is_some_and(|a| a.eq_ignore_ascii_case("buy"));
            if !buy {
                reply(server, client, format!("The {} shipyard sells a fishing boat for {} coins today. Use /port boat buy.", port.name, price));
            } else {
                let has_coins = {
                    let ecs = server.state.ecs();
                    let inventories = ecs.read_storage::<Inventory>();
                    inventories
                        .get(target)
                        .is_some_and(|inv| item_count(inv, ocean_depths::COIN_ITEM_ID) >= price)
                };
                if !has_coins {
                    return Err(Content::Plain(format!("You need {} coins to buy the boat.", price)));
                }
                if !consume_item(server, target, ocean_depths::COIN_ITEM_ID, price) {
                    return Err(Content::Plain("Could not take the coins.".to_string()));
                }
                if !give_item(server, target, ocean_round5::PORT_BOAT_ITEM, 1) {
                    give_item(server, target, ocean_depths::COIN_ITEM_ID, price);
                    return Err(Content::Plain("Your inventory is full.".to_string()));
                }
                reply(server, client, format!("Bought a fishing boat from {} for {} coins.", port.name, price));
            }
        }
        Some(q) => {
            let role = if q.contains("harbour") || q.contains("harbor") {
                Some(PortRole::HarbourMaster)
            } else if q.contains("market") || q.contains("price") {
                Some(PortRole::Market)
            } else if q.contains("guild") {
                Some(PortRole::FishingGuild)
            } else if q.contains("ship") || q.contains("boat") {
                Some(PortRole::Shipwright)
            } else {
                PortRole::ALL.into_iter().find(|r| {
                    port.names[*r as usize % 4].to_ascii_lowercase().contains(q)
                })
            };
            let Some(role) = role else {
                return Err(Content::Plain("Unknown port topic. Use /port, /port prices, /port jobs, /port job <n>, /port boat, or a role name.".to_string()));
            };
            reply(server, client, ocean_round5::port_role_dialogue(port_idx, role, day));
        }
    }
    Ok(())
}

pub fn handle_city(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let pos = pos_of(server, target)?;
    let action = args.first().map(|s| s.to_ascii_lowercase());
    if action.as_deref() == Some("leave") {
        let back = {
            let mut state = server.state.ecs_mut().write_resource::<OceanState>();
            state.player_mut(uid).city_return.take()
        };
        if let Some(back) = back {
            {
                let mut positions = server.state.ecs_mut().write_storage::<comp::Pos>();
                if let Some(mut p) = positions.get_mut(target) {
                    p.0 = back;
                }
            }
            {
                let mut velocities = server.state.ecs_mut().write_storage::<comp::Vel>();
                if let Some(mut v) = velocities.get_mut(target) {
                    v.0 = Vec3::zero();
                }
            }
            reply(server, client, "You climb back out of the drowned city toward the carved cave.".to_string());
            return Ok(());
        }
        return Err(Content::Plain("You did not enter a drowned city from a cave.".to_string()));
    }
    let cities = server.world().ocean_cities();
    let Some(city) = cities.into_iter().min_by(|a, b| {
        let da = (a.wpos.x - pos.x as i32).pow(2) + (a.wpos.y - pos.y as i32).pow(2);
        let db = (b.wpos.x - pos.x as i32).pow(2) + (b.wpos.y - pos.y as i32).pow(2);
        da.cmp(&db)
    }) else {
        return Err(Content::Plain("No drowned city found in this world.".to_string()));
    };
    let def = ocean::city_by_id(city.city_id);
    let name = def.map(|d| d.name.as_str()).unwrap_or(city.city_id);
    let depth = city.depth_below_sea.unwrap_or(15.0).max(1.0);
    if action.as_deref() == Some("enter") {
        let has_cave = {
            let state = server.state.ecs().read_resource::<OceanState>();
            state.carved_caves.contains_key(&uid)
        };
        if !has_cave {
            return Err(Content::Plain("You need a carved cave first. Use /cave, then /city enter.".to_string()));
        }
        let floor_z = world::config::CONFIG.sea_level as f32 - depth + 3.0;
        let dest = Vec3::new(city.wpos.x as f32 + 0.5, city.wpos.y as f32 + 0.5, floor_z);
        {
            let mut state = server.state.ecs_mut().write_resource::<OceanState>();
            let runtime = state.player_mut(uid);
            runtime.city_return = Some(pos);
            runtime.dive_mode = true;
        }
        {
            let mut positions = server.state.ecs_mut().write_storage::<comp::Pos>();
            if let Some(mut p) = positions.get_mut(target) {
                p.0 = dest;
            }
        }
        {
            let mut velocities = server.state.ecs_mut().write_storage::<comp::Vel>();
            if let Some(mut v) = velocities.get_mut(target) {
                v.0 = Vec3::zero();
            }
        }
        reply(
            server,
            client,
            format!(
                "You dive through the cave passage into {} at depth {:.0}. Streets, rooms, chests, guardians and lit air pockets await. Use /use near chests, /city vault at the sanctum gate, and /city leave to go back.",
                name, depth
            ),
        );
        return Ok(());
    }
    if action.as_deref() == Some("vault") {
        let Some((city_key, layout, base, variant)) = nearest_city_layout(server, pos) else {
            return Err(Content::Plain("No drowned city sanctum vault within reach.".to_string()));
        };
        let Some(vault) = &layout.vault else {
            return Err(Content::Plain("This city has no sealed sanctum vault.".to_string()));
        };
        let gear = {
            let ecs = server.state.ecs();
            let inventories = ecs.read_storage::<Inventory>();
            inventories
                .get(target)
                .map(|inv| DivingGear {
                    mask: has_item(inv, ocean_round6::MASK_ITEM),
                    fins: has_item(inv, ocean_round6::FINS_ITEM),
                    lantern: has_item(inv, ocean_round6::LANTERN_ITEM),
                    air_bladder: has_item(inv, ocean_round6::BLADDER_ITEM),
                    pressure_suit: has_item(inv, ocean_round6::SUIT_ITEM),
                    heat_suit: has_item(inv, ocean_round6::HEAT_ITEM),
                    diving_bell: has_item(inv, ocean::DIVING_BELL_ITEM_ID),
                })
                .unwrap_or_default()
        };
        let missing = ocean_round7::missing_vault_gate_gear(&gear);
        if !missing.is_empty() {
            return Err(Content::Plain(format!(
                "The sanctum vault gate is sealed. It needs all dive gear: missing {}.",
                missing.join(", ")
            )));
        }
        let door = base + vault.door_pos;
        {
            let mut bc = server.state.ecs_mut().write_resource::<BlockChange>();
            bc.set(door, Block::air(SpriteKind::Empty));
            bc.set(door + Vec3::unit_z(), Block::air(SpriteKind::Empty));
        }
        let already_open = {
            let mut state = server.state.ecs_mut().write_resource::<OceanState>();
            let vault_state = state
                .vaults
                .entry(city_key.clone())
                .or_insert_with(|| ocean::VaultState::new(vault.sequence.clone()));
            let was = vault_state.open;
            vault_state.open = true;
            was
        };
        let mut guardian_msg = String::new();
        if !already_open {
            let mut rng = rand::rng();
            let spawn = pos + Vec3::new(3.0, 0.0, 0.0);
            let info = EntityInfo::at(spawn)
                .with_asset_expect("common.entity.ocean_bosses.sanctum_guardian", &mut rng, None)
                .with_scale(2.8);
            if let crate::sys::terrain::SpawnEntityData::Npc(data) =
                crate::sys::terrain::SpawnEntityData::from_entity_info(info)
            {
                let (npc, p) = data.to_npc_builder();
                server
                    .state
                    .ecs()
                    .read_resource::<EventBus<CreateNpcEvent>>()
                    .emit_now(CreateNpcEvent {
                        pos: p,
                        ori: comp::Ori::default(),
                        npc,
                    });
                guardian_msg = " The Sanctum Guardian wakes behind the gate!".to_string();
            }
        }
        reply(
            server,
            client,
            format!(
                "Your dive gear opens the {} sanctum vault gate. The treasury chest awaits inside.{} Use /use at the treasury chest.",
                variant, guardian_msg
            ),
        );
        return Ok(());
    }
    reply(
        server,
        client,
        format!(
            "Nearest drowned city: {} ({}, depth {:.0}) near {}. It has streets, rooms, chests, guardians, lit air pockets and an arena. Carve a cave with /cave, then /city enter from there; /city leave returns.",
            name,
            city.city_id.replace('_', " "),
            depth,
            city.wpos
        ),
    );
    Ok(())
}

pub fn handle_trade(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let uid = uid_of(server, target)?;
    let pos = pos_of(server, target)?;
    let port_at = nearest_village(server, pos).map(|(i, _)| i % ocean_round5::PORT_COUNT);
    let action = args.first().map(|s| s.to_ascii_lowercase());
    match action.as_deref() {
        None | Some("list") => {
            let list = ocean_round6::freight_jobs()
                .iter()
                .map(|j| {
                    format!(
                        "{}: {} -> {} ({} x{} cargo, {} coins, risk {:.0}%)",
                        j.id,
                        ocean_round5::PORTS[j.from_port].name,
                        ocean_round5::PORTS[j.to_port].name,
                        j.cargo_item.rsplit('.').next().unwrap_or(j.cargo_item),
                        j.qty,
                        j.reward_coins,
                        j.risk * 100.0
                    )
                })
                .collect::<Vec<_>>()
                .join(" | ");
            reply(server, client, format!("Sea freight jobs: {}. Accept with /trade accept <id>.", list));
        }
        Some("accept") => {
            let Some(port_idx) = port_at else {
                return Err(Content::Plain("Accept freight at a port city.".to_string()));
            };
            let requested = args.get(1).map(|s| s.as_str());
            let job = match requested {
                Some(id) => ocean_round6::freight_job(id),
                None => ocean_round6::freight_jobs().get(port_idx),
            }
            .copied()
            .ok_or_else(|| Content::Plain("Unknown freight job. Use /trade list.".to_string()))?;
            if job.from_port != port_idx {
                return Err(Content::Plain(format!(
                    "This job starts at {}.",
                    ocean_round5::PORTS[job.from_port].name
                )));
            }
            {
                let mut state = server.state.ecs_mut().write_resource::<OceanState>();
                let runtime = state.player_mut(uid);
                if runtime.freight.is_some() {
                    return Err(Content::Plain("Finish or drop your current freight job first.".to_string()));
                }
                runtime.freight = Some(FreightState {
                    job_id: job.id,
                    from_port: job.from_port,
                    to_port: job.to_port,
                    cargo_item: job.cargo_item,
                    qty: job.qty,
                    cargo_held: true,
                    last_event: "loaded at dock".to_string(),
                });
            }
            reply(
                server,
                client,
                format!(
                    "Loaded {} x{} for {}. Sail to {}. Pirates and storms may hit your cargo; /trade brace saves it in a storm. Deliver with /trade deliver.",
                    job.qty,
                    job.cargo_item.rsplit('.').next().unwrap_or(job.cargo_item),
                    job.id,
                    ocean_round5::PORTS[job.to_port].name
                ),
            );
        }
        Some("brace") => {
            let now = server.state().get_program_time();
            let storm = current_storm(server);
            let status = {
                let mut state = server.state.ecs_mut().write_resource::<OceanState>();
                let runtime = state.player_mut(uid);
                if runtime.freight.is_none() {
                    return Err(Content::Plain("You carry no freight job.".to_string()));
                }
                runtime.freight_brace_until = now + ocean_round7::STORM_BRACE_SECONDS;
                if let Some(f) = runtime.freight.as_mut() {
                    f.last_event = "crew braced the cargo ship".to_string();
                }
                format!(
                    "Crew braces the cargo ship. Safe from storm sinking for {:.0}s. Sea state: waves {:.1}x, fish scatter {:.0}%{}. Use /trade brace in storms.",
                    ocean_round7::STORM_BRACE_SECONDS,
                    storm.wave_scale,
                    storm.fish_scatter * 100.0,
                    if storm.ports_closed { ", ports closed" } else { "" }
                )
            };
            reply(server, client, status);
        }
        Some("status") => {
            let now = server.state().get_program_time();
            let storm = current_storm(server);
            let status = {
                let state = server.state.ecs().read_resource::<OceanState>();
                state.player(uid).and_then(|p| p.freight.as_ref()).map(|f| {
                    format!(
                        "Freight {}: {} x{} -> {}, cargo {}. Braced {:.0}s. Sea waves {:.1}x, fish scatter {:.0}%, ports {} . Last event: {}.",
                        f.job_id,
                        f.qty,
                        f.cargo_item.rsplit('.').next().unwrap_or(f.cargo_item),
                        ocean_round5::PORTS[f.to_port].name,
                        if f.cargo_held { "held" } else { "LOST" },
                        (state.player(uid).map(|p| p.freight_brace_until).unwrap_or(0.0) - now).max(0.0),
                        storm.wave_scale,
                        storm.fish_scatter * 100.0,
                        if storm.ports_closed { "closed" } else { "open" },
                        f.last_event
                    )
                })
            };
            let Some(status) = status else {
                return Err(Content::Plain("You carry no freight job.".to_string()));
            };
            reply(server, client, status);
        }
        Some("deliver") => {
            let Some(port_idx) = port_at else {
                return Err(Content::Plain("Deliver freight at a port city.".to_string()));
            };
            if current_storm(server).ports_closed {
                return Err(Content::Plain("Storm closes the port. You cannot deliver freight until it passes.".to_string()));
            }
            let (job, cargo_held, reward) = {
                let mut state = server.state.ecs_mut().write_resource::<OceanState>();
                let runtime = state.player_mut(uid);
                let Some(freight) = runtime.freight.as_ref() else {
                    return Err(Content::Plain("You carry no freight job.".to_string()));
                };
                let job = *ocean_round6::freight_job(freight.job_id)
                    .ok_or_else(|| Content::Plain("Unknown freight job.".to_string()))?;
                let held = freight.cargo_held;
                match ocean_round6::freight_payout(&job, port_idx, held) {
                    Ok(reward) => {
                        runtime.freight = None;
                        (job, held, reward)
                    }
                    Err(err) => return Err(Content::Plain(format!("Cannot deliver: {}.", err))),
                }
            };
            let _ = cargo_held;
            give_item(server, target, ocean_depths::COIN_ITEM_ID, reward);
            reply(
                server,
                client,
                format!(
                    "Delivered {} cargo to {}! Received {} coins.",
                    job.id,
                    ocean_round5::PORTS[job.to_port].name,
                    reward
                ),
            );
        }
        Some(other) => {
            return Err(Content::Plain(format!(
                "Unknown trade action '{}'. Use /trade list, /trade accept <id>, /trade status or /trade deliver.",
                other
            )));
        }
    }
    Ok(())
}

pub fn handle_contest(
    server: &mut Server,
    client: specs::Entity,
    _target: specs::Entity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let now = server.state().get_program_time();
    let action = args.first().map(|s| s.to_ascii_lowercase());
    if action.as_deref() == Some("start") {
        let target = {
            let mut state = server.state.ecs_mut().write_resource::<OceanState>();
            if state.contest.is_active(now) {
                return Err(Content::Plain("A fishing contest is already running. Check /contest board.".to_string()));
            }
            let day = ((now / 600.0).floor() as u32) + 1;
            state.contest.start(now, day);
            state.contest.target_species.clone()
        };
        reply(
            server,
            client,
            format!(
                "Fishing contest started! Target: {} for {} minutes. Catch fish to enter the record board. The Golden Tide King is very rare and hard to land.",
                target.replace('_', " "),
                (ocean_round6::CONTEST_SECONDS / 60.0) as i64
            ),
        );
        return Ok(());
    }
    let (active, left, target, board) = {
        let state = server.state.ecs().read_resource::<OceanState>();
        let active = state.contest.is_active(now);
        let left = state.contest.seconds_left(now);
        let target = if state.contest.target_species.is_empty() {
            ocean_round6::contest_target(((now / 600.0).floor() as u32) + 1).to_string()
        } else {
            state.contest.target_species.clone()
        };
        let board = if state.contest.board.is_empty() {
            "no catches yet".to_string()
        } else {
            state
                .contest
                .board
                .iter()
                .enumerate()
                .map(|(i, e)| format!("#{} {} {:.1} kg ({})", i + 1, e.species.replace('_', " "), e.weight_kg, e.name))
                .collect::<Vec<_>>()
                .join(", ")
        };
        (active, left, target, board)
    };
    reply(
        server,
        client,
        format!(
            "Fishing contest: {}{}. Target species: {}. Record board: {}. Start with /contest start. Golden catch: Golden Tide King (1 in 1000+ bites with a legendary rod).",
            if active { "RUNNING" } else { "not running" },
            if active { format!(", {:.0}s left", left) } else { String::new() },
            target.replace('_', " "),
            board
        ),
    );
    Ok(())
}
