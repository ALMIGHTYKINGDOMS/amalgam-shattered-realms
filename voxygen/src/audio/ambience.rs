//! Handles ambient non-positional sounds

use crate::{
    audio::{AudioFrontend, channel::AmbienceChannelTag},
    scene::{Camera, Terrain},
    settings::AudioSettings,
};
use client::Client;
use common::{
    assets::{AssetExt, AssetHandle, Ron},
    comp::{Body, Pos},
    terrain::{Block, CoordinateConversions, TerrainChunk, site::SiteKindMeta},
    vol::{ReadVol, RectRasterableVol},
};
use common_state::State;
use kira::Tween;
use serde::Deserialize;
use specs::{Join, WorldExt};
use std::time::{Duration, Instant};
use strum::IntoEnumIterator;
use tracing::warn;
use vek::*;

const RIVER_BLOCK_UPDATE_FREQ: f32 = 1.0 / 3.0;

#[derive(Debug, Default, Deserialize)]
pub struct AmbienceCollection {
    tracks: Vec<AmbienceItem>,
}

#[derive(Debug, Deserialize)]
pub struct AmbienceItem {
    path: String,
    /// Specifies which ambient channel to play on
    tag: AmbienceChannelTag,
    start: usize,
    end: usize,
}

pub struct AmbienceMgr {
    pub ambience: AssetHandle<Ron<AmbienceCollection>>,
    // Some tracked structures to avoid unnecessary repeated calculations and allocations
    cam_pos: Vec3<f32>,
    cam_pos_i32: Vec3<i32>,
    terrain_alt: f32,
    river_blocks: Vec<Vec3<i32>>,
    river_blocks_last_update: Instant,
    distance_to_closest_river_block: Option<f32>,
    river_strength: f32,
    chatter_strength: f32,
    market_strength: f32,
    chatter_last_update: Instant,
    gust_time: f32,
    last_update: Instant,
}

impl AmbienceMgr {
    pub fn new(assets: AssetHandle<Ron<AmbienceCollection>>) -> Self {
        Self {
            ambience: assets,
            cam_pos: Vec3::zero(),
            cam_pos_i32: Vec3::zero(),
            terrain_alt: 0.0,
            river_blocks: Vec::new(),
            river_blocks_last_update: Instant::now(),
            distance_to_closest_river_block: None,
            river_strength: 0.0,
            chatter_strength: 0.0,
            market_strength: 0.0,
            chatter_last_update: Instant::now(),
            gust_time: 0.0,
            last_update: Instant::now(),
        }
    }

