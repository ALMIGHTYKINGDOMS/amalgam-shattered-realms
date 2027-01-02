//! Full map page model: zoom, player marker, mouse-set markers and a legend.
//! Works in both the 1280x720 layout and the narrow 720x1600 layout.

use super::page_frame::{PageFrame, PageKind, Rect};

#[derive(Clone, Debug, PartialEq)]
pub struct MapMarker {
    /// World position in 0..1 on both axes (same as the map texture).
    pub x: f32,
    pub y: f32,
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegendEntry {
    pub label: &'static str,
    pub color: [f32; 4],
}

pub const LEGEND: [LegendEntry; 5] = [
    LegendEntry { label: "Player", color: [0.95, 0.74, 0.41, 1.0] },
    LegendEntry { label: "Waypoint", color: [0.18, 0.85, 0.78, 1.0] },
    LegendEntry { label: "Town", color: [0.96, 0.94, 0.89, 1.0] },
    LegendEntry { label: "Dungeon", color: [0.85, 0.35, 0.35, 1.0] },
    LegendEntry { label: "Landmark", color: [0.60, 0.70, 0.95, 1.0] },
];

/// Where the map, controls and legend sit on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct MapLayout {
    pub frame: PageFrame,
    pub map: Rect,
    pub legend: Rect,
    pub zoom_in: Rect,
    pub zoom_out: Rect,
    pub marker_list: Rect,
}

#[derive(Clone, Debug)]
pub struct MapPage {
    /// Map zoom in screen pixels per map unit. 1.0 is the whole map.
    zoom: f32,
    pub player: (f32, f32),
    pub player_heading: f32,
    markers: Vec<MapMarker>,
    selected: Option<usize>,
}

pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 16.0;

impl Default for MapPage {
    fn default() -> Self { Self::new() }
}

impl MapPage {
    pub fn new() -> Self {
        Self {
            zoom: 1.0,
            player: (0.5, 0.5),
            player_heading: 0.0,
            markers: Vec::new(),
            selected: None,
        }
    }

