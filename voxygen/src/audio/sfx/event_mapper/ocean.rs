//! Plays 3D ocean life, harbour worker, ship and navy sounds near the player.
use std::time::{Duration, Instant};

use client::Client;
use common::{
    comp::{Body, Pos},
    ocean_life,
    terrain::TerrainChunk,
};
use common_state::State;
use hashbrown::HashMap;
use specs::{Entity, Join, WorldExt};

/// Pick the species clip event for an ocean life art id, when the data has one.
fn species_clip_event(id: &str, count: u32) -> Option<SfxEvent> {
    let clip = if count % 2 == 0 { "Swim" } else { "Turn" };
    match (id, clip) {
        ("silver_herring", "Swim") => Some(SfxEvent::OceanLifeSilverHerringSwim),
        ("silver_herring", "Turn") => Some(SfxEvent::OceanLifeSilverHerringTurn),
        ("emerald_perch", "Swim") => Some(SfxEvent::OceanLifeEmeraldPerchSwim),
        ("emerald_perch", "Turn") => Some(SfxEvent::OceanLifeEmeraldPerchTurn),
        ("clown_reef_fish", "Swim") => Some(SfxEvent::OceanLifeClownReefFishSwim),
        ("clown_reef_fish", "Turn") => Some(SfxEvent::OceanLifeClownReefFishTurn),
        ("parrot_wrasse", "Swim") => Some(SfxEvent::OceanLifeParrotWrasseSwim),
        ("parrot_wrasse", "Turn") => Some(SfxEvent::OceanLifeParrotWrasseTurn),
        ("lantern_angler", "Swim") => Some(SfxEvent::OceanLifeLanternAnglerSwim),
        ("lantern_angler", "Turn") => Some(SfxEvent::OceanLifeLanternAnglerTurn),
        ("pale_gulper", "Swim") => Some(SfxEvent::OceanLifePaleGulperSwim),
        ("pale_gulper", "Turn") => Some(SfxEvent::OceanLifePaleGulperTurn),
        ("ice_cod", "Swim") => Some(SfxEvent::OceanLifeIceCodSwim),
        ("ice_cod", "Turn") => Some(SfxEvent::OceanLifeIceCodTurn),
        ("frost_capelin", "Swim") => Some(SfxEvent::OceanLifeFrostCapelinSwim),
        ("frost_capelin", "Turn") => Some(SfxEvent::OceanLifeFrostCapelinTurn),
        ("giant_kelp", "Swim") => Some(SfxEvent::OceanLifeGiantKelpSwim),
        ("giant_kelp", "Turn") => Some(SfxEvent::OceanLifeGiantKelpTurn),
        ("bull_kelp", "Swim") => Some(SfxEvent::OceanLifeBullKelpSwim),
        ("bull_kelp", "Turn") => Some(SfxEvent::OceanLifeBullKelpTurn),
        ("sea_grass", "Swim") => Some(SfxEvent::OceanLifeSeaGrassSwim),
        ("sea_grass", "Turn") => Some(SfxEvent::OceanLifeSeaGrassTurn),
        ("brain_coral", "Swim") => Some(SfxEvent::OceanLifeBrainCoralSwim),
        ("brain_coral", "Turn") => Some(SfxEvent::OceanLifeBrainCoralTurn),
        ("tube_coral", "Swim") => Some(SfxEvent::OceanLifeTubeCoralSwim),
        ("tube_coral", "Turn") => Some(SfxEvent::OceanLifeTubeCoralTurn),
        ("fan_coral", "Swim") => Some(SfxEvent::OceanLifeFanCoralSwim),
        ("fan_coral", "Turn") => Some(SfxEvent::OceanLifeFanCoralTurn),
        ("sea_anemone", "Swim") => Some(SfxEvent::OceanLifeSeaAnemoneSwim),
        ("sea_anemone", "Turn") => Some(SfxEvent::OceanLifeSeaAnemoneTurn),
        ("barrel_sponge", "Swim") => Some(SfxEvent::OceanLifeBarrelSpongeSwim),
        ("barrel_sponge", "Turn") => Some(SfxEvent::OceanLifeBarrelSpongeTurn),
        ("sea_urchin", "Swim") => Some(SfxEvent::OceanLifeSeaUrchinSwim),
        ("sea_urchin", "Turn") => Some(SfxEvent::OceanLifeSeaUrchinTurn),
        ("starfish", "Swim") => Some(SfxEvent::OceanLifeStarfishSwim),
        ("starfish", "Turn") => Some(SfxEvent::OceanLifeStarfishTurn),
        ("moon_jellyfish", "Swim") => Some(SfxEvent::OceanLifeMoonJellyfishSwim),
        ("moon_jellyfish", "Turn") => Some(SfxEvent::OceanLifeMoonJellyfishTurn),
        ("lantern_jellyfish", "Swim") => Some(SfxEvent::OceanLifeLanternJellyfishSwim),
        ("lantern_jellyfish", "Turn") => Some(SfxEvent::OceanLifeLanternJellyfishTurn),
        ("grey_whale", "Swim") => Some(SfxEvent::OceanLifeGreyWhaleSwim),
        ("grey_whale", "Turn") => Some(SfxEvent::OceanLifeGreyWhaleTurn),
        ("humpback_singer", "Swim") => Some(SfxEvent::OceanLifeHumpbackSingerSwim),
        ("humpback_singer", "Turn") => Some(SfxEvent::OceanLifeHumpbackSingerTurn),
        ("gull", "Swim") => Some(SfxEvent::OceanLifeGullSwim),
        ("gull", "Turn") => Some(SfxEvent::OceanLifeGullTurn),
        ("tern", "Swim") => Some(SfxEvent::OceanLifeTernSwim),
        ("tern", "Turn") => Some(SfxEvent::OceanLifeTernTurn),
        ("vent_worm", "Swim") => Some(SfxEvent::OceanLifeVentWormSwim),
        ("vent_worm", "Turn") => Some(SfxEvent::OceanLifeVentWormTurn),
        ("blind_fish", "Swim") => Some(SfxEvent::OceanLifeBlindFishSwim),
        ("blind_fish", "Turn") => Some(SfxEvent::OceanLifeBlindFishTurn),
        ("abyss_stalker", "Swim") => Some(SfxEvent::OceanLifeAbyssStalkerSwim),
        ("abyss_stalker", "Turn") => Some(SfxEvent::OceanLifeAbyssStalkerTurn),
        ("ember_koi", "Swim") => Some(SfxEvent::OceanLifeEmberKoiSwim),
        ("ember_koi", "Turn") => Some(SfxEvent::OceanLifeEmberKoiTurn),
        ("frost_whale_fry", "Swim") => Some(SfxEvent::OceanLifeFrostWhaleFrySwim),
        ("frost_whale_fry", "Turn") => Some(SfxEvent::OceanLifeFrostWhaleFryTurn),
        ("abyss_king", "Swim") => Some(SfxEvent::OceanLifeAbyssKingSwim),
        ("abyss_king", "Turn") => Some(SfxEvent::OceanLifeAbyssKingTurn),
        ("tide_oracle", "Swim") => Some(SfxEvent::OceanLifeTideOracleSwim),
        ("tide_oracle", "Turn") => Some(SfxEvent::OceanLifeTideOracleTurn),
        _ => None,
    }
}

