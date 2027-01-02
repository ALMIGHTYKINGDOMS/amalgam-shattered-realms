//! Phone-safe HUD layout for the on-screen touch controls.
//!
//! All positions are in physical pixels. Sizes are chosen in dp (density
//! independent pixels) so tap targets stay at least 48 dp on every screen.
//! The layout respects the window safe-area insets (notch, punch hole,
//! rounded corners and the gesture bar) and never lets two controls overlap,
//! at the default size and at the largest slider size.
//!
//! This module has no platform code so its maths can be tested on desktop.

use vek::*;

/// Safe-area insets in physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Insets {
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left: left.max(0.0),
            top: top.max(0.0),
            right: right.max(0.0),
            bottom: bottom.max(0.0),
        }
    }
}

/// Inputs for the layout.
#[derive(Clone, Copy, Debug)]
pub struct LayoutConfig {
    /// Physical pixels per dp (the window scale factor).
    pub density: f32,
    /// Button size slider (0.6 .. 1.8).
    pub button_scale: f32,
    /// Stick size slider (0.6 .. 1.8).
    pub stick_scale: f32,
    /// HUD scale slider (0.6 .. 1.6).
    pub hud_scale: f32,
    /// Mirror the layout for the left hand.
    pub left_handed: bool,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            density: 2.0,
            button_scale: 1.0,
            stick_scale: 1.0,
            hud_scale: 1.0,
            left_handed: false,
        }
    }
}

/// Minimum size of any tap target in dp.
pub const MIN_TAP_DP: f32 = 48.0;

/// On-screen buttons, in drawing order.
pub const BTN_ATTACK: usize = 0;
pub const BTN_JUMP: usize = 1;
pub const BTN_USE: usize = 2;
pub const BTN_SLOT: usize = 3;
pub const BTN_BAG: usize = 4;
pub const BTN_MENU: usize = 5;
pub const BTN_KEYBOARD: usize = 6;
pub const BTN_SNEAK: usize = 7;
pub const BTN_DROP: usize = 8;
pub const BTN_BLOCK: usize = 9;
pub const BTN_MAP: usize = 10;
pub const BTN_QUESTS: usize = 11;
pub const BTN_COUNT: usize = 12;

pub const BUTTON_LABELS: [&str; BTN_COUNT] = [
    "ATK", "JMP", "USE", "SLOT", "BAG", "PAUSE", "TXT", "SNEAK", "DROP", "BLOCK", "MAP", "QUEST",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: Vec2<f32>,
    pub max: Vec2<f32>,
}

