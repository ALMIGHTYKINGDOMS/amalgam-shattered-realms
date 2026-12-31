//! Chunk level of detail and occlusion culling.
//!
//! LOD picks a mesh detail level from camera distance. Occlusion culling walks
//! the line from the camera to a chunk and hides the chunk when a nearer
//! terrain column blocks the view. Both are pure functions over chunk columns
//! so they can be tested without a GPU.

use hashbrown::HashMap;
use vek::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChunkLod {
    /// Full detail, close to the camera.
    Full,
    /// Half detail.
    Half,
    /// Quarter detail.
    Quarter,
    /// A single far silhouette.
    Silhouette,
    /// Not drawn.
    Culled,
}

impl ChunkLod {
    pub fn vertex_step(self) -> u32 {
        match self {
            Self::Full => 1,
            Self::Half => 2,
            Self::Quarter => 4,
            Self::Silhouette => 8,
            Self::Culled => 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LodConfig {
    /// Distance in chunks for each transition.
    pub full_until: f32,
    pub half_until: f32,
    pub quarter_until: f32,
    pub silhouette_until: f32,
    /// Hysteresis so a chunk at a border does not flip every frame.
    pub hysteresis: f32,
}

impl Default for LodConfig {
    fn default() -> Self {
        Self {
            full_until: 4.0,
            half_until: 7.0,
            quarter_until: 10.0,
            silhouette_until: 14.0,
            hysteresis: 0.25,
        }
    }
}

impl LodConfig {
    /// Pick a LOD for a chunk at `dist` chunks away. `previous` adds
    /// hysteresis: the chunk keeps its lower-detail level until it is clearly
    /// inside the nearer band.
    pub fn lod_for(&self, dist: f32, previous: Option<ChunkLod>) -> ChunkLod {
        let h = self.hysteresis.max(0.0);
        let pick = |d: f32| {
            if d <= self.full_until {
                ChunkLod::Full
            } else if d <= self.half_until {
                ChunkLod::Half
            } else if d <= self.quarter_until {
                ChunkLod::Quarter
            } else if d <= self.silhouette_until {
                ChunkLod::Silhouette
            } else {
                ChunkLod::Culled
            }
        };
        let now = pick(dist);
        match previous {
            Some(prev) if prev != now => {
                // Keep a coarser level until the camera is h past the border.
                let prev_rank = rank(prev);
                let now_rank = rank(now);
                if prev_rank > now_rank {
                    let border = match prev {
                        ChunkLod::Half => self.full_until,
                        ChunkLod::Quarter => self.half_until,
                        ChunkLod::Silhouette => self.quarter_until,
                        ChunkLod::Culled => self.silhouette_until,
                        ChunkLod::Full => f32::NEG_INFINITY,
                    };
                    if dist > border - h {
                        return prev;
                    }
                }
                now
            },
            _ => now,
        }
    }

    pub fn toggles_per_frame(&self, dist: f32, previous: Option<ChunkLod>) -> bool {
        self.lod_for(dist, previous) != self.lod_for(dist, None)
    }
}

fn rank(lod: ChunkLod) -> u8 {
    match lod {
        ChunkLod::Full => 0,
        ChunkLod::Half => 1,
        ChunkLod::Quarter => 2,
        ChunkLod::Silhouette => 3,
        ChunkLod::Culled => 4,
    }
}

/// A map of chunk column tops (the highest solid point), keyed by chunk
/// coordinate.
#[derive(Clone, Debug, Default)]
pub struct ChunkColumns {
    tops: HashMap<Vec2<i32>, f32>,
}

impl ChunkColumns {
    pub fn new() -> Self { Self::default() }

    pub fn insert(&mut self, chunk: Vec2<i32>, top: f32) {
        self.tops.insert(chunk, top);
    }

    pub fn get(&self, chunk: Vec2<i32>) -> Option<f32> { self.tops.get(&chunk).copied() }

    pub fn len(&self) -> usize { self.tops.len() }
    pub fn is_empty(&self) -> bool { self.tops.is_empty() }
}

/// Decide if the target chunk column is hidden behind nearer terrain.
///
/// `cam` is in chunk units with `y` as world height. The target is visible if
/// any of its sample points can be seen from the camera. Chunks within
/// `ignore_near` of the camera or the target never block the view, which stops
/// the chunk that touches the camera from hiding itself.
pub fn is_visible(
    columns: &ChunkColumns,
    cam: Vec3<f32>,
    target: Vec2<i32>,
    target_top: f32,
    ignore_near: f32,
) -> bool {
    // Sample the full width of the target face so a partially visible chunk
    // still draws.
    let y = target_top;
    let samples = [
        Vec3::new(target.x as f32 + 0.5, y, target.y as f32 + 0.5),
        Vec3::new(target.x as f32 + 0.1, y, target.y as f32 + 0.5),
        Vec3::new(target.x as f32 + 0.9, y, target.y as f32 + 0.5),
        Vec3::new(target.x as f32 + 0.5, y, target.y as f32 + 0.1),
        Vec3::new(target.x as f32 + 0.5, y, target.y as f32 + 0.9),
    ];
    samples.iter().any(|&point| line_clear(columns, cam, point, ignore_near))
}

fn line_clear(columns: &ChunkColumns, cam: Vec3<f32>, target: Vec3<f32>, ignore_near: f32) -> bool {
    let delta = target - cam;
    let flat = Vec2::new(delta.x, delta.z).magnitude();
    if flat < f32::EPSILON {
        return true;
    }
    let steps = (flat / 0.5).ceil().max(1.0) as i32;
    let end_chunk = Vec2::new(target.x.floor() as i32, target.z.floor() as i32);
    let start_chunk = Vec2::new(cam.x.floor() as i32, cam.z.floor() as i32);
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let p = cam + delta * t;
        let c = Vec2::new(p.x.floor() as i32, p.z.floor() as i32);
        if c == start_chunk || c == end_chunk {
            continue;
        }
        if (p.x - cam.x).powi(2) + (p.z - cam.z).powi(2) < ignore_near * ignore_near {
            continue;
        }
        if (p.x - target.x).powi(2) + (p.z - target.z).powi(2) < ignore_near * ignore_near {
            continue;
        }
        if let Some(top) = columns.get(c) {
            // Add a small margin so a flat floor never blocks a ray that runs
            // just above it.
            if top > p.y + 0.05 {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lod_gets_coarser_with_distance() {
        let cfg = LodConfig::default();
        assert_eq!(cfg.lod_for(1.0, None), ChunkLod::Full);
        assert_eq!(cfg.lod_for(5.0, None), ChunkLod::Half);
        assert_eq!(cfg.lod_for(8.0, None), ChunkLod::Quarter);
        assert_eq!(cfg.lod_for(12.0, None), ChunkLod::Silhouette);
        assert_eq!(cfg.lod_for(30.0, None), ChunkLod::Culled);
        assert!(ChunkLod::Full.vertex_step() < ChunkLod::Half.vertex_step());
        assert!(ChunkLod::Half.vertex_step() < ChunkLod::Quarter.vertex_step());
    }

    #[test]
    fn lod_hysteresis_stops_flicker() {
        let cfg = LodConfig::default();
        // Just past the full/half border, a chunk that was already Half stays
        // Half until it is clearly inside the Full band.
        assert_eq!(cfg.lod_for(4.1, Some(ChunkLod::Half)), ChunkLod::Half);
        assert_eq!(cfg.lod_for(3.6, Some(ChunkLod::Half)), ChunkLod::Full);
        assert_eq!(cfg.lod_for(4.1, Some(ChunkLod::Full)), ChunkLod::Half);
        assert!(!cfg.toggles_per_frame(3.7, Some(ChunkLod::Half)));
    }

    #[test]
    fn tall_wall_hides_chunk_behind_it() {
        let mut cols = ChunkColumns::new();
        for z in -2..=2 {
            cols.insert(Vec2::new(2, z), 30.0);
        }
        let cam = Vec3::new(0.0, 10.0, 0.0);
        let hidden = Vec2::new(5, 0);
        cols.insert(hidden, 5.0);
        assert!(!is_visible(&cols, cam, hidden, 5.0, 1.0));
    }

    #[test]
    fn flat_ground_never_hides_chunks() {
        let mut cols = ChunkColumns::new();
        for x in 0..10 {
            for z in -2..=2 {
                cols.insert(Vec2::new(x, z), 10.0);
            }
        }
        let cam = Vec3::new(0.5, 11.0, 0.5);
        for x in 1..10 {
            let target = Vec2::new(x, 0);
            assert!(
                is_visible(&cols, cam, target, 10.0, 0.5),
                "chunk {target:?} should be visible over flat ground"
            );
        }
    }

    #[test]
    fn low_ridge_does_not_hide_tall_chunk() {
        let mut cols = ChunkColumns::new();
        // A low ridge between camera and a tall tower.
        cols.insert(Vec2::new(2, 0), 4.0);
        let cam = Vec3::new(0.5, 10.0, 0.5);
        let tower = Vec2::new(4, 0);
        assert!(is_visible(&cols, cam, tower, 25.0, 0.5));
    }

    #[test]
    fn near_chunks_are_never_culled() {
        let mut cols = ChunkColumns::new();
        for x in 0..=20 {
            cols.insert(Vec2::new(x, 0), 100.0);
        }
        let cam = Vec3::new(0.5, 10.0, 0.5);
        // The chunk the camera stands in must stay visible.
        assert!(is_visible(&cols, cam, Vec2::new(0, 0), 100.0, 1.0));
        // A distant chunk below the ridge is hidden.
        assert!(!is_visible(&cols, cam, Vec2::new(10, 0), 2.0, 1.0));
    }
}