use super::EventMapper;
use crate::{
    AudioFrontend,
    audio::sfx::{SfxEvent, SfxTag, SfxTriggers},
    scene::{Camera, FigureMgr, Terrain},
};

const CLEANUP_SECS: u64 = 60;

struct SoundState {
    last: Instant,
    count: u32,
}

pub struct OceanEventMapper {
    history: HashMap<Entity, SoundState>,
}

impl OceanEventMapper {
    pub fn new() -> Self {
        Self {
            history: HashMap::new(),
        }
    }
}

fn navy_pair(art: &str) -> Option<(&'static [SfxEvent], f32, Duration)> {
    match art {
        "mermaid" => Some((
            &[SfxEvent::NavyMermaidSong],
            0.9,
            Duration::from_secs(5),
        )),
        "sea_serpent" => Some((
            &[SfxEvent::NavySeaSerpentRoar],
            1.1,
            Duration::from_secs(4),
        )),
        "ghost_ship" => Some((
            &[SfxEvent::NavyGhostShipBell],
            1.0,
            Duration::from_secs(6),
        )),
        "pirate_king" => Some((
            &[SfxEvent::NavyPirateKingTheme],
            1.3,
            Duration::from_secs(5),
        )),
        "ship_sloop" | "sloop" => Some((
            &[SfxEvent::NavyCreakWood, SfxEvent::NavySailFlap, SfxEvent::NavyHullHit],
            0.8,
            Duration::from_secs(5),
        )),
        "ship_trade_cog" | "trade_cog" => Some((
            &[SfxEvent::NavyCreakWood, SfxEvent::NavySailFlap, SfxEvent::NavyWaterLapping],
            0.8,
            Duration::from_secs(5),
        )),
        "ship_warship" | "warship" => Some((
            &[SfxEvent::NavyCreakWood, SfxEvent::NavyCannonFire, SfxEvent::NavyHullHit],
            0.9,
            Duration::from_secs(5),
        )),
        "dockmaster" | "shipwright" | "quartermaster" | "harbour_watch" | "tavern_keeper" => {
            Some((&[SfxEvent::NavyCrewShout], 0.7, Duration::from_secs(7)))
        }
        _ => None,
    }
}

