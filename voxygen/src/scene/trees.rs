//! Scene placement and card geometry for the modelled overworld trees.
//!
//! World generation keeps a short trunk of marker wood blocks for each
//! modelled tree. This module scans loaded terrain chunks for those markers,
//! places the matching catalog tree model (small/medium/large, low detail past
//! the catalog LOD distance) and pushes crossed cards into one mesh that is
//! drawn in the normal first pass.

use crate::render::{FirstPassDrawer, Mesh, Model, Quad, Renderer, TreeVertex};
use common::{
    overworld_trees::{self, TreeModel},
    spiral::Spiral2d,
    terrain::{BlockKind, TerrainChunk, TerrainGrid},
    vol::{ReadVol, RectRasterableVol},
};
use hashbrown::{HashMap, HashSet};
use tracing::warn;
use vek::*;

const TREE_RENDER_DISTANCE: f32 = 140.0;
const MAX_CHUNK_SCANS_PER_TICK: usize = 2;
#[allow(dead_code)]
const SCAN_CHUNK_RADIUS: i32 = 6;

#[derive(Clone, Copy)]
struct TreeSpot {
    base: Vec3<i32>,
    species: &'static str,
}

pub struct Trees {
    textures: Option<crate::render::pipelines::tree::TreeTexturesBindGroup>,
    model: Option<Model<TreeVertex>>,
    spots: HashMap<Vec2<i32>, Vec<TreeSpot>>,
    scanned: HashSet<Vec2<i32>>,
    last_focus: Vec3<f32>,
    dirty: bool,
    was_enabled: bool,
}

impl Trees {
    pub fn new(_renderer: &mut Renderer) -> Self {
        // Tree card atlases are deferred until the first world needs them; the
        // main menu scene never decodes them.
        Self {
            textures: None,
            model: None,
            spots: HashMap::new(),
            scanned: HashSet::new(),
            last_focus: Vec3::zero(),
            dirty: true,
            was_enabled: false,
        }
    }

    fn build_textures(renderer: &mut Renderer) -> Option<crate::render::pipelines::tree::TreeTexturesBindGroup> {
        match crate::texture_pack::build_tree_atlases() {
            Ok((leaf_img, bark_img)) => {
                let leaf = renderer.create_texture(
                    &image::DynamicImage::ImageRgba8(leaf_img),
                    Some(crate::render::FilterMode::Linear),
                    Some(crate::render::AddressMode::ClampToEdge),
                );
                let bark = renderer.create_texture(
                    &image::DynamicImage::ImageRgba8(bark_img),
                    Some(crate::render::FilterMode::Linear),
                    Some(crate::render::AddressMode::ClampToEdge),
                );
                match (leaf, bark) {
                    (Ok(leaf), Ok(bark)) => Some(renderer.bind_tree_textures(&leaf, &bark)),
                    (Err(err), _) | (_, Err(err)) => {
                        warn!("Could not create tree card textures: {err:?}");
                        None
                    }
                }
            }
            Err(err) => {
                warn!("Could not build tree card atlases, using block trees: {err}");
                None
            }
        }
    }

