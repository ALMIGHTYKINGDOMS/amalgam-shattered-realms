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