    pub fn maintain(
        &mut self,
        audio: &mut AudioFrontend,
        audio_settings: &AudioSettings,
        state: &State,
        client: &Client,
        camera: &Camera,
        terrain: &Terrain,
    ) {
        if !audio.ambience_enabled() {
            return;
        }

        let ambience_sounds = self.ambience.read();

        // Advance the storm gust swell timer with real elapsed time.
        let dt = self.last_update.elapsed().as_secs_f32().min(0.25);
        self.last_update = Instant::now();
        self.gust_time = (self.gust_time + dt) % 120.0;

        self.cam_pos = camera.get_pos_with_focus();
        self.cam_pos_i32 = self.cam_pos.map(|e| e.floor() as i32);

        self.terrain_alt = if let Some(chunk) = client.current_chunk() {
            chunk.meta().alt()
        } else {
            0.0
        };

        // Lowpass if underwater
        let underwater = state
            .terrain()
            .get(self.cam_pos.map(|e| e.floor() as i32))
            .map(|b| b.is_liquid())
            .unwrap_or(false);

        if underwater {
            audio.set_ambience_master_filter(888, Tween { ..Tween::default() });
        } else if audio_settings.indoor_ambience_enabled && is_indoors(self.cam_pos_i32, state) {
            audio.set_ambience_master_filter(3000, Tween {
                duration: Duration::from_millis(500),
                ..Tween::default()
            });
        } else {
            audio.set_ambience_master_filter(20000, Tween {
                // keep this similar to the indoor tween duration so that it
                // transitions in & out of the filter smoothly in both
                // situations. Otherwise the ambience will be very jumpy.
                duration: Duration::from_millis(500),
                ..Tween::default()
            });
        }

        // Periodically check nearby chunks for water blocks
        if self.river_blocks_last_update.elapsed()
            > Duration::from_secs_f32(RIVER_BLOCK_UPDATE_FREQ)
        {
            self.get_river_blocks(client, terrain);
            self.river_blocks_last_update = Instant::now();
        }

        // Periodically count nearby villagers to blend settlement chatter
        if self.chatter_last_update.elapsed() > Duration::from_secs(1) {
            self.update_chatter(state, client);
            self.chatter_last_update = Instant::now();
        }

        let closest_water_block = self.river_blocks.iter().min_by(|a, b| {
            let distance_a = self
                .cam_pos
                .distance(Vec3::new(a.x as f32, a.y as f32, a.z as f32));
            let distance_b = self
                .cam_pos
                .distance(Vec3::new(b.x as f32, b.y as f32, b.z as f32));
            distance_a.total_cmp(&distance_b)
        });
        self.distance_to_closest_river_block = if let Some(block) = closest_water_block {
            Some(Vec3::new(block.x as f32, block.y as f32, block.z as f32).distance(self.cam_pos))
        } else {
            None
        };

        // TODO: The init could be done when the audio context is first created?
        // Iterate through each tag
        for tag in AmbienceChannelTag::iter() {
            // Init: Spawn a channel for each tag
            // TODO: Find a good way to cull unneeded channels
            if let Some(inner) = audio.inner.as_mut()
                && inner.channels.get_ambience_channel(tag).is_none()
            {
                inner.new_ambience_channel(tag);
                let track = ambience_sounds
                    .0
                    .tracks
                    .iter()
                    .find(|track| track.tag == tag);
                if let Some(track) = track {
                    audio.play_ambience_looping(tag, &track.path, track.start, track.end);
                }
            }
            if let Some(inner) = audio.inner.as_mut()
                && let Some(channel) = inner.channels.get_ambience_channel(tag)
            {
                // Maintain: get the correct volume of whatever the tag of the current
                // channel is
                let target_volume = if !audio_settings.rain_ambience_enabled
                    && tag == AmbienceChannelTag::Rain
                {
                    0.0
                } else {
                    let volume = self.get_tag_volume(tag, client, audio_settings);

                    // Is the camera underneath the terrain? Fade out the lower it goes beneath.
                    // Unless, of course, the player is in a cave.
                    if tag != AmbienceChannelTag::Cave {
                        (volume
                            * ((self.cam_pos.z - self.terrain_alt) / 50.0 + 1.0).clamped(0.0, 1.0))
                        .min(tag.get_max_volume())
                    } else {
                        volume.min(tag.get_max_volume())
                    }
                };

                // Fade to the target volume over a soft crossfade so sounds come
                // in and out smoothly with no sudden cut.
                channel.fade_to(target_volume, 2.5);
            }
        }
    }

