use std::{collections::HashMap, fs::File, io::Write};

use common::{
    terrain::{Block, BlockKind, SpriteKind, TerrainChunk},
    vol::ReadVol,
};
use image::{
    ImageBuffer, ImageEncoder,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
use rayon::ThreadPoolBuilder;
use vek::{Rgb, Vec2, Vec3};
use veloren_world::{
    IndexRef, World,
    layer::overworld::{CAVE_BIOMES, SKY_ISLANDS, block_at, island_anchor},
    sim::{DEFAULT_WORLD_MAP, DEFAULT_WORLD_SEED, FileOpts, WorldOpts},
};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;
const CHUNK: i32 = 32;

fn generate_region(
    world: &World,
    index: IndexRef,
    center: Vec2<i32>,
    radius_chunks: i32,
) -> HashMap<Vec2<i32>, TerrainChunk> {
    let cp = center.map(|e| e.div_euclid(CHUNK));
    let mut map = HashMap::new();
    for dy in -radius_chunks..=radius_chunks {
        for dx in -radius_chunks..=radius_chunks {
            let pos = cp + Vec2::new(dx, dy);
            let (chunk, _) = world
                .generate_chunk(index, pos, None, || false, None)
                .expect("chunk generation should not stop");
            map.insert(pos, chunk);
        }
    }
    map
}

fn top_solid_at(map: &HashMap<Vec2<i32>, TerrainChunk>, wpos2d: Vec2<i32>) -> Option<i32> {
    let cp = wpos2d.map(|e| e.div_euclid(CHUNK));
    let lxy = wpos2d.map(|e| e.rem_euclid(CHUNK));
    let chunk = map.get(&cp)?;
    for z in (chunk.get_min_z()..chunk.get_max_z()).rev() {
        if let Ok(block) = chunk.get(Vec3::new(lxy.x, lxy.y, z))
            && block.kind().is_filled()
            && block.get_color().is_some()
        {
            return Some(z);
        }
    }
    None
}

fn find_sprite(
    map: &HashMap<Vec2<i32>, TerrainChunk>,
    wpos2d: Vec2<i32>,
    wanted: impl Fn(SpriteKind) -> bool,
) -> Option<Vec3<i32>> {
    let cp = wpos2d.map(|e| e.div_euclid(CHUNK));
    let lxy = wpos2d.map(|e| e.rem_euclid(CHUNK));
    let chunk = map.get(&cp)?;
    for z in (chunk.get_min_z()..chunk.get_max_z()).rev() {
        if let Ok(block) = chunk.get(Vec3::new(lxy.x, lxy.y, z))
            && let Some(sprite) = block.get_sprite()
            && wanted(sprite)
        {
            return Some(Vec3::new(wpos2d.x, wpos2d.y, z));
        }
    }
    None
}

fn visible_block_color(block: &Block) -> Option<(Vec3<f32>, bool)> {
    let kind = block.kind();
    if kind.is_air() {
        let sprite = block.get_sprite()?;
        if matches!(sprite, SpriteKind::Empty) {
            return None;
        }
        let (color, emissive) = match sprite {
            SpriteKind::DungeonChest0 => ([236, 196, 78], true),
            SpriteKind::GlowMushroom | SpriteKind::CaveMushroom | SpriteKind::CeilingMushroom => {
                ([140, 255, 176], true)
            },
            SpriteKind::MycelBlue => ([120, 200, 255], true),
            SpriteKind::CrystalHigh | SpriteKind::CrystalLow | SpriteKind::Sapphire => {
                ([150, 226, 255], true)
            },
            SpriteKind::Amethyst => ([190, 150, 255], true),
            SpriteKind::Ruby => ([255, 96, 120], true),
            SpriteKind::Topaz | SpriteKind::Emerald => ([255, 224, 120], true),
            SpriteKind::Gold => ([255, 210, 90], true),
            SpriteKind::Pyrebloom => ([255, 130, 70], true),
            SpriteKind::Moonbell | SpriteKind::WhiteFlower => ([220, 232, 255], false),
            SpriteKind::Sunflower | SpriteKind::YellowFlower => ([255, 222, 90], false),
            SpriteKind::BlueFlower | SpriteKind::LushFlower => ([120, 170, 255], false),
            _ => ([90, 170, 94], false),
        };
        return Some((
            Vec3::new(
                color[0] as f32 / 255.0,
                color[1] as f32 / 255.0,
                color[2] as f32 / 255.0,
            ),
            emissive,
        ));
    }
    let (color, emissive) = if kind == BlockKind::Lava {
        ([255, 116, 44], true)
    } else if matches!(
        kind,
        BlockKind::GlowingRock | BlockKind::GlowingWeakRock | BlockKind::GlowingMushroom
    ) {
        let c = block.get_color().map(|c| c.into_array()).unwrap_or([255, 220, 160]);
        (c, true)
    } else {
        let c = match kind {
            BlockKind::Grass => [88, 150, 78],
            BlockKind::Earth => [104, 78, 52],
            BlockKind::Sand => [194, 170, 120],
            BlockKind::Ice | BlockKind::ArtSnow | BlockKind::Snow => [174, 208, 236],
            BlockKind::Wood => [94, 68, 44],
            BlockKind::Leaves | BlockKind::ArtLeaves => [74, 142, 68],
            _ => block.get_color().map(|c| c.into_array()).unwrap_or([118, 114, 108]),
        };
        (c, false)
    };
    Some((
        Vec3::new(
            color[0] as f32 / 255.0,
            color[1] as f32 / 255.0,
            color[2] as f32 / 255.0,
        ),
        emissive,
    ))
}

struct Camera {
    eye: Vec3<f32>,
    forward: Vec3<f32>,
    right: Vec3<f32>,
    up: Vec3<f32>,
    tan_half_fov: f32,
}

impl Camera {
    fn new(eye: Vec3<f32>, target: Vec3<f32>, fov_deg: f32) -> Self {
        let forward = (target - eye).normalized();
        let right = Vec3::<f32>::cross(forward, Vec3::unit_z()).normalized();
        let up = Vec3::<f32>::cross(right, forward).normalized();
        Self {
            eye,
            forward,
            right,
            up,
            tan_half_fov: (fov_deg.to_radians() * 0.5).tan(),
        }
    }

    fn ray(&self, x: u32, y: u32) -> Vec3<f32> {
        let aspect = WIDTH as f32 / HEIGHT as f32;
        let ndc_x = (x as f32 + 0.5) / WIDTH as f32 * 2.0 - 1.0;
        let ndc_y = 1.0 - (y as f32 + 0.5) / HEIGHT as f32 * 2.0;
        (self.forward
            + self.right * (ndc_x * aspect * self.tan_half_fov)
            + self.up * (ndc_y * self.tan_half_fov))
            .normalized()
    }
}

fn trace(
    chunks: &HashMap<Vec2<i32>, TerrainChunk>,
    origin: Vec3<f32>,
    dir: Vec3<f32>,
    max_dist: f32,
) -> Option<(f32, Vec3<f32>, Vec3<f32>, bool)> {
    let mut voxel = Vec3::new(
        origin.x.floor() as i32,
        origin.y.floor() as i32,
        origin.z.floor() as i32,
    );
    let step = Vec3::new(
        if dir.x >= 0.0 { 1 } else { -1 },
        if dir.y >= 0.0 { 1 } else { -1 },
        if dir.z >= 0.0 { 1 } else { -1 },
    );
    let inv = Vec3::new(
        if dir.x.abs() > 1e-6 { 1.0 / dir.x.abs() } else { f32::INFINITY },
        if dir.y.abs() > 1e-6 { 1.0 / dir.y.abs() } else { f32::INFINITY },
        if dir.z.abs() > 1e-6 { 1.0 / dir.z.abs() } else { f32::INFINITY },
    );
    let next_boundary = |o: f32, v: i32, s: i32| -> f32 {
        if s > 0 {
            (v + 1) as f32 - o
        } else {
            o - v as f32
        }
    };
    let mut t_max = Vec3::new(
        next_boundary(origin.x, voxel.x, step.x) * inv.x,
        next_boundary(origin.y, voxel.y, step.y) * inv.y,
        next_boundary(origin.z, voxel.z, step.z) * inv.z,
    );
    let mut normal = Vec3::unit_z();
    let mut t = 0.0_f32;
    for _ in 0..512 {
        if let Some(block) = block_at(chunks, voxel)
            && let Some((color, emissive)) = visible_block_color(&block)
        {
            if t > 0.05 {
                return Some((t, color, normal, emissive));
            }
        }
        if t_max.x < t_max.y && t_max.x < t_max.z {
            voxel.x += step.x;
            t = t_max.x;
            t_max.x += inv.x;
            normal = Vec3::new(-step.x as f32, 0.0, 0.0);
        } else if t_max.y < t_max.z {
            voxel.y += step.y;
            t = t_max.y;
            t_max.y += inv.y;
            normal = Vec3::new(0.0, -step.y as f32, 0.0);
        } else {
            voxel.z += step.z;
            t = t_max.z;
            t_max.z += inv.z;
            normal = Vec3::new(0.0, 0.0, -step.z as f32);
        }
        if t > max_dist {
            break;
        }
    }
    None
}

fn background(dir: Vec3<f32>, cave: bool) -> Vec3<f32> {
    if cave {
        Vec3::new(0.015, 0.02, 0.04)
    } else {
        let t = (dir.z * 0.5 + 0.5).clamp(0.0, 1.0);
        let horizon = Vec3::new(0.82, 0.90, 0.97);
        let zenith = Vec3::new(0.26, 0.48, 0.82);
        horizon * (1.0 - t) + zenith * t
    }
}

fn render(
    chunks: &HashMap<Vec2<i32>, TerrainChunk>,
    camera: &Camera,
    max_dist: f32,
    cave: bool,
) -> Vec<u8> {
    let mut img: ImageBuffer<image::Rgb<u8>, Vec<u8>> = ImageBuffer::new(WIDTH, HEIGHT);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let dir = camera.ray(x, y);
            let bg = background(dir, cave);
            let mut color = bg;
            if let Some((t, hit, normal, emissive)) = trace(chunks, camera.eye, dir, max_dist) {
                let face = if normal.z > 0.5 {
                    1.0
                } else if normal.z < -0.5 {
                    0.55
                } else if normal.x.abs() > 0.5 {
                    0.82
                } else {
                    0.70
                };
                let shade = if emissive { 1.18 } else { face * if cave { 0.92 } else { 0.98 } };
                let lit = hit * shade * if cave { 1.18 } else { 1.0 };
                let fog_t = ((t / max_dist).clamp(0.0, 1.0)).powf(if cave { 1.4 } else { 2.2 });
                let fog = if cave { fog_t * 0.45 } else { fog_t * 0.32 };
                color = lit * (1.0 - fog) + bg * fog;
            }
            let rgb = Rgb::new(
                (color.x.clamp(0.0, 1.0) * 255.0).round() as u8,
                (color.y.clamp(0.0, 1.0) * 255.0).round() as u8,
                (color.z.clamp(0.0, 1.0) * 255.0).round() as u8,
            );
            img.put_pixel(x, y, image::Rgb(rgb.into_array()));
        }
    }
    img.into_raw()
}