impl Rect {
    pub fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self {
            min: Vec2::new(x0.min(x1), y0.min(y1)),
            max: Vec2::new(x0.max(x1), y0.max(y1)),
        }
    }
    pub fn from_center_half(c: Vec2<f32>, half: Vec2<f32>) -> Self {
        Self {
            min: c - half,
            max: c + half,
        }
    }
    pub fn center(&self) -> Vec2<f32> { (self.min + self.max) * 0.5 }
    pub fn width(&self) -> f32 { self.max.x - self.min.x }
    pub fn height(&self) -> f32 { self.max.y - self.min.y }
    pub fn contains(&self, p: Vec2<f32>) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.min.x < o.max.x && self.max.x > o.min.x && self.min.y < o.max.y && self.max.y > o.min.y
    }
    pub fn inside(&self, o: &Rect) -> bool {
        self.min.x >= o.min.x - 0.01
            && self.min.y >= o.min.y - 0.01
            && self.max.x <= o.max.x + 0.01
            && self.max.y <= o.max.y + 0.01
    }
    fn mirror_x(&self, sum: f32) -> Self {
        Self {
            min: Vec2::new(sum - self.max.x, self.min.y),
            max: Vec2::new(sum - self.min.x, self.max.y),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    Char(char),
    Shift,
    Back,
    Space,
    Enter,
    Close,
}

#[derive(Clone, Debug)]
pub struct KeyboardKey {
    pub kind: KeyKind,
    pub label: String,
    pub rect: Rect,
}

/// Complete touch layout for one window size.
#[derive(Clone, Debug)]
pub struct HudLayout {
    pub size: Vec2<f32>,
    pub safe: Rect,
    pub density: f32,
    pub stick_center: Vec2<f32>,
    pub stick_radius: f32,
    pub button_centers: [Vec2<f32>; BTN_COUNT],
    pub button_radii: [f32; BTN_COUNT],
    /// Touch area of the in-game hotbar.
    pub hotbar: Rect,
    /// Ten hotbar picker cells (0..9).
    pub slot_picker: Vec<Rect>,
    pub keyboard: Vec<KeyboardKey>,
}

impl HudLayout {
    pub fn keyboard_at(&self, p: Vec2<f32>) -> Option<&KeyboardKey> {
        self.keyboard.iter().find(|k| k.rect.contains(p))
    }
    pub fn slot_at(&self, p: Vec2<f32>) -> Option<usize> {
        self.slot_picker.iter().position(|r| r.contains(p))
    }
    pub fn button_at(&self, p: Vec2<f32>) -> Option<usize> {
        (0..BTN_COUNT).find(|&i| p.distance(self.button_centers[i]) <= self.button_radii[i])
    }
    /// The stick is driven from the safe bottom corner area around its base.
    pub fn is_stick_area(&self, p: Vec2<f32>) -> bool {
        p.distance(self.stick_center) <= self.stick_radius * 1.9
            && p.y > self.safe.min.y + self.safe.height() * 0.25
    }
    pub fn is_hotbar_area(&self, p: Vec2<f32>) -> bool { self.hotbar.contains(p) }
}

/// Build the layout for `size` physical pixels with safe-area `insets`.
pub fn compute_layout(size: Vec2<f32>, insets: Insets, cfg: LayoutConfig) -> HudLayout {
    let sw_px = size.x.max(1.0);
    let sh_px = size.y.max(1.0);
    let d = cfg.density.clamp(0.5, 5.0);
    let hud = cfg.hud_scale.clamp(0.6, 1.6);

    // Safe rectangle. If the insets are nonsense (bigger than the window),
    // fall back to the full window.
    let mut safe = Rect::new(insets.left, insets.top, sw_px - insets.right, sh_px - insets.bottom);
    if safe.width() < 4.0 * MIN_TAP_DP * d || safe.height() < 4.0 * MIN_TAP_DP * d {
        safe = Rect::new(0.0, 0.0, sw_px, sh_px);
    }
    // Work in dp inside the safe rectangle.
    let sw = safe.width() / d;
    let sh = safe.height() / d;
    let m = 8.0 * hud;
    let gap = 5.0 * hud;

    // Desired sizes in dp.
    let btn_des = 32.0 * cfg.button_scale.clamp(0.6, 1.8) * hud; // radius dp
    let stick_des = 62.0 * cfg.stick_scale.clamp(0.6, 1.8) * hud; // radius dp

    // Resolve the button radius so the right-hand grid (2 columns x 3 rows),
    // the top row of buttons and the stick all fit without touching.
    let min_r = MIN_TAP_DP * 0.5;
    // Vertical: bottom margin + 3 rows (6r) + 2 gaps + clear gap + top button
    // row (2r) + top margin => sh >= 8r + 2gap + 2m + clear.
    let r_h = (sh - 2.0 * m - 2.0 * gap - 10.0 * hud) / 8.2;
    // Horizontal: stick diameter (4.4r) + margins + grid width (3 columns,
    // 6r + 2 gaps) + clear gap => r <= (sw - 2.4m - 2gap - 8hud) / 10.4.
    let r_w = (sw - 2.4 * m - 2.0 * gap - 8.0 * hud) / 10.4;
    let r_dp = btn_des.min(r_h).min(r_w).max(min_r);
    let r = r_dp * d;

    // Stick radius: follows the stick slider, stays clear of the buttons and
    // always fits inside the safe area.
    let stick_dp = stick_des
        .min(sw * 0.30)
        .min(sh * 0.30)
        .min(r_dp * 2.2)
        .max(MIN_TAP_DP * 0.75);
    let rs = stick_dp * d;

    let sx0 = safe.min.x + m * d;
    let sy0 = safe.min.y + m * d;
    let sx1 = safe.max.x - m * d;
    let sy1 = safe.max.y - m * d;

    // Stick base in the bottom-left corner of the safe area.
    let stick_center = Vec2::new(sx0 + rs, sy1 - rs);

    // Action button grid, bottom-right. Three columns: outer, inner, far.
    let outer_x = sx1 - r;
    let inner_x = outer_x - (2.0 * r + gap * d);
    let far_x = inner_x - (2.0 * r + gap * d);
    let row0_y = sy1 - r;
    let row1_y = row0_y - (2.0 * r + gap * d);
    let row2_y = row1_y - (2.0 * r + gap * d);

    // s11: Block, Map and Quests stay in the outer/inner columns because the
    // far column reaches into the thumb stick area on a 6 inch screen.
    let mut centers = [Vec2::zero(); BTN_COUNT];
    centers[BTN_ATTACK] = Vec2::new(outer_x, row0_y);
    centers[BTN_USE] = Vec2::new(inner_x, row0_y);
    centers[BTN_JUMP] = Vec2::new(outer_x, row1_y);
    centers[BTN_SLOT] = Vec2::new(inner_x, row1_y);
    centers[BTN_DROP] = Vec2::new(far_x, row0_y);
    centers[BTN_BAG] = Vec2::new(far_x, row1_y);
    centers[BTN_SNEAK] = Vec2::new(far_x, row2_y);
    centers[BTN_BLOCK] = Vec2::new(outer_x, row2_y);
    centers[BTN_MAP] = Vec2::new(inner_x, row2_y);
    // Top row, top-right corner: MENU outer, QUESTS inner, TXT far.
    centers[BTN_MENU] = Vec2::new(outer_x, sy0 + r);
    centers[BTN_QUESTS] = Vec2::new(inner_x, sy0 + r);
    centers[BTN_KEYBOARD] = Vec2::new(far_x, sy0 + r);

    // Hotbar touch zone: between the stick and the button grid at the bottom,
    // or at the top centre when that space is too narrow.
    let free_left = stick_center.x + rs + gap * d;
    let free_right = far_x - r - gap * d;
    let hotbar = if free_right - free_left >= 100.0 * d {
        let w = (free_right - free_left).min(130.0 * d * hud);
        let cx = (free_left + free_right) * 0.5;
        Rect::from_center_half(
            Vec2::new(cx, sy1 - 26.0 * d * hud),
            Vec2::new(w * 0.5, 26.0 * d * hud),
        )
    } else {
        // Top centre, clear of the MENU/TXT buttons.
        let right_limit = far_x - r - gap * d;
        let left_limit = sx0;
        let w = (right_limit - left_limit).min(150.0 * d * hud).max(10.0);
        let cx = (left_limit + right_limit) * 0.5;
        Rect::from_center_half(
            Vec2::new(cx, sy0 + 24.0 * d * hud),
            Vec2::new(w * 0.5, 24.0 * d * hud),
        )
    };

    // Slot picker: 10 cells, 5 x 2 when it fits, else 2 x 5. Centred.
    let slot_picker = build_slot_picker(&safe, d, hud);

    // Keyboard: anchored to the bottom of the safe area.
    let keyboard = build_keyboard(&safe, d, hud);

    let mut layout = HudLayout {
        size: Vec2::new(sw_px, sh_px),
        safe,
        density: d,
        stick_center,
        stick_radius: rs,
        button_centers: centers,
        button_radii: [r; BTN_COUNT],
        hotbar,
        slot_picker,
        keyboard,
    };

    if cfg.left_handed {
        let sum = safe.min.x + safe.max.x;
        layout.stick_center.x = sum - layout.stick_center.x;
        for c in &mut layout.button_centers {
            c.x = sum - c.x;
        }
        layout.hotbar = layout.hotbar.mirror_x(sum);
        layout.slot_picker = layout.slot_picker.iter().map(|r| r.mirror_x(sum)).collect();
    }
    layout
}

fn build_slot_picker(safe: &Rect, d: f32, hud: f32) -> Vec<Rect> {
    let m = 8.0 * hud * d;
    let gap = 5.0 * hud * d;
    let min_cell = MIN_TAP_DP * d;
    let avail_w = safe.width() - 2.0 * m;
    let avail_h = (safe.height() * 0.42 - 2.0 * m).max(2.0 * min_cell);
    let mut cols = 5usize;
    let mut rows = 2usize;
    if 5.0 * min_cell + 4.0 * gap > avail_w {
        cols = 2;
        rows = 5;
    }
    let cell_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).min(74.0 * hud * d);
    let cell_h = ((avail_h - gap * (rows as f32 - 1.0)) / rows as f32).min(cell_w * 1.15);
    let cell_w = cell_w.max(min_cell.min(avail_w / cols as f32));
    let cell_h = cell_h.max(min_cell.min(avail_h / rows as f32));
    let total_w = cell_w * cols as f32 + gap * (cols as f32 - 1.0);
    let total_h = cell_h * rows as f32 + gap * (rows as f32 - 1.0);
    let x0 = safe.center().x - total_w * 0.5;
    let y0 = safe.center().y - total_h * 0.5;
    let mut out = Vec::with_capacity(10);
    for i in 0..10 {
        let row = i / cols;
        let col = i % cols;
        let x = x0 + col as f32 * (cell_w + gap);
        let y = y0 + row as f32 * (cell_h + gap);
        out.push(Rect::new(x, y, x + cell_w, y + cell_h));
    }
    out
}

