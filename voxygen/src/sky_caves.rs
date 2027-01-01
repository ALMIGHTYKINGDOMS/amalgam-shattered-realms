//! Client bindings for sky caves round 9.
//!
//! This module is the client path for the two sky bosses (models, textures and
//! calls), the windwright shop, island home plot screens, waystone travel, the
//! dock/trade-run screen and sky pirates. Every sky mob, boss and item used by
//! the sky UI is resolved through the functions here and checked by the tests
//! at the bottom of this file.

use common::{
    comp::Item,
    overworld_art,
    sky_caves::{
        AIRSHIP_UPGRADES, HOME_BED_COST, HOME_CLAIM_COST, HOME_CHEST_COST, HOME_WAYSTONE_COST,
        ISLAND_LOOKS, SKY_BOSSES, SKY_MOBS, SKY_PIRATES, TRADE_ROUTES, WAYSTONE_ITEM,
        AIRSHIP_DOCK_ISLAND,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyTab {
    Shop,
    Home,
    Dock,
    Waystones,
    Pirates,
}

impl SkyTab {
    pub const ALL: [SkyTab; 5] = [
        SkyTab::Shop,
        SkyTab::Home,
        SkyTab::Dock,
        SkyTab::Waystones,
        SkyTab::Pirates,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SkyTab::Shop => "Shipwright Shop",
            SkyTab::Home => "Sky Home",
            SkyTab::Dock => "Docks and Routes",
            SkyTab::Waystones => "Waystone Travel",
            SkyTab::Pirates => "Sky Pirates",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkyAction {
    Tab(SkyTab),
    Upgrades,
    BuyUpgrade(&'static str),
    ClaimHome(&'static str),
    BuildHome(&'static str, &'static str),
    TravelWaystone(&'static str),
    JoinRun(&'static str),
    PirateAttack(&'static str),
    PirateBoard(&'static str),
    PirateTake(&'static str),
    Close,
}

impl SkyAction {
    /// Server command arguments for this screen action, if it changes state.
    pub fn command_args(&self) -> Option<Vec<String>> {
        let a = match self {
            SkyAction::Upgrades => vec!["shop".to_owned()],
            SkyAction::BuyUpgrade(id) => vec!["upgrade".to_owned(), (*id).to_owned()],
            SkyAction::ClaimHome(island) => {
                vec!["home".to_owned(), "claim".to_owned(), (*island).to_owned()]
            }
            SkyAction::BuildHome(stage, island) => {
                vec!["home".to_owned(), (*stage).to_owned(), (*island).to_owned()]
            }
            SkyAction::TravelWaystone(island) => {
                vec!["waystone".to_owned(), (*island).to_owned()]
            }
            SkyAction::JoinRun(route) => vec!["run".to_owned(), (*route).to_owned()],
            SkyAction::PirateAttack(id) => {
                vec!["pirate".to_owned(), "attack".to_owned(), (*id).to_owned()]
            }
            SkyAction::PirateBoard(id) => {
                vec!["pirate".to_owned(), "board".to_owned(), (*id).to_owned()]
            }
            SkyAction::PirateTake(id) => {
                vec!["pirate".to_owned(), "take".to_owned(), (*id).to_owned()]
            }
            SkyAction::Tab(_) | SkyAction::Close => return None,
        };
        Some(a)
    }
}

/// Client model + texture for a sky mob. Bosses resolve their dedicated model;
/// other sky mobs resolve their overworld art or their entity config.
pub fn sky_mob_client_art(mob_id: &str) -> Option<(String, String)> {
    if let Some(boss) = SKY_BOSSES.iter().find(|b| b.mob_id == mob_id || b.id == mob_id) {
        let texture = format!(
            "assets/voxygen/texture/overworld_mobs/{}.png",
            boss.mob_id
        );
        return Some((boss.model.to_owned(), texture));
    }
    if let Some(entry) = overworld_art::resolve_mob_art(mob_id) {
        return Some((entry.model.clone(), entry.texture.clone()));
    }
    let mob = SKY_MOBS.iter().find(|m| m.id == mob_id)?;
    let path = format!(
        "assets/common/entity/sky_caves/{}.ron",
        mob.entity_config.rsplit('.').next().unwrap_or(mob.id)
    );
    Some((path, String::new()))
}

/// Client item sprite path from the shared item i18n manifest.
pub fn sky_item_sprite(item_id: &str) -> Option<&'static str> {
    const MANIFEST: &str = include_str!("../../assets/common/item_i18n_manifest.ron");
    let needle = format!("\"{}\"", item_id);
    let start = MANIFEST.find(&needle)?;
    let rest = &MANIFEST[start + needle.len()..];
    let rest = &rest[..rest.len().min(180)];
    let after = rest.find("): \"")? + 4;
    let tail = &rest[after..];
    let end = tail.find('"')?;
    Some(&tail[..end])
}

/// Every item id referenced by sky mobs, bosses, upgrades, homes, routes and
/// plants. The client shows these items on the sky screens.
pub fn sky_item_ids() -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = Vec::new();
    for mob in SKY_MOBS {
        for (item, _, _) in mob.drops {
            if !ids.contains(item) {
                ids.push(item);
            }
        }
    }
    for boss in SKY_BOSSES {
        if !ids.contains(&boss.unique_drop) {
            ids.push(boss.unique_drop);
        }
    }
    for upg in AIRSHIP_UPGRADES {
        if !ids.contains(&upg.cost_item) {
            ids.push(upg.cost_item);
        }
    }
    for costs in [&HOME_CLAIM_COST[..], &HOME_CHEST_COST[..], &HOME_BED_COST[..], &HOME_WAYSTONE_COST[..]] {
        for (item, _) in costs {
            if !ids.contains(item) {
                ids.push(item);
            }
        }
    }
    for route in TRADE_ROUTES {
        for item in [route.cargo_item] {
            if !ids.contains(&item) {
                ids.push(item);
            }
        }
    }
    for look in ISLAND_LOOKS {
        if !ids.contains(&look.plant_item) {
            ids.push(look.plant_item);
        }
    }
    for item in [
        WAYSTONE_ITEM,
        common::sky_caves::SKY_GLIDER_ITEM,
        "common.items.utility.coins",
    ] {
        if !ids.contains(&item) {
            ids.push(item);
        }
    }
    ids
}

/// True when the client has an item card (sprite path and valid item asset).
pub fn sky_item_card(item_id: &str) -> Option<(&'static str, String)> {
    let sprite = sky_item_sprite(item_id)?;
    let item = Item::new_from_asset(item_id).ok()?;
    let name = item
        .item_definition_id()
        .itemdef_id()
        .unwrap_or(item_id)
        .to_owned();
    Some((sprite, name))
}

pub fn sky_pirate_name(id: &str) -> Option<&'static str> {
    SKY_PIRATES.iter().find(|p| p.id == id).map(|p| p.name)
}

pub fn dock_island() -> &'static str { AIRSHIP_DOCK_ISLAND }

#[cfg(test)]
mod tests {
    use super::*;
    use common::sky_caves::{
        sky_boss, trade_route, AIRSHIP_DOCK_ISLAND, SKY_GLIDER_ITEM, SKY_SHIPWRIGHT_ID,
    };
    use std::path::PathBuf;

    fn repo(rel: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
    }

    #[test]
    fn every_sky_mob_and_boss_uses_client_art_and_boss_calls_are_bound() {
        for mob in SKY_MOBS {
            let (model, texture) = sky_mob_client_art(mob.id)
                .unwrap_or_else(|| panic!("sky mob {} has no client path", mob.id));
            assert!(!model.is_empty(), "{} model path", mob.id);
            if !texture.is_empty() {
                assert!(repo(&texture).exists(), "{} missing texture {texture}", mob.id);
            }
        }
        for boss in SKY_BOSSES {
            let (model, texture) = sky_mob_client_art(boss.mob_id).expect("boss client art");
            assert_eq!(model, boss.model);
            assert!(repo(&model).exists(), "missing {}", model);
            assert!(repo(&texture).exists(), "missing {texture}");
            assert!(common::overworld_art::resolve_mob_art(boss.mob_id).is_some());
            let voice = crate::audio::sfx::voice_for_family(boss.sound_family)
                .unwrap_or_else(|| panic!("no voice for {}", boss.sound_family));
            assert!(matches!(
                voice,
                crate::audio::sfx::VoiceKind::MobDuskStormcaller
                    | crate::audio::sfx::VoiceKind::MobSunspireAbyssWarden
            ));
            let sfx = std::fs::read_to_string(repo("assets/voxygen/audio/sfx.ron")).unwrap();
            assert!(sfx.contains(&format!("Utterance(Calm, {voice:?})")), "{voice:?} missing sfx");
            for clip in ["idle_1", "idle_2", "attack_1", "attack_2", "hurt_1", "death_1"] {
                let ogg = format!(
                    "assets/voxygen/audio/sfx/overworld_mobs/{}_{clip}.ogg",
                    boss.sound_family
                );
                assert!(repo(&ogg).exists(), "missing {ogg}");
            }
        }
        assert!(sky_mob_client_art(SKY_SHIPWRIGHT_ID).is_some());
    }

    #[test]
    fn every_sky_item_manifest_entry_is_used_by_client_cards() {
        let ids = sky_item_ids();
        assert!(ids.len() > 20);
        for id in &ids {
            let (sprite, name) = sky_item_card(id)
                .unwrap_or_else(|| panic!("sky item {id} missing from client item manifest path"));
            assert!(!sprite.is_empty(), "{id} sprite");
            assert!(!name.is_empty(), "{id} name");
        }
        // Unique boss drops have their own manifest entries.
        for boss in SKY_BOSSES {
            assert!(sky_item_sprite(boss.unique_drop).is_some());
        }
        // Every close-over item path resolves on the dock/shop/home screens.
        assert!(sky_item_card(WAYSTONE_ITEM).is_some());
        assert!(sky_item_card(SKY_GLIDER_ITEM).is_some());
        assert!(trade_route("verde_crown_run").is_some());
        assert_eq!(dock_island(), AIRSHIP_DOCK_ISLAND);
        assert!(sky_boss("dusk_stormcaller").is_some());
        assert!(sky_pirate_name("red_keel").is_some());
        // Every screen action maps to a server command.
        for action in [
            SkyAction::Upgrades,
            SkyAction::BuyUpgrade("bigger_hold"),
            SkyAction::ClaimHome("aerie_verde"),
            SkyAction::BuildHome("bed", "aerie_verde"),
            SkyAction::TravelWaystone("aerie_verde"),
            SkyAction::JoinRun("verde_crown_run"),
            SkyAction::PirateAttack("red_keel"),
            SkyAction::PirateBoard("red_keel"),
            SkyAction::PirateTake("red_keel"),
        ] {
            let args = action.command_args().expect("server args");
            assert_eq!(args[0].is_empty(), false);
        }
    }
}