    pub fn zoom(&self) -> f32 { self.zoom }
    pub fn markers(&self) -> &[MapMarker] { &self.markers }
    pub fn selected(&self) -> Option<usize> { self.selected }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = if zoom.is_finite() {
            zoom.clamp(MIN_ZOOM, MAX_ZOOM)
        } else {
            1.0
        };
    }

    /// Zoom in or out by a factor (for buttons or mouse wheel steps).
    pub fn zoom_by(&mut self, factor: f32) {
        self.set_zoom(self.zoom * factor);
    }

    pub fn zoom_in(&mut self) { self.zoom_by(1.25); }
    pub fn zoom_out(&mut self) { self.zoom_by(0.8); }

    pub fn set_player(&mut self, x: f32, y: f32) {
        self.player = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
    }

    /// Choose which side the legend sits on.
    pub fn layout(kind: PageKind, width: f32, height: f32, art_available: bool) -> MapLayout {
        let frame = PageFrame::layout(kind, width, height, art_available);
        let c = frame.content;
        let (map, legend, marker_list) = if frame.narrow {
            // Tall layout: map on top, legend and marker list below it.
            let map_h = (c.h * 0.56).max(220.0);
            let map = Rect::new(c.x, c.y, c.w, map_h);
            let below_y = map.bottom() + 12.0;
            let below_h = (c.bottom() - below_y).max(80.0);
            let legend = Rect::new(c.x, below_y, c.w, below_h * 0.45);
            let marker_list = Rect::new(c.x, legend.bottom() + 8.0, c.w, (c.bottom() - legend.bottom() - 8.0).max(40.0));
            (map, legend, marker_list)
        } else {
            // Wide layout: map on the left, legend and marker list on the right.
            let side_w = (c.w * 0.27).clamp(230.0, 320.0);
            let map_w = (c.w - side_w - 14.0).max(200.0);
            let map = Rect::new(c.x, c.y, map_w, c.h);
            let side_x = map.right() + 14.0;
            let legend_h = (c.h * 0.42).max(120.0);
            let legend = Rect::new(side_x, c.y, side_w, legend_h);
            let marker_list = Rect::new(side_x, legend.bottom() + 10.0, side_w, (c.h - legend_h - 10.0).max(60.0));
            (map, legend, marker_list)
        };
        let button = 32.0;
        let zoom_in = Rect::new(map.right() - button - 10.0, map.y + 10.0, button, button);
        let zoom_out = Rect::new(map.right() - button * 2.0 - 18.0, map.y + 10.0, button, button);
        MapLayout {
            frame,
            map,
            legend,
            zoom_in,
            zoom_out,
            marker_list,
        }
    }

    /// Convert a map-normalised point (0..1) to screen pixels, zoomed around
    /// the player marker.
    pub fn world_to_screen(&self, layout: &MapLayout, x: f32, y: f32) -> (f32, f32) {
        let m = layout.map;
        let cx = m.x + m.w * 0.5;
        let cy = m.y + m.h * 0.5;
        let base = m.w.min(m.h);
        let px = cx + (x - self.player.0) * base * self.zoom;
        let py = cy + (y - self.player.1) * base * self.zoom;
        (px, py)
    }

    /// Convert screen pixels inside the map back to a map-normalised point.
    pub fn screen_to_world(&self, layout: &MapLayout, px: f32, py: f32) -> (f32, f32) {
        let m = layout.map;
        let cx = m.x + m.w * 0.5;
        let cy = m.y + m.h * 0.5;
        let base = m.w.min(m.h);
        let x = self.player.0 + (px - cx) / (base * self.zoom);
        let y = self.player.1 + (py - cy) / (base * self.zoom);
        (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
    }

    /// Click inside the map sets a marker there (mouse waypoint).
    pub fn click_at(&mut self, layout: &MapLayout, px: f32, py: f32, label: impl Into<String>) -> Option<usize> {
        if !layout.map.contains(px, py) {
            return None;
        }
        // Zoom buttons sit on top of the map and must not set a marker.
        if layout.zoom_in.contains(px, py) || layout.zoom_out.contains(px, py) {
            return None;
        }
        let (x, y) = self.screen_to_world(layout, px, py);
        let label = label.into();
        // Clicking an existing marker selects it instead of stacking a new one.
        if let Some((i, _)) = self.markers.iter().enumerate().find(|(_, m)| {
            let (mx, my) = self.world_to_screen(layout, m.x, m.y);
            (mx - px).powi(2) + (my - py).powi(2) <= 12.0 * 12.0
        }) {
            self.selected = Some(i);
            return Some(i);
        }
        self.markers.push(MapMarker { x, y, label });
        let i = self.markers.len() - 1;
        self.selected = Some(i);
        Some(i)
    }

    pub fn remove_selected(&mut self) -> bool {
        if let Some(i) = self.selected.take() {
            if i < self.markers.len() {
                self.markers.remove(i);
                return true;
            }
        }
        false
    }

    pub fn player_screen(&self, layout: &MapLayout) -> (f32, f32) {
        self.world_to_screen(layout, self.player.0, self.player.1)
    }

    pub fn marker_screen(&self, layout: &MapLayout, index: usize) -> Option<(f32, f32)> {
        let m = self.markers.get(index)?;
        Some(self.world_to_screen(layout, m.x, m.y))
    }

    pub fn legend(&self) -> &'static [LegendEntry] { &LEGEND }

    /// The map always draws a background and a player marker, so it is never
    /// an empty screen.
    pub fn has_map_content(&self) -> bool { true }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes() -> [(f32, f32); 2] { [(1280.0, 720.0), (720.0, 1600.0)] }

    #[test]
    fn map_layout_fits_both_sizes_with_legend_and_controls() {
        for (w, h) in sizes() {
            let layout = MapPage::layout(PageKind::Map, w, h, true);
            assert!(layout.frame.is_valid(), "frame invalid at {w}x{h}");
            let c = layout.frame.content;
            let inside = |r: Rect| {
                r.x >= c.x - 0.01
                    && r.y >= c.y - 0.01
                    && r.right() <= c.right() + 0.01
                    && r.bottom() <= c.bottom() + 0.01
                    && r.w > 40.0
                    && r.h > 30.0
            };
            assert!(inside(layout.map), "map out of content at {w}x{h}: {:?}", layout.map);
            assert!(inside(layout.legend), "legend out of content at {w}x{h}");
            assert!(inside(layout.marker_list), "marker list out of content at {w}x{h}");
            assert!(!layout.map.overlaps(layout.legend));
            assert!(!layout.legend.overlaps(layout.marker_list));
            assert!(layout.map.contains(layout.zoom_in.x + 1.0, layout.zoom_in.y + 1.0));
            assert!(layout.map.contains(layout.zoom_out.x + 1.0, layout.zoom_out.y + 1.0));
            assert!(!layout.zoom_in.overlaps(layout.zoom_out));
        }
        assert!(MapPage::layout(PageKind::Map, 720.0, 1600.0, true).frame.narrow);
        assert!(!MapPage::layout(PageKind::Map, 1280.0, 720.0, true).frame.narrow);
    }

    #[test]
    fn zoom_changes_spacing_and_clamps() {
        let layout = MapPage::layout(PageKind::Map, 1280.0, 720.0, true);
        let mut page = MapPage::new();
        page.set_player(0.5, 0.5);
        page.set_zoom(1.0);
        let (x1, y1) = page.world_to_screen(&layout, 0.75, 0.25);
        let (px, py) = page.player_screen(&layout);
        let d1 = ((x1 - px).powi(2) + (y1 - py).powi(2)).sqrt();

        page.zoom_in();
        let (x2, y2) = page.world_to_screen(&layout, 0.75, 0.25);
        let d2 = ((x2 - px).powi(2) + (y2 - py).powi(2)).sqrt();
        assert!(d2 > d1 * 1.2, "zoom in must spread points out");

        page.zoom_out();
        page.zoom_out();
        let (x3, y3) = page.world_to_screen(&layout, 0.75, 0.25);
        let d3 = ((x3 - px).powi(2) + (y3 - py).powi(2)).sqrt();
        assert!(d3 < d1);

        for _ in 0..40 { page.zoom_in(); }
        assert_eq!(page.zoom(), MAX_ZOOM);
        for _ in 0..80 { page.zoom_out(); }
        assert_eq!(page.zoom(), MIN_ZOOM);
        page.set_zoom(f32::NAN);
        assert_eq!(page.zoom(), 1.0);
    }

    #[test]
    fn mouse_sets_markers_and_roundtrips_at_both_sizes() {
        for (w, h) in sizes() {
            let layout = MapPage::layout(PageKind::Map, w, h, true);
            let mut page = MapPage::new();
            page.set_player(0.5, 0.5);
            assert!(page.has_map_content());
            let (px, py) = page.player_screen(&layout);
            assert!(layout.map.contains(px, py), "player marker outside map at {w}x{h}");

            // Click a point inside the map, away from the zoom buttons.
            let cx = layout.map.x + layout.map.w * 0.25;
            let cy = layout.map.y + layout.map.h * 0.7;
            assert!(!layout.zoom_in.contains(cx, cy) && !layout.zoom_out.contains(cx, cy));
            let idx = page.click_at(&layout, cx, cy, "Waypoint 1").unwrap();
            assert_eq!(idx, 0);
            assert_eq!(page.markers().len(), 1);
            let marker = &page.markers()[0];
            assert!(marker.x > 0.0 && marker.x < 1.0 && marker.y > 0.0 && marker.y < 1.0);
            let (sx, sy) = page.marker_screen(&layout, 0).unwrap();
            assert!((sx - cx).abs() < 0.5 && (sy - cy).abs() < 0.5, "marker roundtrip at {w}x{h}");
            assert!(layout.map.contains(sx, sy));
            assert_eq!(page.selected(), Some(0));

            // Click outside the map or on a zoom button does nothing.
            assert_eq!(page.click_at(&layout, layout.legend.x + 2.0, layout.legend.y + 2.0, "bad"), None);
            let (zin_x, zin_y) = (layout.zoom_in.x + 2.0, layout.zoom_in.y + 2.0);
            assert_eq!(page.click_at(&layout, zin_x, zin_y, "bad"), None);
            assert_eq!(page.markers().len(), 1);

            // Clicking the same marker selects it, not adds a second one.
            let idx = page.click_at(&layout, sx, sy, "again").unwrap();
            assert_eq!(idx, 0);
            assert_eq!(page.markers().len(), 1);

            // Remove selected marker.
            assert!(page.remove_selected());
            assert!(page.markers().is_empty());
        }
    }

    #[test]
    fn legend_has_player_waypoint_and_map_kinds() {
        let page = MapPage::new();
        let labels: Vec<&str> = page.legend().iter().map(|e| e.label).collect();
        assert!(labels.contains(&"Player"));
        assert!(labels.contains(&"Waypoint"));
        assert!(labels.len() >= 5);
        for entry in page.legend() {
            assert!(!entry.label.is_empty());
            assert_eq!(entry.color[3], 1.0);
        }
    }
}