fn build_keyboard(safe: &Rect, d: f32, hud: f32) -> Vec<KeyboardKey> {
    let m = 6.0 * hud * d;
    let gap = 4.0 * hud * d;
    let min_key = MIN_TAP_DP * d;
    let avail_w = safe.width() - 2.0 * m;
    let avail_h = safe.height() - 2.0 * m;
    // How many keys fit side by side at 48 dp.
    let max_cols = (((avail_w + gap) / (min_key + gap)).floor() as usize).clamp(4, 10);

    let letters: Vec<char> = ('A'..='Z').collect();
    let mut rows: Vec<Vec<(KeyKind, String, f32)>> = Vec::new();
    if max_cols >= 10 {
        rows.push(
            "QWERTYUIOP"
                .chars()
                .map(|c| (KeyKind::Char(c.to_ascii_lowercase()), c.to_string(), 1.0))
                .collect(),
        );
        rows.push(
            "ASDFGHJKL"
                .chars()
                .map(|c| (KeyKind::Char(c.to_ascii_lowercase()), c.to_string(), 1.0))
                .collect(),
        );
        rows.push(
            "ZXCVBNM"
                .chars()
                .map(|c| (KeyKind::Char(c.to_ascii_lowercase()), c.to_string(), 1.0))
                .collect(),
        );
    } else {
        // Split the alphabet over as few rows as the 48 dp minimum allows.
        let letter_rows = 26usize.div_ceil(max_cols).max(1);
        let base = 26 / letter_rows;
        let extra = 26 % letter_rows;
        let mut start = 0usize;
        for row_i in 0..letter_rows {
            let n = base + usize::from(row_i < extra);
            rows.push(
                letters[start..start + n]
                    .iter()
                    .map(|&c| (KeyKind::Char(c.to_ascii_lowercase()), c.to_string(), 1.0))
                    .collect(),
            );
            start += n;
        }
    }
    rows.push(vec![
        (KeyKind::Shift, "SHIFT".to_owned(), 1.0),
        (KeyKind::Space, "SPACE".to_owned(), 1.0),
        (KeyKind::Back, "DEL".to_owned(), 1.0),
        (KeyKind::Enter, "OK".to_owned(), 1.0),
        (KeyKind::Close, "HIDE".to_owned(), 1.0),
    ]);

    let row_count = rows.len() as f32;
    let row_h_des = (56.0 * d).max(min_key);
    let row_h = row_h_des
        .min((avail_h - gap * (row_count - 1.0)) / row_count)
        .max((MIN_TAP_DP * d).min((avail_h - gap * (row_count - 1.0)) / row_count));
    let total_h = row_h * row_count + gap * (row_count - 1.0);
    // Anchor to the bottom of the safe area so the text field above stays clear.
    let mut y = (safe.max.y - m - total_h).max(safe.min.y + m);
    let mut out = Vec::new();
    for row in rows {
        let weights: f32 = row.iter().map(|k| k.2).sum();
        let unit = (avail_w - gap * (row.len() as f32 - 1.0)) / weights;
        let mut x = safe.min.x + m;
        for (kind, label, weight) in row {
            let w = unit * weight;
            out.push(KeyboardKey {
                kind,
                label,
                rect: Rect::new(x, y, x + w, y + row_h),
            });
            x += w + gap;
        }
        y += row_h + gap;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insets_for(size: Vec2<f32>, density: f32, notch: bool) -> Insets {
        // Portrait or landscape phone: status bar/notch at the top, gesture bar
        // at the bottom, and side insets when the cutout is on the side.
        let top = if notch { 34.0 * density } else { 24.0 * density };
        let bottom = 20.0 * density;
        let side = if notch && size.x > size.y {
            32.0 * density
        } else {
            0.0
        };
        Insets::new(side, top, side, bottom)
    }

    fn check(size: Vec2<f32>, density: f32, notch: bool, cfg: LayoutConfig) {
        let insets = insets_for(size, density, notch);
        let l = compute_layout(size, insets, LayoutConfig { density, ..cfg });
        assert!(l.safe.inside(&Rect::new(0.0, 0.0, size.x, size.y)));
        // Every button is inside the safe area and at least 48 dp wide.
        for i in 0..BTN_COUNT {
            let r = l.button_radii[i];
            assert!(
                r * 2.0 >= MIN_TAP_DP * density - 0.01,
                "button {i} too small: {:.1}dp at {:?} d={density}",
                r * 2.0 / density,
                size
            );
            let rect = Rect::from_center_half(l.button_centers[i], Vec2::broadcast(r));
            assert!(
                rect.inside(&l.safe),
                "button {i} outside safe at {:?} d={density} cfg={:?}",
                size,
                cfg
            );
        }
        // No two buttons overlap.
        for i in 0..BTN_COUNT {
            for j in (i + 1)..BTN_COUNT {
                let d = l.button_centers[i].distance(l.button_centers[j]);
                assert!(
                    d >= l.button_radii[i] + l.button_radii[j] - 0.01,
                    "buttons {i} and {j} overlap at {:?} d={density} cfg={:?}: {d} < {} + {}",
                    size,
                    cfg,
                    l.button_radii[i],
                    l.button_radii[j]
                );
            }
        }
        // Stick inside safe and clear of the buttons.
        let stick_rect =
            Rect::from_center_half(l.stick_center, Vec2::broadcast(l.stick_radius));
        assert!(stick_rect.inside(&l.safe), "stick outside safe at {:?}", size);
        for i in 0..BTN_COUNT {
            let d = l.stick_center.distance(l.button_centers[i]);
            assert!(
                d >= l.stick_radius + l.button_radii[i] - 0.01,
                "stick overlaps button {i} at {:?} d={density} cfg={:?}",
                size,
                cfg
            );
        }
        // Hotbar zone inside safe and clear of everything.
        assert!(l.hotbar.inside(&l.safe));
        assert!(!l.hotbar.overlaps(&stick_rect));
        for i in 0..BTN_COUNT {
            assert!(!l.hotbar.overlaps(&Rect::from_center_half(
                l.button_centers[i],
                Vec2::broadcast(l.button_radii[i])
            )));
        }
        // Slot picker: 10 cells, inside safe, >= 48 dp, no overlap.
        assert_eq!(l.slot_picker.len(), 10);
        for (i, r) in l.slot_picker.iter().enumerate() {
            assert!(r.inside(&l.safe), "slot {i} outside safe at {:?}", size);
            assert!(
                r.width() >= MIN_TAP_DP * density - 0.01
                    && r.height() >= MIN_TAP_DP * density - 0.01,
                "slot {i} too small at {:?} d={density}: {:.1}x{:.1}dp",
                size,
                r.width() / density,
                r.height() / density
            );
            for (j, o) in l.slot_picker.iter().enumerate().skip(i + 1) {
                assert!(!r.overlaps(o), "slots {i}/{j} overlap");
            }
        }
        // Keyboard: all keys inside safe, >= 48 dp, no overlap, above bottom inset.
        for (i, k) in l.keyboard.iter().enumerate() {
            assert!(k.rect.inside(&l.safe), "key {i} outside safe at {:?}", size);
            assert!(
                k.rect.width() >= MIN_TAP_DP * density - 0.5
                    && k.rect.height() >= MIN_TAP_DP * density - 0.5,
                "key {} too small at {:?} d={density}: {:.1}x{:.1}dp",
                k.label,
                size,
                k.rect.width() / density,
                k.rect.height() / density
            );
            for (j, o) in l.keyboard.iter().enumerate().skip(i + 1) {
                assert!(!k.rect.overlaps(&o.rect), "keys {} / {} overlap", k.label, o.label);
            }
        }
        // Keyboard does not cover the top quarter (text field area).
        if let Some(top) = l.keyboard.iter().map(|k| k.rect.min.y).reduce(f32::min) {
            assert!(top > l.safe.min.y + l.safe.height() * 0.15);
        }
    }

    fn check_all(cfg: LayoutConfig) {
        // (width, height, physical pixels per dp) in one orientation.
        let screens: &[(f32, f32, f32)] = &[
            // 16:9 phones
            (1280.0, 720.0, 2.0),
            (1920.0, 1080.0, 2.75),
            (2560.0, 1440.0, 3.5),
            // 19.5:9 phones
            (720.0, 1560.0, 2.0),
            (1080.0, 2340.0, 2.75),
            (1440.0, 3120.0, 3.5),
            // 20:9 phones
            (720.0, 1600.0, 2.0),
            (1080.0, 2400.0, 2.75),
            (1440.0, 3200.0, 3.5),
            // 21:9 phones
            (720.0, 1680.0, 2.0),
            (1080.0, 2520.0, 2.75),
            (1440.0, 3360.0, 3.5),
            // 4:3 tablets
            (960.0, 720.0, 1.5),
            (1440.0, 1080.0, 2.0),
            (1920.0, 1440.0, 2.0),
        ];
        for &(w, h, density) in screens {
            for &(sw, sh) in &[(w, h), (h, w)] {
                for &notch in &[false, true] {
                    check(Vec2::new(sw, sh), density, notch, cfg);
                }
            }
        }
    }

    #[test]
    fn layout_default_landscape_and_portrait() {
        check_all(LayoutConfig::default());
    }

    #[test]
    fn layout_largest_sliders() {
        check_all(LayoutConfig {
            button_scale: 1.8,
            stick_scale: 1.8,
            hud_scale: 1.6,
            ..LayoutConfig::default()
        });
    }

    #[test]
    fn layout_left_handed_and_small() {
        check_all(LayoutConfig {
            left_handed: true,
            button_scale: 0.6,
            stick_scale: 0.6,
            hud_scale: 0.6,
            ..LayoutConfig::default()
        });
    }

    #[test]
    fn left_handed_mirrors_positions() {
        let size = Vec2::new(2400.0, 1080.0);
        let insets = Insets::new(0.0, 48.0, 0.0, 40.0);
        let right = compute_layout(size, insets, LayoutConfig::default());
        let left = compute_layout(
            size,
            insets,
            LayoutConfig {
                left_handed: true,
                ..LayoutConfig::default()
            },
        );
        let sum = right.safe.min.x + right.safe.max.x;
        assert!((right.stick_center.x + left.stick_center.x - sum).abs() < 0.01);
        assert!((right.button_centers[BTN_ATTACK].x + left.button_centers[BTN_ATTACK].x - sum).abs() < 0.01);
    }

    #[test]
    fn insets_keep_buttons_away_from_notch() {
        let size = Vec2::new(2340.0, 1080.0);
        let insets = Insets::new(96.0, 80.0, 96.0, 48.0);
        let l = compute_layout(size, insets, LayoutConfig::default());
        for c in &l.button_centers {
            assert!(c.x >= 96.0 && c.x <= size.x - 96.0);
            assert!(c.y >= 80.0 && c.y <= size.y - 48.0);
        }
        assert!(l.stick_center.x >= 96.0);
        for k in &l.keyboard {
            assert!(k.rect.min.x >= 96.0 && k.rect.max.x <= size.x - 96.0);
            assert!(k.rect.max.y <= size.y - 48.0);
        }
    }
}

#[cfg(test)]
mod s11_tests {
    use super::*;

    #[test]
    fn default_layout_keeps_block_map_quests_clear_of_stick() {
        // 6 inch phones in landscape and portrait, at default size and with a
        // larger HUD or stick, right and left handed.
        let screens = [
            (1280.0f32, 720.0f32, 2.0f32),
            (2340.0, 1080.0, 2.75),
            (2400.0, 1080.0, 2.75),
            (1080.0, 2340.0, 2.75),
            (720.0, 1600.0, 2.0),
        ];
        let cfgs = [
            LayoutConfig::default(),
            LayoutConfig {
                hud_scale: 1.3,
                ..LayoutConfig::default()
            },
            LayoutConfig {
                stick_scale: 1.8,
                ..LayoutConfig::default()
            },
        ];
        for (w, h, d) in screens {
            for cfg in cfgs {
                let size = Vec2::new(w, h);
                let insets = Insets::new(0.0, 20.0 * d, 0.0, 16.0 * d);
                for left_handed in [false, true] {
                    let l = compute_layout(
                        size,
                        insets,
                        LayoutConfig {
                            density: d,
                            left_handed,
                            ..cfg
                        },
                    );
                    let area = l.stick_radius * 1.9;
                    // On the landscape phone (the locked game orientation)
                    // no control sits under the thumb stick area. On portrait
                    // the three named buttons stay clear at least.
                    let checked: &[usize] = if w > h {
                        &(0..BTN_COUNT).collect::<Vec<_>>()
                    } else {
                        &[BTN_BLOCK, BTN_MAP, BTN_QUESTS]
                    };
                    for &i in checked {
                        let c = l.button_centers[i];
                        let r = l.button_radii[i];
                        let clear = c.distance(l.stick_center) > area + r;
                        assert!(
                            clear,
                            "button {} ({}) sits under the stick area on {w}x{h} d={d} cfg={cfg:?} left={left_handed}: {:.1} <= {:.1}",
                            i,
                            BUTTON_LABELS[i],
                            c.distance(l.stick_center),
                            area + r
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn block_map_quests_are_in_the_right_columns() {
        let size = Vec2::new(1280.0, 720.0);
        let l = compute_layout(size, Insets::default(), LayoutConfig::default());
        // Right-hand outer/inner columns, never the far column that reaches
        // toward the thumb stick.
        let far_x = l.button_centers[BTN_DROP].x;
        for i in [BTN_BLOCK, BTN_MAP, BTN_QUESTS] {
            assert!(l.button_centers[i].x > far_x + 1.0);
        }
    }
}
