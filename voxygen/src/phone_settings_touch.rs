//! Touch settings page overlay (s13): the five-tab phone settings page drawn
//! and driven by touch, with big rows, scroll, toggles, sliders and a search
//! box that uses the Android phone keyboard.
//!
//! Pure layout/state logic lives here and is tested at 720x1600. The overlay
//! in `touch.rs` draws it and forwards touches; `Hud` fills the rows each frame
//! and turns the actions into `SettingsChange` events.
#![allow(dead_code)]

use crate::{
    hud_layout::{Insets, Rect},
    phone_pages::{PhoneTab, Row},
};
use std::sync::Mutex;
use vek::Vec2;

pub const MIN_TOUCH_DP: f32 = 48.0;

/// Keys whose row is a slider (0..1 fraction along the track).
pub const SLIDER_KEYS: [&str; 7] = [
    "volume",
    "music",
    "render_scale",
    "look_sensitivity",
    "button_size",
    "fov",
    "hud_scale",
];

/// Keys with a minus and plus button.
pub const STEPPER_KEYS: [&str; 3] = ["view_distance", "frame_cap", "language"];

/// Keys whose right button toggles on/off.
pub const TOGGLE_KEYS: [&str; 7] = [
    "battery_saver",
    "low_memory",
    "subtitles",
    "left_handed",
    "hide_hud",
    "readout",
    "voice",
];

/// Keys with no control (read-only info rows).
pub fn is_read_only(key: &str) -> bool {
    !SLIDER_KEYS.contains(&key)
        && !STEPPER_KEYS.contains(&key)
        && !TOGGLE_KEYS.contains(&key)
        && key != "edit_keybinds"
}

pub fn is_slider(key: &str) -> bool { SLIDER_KEYS.contains(&key) }
pub fn is_stepper(key: &str) -> bool { STEPPER_KEYS.contains(&key) }
pub fn is_toggle(key: &str) -> bool { TOGGLE_KEYS.contains(&key) }

/// Rows and slider fractions for one tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabData {
    pub rows: Vec<Row>,
    /// Slider fraction (0..1) for slider rows, `None` for other rows.
    pub fractions: Vec<Option<f32>>,
}