    /// Gets appropriate volume for each tag
    pub fn get_tag_volume(
        &self,
        tag: AmbienceChannelTag,
        client: &Client,
        audio_settings: &AudioSettings,
    ) -> f32 {
        match tag {
            AmbienceChannelTag::Wind => {
                let tree_density = if let Some(chunk) = client.current_chunk() {
                    chunk.meta().tree_density()
                } else {
                    0.0
                };

                // Wind volume increases with altitude
                let alt_factor = (self.cam_pos.z / 1200.0).abs();

                // Tree density factors into wind volume. The more trees,
                // the lower wind volume. The trees make more of an impact
                // the closer the camera is to the ground.
                let tree_factor = ((1.0 - (tree_density * 0.5))
                    + ((self.cam_pos.z - self.terrain_alt).abs() / 150.0).powi(2))
                .min(1.0);

                // Lastly, we of course have to take into account actual wind speed from
                // weathersim
                // Client wind speed is a float approx. -30.0 to 30.0 (polarity depending on
                // direction)
                let wind_speed_factor = (client.weather_at_player().wind.magnitude_squared()
                    / 15.0_f32.powi(2))
                .min(1.33);

                (alt_factor
                    * tree_factor
                    * (wind_speed_factor
                        + ((self.cam_pos.z - self.terrain_alt).abs() / 150.0).powi(2)))
                    + (alt_factor * 0.15) * tree_factor
            },
            AmbienceChannelTag::Rain => {
                // Make rain diminish with camera distance above terrain
                let camera_factor = 1.0
                    - ((self.cam_pos.z - self.terrain_alt).abs() / 75.0)
                        .powi(2)
                        .min(1.0);

                let indoor_factor = if audio_settings.indoor_ambience_enabled
                    && is_indoors(self.cam_pos_i32, client.state())
                {
                    0.7
                } else {
                    1.0
                };

                (client.weather_at_player().rain * 3.0) * camera_factor * indoor_factor
            },
            AmbienceChannelTag::ThunderRumbling => {
                let rain_intensity = client.weather_at_player().rain * 3.0;

                if rain_intensity < 0.7 {
                    0.0
                } else {
                    rain_intensity
                }
            },
            AmbienceChannelTag::Leaves => {
                let tree_density = if let Some(chunk) = client.current_chunk() {
                    chunk.meta().tree_density()
                } else {
                    0.0
                };

                // Tree density factors into leaves volume. The more trees,
                // the higher volume. The trees make more of an impact
                // the closer the camera is to the ground
                let tree_factor = 1.0
                    - (((1.0 - tree_density)
                        + ((self.cam_pos.z - self.terrain_alt - 20.0).abs() / 150.0).powi(2))
                    .min(1.1));

                // Take into account wind speed too, which amplifies tree noise
                let wind_speed_factor = (client.weather_at_player().wind.magnitude_squared()
                    / 20.0_f32.powi(2))
                .min(1.0);

                if tree_factor > 0.1 {
                    tree_factor * (1.0 + wind_speed_factor)
                } else {
                    0.0
                }
            },
            AmbienceChannelTag::Cave => {
                // When the camera is roughly above ground, don't play cave sounds
                let camera_factor = (-(self.cam_pos.z - self.terrain_alt) / 100.0).max(0.0);

                if client.current_site() == SiteKindMeta::Cave {
                    camera_factor
                } else {
                    0.0
                }
            },
            AmbienceChannelTag::RiverLoud => {
                if let Some(distance) = self.distance_to_closest_river_block {
                    let hearing_distance = (TerrainChunk::RECT_SIZE.x * 2) as f32;
                    let listener_factor = (hearing_distance - distance) / hearing_distance;
                    // A linear upward slope starting at 0.1 and ending with a volume of 1.2.
                    listener_factor.max(0.0) * (self.river_strength - 0.1) * 1.1
                } else {
                    0.0
                }
            },
            AmbienceChannelTag::RiverQuiet => {
                if let Some(distance) = self.distance_to_closest_river_block {
                    let hearing_distance = (TerrainChunk::RECT_SIZE.x * 2) as f32;
                    let listener_factor = (hearing_distance - distance) / hearing_distance;
                    if self.river_strength < 0.3 {
                        // A parabolic swing starting fast at approx. 0 and easing to 1 at 0.3.
                        listener_factor.max(0.0)
                            * (-11.0 * (self.river_strength - 0.3).powi(2) + 1.0)
                    } else {
                        // A linear slide starting with 1 at 0.3 and hitting 0 at 0.9.
                        listener_factor.max(0.0) * ((-self.river_strength + 0.9) / 0.6)
                    }
                } else {
                    0.0
                }
            },
            AmbienceChannelTag::ForestBirds1
            | AmbienceChannelTag::ForestBirds2
            | AmbienceChannelTag::ForestBirds3
            | AmbienceChannelTag::ForestBirds4 => {
                let tree_density = client
                    .current_chunk()
                    .map(|chunk| chunk.meta().tree_density())
                    .unwrap_or(0.0);
                let near_ground =
                    (1.0 - ((self.cam_pos.z - self.terrain_alt - 8.0).abs() / 90.0).powi(2))
                        .clamp(0.0, 1.0);
                let forest = (tree_density * 1.4).clamp(0.0, 1.0) * near_ground;
                let day = if client.state().get_day_period().is_light() {
                    1.0
                } else {
                    0.0
                };
                let dry = (1.0 - client.weather_at_player().rain * 3.0).clamp(0.0, 1.0);
                let variant = match tag {
                    AmbienceChannelTag::ForestBirds1 => 0.9,
                    AmbienceChannelTag::ForestBirds2 => 0.72,
                    AmbienceChannelTag::ForestBirds3 => 0.82,
                    _ => 0.64,
                };
                forest * day * dry * variant
            }
            AmbienceChannelTag::MountainWind => {
                let tree_density = client
                    .current_chunk()
                    .map(|chunk| chunk.meta().tree_density())
                    .unwrap_or(0.0);
                let height = ((self.terrain_alt.max(self.cam_pos.z) - 120.0) / 180.0)
                    .clamp(0.0, 1.0);
                let wind = (client.weather_at_player().wind.magnitude() / 12.0).min(1.0);
                height * (0.55 + 0.45 * wind) * (1.0 - tree_density * 0.5)
            }
            AmbienceChannelTag::Ocean => {
                if let Some(distance) = self.distance_to_closest_river_block {
                    let hearing_distance = (TerrainChunk::RECT_SIZE.x * 3) as f32;
                    let listener_factor = ((hearing_distance - distance) / hearing_distance)
                        .clamp(0.0, 1.0);
                    // Ocean waves only near the sea surface at low altitude.
                    let low = (1.0 - (self.cam_pos.z - 40.0) / 80.0).clamp(0.0, 1.0);
                    listener_factor * low
                } else {
                    0.0
                }
            }
            AmbienceChannelTag::LakeWater => {
                if let Some(distance) = self.distance_to_closest_river_block {
                    let hearing_distance = (TerrainChunk::RECT_SIZE.x * 2) as f32;
                    let listener_factor = ((hearing_distance - distance) / hearing_distance)
                        .clamp(0.0, 1.0);
                    let still = (1.0 - self.river_strength * 1.5).clamp(0.0, 1.0);
                    listener_factor * still
                } else {
                    0.0
                }
            }
            AmbienceChannelTag::CaveDrips => {
                let camera_factor = (-(self.cam_pos.z - self.terrain_alt) / 100.0).max(0.0);
                if client.current_site() == SiteKindMeta::Cave {
                    camera_factor * 0.9
                } else {
                    0.0
                }
            }
            AmbienceChannelTag::CaveRumble => {
                let camera_factor = (-(self.cam_pos.z - self.terrain_alt) / 100.0).max(0.0);
                if client.current_site() == SiteKindMeta::Cave {
                    camera_factor * 0.8
                } else {
                    0.0
                }
            }
            AmbienceChannelTag::HearthwakeAmbient => {
                let zone = common::hearthwake_audio::hearthwake_audio_zone(
                    Vec2::new(self.cam_pos_i32.x, self.cam_pos_i32.y),
                    false,
                );
                if zone == common::hearthwake_audio::HearthwakeAudioZone::None {
                    0.0
                } else {
                    0.55
                }
            }
            AmbienceChannelTag::VillageChatter => {
                let rain_damp = (1.0 - client.weather_at_player().rain * 0.5).clamp(0.2, 1.0);
                self.chatter_strength * rain_damp
            }
            AmbienceChannelTag::MarketChatter => {
                let rain_damp = (1.0 - client.weather_at_player().rain * 0.5).clamp(0.2, 1.0);
                self.market_strength * rain_damp
            }
            AmbienceChannelTag::Crickets => {
                let temp = client
                    .current_chunk()
                    .map(|chunk| chunk.meta().temp())
                    .unwrap_or(0.0);
                let temp_c = temp * 30.0 + 15.0;
                let night = if client.state().get_day_period().is_dark() {
                    1.0
                } else {
                    0.0
                };
                let warm = ((temp_c - 4.0) / 6.0).clamp(0.0, 1.0);
                let dry = (1.0 - client.weather_at_player().rain * 4.0).clamp(0.0, 1.0);
                let near_ground =
                    (1.0 - ((self.cam_pos.z - self.terrain_alt - 4.0).abs() / 90.0).powi(2))
                        .clamp(0.0, 1.0);
                night * warm * dry * near_ground
            }
            AmbienceChannelTag::SnowHush => {
                let temp = client
                    .current_chunk()
                    .map(|chunk| chunk.meta().temp())
                    .unwrap_or(0.0);
                let temp_c = temp * 30.0 + 15.0;
                let cold = ((2.0 - temp_c) / 6.0).clamp(0.0, 1.0);
                let weather = client.weather_at_player();
                let precip = (weather.rain * 2.5 + weather.cloud * 0.35).clamp(0.0, 1.0);
                let camera_factor =
                    (1.0 - ((self.cam_pos.z - self.terrain_alt).abs() / 75.0).powi(2))
                        .clamp(0.0, 1.0);
                let indoor_factor = if audio_settings.indoor_ambience_enabled
                    && is_indoors(self.cam_pos_i32, client.state())
                {
                    0.45
                } else {
                    1.0
                };
                cold * precip * camera_factor * indoor_factor
            }
            AmbienceChannelTag::StormWind => {
                let tree_density = client
                    .current_chunk()
                    .map(|chunk| chunk.meta().tree_density())
                    .unwrap_or(0.0);
                let wind_mag = client.weather_at_player().wind.magnitude();
                let storm = ((wind_mag - 10.0) / 12.0).clamp(0.0, 1.2);
                let indoor_factor = if audio_settings.indoor_ambience_enabled
                    && is_indoors(self.cam_pos_i32, client.state())
                {
                    0.5
                } else {
                    1.0
                };
                // Add slow irregular gust swells so the storm wind rises and falls.
                let gust = 1.0
                    + 0.28 * (self.gust_time * 0.55).sin().max(0.0).powi(2)
                    + 0.16 * (self.gust_time * 1.3 + 1.7).sin().max(0.0).powi(3);
                storm * indoor_factor * (1.0 - tree_density * 0.25) * gust
            }
            AmbienceChannelTag::MythicLair => match client.current_site() {
                SiteKindMeta::DragonLair | SiteKindMeta::SecretArena => 1.0,
                _ => 0.0,
            },
            _ => 1.0,
        }
    }

