//! Scene placement and card geometry for the new plant models.
//!
//! Loaded terrain chunks are scanned for old plant sprite blocks (grass,
//! flowers, reeds, crops). Each one is drawn as two crossed cards using the
//! plant atlas built from `assets/voxygen/texture/overworld/plants/`.
//! Sprites without a new plant model stay on the voxel sprite path.

use crate::{
    overworld_sprites::{self, PlantModel},
    render::{FirstPassDrawer, Mesh, Model, Quad, Renderer, TreeVertex},
};
use common::{
    spiral::Spiral2d,
    terrain::{TerrainChunk, TerrainGrid},
    vol::{ReadVol, RectRasterableVol},
};
use hashbrown::{HashMap, HashSet};
use tracing::warn;
use vek::*;

const PLANT_RENDER_DISTANCE: f32 = 96.0;
const MAX_CHUNK_SCANS_PER_TICK: usize = 2;

#[derive(Clone, Copy)]
struct PlantSpot {
    base: Vec3<i32>,
    model: PlantModel,
}

pub struct Plants {
    textures: Option<crate::render::pipelines::tree::TreeTexturesBindGroup>,
    model: Option<Model<TreeVertex>>,
    spots: HashMap<Vec2<i32>, Vec<PlantSpot>>,
    scanned: HashSet<Vec2<i32>>,
    last_focus: Vec3<f32>,
    dirty: bool,
}

impl Plants {
    pub fn new(_renderer: &mut Renderer) -> Self {
        // Plant card atlases are deferred until the first world needs them.
        Self {
            textures: None,
            model: None,
            spots: HashMap::new(),
            scanned: HashSet::new(),
            last_focus: Vec3::zero(),
            dirty: true,
        }
    }

    fn build_textures(renderer: &mut Renderer) -> Option<crate::render::pipelines::tree::TreeTexturesBindGroup> {
        match crate::texture_pack::build_plant_atlas() {
            Ok(img) => {
                let tex = renderer.create_texture(
                    &image::DynamicImage::ImageRgba8(img),
                    Some(crate::render::FilterMode::Linear),
                    Some(crate::render::AddressMode::ClampToEdge),
                );
                match tex {
                    Ok(tex) => Some(renderer.bind_tree_textures(&tex, &tex)),
                    Err(err) => {
                        warn!("Could not create plant card texture: {err:?}");
                        None
                    },
                }
            },
            Err(err) => {
                warn!("Could not build plant atlas, using voxel plant sprites: {err}");
                None
            },
        }
    }

    pub fn maintain(
        &mut self,
        renderer: &mut Renderer,
        terrain: &TerrainGrid,
        focus_pos: Vec3<f32>,
    ) {
        if self.textures.is_none() {
            self.textures = Self::build_textures(renderer);
        }
        if self.textures.is_none() {
            self.model = None;
            return;
        }

        let focus_chunk = Vec2::from(focus_pos)
            .map2(TerrainChunk::RECT_SIZE, |e: f32, sz| (e as i32).div_euclid(sz as i32));

        let mut scans = 0;
        for rpos in Spiral2d::new() {
            let cpos = focus_chunk + rpos;
            if self.scanned.contains(&cpos) {
                continue;
            }
            let Some(chunk) = terrain.get_key(cpos) else {
                continue;
            };
            let spots = scan_chunk(chunk, cpos);
            self.spots.insert(cpos, spots);
            self.scanned.insert(cpos);
            self.dirty = true;
            scans += 1;
            if scans >= MAX_CHUNK_SCANS_PER_TICK {
                break;
            }
        }

        if self.last_focus.distance_squared(focus_pos) > 4.0 {
            self.last_focus = focus_pos;
            self.dirty = true;
        }

        if self.dirty {
            self.dirty = false;
            self.rebuild_mesh(renderer, terrain, focus_pos);
        }
    }

