//! Exact nearest-site lookup on a coarse grid.
//!
//! World generation used to scan every site for every map chunk to find the
//! closest site for the natural resource pass. That is `chunks * sites` work.
//! This index puts sites in square cells, searches cells in rings around a
//! query point, and stops when the nearest possible site outside the searched
//! box cannot beat the best site found so far. The result is exactly the same
//! site as a full scan, including ties (the lowest site index wins).

use fxhash::FxHashMap;
use vek::Vec2;

pub struct NearestSiteIndex {
    origins: Vec<Vec2<i64>>,
    cell: i64,
    cells: FxHashMap<(i32, i32), Vec<usize>>,
}

impl NearestSiteIndex {
    /// Build an index over `origins` (site indices are their positions).
    /// `cell` is the cell side length in world units; values below 1 are
    /// treated as 1.
    pub fn new(origins: Vec<Vec2<i64>>, cell: i64) -> Self {
        let cell = cell.max(1);
        let mut cells: FxHashMap<(i32, i32), Vec<usize>> = FxHashMap::default();
        for (index, origin) in origins.iter().enumerate() {
            let key = (
                origin.x.div_euclid(cell) as i32,
                origin.y.div_euclid(cell) as i32,
            );
            cells.entry(key).or_default().push(index);
        }
        Self {
            origins,
            cell,
            cells,
        }
    }

    pub fn len(&self) -> usize { self.origins.len() }
    pub fn is_empty(&self) -> bool { self.origins.is_empty() }

    /// Index of the nearest site to `p`, or `None` when there are no sites.
    /// Ties pick the lowest index, same as `min_by_key` over the site order.
    pub fn nearest(&self, p: Vec2<i64>) -> Option<usize> {
        if self.origins.is_empty() {
            return None;
        }
        let cell = self.cell;
        let cx = p.x.div_euclid(cell) as i32;
        let cy = p.y.div_euclid(cell) as i32;
        let mut best: Option<(i64, usize)> = None;
        // Radius needed to cover every cell that holds a site.
        let max_r = self
            .cells
            .keys()
            .map(|&(x, y)| (x - cx).abs().max((y - cy).abs()) as i64)
            .max()
            .unwrap_or(0);
        let mut r = 0_i64;
        loop {
            let x0 = cx as i64 - r;
            let x1 = cx as i64 + r;
            let y0 = cy as i64 - r;
            let y1 = cy as i64 + r;
            // Visit only the border ring of the box for r > 0.
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let border = r == 0 || x == x0 || x == x1 || y == y0 || y == y1;
                    if !border {
                        continue;
                    }
                    let (Ok(x), Ok(y)) = (i32::try_from(x), i32::try_from(y)) else {
                        continue;
                    };
                    let Some(bucket) = self.cells.get(&(x, y)) else {
                        continue;
                    };
                    for &index in bucket {
                        let d2 = self.origins[index].distance_squared(p);
                        match best {
                            Some((best_d2, best_index))
                                if d2 > best_d2 || (d2 == best_d2 && index >= best_index) => {}
                            _ => best = Some((d2, index)),
                        }
                    }
                }
            }
            if let Some((best_d2, _)) = best {
                // Squared distance from p to the nearest point outside the
                // searched box. Any site not yet visited is at least this far.
                let left = (cx as i64 - r) * cell;
                let right = (cx as i64 + r + 1) * cell;
                let bottom = (cy as i64 - r) * cell;
                let top = (cy as i64 + r + 1) * cell;
                let dx = (p.x - left).min(right - p.x);
                let dy = (p.y - bottom).min(top - p.y);
                let outside = dx.min(dy);
                // Strict: an outside site at exactly the same distance could
                // have a lower index and win the tie.
                if outside.saturating_mul(outside) > best_d2 {
                    return Some(best.expect("checked").1);
                }
            }
            if r >= max_r {
                return best.map(|(_, index)| index);
            }
            r += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brute(origins: &[Vec2<i64>], p: Vec2<i64>) -> Option<usize> {
        origins
            .iter()
            .enumerate()
            .min_by_key(|(_, origin)| origin.distance_squared(p))
            .map(|(index, _)| index)
    }

    fn pseudo_points(count: usize, seed: u64) -> Vec<Vec2<i64>> {
        let mut state = seed;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 33) % 20_000) as i64 - 10_000
        };
        (0..count).map(|_| Vec2::new(next(), next())).collect()
    }

    #[test]
    fn empty_index_returns_none() {
        let index = NearestSiteIndex::new(Vec::new(), 64);
        assert!(index.is_empty());
        assert_eq!(index.nearest(Vec2::new(0, 0)), None);
    }

    #[test]
    fn single_site_always_found() {
        let site = Vec2::new(1000, -500);
        let index = NearestSiteIndex::new(vec![site], 128);
        assert_eq!(index.nearest(Vec2::new(0, 0)), Some(0));
        assert_eq!(index.nearest(Vec2::new(-9000, 8000)), Some(0));
    }

    #[test]
    fn ties_pick_the_lowest_index() {
        // Two sites at the same distance from the query point.
        let origins = vec![Vec2::new(10, 0), Vec2::new(-10, 0)];
        let index = NearestSiteIndex::new(origins.clone(), 8);
        assert_eq!(index.nearest(Vec2::new(0, 0)), brute(&origins, Vec2::new(0, 0)));
        assert_eq!(index.nearest(Vec2::new(0, 0)), Some(0));
        // Same two sites in the other order: still index 0.
        let swapped = vec![Vec2::new(-10, 0), Vec2::new(10, 0)];
        let index = NearestSiteIndex::new(swapped.clone(), 8);
        assert_eq!(index.nearest(Vec2::new(0, 0)), Some(0));
    }

    #[test]
    fn matches_brute_force_on_random_points() {
        let origins = pseudo_points(120, 0x5EED_1234);
        for &cell in &[32_i64, 128, 512, 4096] {
            let index = NearestSiteIndex::new(origins.clone(), cell);
            assert_eq!(index.len(), origins.len());
            let queries = pseudo_points(400, 0xC0FF_EE01 + cell as u64);
            for p in queries {
                assert_eq!(index.nearest(p), brute(&origins, p), "cell {cell} at {p:?}");
            }
        }
    }

    #[test]
    fn matches_brute_force_when_sites_share_a_cell() {
        let origins = vec![
            Vec2::new(1, 1),
            Vec2::new(2, 2),
            Vec2::new(5, 1),
            Vec2::new(1, 6),
            Vec2::new(7, 7),
        ];
        let index = NearestSiteIndex::new(origins.clone(), 16);
        for x in -20..40 {
            for y in -20..40 {
                let p = Vec2::new(x, y);
                assert_eq!(index.nearest(p), brute(&origins, p), "at {p:?}");
            }
        }
    }
}