    fn update_chatter(&mut self, state: &State, client: &Client) {
        let in_settlement = matches!(client.current_site(), SiteKindMeta::Settlement(_));
        if !in_settlement {
            self.chatter_strength = 0.0;
            self.market_strength = 0.0;
            return;
        }
        let ecs = state.ecs();
        let positions = ecs.read_storage::<Pos>();
        let bodies = ecs.read_storage::<Body>();
        let mut nearby = 0usize;
        for (pos, body) in (&positions, &bodies).join() {
            if matches!(body, Body::Humanoid(_))
                && pos.0.distance_squared(self.cam_pos) < 30.0 * 30.0
            {
                nearby += 1;
            }
        }
        let day = if state.get_day_period().is_light() {
            1.0
        } else {
            0.75
        };
        self.chatter_strength = 0.75 * day;
        self.market_strength =
            ((nearby.saturating_sub(3) as f32) / 8.0).clamp(0.0, 1.0) * day;
    }

    fn get_river_blocks(&mut self, client: &Client, terrain: &Terrain) {
        self.river_blocks.clear();
        let mut river_velocities = Vec::new();
        // Sample a chunk spiral of radius 2 around the player character. Collect
        // all water blocks so still lakes also blend, not only river chunks.
        if let Some(chonks) = client.chunks_around(2) {
            for (chonk, chunk_pos) in &chonks {
                if let Some(block_data) = terrain.get(*chunk_pos) {
                    if block_data.blocks_of_interest.water.is_empty() {
                        continue;
                    }
                    let wpos = Vec3::<i32>::from(chunk_pos.cpos_to_wpos());
                    self.river_blocks.extend(
                        block_data
                            .blocks_of_interest
                            .water
                            .iter()
                            .map(|b| wpos + *b),
                    );
                    river_velocities.push(chonk.meta().river_velocity());
                }
            }
        }
        // Calculate the average velocity, counting chunks not containing the river (but
        // still containing water) as zero velocity. This makes the system more
        // resilient to sudden chunk-to-chunk changes in river velocity.
        let avg_river_velocity = if river_velocities.is_empty() {
            Vec3::<f32>::zero()
        } else {
            let total_velocity: Vec3<f32> = river_velocities.iter().copied().sum();
            total_velocity / river_velocities.len() as f32
        };
        self.river_strength = avg_river_velocity.magnitude_squared() * 2.0;
    }
}