/// What the HUD sends to the settings overlay each frame.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsData {
    pub open: bool,
    pub tabs: [TabData; 5],
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            open: false,
            tabs: std::array::from_fn(|_| TabData::default()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    Close,
    OpenKeybinds,
    /// Toggle or step a row up/down.
    Step { key: &'static str, plus: bool },
    /// Slider moved to a 0..1 fraction (or absolute value).
    Slider { key: &'static str, fraction: f32 },
    Tab(PhoneTab),
    OpenSearch,
    SearchChanged(String),
    CloseSearch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPress {
    Start,
    Move,
    End,
    Cancel,
}

/// Geometry of the touch settings page for one screen.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsLayout {
    pub size: Vec2<f32>,
    pub safe: Rect,
    pub density: f32,
    pub touch: f32,
    pub close: Rect,
    pub tabs: [Rect; 5],
    pub search: Rect,
    pub viewport: Rect,
    pub scrollbar_w: f32,
    pub row_h: f32,
    pub row_gap: f32,
}

impl SettingsLayout {
    pub fn compute(size: Vec2<f32>, insets: Insets, density: f32) -> Self {
        let density = density.clamp(1.0, 4.0);
        let touch = MIN_TOUCH_DP * density;
        let pad = (6.0 * density).min(size.x.min(size.y) * 0.03);
        let gap = (4.0 * density).min(touch * 0.25);
        let w = size.x.max(1.0);
        let h = size.y.max(1.0);
        let safe = Rect::new(
            insets.left.min(w * 0.25),
            insets.top.min(h * 0.25),
            w - insets.right.min(w * 0.25),
            h - insets.bottom.min(h * 0.25),
        );
        let header_y = safe.min.y + pad;
        let close = Rect::new(
            safe.max.x - pad - touch,
            header_y,
            safe.max.x - pad,
            header_y + touch,
        );
        // Five tabs in one row, each at least 48 dp wide and tall.
        let tab_w = ((safe.width() - 2.0 * pad - 4.0 * gap) / 5.0).max(1.0);
        let tab_h = touch;
        let tabs_y = header_y + touch + gap;
        let mut tabs = [Rect::new(0.0, 0.0, 0.0, 0.0); 5];
        for (i, r) in tabs.iter_mut().enumerate() {
            let x = safe.min.x + pad + i as f32 * (tab_w + gap);
            *r = Rect::new(x, tabs_y, x + tab_w, tabs_y + tab_h);
        }
        let mut y = tabs_y + tab_h + gap;
        let search = Rect::new(safe.min.x + pad, y, safe.max.x - pad, y + touch);
        y += touch + gap;
        let scrollbar_w = (8.0 * density).clamp(6.0, 24.0);
        let vp_y1 = (safe.max.y - pad).max(y + 1.0);
        let viewport = Rect::new(
            safe.min.x + pad,
            y,
            (safe.max.x - pad - scrollbar_w - gap).max(safe.min.x + pad + 1.0),
            vp_y1,
        );
        Self {
            size: Vec2::new(w, h),
            safe,
            density,
            touch,
            close,
            tabs,
            search,
            viewport,
            scrollbar_w,
            row_h: touch * 1.15,
            row_gap: gap,
        }
    }

    pub fn tab_at(&self, pos: Vec2<f32>) -> Option<PhoneTab> {
        self.tabs
            .iter()
            .position(|r| r.contains(pos))
            .map(|i| PhoneTab::ALL[i])
    }

    fn row_pitch(&self) -> f32 { self.row_h + self.row_gap }

    pub fn row_rect(&self, idx: usize, scroll: f32) -> Rect {
        let y = self.viewport.min.y + idx as f32 * self.row_pitch() - scroll;
        Rect::new(self.viewport.min.x, y, self.viewport.max.x, y + self.row_h)
    }

    /// Height of all rows for `len` rows.
    pub fn content_height(&self, len: usize) -> f32 {
        if len == 0 {
            0.0
        } else {
            len as f32 * self.row_h + (len - 1) as f32 * self.row_gap
        }
    }

    pub fn max_scroll(&self, len: usize) -> f32 {
        (self.content_height(len) - self.viewport.height()).max(0.0)
    }

    /// Row index under `pos` (visible viewport only).
    pub fn row_at(&self, pos: Vec2<f32>, scroll: f32, len: usize) -> Option<usize> {
        if !self.viewport.contains(pos) {
            return None;
        }
        let y = pos.y - self.viewport.min.y + scroll;
        if y < 0.0 {
            return None;
        }
        let row = (y / self.row_pitch()) as usize;
        let inside = y - row as f32 * self.row_pitch() <= self.row_h;
        (inside && row < len).then_some(row)
    }

    /// Right-hand control column of a row.
    fn control_area(&self, row: &Rect) -> Rect {
        let x0 = row.min.x + row.width() * 0.48;
        Rect::new(x0, row.min.y, row.max.x, row.max.y)
    }

    /// Slider track (right half of the row, leaving the label on the left).
    pub fn slider_rect(&self, idx: usize, scroll: f32) -> Rect {
        let row = self.row_rect(idx, scroll);
        let inset = self.touch * 0.25;
        Rect::new(
            row.min.x + row.width() * 0.50,
            row.center().y - inset,
            row.max.x - inset,
            row.center().y + inset,
        )
    }

    /// Minus (left) and plus (right) buttons inside the control area.
    pub fn step_rects(&self, idx: usize, scroll: f32) -> (Rect, Rect) {
        let row = self.row_rect(idx, scroll);
        let area = self.control_area(&row);
        let bw = (area.width() * 0.42).min(self.touch * 1.5).max(self.touch * 0.8);
        let pad = self.row_gap * 0.5;
        let minus = Rect::new(area.max.x - 2.0 * bw - pad, row.min.y + pad, area.max.x - bw - pad, row.max.y - pad);
        let plus = Rect::new(area.max.x - bw, row.min.y + pad, area.max.x, row.max.y - pad);
        (minus, plus)
    }

    /// Big toggle/value button on the right of a toggle row.
    pub fn toggle_rect(&self, idx: usize, scroll: f32) -> Rect {
        let row = self.row_rect(idx, scroll);
        let area = self.control_area(&row);
        let pad = self.row_gap * 0.5;
        Rect::new(area.min.x, row.min.y + pad, area.max.x, row.max.y - pad)
    }

    /// Thumb of the scroll bar: (top, height) in window pixels.
    pub fn scroll_thumb(&self, scroll: f32, max_scroll: f32, content_h: f32) -> (f32, f32) {
        let vp_h = self.viewport.height();
        if content_h <= vp_h || max_scroll <= 0.0 {
            return (self.viewport.min.y, vp_h);
        }
        let thumb_h = (vp_h * vp_h / content_h).clamp(self.touch * 0.5, vp_h);
        let t = (scroll / max_scroll).clamp(0.0, 1.0);
        (self.viewport.min.y + t * (vp_h - thumb_h), thumb_h)
    }
}

#[derive(Clone, Debug)]
struct Press {
    id: u64,
    start: Vec2<f32>,
    last_y: f32,
    scroll_start: f32,
    /// Slider drag in progress: (key, track rect).
    slider: Option<(&'static str, Rect)>,
    /// Press on a control button: kind and row key; fired on release if still
    /// on the same control.
    button: Option<(ButtonKind, &'static str)>,
    moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ButtonKind {
    Minus,
    Plus,
    Toggle,
}

#[derive(Clone, Debug)]
pub struct TouchSettings {
    pub tab: PhoneTab,
    pub scroll: f32,
    pub search: String,
    pub search_focus: bool,
    press: Option<Press>,
}

impl Default for TouchSettings {
    fn default() -> Self {
        Self {
            tab: PhoneTab::Graphics,
            scroll: 0.0,
            search: String::new(),
            search_focus: false,
            press: None,
        }
    }
}

impl TouchSettings {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn search_words(&self) -> Vec<String> {
        self.search.split_whitespace().map(|w| w.to_lowercase()).collect()
    }

    /// Indices of the visible rows of the active tab (after search).
    pub fn visible_rows(&self, data: &TabData) -> Vec<usize> {
        let words = self.search_words();
        data.rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                if words.is_empty() {
                    return true;
                }
                let hay = format!("{} {} {}", r.key, r.label, r.value).to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn max_scroll(&self, layout: &SettingsLayout, data: &TabData) -> f32 {
        layout.max_scroll(self.visible_rows(data).len())
    }

    pub fn set_scroll(&mut self, scroll: f32, layout: &SettingsLayout, data: &TabData) {
        self.scroll = scroll.clamp(0.0, self.max_scroll(layout, data));
    }

    pub fn on_touch(
        &mut self,
        id: u64,
        phase: TouchPress,
        pos: Vec2<f32>,
        layout: &SettingsLayout,
        data: &SettingsData,
    ) -> Vec<SettingsAction> {
        let mut actions = Vec::new();
        let tab_data = &data.tabs[self.tab as usize];
        let visible = self.visible_rows(tab_data);
        let slop = layout.density * 8.0;
        match phase {
            TouchPress::Start => {
                self.press = None;
                if layout.close.contains(pos) {
                    actions.push(SettingsAction::Close);
                    return actions;
                }
                if let Some(tab) = layout.tab_at(pos) {
                    if self.tab != tab {
                        self.tab = tab;
                        self.scroll = 0.0;
                        if self.search_focus {
                            self.search_focus = false;
                            actions.push(SettingsAction::CloseSearch);
                        }
                        actions.push(SettingsAction::Tab(tab));
                    }
                    return actions;
                }
                if layout.search.contains(pos) {
                    self.search_focus = true;
                    actions.push(SettingsAction::OpenSearch);
                    return actions;
                }
                if let Some(row_vis) = layout.row_at(pos, self.scroll, visible.len()) {
                    let idx = visible[row_vis];
                    let row = &tab_data.rows[idx];
                    let key = row.key;
                    let rect = layout.row_rect(row_vis, self.scroll);
                    if key == "edit_keybinds" {
                        if layout.toggle_rect(row_vis, self.scroll).contains(pos) {
                            actions.push(SettingsAction::OpenKeybinds);
                        }
                        return actions;
                    }
                    if is_slider(key) {
                        let track = layout.slider_rect(row_vis, self.scroll);
                        let fraction = ((pos.x - track.min.x) / track.width().max(1.0)).clamp(0.0, 1.0);
                        actions.push(SettingsAction::Slider { key, fraction });
                        self.press = Some(Press {
                            id,
                            start: pos,
                            last_y: pos.y,
                            scroll_start: self.scroll,
                            slider: Some((key, track)),
                            button: None,
                            moved: false,
                        });
                        return actions;
                    }
                    if is_toggle(key) {
                        if layout.toggle_rect(row_vis, self.scroll).contains(pos) {
                            self.press = Some(Press {
                                id,
                                start: pos,
                                last_y: pos.y,
                                scroll_start: self.scroll,
                                slider: None,
                                button: Some((ButtonKind::Toggle, key)),
                                moved: false,
                            });
                        } else {
                            self.press = Some(Press {
                                id,
                                start: pos,
                                last_y: pos.y,
                                scroll_start: self.scroll,
                                slider: None,
                                button: None,
                                moved: false,
                            });
                        }
                        return actions;
                    }
                    if is_stepper(key) {
                        let (minus, plus) = layout.step_rects(row_vis, self.scroll);
                        let button = if minus.contains(pos) {
                            Some((ButtonKind::Minus, key))
                        } else if plus.contains(pos) {
                            Some((ButtonKind::Plus, key))
                        } else {
                            None
                        };
                        self.press = Some(Press {
                            id,
                            start: pos,
                            last_y: pos.y,
                            scroll_start: self.scroll,
                            slider: None,
                            button,
                            moved: false,
                        });
                        return actions;
                    }
                    // Read-only row or empty part of a row: drag scrolls.
                    let _ = rect;
                }
                self.press = Some(Press {
                    id,
                    start: pos,
                    last_y: pos.y,
                    scroll_start: self.scroll,
                    slider: None,
                    button: None,
                    moved: false,
                });
            }
            TouchPress::Move => {
                if self.press.as_ref().is_none_or(|p| p.id != id) {
                    return actions;
                }
                let max_scroll = self.max_scroll(layout, tab_data);
                let Some(press) = self.press.as_mut() else {
                    return actions;
                };
                if (pos - press.start).magnitude() > slop {
                    press.moved = true;
                }
                if let Some((key, track)) = press.slider {
                    let fraction = ((pos.x - track.min.x) / track.width().max(1.0)).clamp(0.0, 1.0);
                    actions.push(SettingsAction::Slider { key, fraction });
                } else if press.button.is_none() {
                    let dy = press.start.y - pos.y;
                    self.scroll = (press.scroll_start + dy).clamp(0.0, max_scroll);
                }
                press.last_y = pos.y;
            }
            TouchPress::End | TouchPress::Cancel => {
                let Some(press) = self.press.take() else {
                    return actions;
                };
                if press.id != id || phase == TouchPress::Cancel || press.moved {
                    return actions;
                }
                if let Some((kind, key)) = press.button {
                    // Fire only if the finger is still on the control.
                    let vis = self
                        .visible_rows(tab_data)
                        .iter()
                        .position(|i| tab_data.rows[*i].key == key);
                    if let Some(row_vis) = vis {
                        match kind {
                            ButtonKind::Toggle => {
                                if layout.toggle_rect(row_vis, self.scroll).contains(pos) {
                                    actions.push(SettingsAction::Step { key, plus: true });
                                }
                            }
                            ButtonKind::Minus => {
                                let (minus, _) = layout.step_rects(row_vis, self.scroll);
                                if minus.contains(pos) {
                                    actions.push(SettingsAction::Step { key, plus: false });
                                }
                            }
                            ButtonKind::Plus => {
                                let (_, plus) = layout.step_rects(row_vis, self.scroll);
                                if plus.contains(pos) {
                                    actions.push(SettingsAction::Step { key, plus: true });
                                }
                            }
                        }
                    }
                }
            }
        }
        actions
    }
}

#[derive(Debug, Default)]
struct SharedSettings {
    data: SettingsData,
    ui: TouchSettings,
    actions: Vec<SettingsAction>,
}

static SHARED: Mutex<Option<SharedSettings>> = Mutex::new(None);

fn with_shared<R>(f: impl FnOnce(&mut SharedSettings) -> R) -> R {
    let mut guard = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    let shared = guard.get_or_insert_with(SharedSettings::default);
    f(shared)
}

/// Called by the HUD each frame while the settings page is open.
pub fn set_data(data: SettingsData) {
    with_shared(|s| {
        if data.open && !s.data.open {
            s.ui.reset();
        }
        s.data = data;
    });
}

pub fn set_open(open: bool) {
    with_shared(|s| {
        if open && !s.data.open {
            s.ui.reset();
        }
        if !open {
            s.actions.clear();
        }
        s.data.open = open;
    });
}

pub fn is_open() -> bool { with_shared(|s| s.data.open) }

pub fn current() -> (SettingsData, TouchSettings) {
    with_shared(|s| (s.data.clone(), s.ui.clone()))
}

pub fn handle_touch(
    id: u64,
    phase: TouchPress,
    pos: Vec2<f32>,
    size: Vec2<f32>,
    insets: Insets,
    density: f32,
) -> Vec<SettingsAction> {
    with_shared(|s| {
        if !s.data.open {
            return Vec::new();
        }
        let layout = SettingsLayout::compute(size, insets, density);
        let actions = s.ui.on_touch(id, phase, pos, &layout, &s.data);
        s.actions.extend(actions.iter().cloned());
        actions
    })
}

/// Search text from the phone keyboard.
pub fn set_search_text(text: String) {
    with_shared(|s| {
        let text: String = text.chars().take(40).collect();
        if s.ui.search != text {
            s.ui.search = text;
            s.ui.scroll = 0.0;
            s.actions.push(SettingsAction::SearchChanged(s.ui.search.clone()));
        }
    });
}

pub fn search_done() {
    with_shared(|s| {
        if s.ui.search_focus {
            s.ui.search_focus = false;
            s.actions.push(SettingsAction::CloseSearch);
        }
    });
}

pub fn take_actions() -> Vec<SettingsAction> {
    with_shared(|s| std::mem::take(&mut s.actions))
}

pub fn reset_shared() {
    with_shared(|s| *s = SharedSettings::default());
}

#[cfg(test)]
mod s13_tests {
    use super::*;

    fn insets(size: Vec2<f32>) -> Insets {
        if size.x < size.y {
            Insets::new(0.0, 24.0, 0.0, 24.0)
        } else {
            Insets::new(40.0, 0.0, 40.0, 16.0)
        }
    }

    fn row(key: &'static str, label: &str, value: &str) -> Row {
        Row {
            key,
            label: label.to_owned(),
            value: value.to_owned(),
        }
    }

    fn sample() -> SettingsData {
        let mut tabs: [TabData; 5] = std::array::from_fn(|_| TabData::default());
        tabs[PhoneTab::Graphics as usize] = TabData {
            rows: vec![
                row("view_distance", "Render distance", "4 chunks"),
                row("frame_cap", "Frame cap", "60 fps"),
                row("render_scale", "Render scale", "80 %"),
                row("battery_saver", "Battery saver", "Off"),
                row("low_memory", "Low memory", "Off"),
                row("heat_guard", "Heat guard", "On, battery saver is on"),
                row("fov", "Field of view", "75 deg"),
            ],
            fractions: vec![None, None, Some(0.6), None, None, None, Some((75.0 - 40.0) / 70.0)],
        };
        tabs[PhoneTab::Audio as usize] = TabData {
            rows: vec![
                row("volume", "Volume", "80 %"),
                row("music", "Music", "50 %"),
                row("subtitles", "Subtitles", "Off"),
            ],
            fractions: vec![Some(0.8), Some(0.5), None],
        };
        SettingsData { open: true, tabs }
    }

    #[test]
    fn five_tabs_and_layout_at_720x1600() {
        let size = Vec2::new(720.0, 1600.0);
        let l = SettingsLayout::compute(size, insets(size), 2.0);
        let touch = MIN_TOUCH_DP * 2.0;
        assert_eq!(PhoneTab::ALL.len(), 5);
        assert!(l.safe.inside(&Rect::new(0.0, 0.0, size.x, size.y)));
        assert!(l.close.width() >= touch && l.close.height() >= touch);
        assert!(l.search.width() >= touch && l.search.height() >= touch);
        for (i, r) in l.tabs.iter().enumerate() {
            assert!(r.width() >= touch, "tab {i} narrow: {}", r.width());
            assert!(r.height() >= touch, "tab {i} short: {}", r.height());
            assert!(r.inside(&l.safe));
        }
        assert!(l.viewport.width() > touch * 2.0);
        assert!(l.viewport.height() > l.row_h * 4.0, "settings viewport too short");
        assert!(!l.close.overlaps(&l.tabs[0]));
        assert!(!l.search.overlaps(&l.tabs[0]));
        assert!(l.tabs[4].max.x <= l.safe.max.x);
    }

    #[test]
    fn rows_big_enough_and_none_cut_off() {
        for (size, density) in [(Vec2::new(720.0, 1600.0), 2.0), (Vec2::new(1600.0, 720.0), 2.0)] {
            let l = SettingsLayout::compute(size, insets(size), density);
            let touch = MIN_TOUCH_DP * density;
            assert!(l.row_h >= touch, "row too short at {size:?}");
            let data = sample();
            let tab = &data.tabs[PhoneTab::Graphics as usize];
            let len = tab.rows.len();
            // At the top every visible row is fully inside the viewport and none
            // is cut by the left or right edge.
            for i in 0..len {
                let r = l.row_rect(i, 0.0);
                assert!(r.width() <= l.viewport.width() + 0.01);
                assert!(r.min.x >= l.viewport.min.x - 0.01);
                assert!(r.max.x <= l.viewport.max.x + 0.01);
                if r.min.y >= l.viewport.min.y && r.max.y <= l.viewport.max.y {
                    // Slider track, step buttons and toggle buttons inside row.
                    let track = l.slider_rect(i, 0.0);
                    assert!(track.min.x >= r.min.x && track.max.x <= r.max.x);
                    assert!(track.min.y >= r.min.y && track.max.y <= r.max.y);
                    let (minus, plus) = l.step_rects(i, 0.0);
                    assert!(minus.inside(&r) && plus.inside(&r));
                    assert!(minus.width() >= touch * 0.8 && minus.height() >= l.row_h - l.row_gap - 0.05);
                    assert!(minus.max.x <= plus.min.x);
                    let toggle = l.toggle_rect(i, 0.0);
                    assert!(toggle.inside(&r));
                    assert!(toggle.height() >= l.row_h - l.row_gap - 0.05);
                }
            }
            // Scrolling to the end keeps the last row fully inside the viewport.
            let max = l.max_scroll(len);
            let last = l.row_rect(len - 1, max);
            assert!(last.max.y <= l.viewport.max.y + 0.01);
            assert!(last.min.y >= l.viewport.min.y - 0.01);
            // Rows do not overlap each other.
            for i in 1..len {
                assert!(l.row_rect(i, 0.0).min.y >= l.row_rect(i - 1, 0.0).max.y);
            }
        }
    }

    #[test]
    fn scroll_toggle_slider_and_tabs_by_touch() {
        let size = Vec2::new(720.0, 1600.0);
        let ins = insets(size);
        let l = SettingsLayout::compute(size, ins, 2.0);
        let data = sample();
        let mut ui = TouchSettings::default();
        let tab = &data.tabs[ui.tab as usize];

        // Tap the Battery saver toggle button -> toggle action.
        let idx = tab.rows.iter().position(|r| r.key == "battery_saver").unwrap();
        let toggle = l.toggle_rect(idx, 0.0);
        let a = ui.on_touch(1, TouchPress::Start, toggle.center(), &l, &data);
        assert!(a.is_empty());
        let a = ui.on_touch(1, TouchPress::End, toggle.center(), &l, &data);
        assert_eq!(a, vec![SettingsAction::Step { key: "battery_saver", plus: true }]);

        // Tap a stepper plus and minus.
        let far = tab.rows.iter().position(|r| r.key == "frame_cap").unwrap();
        let (minus, plus) = l.step_rects(far, 0.0);
        let _ = ui.on_touch(2, TouchPress::Start, plus.center(), &l, &data);
        let a = ui.on_touch(2, TouchPress::End, plus.center(), &l, &data);
        assert_eq!(a, vec![SettingsAction::Step { key: "frame_cap", plus: true }]);
        let _ = ui.on_touch(3, TouchPress::Start, minus.center(), &l, &data);
        let a = ui.on_touch(3, TouchPress::End, minus.center(), &l, &data);
        assert_eq!(a, vec![SettingsAction::Step { key: "frame_cap", plus: false }]);

        // Tap a slider at 25% and drag it to 90%.
        let scale = tab.rows.iter().position(|r| r.key == "render_scale").unwrap();
        let track = l.slider_rect(scale, 0.0);
        let p25 = Vec2::new(track.min.x + track.width() * 0.25, track.center().y);
        let a = ui.on_touch(4, TouchPress::Start, p25, &l, &data);
        match a.as_slice() {
            [SettingsAction::Slider { key, fraction }] => {
                assert_eq!(*key, "render_scale");
                assert!((fraction - 0.25).abs() < 0.01);
            }
            other => panic!("unexpected {other:?}"),
        }
        let p90 = Vec2::new(track.min.x + track.width() * 0.90, p25.y);
        let a = ui.on_touch(4, TouchPress::Move, p90, &l, &data);
        match a.as_slice() {
            [SettingsAction::Slider { key, fraction }] => {
                assert_eq!(*key, "render_scale");
                assert!((fraction - 0.90).abs() < 0.01);
            }
            other => panic!("unexpected {other:?}"),
        }
        let _ = ui.on_touch(4, TouchPress::End, p90, &l, &data);

        // Drag on a read-only row scrolls when the list is taller than the viewport.
        let many = SettingsData {
            open: true,
            tabs: std::array::from_fn(|i| {
                if i == PhoneTab::Graphics as usize {
                    TabData {
                        rows: (0..30)
                            .map(|n| row("heat_guard", &format!("Info {n}"), "value"))
                            .collect(),
                        fractions: vec![None; 30],
                    }
                } else {
                    TabData::default()
                }
            }),
        };
        let mut ui = TouchSettings::default();
        let start = Vec2::new(l.viewport.center().x, l.viewport.min.y + l.row_h * 0.5);
        let _ = ui.on_touch(5, TouchPress::Start, start, &l, &many);
        let _ = ui.on_touch(5, TouchPress::Move, start - Vec2::new(0.0, 200.0), &l, &many);
        assert!(ui.scroll > 0.0);
        // Clamps at the top and the end.
        let _ = ui.on_touch(5, TouchPress::Move, start + Vec2::new(0.0, 5000.0), &l, &many);
        assert_eq!(ui.scroll, 0.0);
        let _ = ui.on_touch(5, TouchPress::End, start, &l, &many);
        let _ = ui.on_touch(6, TouchPress::Start, start, &l, &many);
        let _ = ui.on_touch(6, TouchPress::Move, start - Vec2::new(0.0, 9000.0), &l, &many);
        let max = l.max_scroll(30);
        assert!((ui.scroll - max).abs() < 0.01);
        let _ = ui.on_touch(6, TouchPress::End, start, &l, &many);

        // Tabs switch with one tap.
        let tab5 = l.tabs[2].center();
        let a = ui.on_touch(7, TouchPress::Start, tab5, &l, &many);
        assert!(a.contains(&SettingsAction::Tab(PhoneTab::Audio)));
        assert_eq!(ui.tab, PhoneTab::Audio);
        assert_eq!(ui.scroll, 0.0);
    }

    #[test]
    fn search_box_filters_and_uses_phone_keyboard() {
        let size = Vec2::new(720.0, 1600.0);
        let ins = insets(size);
        let l = SettingsLayout::compute(size, ins, 2.0);
        let data = sample();
        let mut ui = TouchSettings::default();
        // Tap the search box -> open keyboard for search.
        let a = ui.on_touch(1, TouchPress::Start, l.search.center(), &l, &data);
        assert_eq!(a, vec![SettingsAction::OpenSearch]);
        assert!(ui.search_focus);
        // Typing filters the rows on the current tab.
        ui.search = "battery_saver".into();
        let tab = &data.tabs[ui.tab as usize];
        let vis = ui.visible_rows(tab);
        assert_eq!(vis.len(), 1);
        assert_eq!(tab.rows[vis[0]].key, "battery_saver");
        ui.search = "fov".into();
        let vis = ui.visible_rows(tab);
        assert!(vis.iter().any(|i| tab.rows[*i].key == "fov"));
        ui.search = "nothing-matches".into();
        assert!(ui.visible_rows(tab).is_empty());
        ui.search.clear();
        assert_eq!(ui.visible_rows(tab).len(), tab.rows.len());
        // Switching tab closes the search keyboard.
        ui.search_focus = true;
        let tab_audio = l.tabs[2].center();
        let a = ui.on_touch(2, TouchPress::Start, tab_audio, &l, &data);
        assert!(a.contains(&SettingsAction::CloseSearch));
        assert!(a.contains(&SettingsAction::Tab(PhoneTab::Audio)));
        assert!(!ui.search_focus);

        // Shared state routes keyboard text and drains actions once.
        reset_shared();
        set_data(sample());
        let acts = handle_touch(1, TouchPress::Start, l.search.center(), size, ins, 2.0);
        assert_eq!(acts, vec![SettingsAction::OpenSearch]);
        let _ = take_actions();
        set_search_text("render".into());
        let acts = take_actions();
        assert_eq!(acts, vec![SettingsAction::SearchChanged("render".into())]);
        assert_eq!(current().1.search, "render");
        search_done();
        assert!(take_actions().contains(&SettingsAction::CloseSearch));
        // Close button queues a Close action.
        let acts = handle_touch(2, TouchPress::Start, l.close.center(), size, ins, 2.0);
        assert_eq!(acts, vec![SettingsAction::Close]);
        reset_shared();
    }
}
