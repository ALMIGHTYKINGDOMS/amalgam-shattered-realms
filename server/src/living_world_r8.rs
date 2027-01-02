//! Round 8 living world pieces: seasons on the world clock, craftable
//! waystones and their travel page, sailing ships that answer the wind,
//! companions that follow, fight and carry, and player home claims.

use common::{
    companions::{CompanionRoster, MAX_COMPANIONS},
    homestead::PlayerHomeManager,
    sailing::{self, Dock, SailBoat, Wind},
    seasons::{self, Season, SeasonDef, SeasonFestival},
    waystones::WaystoneRegistry,
};

/// One shared living world state for a server. It holds the world day and all
/// Round 8 state that works without a rendering window.
pub struct LivingWorldR8 {
    pub world_day: u32,
    pub clock_secs: u64,
    pub waystones: WaystoneRegistry,
    pub homes: PlayerHomeManager,
    pub roster: CompanionRoster,
    pub boats: Vec<SailBoat>,
    pub docks: Vec<Dock>,
}

impl Default for LivingWorldR8 {
    fn default() -> Self {
        Self::new()
    }
}

impl LivingWorldR8 {
    pub fn new() -> Self {
        Self {
            world_day: 0,
            clock_secs: 0,
            waystones: WaystoneRegistry::new(),
            homes: PlayerHomeManager::new(),
            roster: CompanionRoster::new(),
            boats: Vec::new(),
            docks: vec![Dock::new("hearth_harbour_dock", [512.0, 384.0, 40.0])],
        }
    }

    pub fn advance_days(&mut self, days: u32) {
        self.world_day = self.world_day.saturating_add(days);
        self.clock_secs = self
            .clock_secs
            .saturating_add((days as f64 * seasons::day_minutes(self.world_day) as f64 * 60.0) as u64);
    }

    pub fn season(&self) -> Season {
        seasons::season_for_day(self.world_day)
    }