    fn rebuild_mesh(&mut self, renderer: &mut Renderer, terrain: &TerrainGrid, focus: Vec3<f32>) {
        let mut mesh = Mesh::<TreeVertex>::new();
        for (cpos, spots) in &self.spots {
            if terrain.get_key(*cpos).is_none() {
                continue;
            }
            for spot in spots {
                let center = Vec3::new(
                    spot.base.x as f32 + 0.5,
                    spot.base.y as f32 + 0.5,
                    spot.base.z as f32,
                );
                if center.distance(focus) > PLANT_RENDER_DISTANCE {
                    continue;
                }
                let hash = (spot.base.x as u32)
                    .wrapping_mul(73_856_093)
                    ^ (spot.base.y as u32).wrapping_mul(19_349_663)
                    ^ (spot.base.z as u32).wrapping_mul(83_492_791);
                build_plant_cards(&mut mesh, center, spot.model, hash);
            }
        }
        self.model = renderer.create_model(&mesh);
    }

    pub fn render<'a>(&'a self, first_pass: &mut FirstPassDrawer<'a>) {
        let (Some(model), Some(textures)) = (&self.model, &self.textures) else {
            return;
        };
        let mut drawer = first_pass.draw_trees();
        drawer.draw(model, textures);
    }
}

fn scan_chunk(chunk: &TerrainChunk, cpos: Vec2<i32>) -> Vec<PlantSpot> {
    let mut spots = Vec::new();
    let size = TerrainChunk::RECT_SIZE.map(|e| e as i32);
    let origin = cpos * size;
    let min_z = chunk.get_min_z();
    let max_z = chunk.get_max_z();
    for x in 0..size.x {
        for y in 0..size.y {
            for z in min_z..=max_z {
                let Ok(block) = chunk.get(Vec3::new(x, y, z)) else {
                    continue;
                };
                let Some(sprite) = block.get_sprite() else {
                    continue;
                };
                let Some(model) = overworld_sprites::plant_model(sprite) else {
                    continue;
                };
                spots.push(PlantSpot {
                    base: Vec3::new(origin.x + x, origin.y + y, z),
                    model,
                });
            }
        }
    }
    spots
}

fn rand01(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*seed >> 8) as f32) / 16_777_216.0
}

fn push_card(
    mesh: &mut Mesh<TreeVertex>,
    center: Vec3<f32>,
    a: Vec3<f32>,
    b: Vec3<f32>,
    layer: u32,
    light: f32,
) {
    let va = |corner: Vec3<f32>, uv: Vec2<f32>| TreeVertex::new(corner, uv, layer, light);
    let quad = Quad::new(
        va(center - a - b, Vec2::new(0.0, 1.0)),
        va(center + a - b, Vec2::new(1.0, 1.0)),
        va(center + a + b, Vec2::new(1.0, 0.0)),
        va(center - a + b, Vec2::new(0.0, 0.0)),
    );
    mesh.push_quad(quad);
}

fn build_plant_cards(
    mesh: &mut Mesh<TreeVertex>,
    base: Vec3<f32>,
    model: PlantModel,
    hash: u32,
) {
    let mut seed = hash | 1;
    let (height, width) = match model {
        PlantModel::Grass => (0.75 + rand01(&mut seed) * 0.35, 0.85),
        PlantModel::Flower => (0.65 + rand01(&mut seed) * 0.25, 0.7),
        PlantModel::Reed => (1.35 + rand01(&mut seed) * 0.5, 0.75),
        PlantModel::Crop => (0.75 + rand01(&mut seed) * 0.3, 0.85),
    };
    let offset_x = (rand01(&mut seed) - 0.5) * 0.25;
    let offset_y = (rand01(&mut seed) - 0.5) * 0.25;
    let center = base + Vec3::new(offset_x, offset_y, height * 0.5);
    let b = Vec3::unit_z() * (height * 0.5);
    let rot = rand01(&mut seed) * std::f32::consts::TAU;
    for i in 0..2 {
        let ang = rot + i as f32 * std::f32::consts::FRAC_PI_2;
        let dir = Vec3::new(ang.cos(), ang.sin(), 0.0);
        let a = dir * (width * 0.5);
        push_card(mesh, center, a, b, model.slot(), 1.0);
    }
}