    pub fn maintain(
        &mut self,
        renderer: &mut Renderer,
        terrain: &TerrainGrid,
        focus_pos: Vec3<f32>,
        enabled: bool,
    ) {
        if enabled && self.textures.is_none() && overworld_trees::catalog().is_some() {
            self.textures = Self::build_textures(renderer);
        }
        let active = enabled
            && self.textures.is_some()
            && overworld_trees::catalog().is_some();
        if !active {
            self.model = None;
            self.was_enabled = false;
            return;
        }
        if !self.was_enabled {
            self.was_enabled = true;
            self.dirty = true;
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
        let Some(catalog) = overworld_trees::catalog() else {
            return;
        };
        let mut mesh = Mesh::<TreeVertex>::new();
        let sizes = ["small", "medium", "large"];

        for (cpos, spots) in &self.spots {
            if terrain.get_key(*cpos).is_none() {
                continue;
            }
            for spot in spots {
                let origin = spot.base.map(|e| e as f32);
                if origin.distance(focus) > TREE_RENDER_DISTANCE {
                    continue;
                }
                let low_lod = origin.distance(focus) > catalog.lod_distance;
                let hash = (spot.base.x as u32)
                    .wrapping_mul(73_856_093)
                    ^ (spot.base.y as u32).wrapping_mul(19_349_663)
                    ^ (spot.base.z as u32).wrapping_mul(83_492_791);
                let size = sizes[(hash % 3) as usize];
                let Some(model) = overworld_trees::model_for(spot.species, size, low_lod) else {
                    continue;
                };
                let Some(leaf_slot) = crate::texture_pack::TREE_LEAF_LAYERS
                    .iter()
                    .position(|l| *l == model.leaf_layer)
                else {
                    continue;
                };
                let Some(bark_slot) = crate::texture_pack::TREE_BARK_LAYERS
                    .iter()
                    .position(|l| *l == model.bark_layer)
                else {
                    continue;
                };
                let bark_layer =
                    (crate::texture_pack::TREE_LEAF_LAYERS.len() + bark_slot) as u32;
                let leaf_layer = leaf_slot as u32;
                build_tree_cards(&mut mesh, origin, model, hash, leaf_layer, bark_layer);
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

fn scan_chunk(chunk: &TerrainChunk, cpos: Vec2<i32>) -> Vec<TreeSpot> {
    let mut raw = Vec::new();
    let size = TerrainChunk::RECT_SIZE.map(|e| e as i32);
    let origin = cpos * size;
    let min_z = chunk.get_min_z();
    let max_z = chunk.get_max_z();

    for x in 0..size.x {
        for y in 0..size.y {
            let mut top: Option<(i32, &'static str)> = None;
            for z in (min_z..=max_z).rev() {
                let Ok(block) = chunk.get(Vec3::new(x, y, z)) else {
                    continue;
                };
                if block.kind() != BlockKind::Wood {
                    continue;
                }
                let Some(color) = block.get_color() else {
                    continue;
                };
                if let Some(species) = overworld_trees::species_for_marker(block.kind(), color) {
                    top = Some((z, species));
                    break;
                }
            }
            let Some((top_z, species)) = top else {
                continue;
            };
            // Walk down the kept trunk to its base block.
            let mut base_z = top_z;
            for z in (min_z..top_z).rev() {
                let Ok(block) = chunk.get(Vec3::new(x, y, z)) else {
                    break;
                };
                let matches_marker = block
                    .get_color()
                    .and_then(|c| overworld_trees::species_for_marker(block.kind(), c))
                    == Some(species);
                if matches_marker {
                    base_z = z;
                } else {
                    break;
                }
            }
            raw.push(TreeSpot {
                base: Vec3::new(origin.x + x, origin.y + y, base_z),
                species,
            });
        }
    }
    cluster_spots(raw)
}

/// A wide trunk keeps several marker columns. Merge nearby columns of the same
/// species on the same ground level into one tree at their average position.
fn cluster_spots(raw: Vec<TreeSpot>) -> Vec<TreeSpot> {
    struct Cluster {
        species: &'static str,
        sum: Vec3<i64>,
        count: i64,
    }
    let mut clusters: Vec<Cluster> = Vec::new();
    for spot in raw {
        let merged = clusters.iter_mut().find(|c| {
            if c.species != spot.species {
                return false;
            }
            let avg = c.sum.map(|e| e as f32 / c.count as f32);
            let p = spot.base.map(|e| e as f32);
            (avg.z - p.z).abs() <= 2.0 && (avg.xy() - p.xy()).magnitude() <= 3.2
        });
        if let Some(cluster) = merged {
            cluster.sum += spot.base.map(|e| e as i64);
            cluster.count += 1;
        } else {
            clusters.push(Cluster {
                species: spot.species,
                sum: spot.base.map(|e| e as i64),
                count: 1,
            });
        }
    }
    clusters
        .into_iter()
        .map(|c| TreeSpot {
            base: c.sum.map(|e| (e as f32 / c.count as f32).round() as i32),
            species: c.species,
        })
        .collect()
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

fn add_segment(
    mesh: &mut Mesh<TreeVertex>,
    p0: Vec3<f32>,
    p1: Vec3<f32>,
    r0: f32,
    r1: f32,
    layer: u32,
    light: f32,
) {
    let axis = p1 - p0;
    let len = axis.magnitude();
    if len < 1e-4 {
        return;
    }
    let axis = axis / len;
    let mid = (p0 + p1) * 0.5;
    let rm = (r0 + r1) * 0.5;
    let up = Vec3::unit_z();
    let d1 = if axis.z.abs() < 0.95 {
        axis.cross(up).normalized()
    } else {
        Vec3::unit_x()
    };
    let d2 = axis.cross(d1).normalized();
    for d in [d1, d2] {
        push_card(mesh, mid, d * rm, axis * (len * 0.5), layer, light);
    }
}

fn build_tree_cards(
    mesh: &mut Mesh<TreeVertex>,
    origin: Vec3<f32>,
    model: &TreeModel,
    hash: u32,
    leaf_layer: u32,
    bark_layer: u32,
) {
    let mut seed = hash | 1;
    let scale = match model.size.as_str() {
        "small" => 0.72,
        "large" => 1.35,
        _ => 1.0,
    };
    let low = model.lod == "low";
    let h = model.height.max(2.0);
    let r = (0.32_f32 * scale).max(0.12);
    let up = Vec3::unit_z();

    // Trunk segments.
    let segs = model.trunk_segments.max(1);
    for i in 0..segs {
        let t0 = i as f32 / segs as f32;
        let t1 = (i + 1) as f32 / segs as f32;
        let p0 = origin + up * (h * t0);
        let p1 = origin + up * (h * t1);
        add_segment(
            mesh,
            p0,
            p1,
            r * (1.12 - 0.3 * t0),
            r * (1.08 - 0.3 * t1),
            bark_layer,
            0.92,
        );
    }

    // Branches with a leaf cluster at the end.
    if !low && model.branches > 0 {
        for i in 0..model.branches {
            let ang = i as f32 * std::f32::consts::TAU / model.branches as f32
                + (rand01(&mut seed) - 0.5) * 0.6;
            let z0 = h * (0.45 + 0.33 * rand01(&mut seed));
            let len = (1.6 + rand01(&mut seed) * 1.0) * scale;
            let rise = (0.35 + rand01(&mut seed) * 0.55) * scale;
            let start = origin + up * z0;
            let end = start + Vec3::new(ang.cos() * len, ang.sin() * len, rise);
            add_segment(mesh, start, end, r * 0.45, r * 0.25, bark_layer, 0.9);
            add_leaf_cluster(
                mesh,
                end + up * 0.2,
                (1.15 + rand01(&mut seed) * 0.4) * scale,
                leaf_layer,
                0.9 + rand01(&mut seed) * 0.12,
                low,
                &mut seed,
            );
        }
    }

    // Crown leaf clusters.
    let clusters = model.leaf_clusters.max(1);
    let crown_r = 1.9 * scale;
    for i in 0..clusters {
        let ang = i as f32 * 2.399 + (rand01(&mut seed) - 0.5) * 0.5;
        let rad = crown_r
            * (0.35 + rand01(&mut seed) * 0.6)
            * (0.55 + 0.45 * i as f32 / clusters as f32);
        let cz = h * (0.72 + 0.3 * rand01(&mut seed));
        let center = origin + Vec3::new(ang.cos() * rad, ang.sin() * rad, cz);
        let size = (1.15 + rand01(&mut seed) * 0.45) * scale;
        add_leaf_cluster(
            mesh,
            center,
            if low { size * 1.25 } else { size },
            leaf_layer,
            0.9 + rand01(&mut seed) * 0.12,
            low,
            &mut seed,
        );
    }
    add_leaf_cluster(
        mesh,
        origin + up * (h + 0.25),
        1.45 * scale,
        leaf_layer,
        1.0,
        low,
        &mut seed,
    );
}

fn add_leaf_cluster(
    mesh: &mut Mesh<TreeVertex>,
    center: Vec3<f32>,
    size: f32,
    leaf_layer: u32,
    light: f32,
    low: bool,
    seed: &mut u32,
) {
    let up = Vec3::unit_z();
    let count = if low { 1 } else { 3 };
    for i in 0..count {
        let ang = i as f32 * std::f32::consts::PI / 3.0
            + (rand01(seed) - 0.5) * 0.6;
        let a = Vec3::new(ang.cos(), ang.sin(), 0.08).normalized() * size;
        push_card(mesh, center, a, up * (size * 0.9), leaf_layer, light);
    }
    if !low {
        let ang = rand01(seed) * std::f32::consts::TAU;
        let a = Vec3::new(ang.cos(), ang.sin(), 0.0) * (size * 0.95);
        let b = Vec3::new(-ang.sin(), ang.cos(), 0.35) * (size * 0.85);
        push_card(
            mesh,
            center + up * (size * 0.15),
            a,
            b,
            leaf_layer,
            light,
        );
    }
}