    pub fn season_def(&self) -> &'static SeasonDef {
        seasons::table().def(self.season())
    }

    pub fn day_minutes(&self) -> f32 {
        seasons::day_minutes(self.world_day)
    }

    pub fn festival_today(&self) -> Option<&'static SeasonFestival> {
        seasons::festival_today(self.world_day)
    }

    pub fn wind(&self) -> Wind {
        sailing::wind_at(self.clock_secs, self.world_day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{
        companions::{COMPANION_MIN_PLAYER_DISTANCE, CompanionError, companion_can_block_door, companion_pushes_player},
        homestead::{HomeError, HomeClaim},
        sailing::SailError,
        waystones::{WaystoneError, WaystoneKind},
    };
    use std::collections::BTreeMap;

    fn stock(pairs: &[(&str, u32)]) -> BTreeMap<String, u32> {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
    }

    #[test]
    fn seasons_turn_on_world_clock_change_growth_look_festival_and_day_length() {
        let mut world = LivingWorldR8::new();
        assert_eq!(world.season(), Season::Spring);
        world.advance_days(10);
        assert_eq!(world.season(), Season::Summer);
        world.advance_days(10);
        assert_eq!(world.season(), Season::Autumn);
        world.advance_days(10);
        assert_eq!(world.season(), Season::Winter);
        world.advance_days(10);
        assert_eq!(world.season(), Season::Spring);

        // Winter days are short and summer days are long.
        let winter_minutes = seasons::day_minutes(35);
        let summer_minutes = seasons::day_minutes(15);
        let spring_minutes = seasons::day_minutes(5);
        assert!(winter_minutes < spring_minutes, "{winter_minutes} < {spring_minutes}");
        assert!(summer_minutes > spring_minutes, "{summer_minutes} > {spring_minutes}");

        // Every season has two own crops with a unique id.
        let mut crop_ids = Vec::new();
        for season in Season::ALL {
            let crops = seasons::crops_for(season);
            assert_eq!(crops.len(), 2, "{} crops", season.name());
            for crop in crops {
                assert!(!crop_ids.contains(&crop.id), "duplicate crop {}", crop.id);
                crop_ids.push(crop.id.clone());
                assert!(crop.growth_days > 0);
            }
        }
        assert_eq!(crop_ids.len(), 8);

        // Each season has its own festival on its own day.
        let festival_days = [
            (4u32, Season::Spring),
            (15, Season::Summer),
            (26, Season::Autumn),
            (37, Season::Winter),
        ];
        let mut festival_names = Vec::new();
        for (day, season) in festival_days {
            let festival = seasons::festival_today(day).expect("festival day");
            assert_eq!(seasons::season_for_day(day), season);
            assert!(!festival_names.contains(&festival.name), "festival repeat");
            festival_names.push(festival.name.clone());
        }
        assert_eq!(festival_names.len(), 4);
        assert!(seasons::festival_today(0).is_none());

        // Each season has its own ground and leaf look, and the art exists.
        for season in Season::ALL {
            let def = seasons::table().def(season);
            assert_eq!(def.ground_tint, seasons::ground_tint(season));
            assert_eq!(def.leaf_tint, seasons::leaf_tint(season));
            let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../assets/common/living_world");
            assert!(base.join(&def.ground_texture).exists(), "{}", def.ground_texture);
            assert!(base.join(&def.leaf_texture).exists(), "{}", def.leaf_texture);
            for crop in &def.crops {
                assert!(base.join(&crop.texture).exists(), "{}", crop.texture);
            }
        }
        assert_ne!(seasons::ground_tint(Season::Spring), seasons::ground_tint(Season::Winter));
        assert_ne!(seasons::leaf_tint(Season::Summer), seasons::leaf_tint(Season::Autumn));

        // A season changes what grows, not just the colour. Spring crops grow in
        // spring only and stall in summer and winter.
        let table = seasons::table();
        let spring_crop = &table.crops_for(Season::Spring)[0];
        let mut growth = 1.0;
        growth = table.advance_crop(spring_crop, Season::Spring, Season::Spring, growth, 2);
        assert_eq!(growth, 3.0);
        growth = table.advance_crop(spring_crop, Season::Spring, Season::Summer, growth, 4);
        assert_eq!(growth, 3.0, "crop must not grow in summer");
        growth = table.advance_crop(spring_crop, Season::Spring, Season::Winter, growth, 4);
        assert_eq!(growth, 3.0, "crop must not grow in winter");
        growth = table.advance_crop(spring_crop, Season::Spring, Season::Spring, growth, 10);
        assert_eq!(growth, spring_crop.growth_days as f32);
        let summer_crop = &table.crops_for(Season::Summer)[0];
        let stalled = table.advance_crop(summer_crop, Season::Summer, Season::Spring, 0.0, 3);
        assert_eq!(stalled, 0.0, "summer crop must not grow in spring");
    }

    #[test]
    fn waystones_craft_travel_page_cost_and_cooldown() {
        let mut world = LivingWorldR8::new();
        let data = common::waystones::data();
        let cost = data.craft_cost.clone();
        let mut bag = stock(&[
            (&cost[0].0, cost[0].1),
            (&cost[1].0, cost[1].1),
        ]);
        assert!(world
            .waystones
            .waystones()
            .iter()
            .all(|stone| stone.kind == WaystoneKind::Town));

        // The travel page is empty before a waystone is found.
        let page = world.waystones.travel_page("alice", 0);
        assert_eq!(page.found_count, 0);
        assert!(page.entries.is_empty());

        // Craft one base waystone and use up the materials.
        let base = world
            .waystones
            .craft_at_base("alice", "Alice's Rest", [100.0, 120.0, 40.0], &mut bag)
            .expect("craft base waystone");
        assert_eq!(base.kind, WaystoneKind::PlayerBase);
        assert_eq!(base.owner.as_deref(), Some("alice"));
        assert!(bag.is_empty(), "craft cost is consumed");
        assert_eq!(
            world.waystones.craft_at_base("alice", "Second", [0.0, 0.0, 0.0], &mut stock(&[(&cost[0].0, cost[0].1), (&cost[1].0, cost[1].1)])),
            Err(WaystoneError::BaseAlreadyHasWaystone)
        );

        // Discover a town waystone. The page lists found waystones only.
        let town_id = data.town_waystones[0].id.clone();
        world
            .waystones
            .discover("alice", &town_id)
            .expect("discover town waystone");
        let page = world.waystones.travel_page("alice", 0);
        assert_eq!(page.title, "Waystone Travel");
        assert_eq!(page.entries.len(), 2, "own base plus found town");
        assert_eq!(page.found_count, 2);
        assert!(page.entries.iter().all(|entry| entry.can_travel));

        // Travel costs coins and starts a short cooldown.
        let mut coins = 40;
        let receipt = world
            .waystones
            .travel("alice", &town_id, 100, &mut coins)
            .expect("travel to found town");
        assert_eq!(receipt.coins_paid, data.travel_cost_coins);
        assert_eq!(coins, 40 - data.travel_cost_coins);
        assert_eq!(receipt.pos, data.town_waystones[0].pos);
        let left = world.waystones.cooldown_left("alice", 100);
        assert!(left > 0 && left <= data.cooldown_seconds);
        assert_eq!(
            world.waystones.travel("alice", &town_id, 100, &mut coins),
            Err(WaystoneError::OnCooldown(left))
        );
        let page = world.waystones.travel_page("alice", 100);
        assert!(page.entries.iter().all(|entry| !entry.can_travel));
        assert_eq!(page.entries[0].cooldown_left_secs, left);

        // After the cooldown the next travel works again.
        coins += data.travel_cost_coins;
        world
            .waystones
            .travel("alice", &town_id, 100 + data.cooldown_seconds, &mut coins)
            .expect("travel after cooldown");

        // No travel to an unfound waystone, and no travel without coins.
        let far_id = data.town_waystones[1].id.clone();
        assert_eq!(
            world.waystones.travel("alice", &far_id, 500, &mut coins),
            Err(WaystoneError::NotFound)
        );
        let mut poor = 0;
        assert_eq!(
            world.waystones.travel("bob", &town_id, 0, &mut poor),
            Err(WaystoneError::NotFound)
        );
        world.waystones.discover("bob", &town_id).expect("bob discovers");
        assert_eq!(
            world.waystones.travel("bob", &town_id, 0, &mut poor),
            Err(WaystoneError::InsufficientCoins)
        );

        // Portals stay as they are: the realm portal table is still there.
        assert!(!common::bosses::REALM_PORTALS.is_empty());
    }

    #[test]
    fn ship_can_be_built_boarded_sails_on_deep_water_and_never_on_land() {
        let mut world = LivingWorldR8::new();
        let mut bag = stock(&[
            ("common.items.blocks.wood", 20),
            ("common.items.mineral.ingot.iron", 4),
        ]);
        let mut boat = sailing::craft_boat(&mut bag, "alice", "Gull", [10.5, 4.5, 40.0])
            .expect("build boat");
        assert!(bag.is_empty());
        assert_eq!(world.boats.len(), 0);
        world.boats.push(boat.clone());
        assert_eq!(world.boats.len(), 1);
        assert_eq!(
            sailing::craft_boat(&mut bag, "alice", "Second", [0.0, 0.0, 0.0]),
            Err(SailError::NotEnoughItems)
        );

        // Boarding puts the player on the deck stand spot.
        let stand = boat.board("alice").expect("alice boards");
        assert_eq!(stand, boat.stand_position());
        assert_eq!(stand, [10.5, 4.5, 41.0]);
        boat.board("bob").expect("bob boards");
        assert_eq!(boat.board("cara"), Err(SailError::BoatFull));
        assert!(boat.leave("bob"));

        // Clear water all around, then land to the east beyond x = 30.
        let depth = |x: i32, _y: i32| if x >= 30 { 0 } else { 3 };
        // Furled sail gives no speed and no movement.
        let tailwind = Wind {
            dir_radians: 0.0,
            strength: 1.0,
        };
        let before = boat.pos;
        assert_eq!(sailing::sail_step(&mut boat, &tailwind, 1.0, depth), Ok(0.0));
        assert_eq!(boat.pos, before);

        // Full sail with a tailwind moves the boat on deep water.
        boat.sail = 1.0;
        boat.heading_radians = 0.0;
        let speed = sailing::sail_step(&mut boat, &tailwind, 1.0, depth).expect("sail deep water");
        assert!(speed > 6.0, "tailwind speed {speed}");
        assert!(boat.pos[0] > 10.5);
        assert!(depth(boat.pos[0].floor() as i32, boat.pos[1].floor() as i32) >= sailing::DEEP_WATER_MIN_DEPTH);

        // The sail answers the wind: a headwind gives much less push.
        let headwind = Wind {
            dir_radians: std::f32::consts::PI,
            strength: 1.0,
        };
        let tail = sailing::sail_thrust(&tailwind, 0.0, 1.0);
        let head = sailing::sail_thrust(&headwind, 0.0, 1.0);
        assert!(head < tail * 0.5, "headwind {head} vs tailwind {tail}");
        assert_eq!(sailing::sail_thrust(&tailwind, 0.0, 0.0), 0.0);
        // Wind comes from the world clock and is repeatable.
        let wind_a = sailing::wind_at(100, 3);
        let wind_b = sailing::wind_at(100, 3);
        assert_eq!(wind_a, wind_b);
        world.clock_secs = 100;
        world.world_day = 3;
        assert_eq!(world.wind(), wind_a);

        // The boat cannot sail onto land. Stop it just before the coast and push it.
        boat.pos = [29.9, 4.5, 40.0];
        boat.heading_radians = 0.0;
        let landed = boat.pos;
        assert_eq!(
            sailing::sail_step(&mut boat, &tailwind, 1.0, depth),
            Err(SailError::BlockedByLand)
        );
        assert_eq!(boat.pos, landed, "boat stays off land");
        assert!(depth(boat.pos[0].floor() as i32, boat.pos[1].floor() as i32) >= sailing::DEEP_WATER_MIN_DEPTH);
        // Shallow water also blocks the hull.
        let shallow = |x: i32, _y: i32| if x >= 30 { 1 } else { 3 };
        assert_eq!(
            sailing::sail_step(&mut boat, &tailwind, 1.0, shallow),
            Err(SailError::BlockedByLand)
        );

        // Cargo and tying up at a dock.
        assert_eq!(boat.load_cargo("common.items.blocks.wood", 300), Ok(300));
        assert_eq!(boat.load_cargo("common.items.blocks.stone", 200), Err(SailError::CargoFull));
        assert_eq!(boat.unload_cargo("common.items.blocks.wood"), Err(SailError::NotDocked));
        boat.pos = [29.5, 4.5, 40.0];
        // Sail alone does not tie up. A dock in reach is needed.
        let far_docks = vec![Dock::new("far", [100.0, 100.0, 40.0])];
        assert_eq!(boat.dock(&far_docks), Err(SailError::NotDockedInReach));
        let docks = vec![Dock::new("harbour", [30.0, 4.5, 40.0])];
        assert_eq!(boat.dock(&docks), Ok("harbour".to_owned()));
        assert_eq!(boat.docked_at.as_deref(), Some("harbour"));
        // A tied boat stays tied up when the wind blows.
        let docked_pos = boat.pos;
        assert_eq!(sailing::sail_step(&mut boat, &tailwind, 1.0, depth), Ok(0.0));
        assert_eq!(boat.pos, docked_pos);
        assert_eq!(boat.unload_cargo("common.items.blocks.wood"), Ok(300));
        assert!(boat.cargo.is_empty());
        boat.undock().expect("cast off");
        assert!(boat.docked_at.is_none());
    }

    #[test]
    fn companions_follow_fight_carry_and_never_push_or_block_doors() {
        let mut world = LivingWorldR8::new();
        assert_eq!(MAX_COMPANIONS, 3);
        let mira = world.roster.recruit("mira").expect("recruit mira").clone();
        let borin = world.roster.recruit("borin").expect("recruit borin").clone();
        let sable = world.roster.recruit("sable").expect("recruit sable").clone();
        assert_eq!(world.roster.members.len(), 3);
        // A full roster takes no more companions.
        assert_eq!(world.roster.recruit("mira"), Err(CompanionError::RosterFull));
        assert_eq!(world.roster.recruit("nobody"), Err(CompanionError::RosterFull));
        let _ = CompanionError::AlreadyRecruited;

        // Each companion has its own look, voice line and level.
        let looks = [&mira.look, &borin.look, &sable.look];
        assert!(looks[0] != looks[1] && looks[1] != looks[2] && looks[0] != looks[2]);
        let voices = [&mira.voice_line, &borin.voice_line, &sable.voice_line];
        assert!(voices[0] != voices[1] && voices[1] != voices[2] && voices[0] != voices[2]);
        assert!(mira.level != borin.level && borin.level != sable.level);
        assert_eq!(world.roster.voice_line("mira"), Some(mira.voice_line.as_str()));
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../assets/common/living_world");
        for member in &world.roster.members {
            assert!(base.join(&member.look).exists(), "{}", member.look);
        }

        // Carry with a capacity limit; level up raises capacity and damage.
        assert_eq!(world.roster.carry("borin", "common.items.blocks.stone", 90), Ok(90));
        assert_eq!(world.roster.carried_units("borin"), 90);
        assert_eq!(
            world.roster.carry("borin", "common.items.blocks.wood", 1),
            Err(CompanionError::CarryFull)
        );
        let before = world.roster.get("borin").expect("borin").clone();
        let levels = world.roster.gain_xp("borin", 100).expect("level up");
        assert_eq!(levels, 1);
        let after = world.roster.get("borin").expect("borin");
        assert_eq!(after.level, before.level + 1);
        assert!(after.carry_capacity > before.carry_capacity);
        assert!(after.damage > before.damage);
        assert!(after.max_health > before.max_health);
        world
            .roster
            .carry("borin", "common.items.blocks.wood", 1)
            .expect("new level gives more room");

        // Fight: choose the nearest living enemy in range and hit it.
        let pos = [0.0, 0.0];
        let enemies = [([20.0, 0.0], true), ([3.0, 0.0], true), ([1.0, 0.0], false)];
        let target = world.roster.choose_target(pos, &enemies).expect("target");
        assert_eq!(target, 1);
        let mut enemy_hp = 40;
        let damage = world.roster.attack("mira", &mut enemy_hp).expect("attack");
        assert_eq!(damage, mira.damage);
        assert_eq!(enemy_hp, 40 - mira.damage);
        let mut far_hp = 10;
        assert_eq!(
            world.roster.attack("mira", &mut far_hp),
            Ok(mira.damage.min(10))
        );
        assert_eq!(far_hp, 0);

        // Follow: never pushes the player. A companion too close does not move
        // into the player.
        assert!(!companion_pushes_player());
        assert!(!companion_can_block_door());
        world.roster.get("mira").map(|_| ());
        {
            let mira_mut = world
                .roster
                .members
                .iter_mut()
                .find(|m| m.template_id == "mira")
                .expect("mira");
            mira_mut.pos = [1.5, 0.0];
        }
        let owner = [0.0, 0.0];
        let before = world.roster.get("mira").expect("mira").pos;
        let after = world
            .roster
            .follow_step("mira", owner, &[], 0.1)
            .expect("follow");
        let dx = after[0] - owner[0];
        let dy = after[1] - owner[1];
        let dist_owner = (dx * dx + dy * dy).sqrt();
        assert!(dist_owner >= COMPANION_MIN_PLAYER_DISTANCE - 0.001, "distance {dist_owner}");
        assert_eq!(after, before, "stays back instead of pushing the player");

        // Follow: never blocks a door. A door cell ahead stops the companion.
        {
            let mira_mut = world
                .roster
                .members
                .iter_mut()
                .find(|m| m.template_id == "mira")
                .expect("mira");
            mira_mut.pos = [0.9, 1.5];
        }
        let owner = [5.0, 1.5];
        let door_cell = (1, 1);
        let before = world.roster.get("mira").expect("mira").pos;
        let after = world
            .roster
            .follow_step("mira", owner, &[door_cell], 0.1)
            .expect("follow near door");
        assert_eq!(after, before, "does not step into a door");
        assert_ne!(
            (after[0].floor() as i32, after[1].floor() as i32),
            door_cell
        );
        // With no door the companion follows normally.
        let away = world
            .roster
            .follow_step("mira", [5.0, 1.5], &[], 0.1)
            .expect("follow free");
        assert!(away[0] > after[0] || away[1] != after[1]);
    }

    #[test]
    fn player_home_one_claim_rights_chest_and_name_sign() {
        let mut world = LivingWorldR8::new();
        let mut bag = stock(&[
            ("common.items.blocks.stone", 8),
            ("common.items.blocks.wood", 4),
        ]);
        let block_pos = [0, 64, 0];
        let claim: HomeClaim = world
            .homes
            .place_claim_block("alice", "Rose Cottage", block_pos, &mut bag)
            .expect("place claim block")
            .clone();
        assert!(bag.is_empty());
        assert_eq!(claim.name, "Rose Cottage");
        assert_eq!(claim.owner, "alice");
        assert_eq!(world.homes.claim_count(), 1);
        assert_eq!(world.homes.claim_of("alice").map(|c| c.sign.text.clone()), Some("Rose Cottage".to_owned()));

        // One claim per player.
        let mut second_bag = stock(&[
            ("common.items.blocks.stone", 8),
            ("common.items.blocks.wood", 4),
        ]);
        assert_eq!(
            world
                .homes
                .place_claim_block("alice", "Second Home", [100, 64, 100], &mut second_bag)
                .map(|_| ()),
            Err(HomeError::AlreadyOwnsHome)
        );
        assert_eq!(world.homes.claim_count(), 1);

        // Build and break rights inside the claim only.
        let inside = [2, 64, 2];
        let outside = [100, 64, 100];
        assert!(world.homes.can_build_or_break("alice", inside));
        assert!(world.homes.can_build_or_break("alice", block_pos));
        assert!(!world.homes.can_build_or_break("alice", outside));
        assert!(!world.homes.can_build_or_break("bob", inside));
        world.homes.add_friend("alice", "bob").expect("add friend");
        assert!(world.homes.can_build_or_break("bob", inside));
        assert!(!world.homes.can_build_or_break("cara", inside));

        // A chest inside the claim opens for the owner and friends only.
        let chest_pos = [3, 64, 3];
        world.homes.place_chest("alice", chest_pos).expect("place chest");
        assert_eq!(
            world.homes.place_chest("cara", [4, 64, 4]),
            Err(HomeError::NotAllowed)
        );
        assert!(world.homes.chest("alice", chest_pos).is_ok());
        assert!(world.homes.chest("bob", chest_pos).is_ok());
        assert_eq!(world.homes.chest("cara", chest_pos), Err(HomeError::NotAllowed));
        world
            .homes
            .store_in_chest("bob", chest_pos, "common.items.blocks.stone", 5)
            .expect("friend stores item");
        assert_eq!(
            world.homes.chest("alice", chest_pos).expect("owner opens").items.get("common.items.blocks.stone"),
            Some(&5)
        );
        assert_eq!(
            world.homes.store_in_chest("cara", chest_pos, "common.items.blocks.wood", 1),
            Err(HomeError::NotAllowed)
        );
        world.homes.remove_friend("alice", "bob").expect("remove friend");
        assert_eq!(world.homes.chest("bob", chest_pos), Err(HomeError::NotAllowed));

        // Name sign: the owner sets it, nobody else changes it.
        let sign = world.homes.set_sign("alice", "Rose Cottage of Hearth").expect("set sign");
        assert_eq!(sign.text, "Rose Cottage of Hearth");
        assert_eq!(world.homes.set_sign("bob", "Bob's House"), Err(HomeError::NotAllowed));

        // Breaking the claim block frees the slot. Strangers cannot break it.
        assert_eq!(
            world.homes.break_claim_block("bob", block_pos),
            Err(HomeError::NotAllowed)
        );
        world
            .homes
            .break_claim_block("alice", block_pos)
            .expect("owner breaks claim block");
        assert_eq!(world.homes.claim_count(), 0);
        assert!(!world.homes.can_build_or_break("alice", inside));
        assert_eq!(world.homes.chest("alice", chest_pos), Err(HomeError::ChestNotFound));
    }
}