fn sound_for(
    art: &str,
    body: &Body,
    count: u32,
) -> Option<(SfxEvent, f32, Duration)> {
    if let Some(pair) = navy_pair(art) {
        let events = pair.0;
        return Some((
            events[(count as usize) % events.len()].clone(),
            pair.1,
            pair.2,
        ));
    }
    match art {
        "sky_whale" => return Some((SfxEvent::SkyLifeWhaleCall, 1.2, Duration::from_secs(10))),
        "sky_drifter" => return Some((SfxEvent::SkyLifeDrifterHum, 0.9, Duration::from_secs(8))),
        "high_skylark" => return Some((SfxEvent::SkyLifeSkylarkFlock, 0.8, Duration::from_secs(5))),
        "sky_stalker" => return Some((SfxEvent::SkyLifePredatorCry, 1.1, Duration::from_secs(6))),
        "ashen_colossus" => return Some((SfxEvent::ThemeAshenColossus, 1.2, Duration::from_secs(14))),
        "starfall_herald" => return Some((SfxEvent::ThemeStarfallHerald, 1.2, Duration::from_secs(14))),
        _ => {}
    }
    if art.starts_with("worker_") {
        let event = if count % 3 == 2 {
            SfxEvent::OceanLifeMarketCoin
        } else {
            SfxEvent::OceanLifeWorkerWork
        };
        return Some((event, 0.75, Duration::from_secs(5)));
    }
    if let Some(def) = ocean_life::life_def(art) {
        if let Some(event) = species_clip_event(&def.id, count) {
            let vol = match def.kind.as_str() {
                "whale" => 1.2,
                "jellyfish" => 0.75,
                "plant" => 0.65,
                _ => 0.75,
            };
            let secs = if def.kind == "whale" { 9 } else { 5 };
            return Some((event, vol, Duration::from_secs(secs)));
        }
        let (event, vol, secs) = match (def.kind.as_str(), count % 2) {
            ("fish", 0) => (SfxEvent::OceanLifeFishSwim, 0.7, 4),
            ("fish", _) => (SfxEvent::OceanLifeFishFlee, 0.8, 6),
            ("plant", 0) => (SfxEvent::OceanLifeKelpSway, 0.65, 8),
            ("plant", _) => (SfxEvent::OceanLifeCoralBubble, 0.65, 7),
            ("jellyfish", 0) => (SfxEvent::OceanLifeJellyDrift, 0.7, 7),
            ("jellyfish", _) => (SfxEvent::OceanLifeJellySting, 0.9, 5),
            ("whale", 0) => (SfxEvent::OceanLifeWhaleCall, 1.3, 12),
            ("whale", _) => (SfxEvent::OceanLifeWhaleSurface, 1.1, 9),
            ("bird", _) => (SfxEvent::OceanLifeBirdCry, 0.9, 6),
            _ => (SfxEvent::OceanLifeFishSwim, 0.7, 5),
        };
        return Some((event, vol, Duration::from_secs(secs)));
    }
    if matches!(body, Body::Ship(_)) {
        let event = match count % 3 {
            0 => SfxEvent::NavyCreakWood,
            1 => SfxEvent::NavyWaterLapping,
            _ => SfxEvent::NavySailFlap,
        };
        return Some((event, 0.8, Duration::from_secs(6)));
    }
    None
}

impl EventMapper for OceanEventMapper {
    fn maintain(
        &mut self,
        audio: &mut AudioFrontend,
        state: &State,
        player_entity: specs::Entity,
        camera: &Camera,
        triggers: &SfxTriggers,
        _terrain: &Terrain<TerrainChunk>,
        _client: &Client,
        _figure_mgr: &FigureMgr,
    ) {
        let cam_pos = camera.get_pos_with_focus();
        let carry_distance_sq = audio.get_sound_carry_distance().powi(2);
        let ecs = state.ecs();

        for (entity, pos, stats, body) in (
            &ecs.entities(),
            &ecs.read_storage::<Pos>(),
            &ecs.read_storage::<common::comp::Stats>(),
            &ecs.read_storage::<Body>(),
        )
            .join()
        {
            if pos.0.distance_squared(cam_pos) >= carry_distance_sq {
                continue;
            }
            let art = stats.overworld_art.as_deref().unwrap_or("");
            let Some((event, volume, interval)) = sound_for(art, body, {
                self.history.get(&entity).map_or(0, |s| s.count)
            }) else {
                continue;
            };
            let entry = self.history.entry(entity).or_insert_with(|| {
                let stagger = Duration::from_millis(((entity.id() % 8) * 400) as u64);
                SoundState {
                    last: Instant::now() - stagger,
                    count: 0,
                }
            });
            if entry.last.elapsed() >= interval {
                if let Some(trigger) = triggers.0.get_key_value(&event) {
                    audio.emit_sfx(Some(trigger), pos.0, Some(volume), SfxTag::Ambient);
                }
                entry.last = Instant::now();
                entry.count = entry.count.wrapping_add(1);
            }
        }

        let _ = player_entity;
        self.history.retain(|_, s| s.last.elapsed().as_secs() < CLEANUP_SECS);
    }
}