impl AmbienceChannelTag {
    pub fn get_max_volume(&self) -> f32 {
        match *self {
            AmbienceChannelTag::Wind => 1.0,
            AmbienceChannelTag::Rain => 0.95,
            AmbienceChannelTag::ThunderRumbling => 1.33,
            AmbienceChannelTag::Leaves => 1.33,
            AmbienceChannelTag::Cave => 1.0,
            AmbienceChannelTag::Thunder => 1.0,
            AmbienceChannelTag::RiverLoud => 1.2,
            AmbienceChannelTag::RiverQuiet => 1.0,
            AmbienceChannelTag::ForestBirds1
            | AmbienceChannelTag::ForestBirds2
            | AmbienceChannelTag::ForestBirds3
            | AmbienceChannelTag::ForestBirds4 => 0.85,
            AmbienceChannelTag::MountainWind => 1.0,
            AmbienceChannelTag::LakeWater => 0.9,
            AmbienceChannelTag::CaveDrips => 0.85,
            AmbienceChannelTag::CaveRumble => 0.8,
            AmbienceChannelTag::VillageChatter => 0.7,
            AmbienceChannelTag::MarketChatter => 0.85,
            AmbienceChannelTag::Crickets => 0.7,
            AmbienceChannelTag::SnowHush => 0.75,
            AmbienceChannelTag::StormWind => 1.15,
            AmbienceChannelTag::HearthwakeAmbient => 0.8,
            AmbienceChannelTag::Ocean => 0.95,
            AmbienceChannelTag::MythicLair => 0.95,
        }
    }
}
pub fn is_indoors(cam_pos: Vec3<i32>, state: &State) -> bool {
    const INDOOR_CHECK_DISTANCE: f32 = 50.0;

    let directions: [Vec3<f32>; 5] = [
        -Vec3::unit_x(),
        Vec3::unit_x(),
        -Vec3::unit_y(),
        Vec3::unit_y(),
        Vec3::unit_z(),
    ];
    let cam_pos_f32 = cam_pos.map(|e| e as f32);

    directions.iter().all(|dir| {
        state
            .terrain()
            .ray(cam_pos_f32, cam_pos_f32 + dir * INDOOR_CHECK_DISTANCE)
            .until(Block::is_solid)
            .cast()
            .0
            < INDOOR_CHECK_DISTANCE
    })
}

pub fn load_ambience_items() -> AssetHandle<Ron<AmbienceCollection>> {
    Ron::load_or_insert_with("voxygen.audio.ambience", |error| {
        warn!(
            "Error reading ambience config file, ambience will not be available: {:#?}",
            error
        );
        Ron(AmbienceCollection::default())
    })
}