fn write_png(path: &str, pixels: &[u8]) {
    let mut encoded = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut encoded, CompressionType::Best, FilterType::Paeth);
    encoder
        .write_image(pixels, WIDTH, HEIGHT, image::ExtendedColorType::Rgb8)
        .unwrap();
    let mut file = File::create(path).unwrap();
    file.write_all(&encoded).unwrap();
    println!("wrote {path}");
}

fn main() {
    let _guard = common_frontend::init_stdout(None);
    let pool = ThreadPoolBuilder::new().build().unwrap();
    let (world, index) = World::generate(
        DEFAULT_WORLD_SEED,
        WorldOpts {
            seed_elements: true,
            world_file: FileOpts::LoadAsset(DEFAULT_WORLD_MAP.into()),
            calendar: None,
        },
        &pool,
        &|_| {},
    );
    let index_ref = index.as_index_ref();
    let plan = world.overworld_features();

    // Cave preview: crystal caverns at eye height.
    let (cave_placement, cave_def) = plan
        .cave("crystal_caverns")
        .expect("crystal caverns placed");
    let cave_chunks = generate_region(&world, index_ref, cave_placement.center, 2);
    let chest = find_sprite(&cave_chunks, cave_placement.center, |s| {
        s == SpriteKind::DungeonChest0
    })
    .expect("cave chest generated");
    let eye = Vec3::new(
        (cave_placement.center.x - 4) as f32 + 0.5,
        cave_placement.center.y as f32 + 0.5,
        chest.z as f32 + 1.62,
    );
    let target = Vec3::new(
        (cave_placement.center.x + 7) as f32 + 0.5,
        (cave_placement.center.y + 1) as f32 + 0.5,
        chest.z as f32 + 1.15,
    );
    let cave_cam = Camera::new(eye, target, 78.0);
    let cave_pixels = render(&cave_chunks, &cave_cam, 72.0, true);
    write_png("docs/previews/overworld_cave_preview.png", &cave_pixels);
    println!(
        "cave preview: {} at {:?}, eye height {:.2}, palette floor {:?}",
        cave_def.name, cave_placement.center, eye.z, cave_def.floor
    );

    // Sky island preview: Verdant Crown from eye height on the island top.
    let (island_placement, island_def) = plan
        .island("verdant_crown")
        .expect("verdant crown placed");
    let island_chunks = generate_region(&world, index_ref, island_placement.center, 3);
    let anchor = island_anchor(
        island_def.shape,
        island_placement.center,
        island_def.radius,
    );
    let probe = island_placement.center
        + Vec2::new(-(island_def.radius * 45 / 100), island_def.radius * 35 / 100);
    let ground_top = top_solid_at(&island_chunks, probe).expect("island ground generated");
    let top_z = ground_top + 1;
    let eye = Vec3::new(
        (island_placement.center.x - 34) as f32 + 0.5,
        (island_placement.center.y + 12) as f32 + 0.5,
        top_z as f32 + 1.62,
    );
    let target = Vec3::new(
        anchor.x as f32 + 0.5,
        (anchor.y - 2) as f32 + 0.5,
        top_z as f32 + 2.0,
    );
    let island_cam = Camera::new(eye, target, 72.0);
    let island_pixels = render(&island_chunks, &island_cam, 130.0, false);
    write_png(
        "docs/previews/overworld_sky_island_preview.png",
        &island_pixels,
    );
    println!(
        "sky island preview: {} shape {}, at {:?}, way up {} at {:?}, reward {}",
        island_def.name,
        island_def.shape.id(),
        island_placement.center,
        island_def.way_up.id(),
        island_placement.way_up,
        island_def.reward
    );
    let _ = (CAVE_BIOMES, SKY_ISLANDS);
}
