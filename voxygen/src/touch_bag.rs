//! Phone bag overlay (s13): full-screen touch inventory.
//!
//! The layout, hit testing, scroll, drag, split, drop and search rules live
//! here as plain data so they can be tested without a renderer. The overlay in
//! `touch.rs` draws this model and forwards touches to it; `Hud` fills the
//! data (slots and recipes) and turns the actions into the same inventory
//! events the desktop bag uses.

use crate::hud_layout::{Insets, Rect};
use std::sync::Mutex;
use vek::Vec2;

/// Minimum touch target in dp (Android accessibility guideline).
pub const MIN_TOUCH_DP: f32 = 48.0;

/// Hold time that turns a press on a stack into a split (take half).
pub const SPLIT_HOLD_MS: u64 = 550;

/// Movement in dp that turns a press into a drag.
pub const DRAG_SLOP_DP: f32 = 8.0;

/// The eight phone bag tabs, in the order shown on the phone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BagTab {
    Items,
    Craft,
    Gear,
    Recipes,
    Skills,
    Map,
    Mods,
    Setup,
}

impl BagTab {
    pub const ALL: [BagTab; 8] = [
        BagTab::Items,
        BagTab::Craft,
        BagTab::Gear,
        BagTab::Recipes,
        BagTab::Skills,
        BagTab::Map,
        BagTab::Mods,
        BagTab::Setup,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BagTab::Items => "Items",
            BagTab::Craft => "Craft",
            BagTab::Gear => "Gear",
            BagTab::Recipes => "Recipes",
            BagTab::Skills => "Skills",
            BagTab::Map => "Map",
            BagTab::Mods => "Mods",
            BagTab::Setup => "Setup",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    /// Craft and Recipes have the search box and the recipe list.
    pub fn has_search(self) -> bool { matches!(self, BagTab::Craft | BagTab::Recipes) }

    /// Items and Gear show the item slot grid. Other tabs show a list page.
    pub fn has_slots(self) -> bool { matches!(self, BagTab::Items | BagTab::Gear) }
}

/// One stack shown in a bag slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BagSlot {
    /// Short label shown on the slot (item name or id).
    pub label: String,
    /// Stack size; 0 means the slot is empty.
    pub count: u32,
}

impl BagSlot {
    pub fn empty() -> Self {
        Self {
            label: String::new(),
            count: 0,
        }
    }

    pub fn filled(label: impl Into<String>, count: u32) -> Self {
        Self {
            label: label.into(),
            count,
        }
    }

    pub fn is_empty(&self) -> bool { self.count == 0 }
}

/// One row of the Craft/Recipes list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeRow {
    pub name: String,
    pub output: String,
}

/// What the HUD sends to the overlay each frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BagData {
    pub open: bool,
    pub slots: Vec<BagSlot>,
    pub recipes: Vec<RecipeRow>,
}

/// Geometry of the phone bag for one screen size, safe area and tab.
#[derive(Clone, Debug, PartialEq)]
pub struct BagLayout {
    pub size: Vec2<f32>,
    pub safe: Rect,
    pub density: f32,
    /// Clear button in the header.
    pub close: Rect,
    /// Eight tab buttons in two rows of four.
    pub tabs: [Rect; 8],
    /// Search box (Craft and Recipes only).
    pub search: Option<Rect>,
    /// Scrolling list/grid area.
    pub viewport: Rect,
    /// Drop button in the bottom bar.
    pub drop: Rect,
    /// Bottom bar.
    pub bottom: Rect,
    /// Width of the scroll bar column on the right of the viewport.
    pub scrollbar_w: f32,
    pub columns: usize,
    pub slot_size: f32,
    pub slot_gap: f32,
    /// Height of one recipe/list row.
    pub row_h: f32,
    pub touch: f32,
}

impl BagLayout {
    pub fn compute(size: Vec2<f32>, insets: Insets, density: f32, tab: BagTab) -> Self {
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

        // Header: title on the left, big CLOSE button on the right.
        let close = Rect::new(safe.max.x - pad - touch, safe.min.y + pad, safe.max.x - pad, safe.min.y + pad + touch);
        let header_y = safe.min.y + pad;

        // Tabs: two rows of four, each button at least 48 dp tall and wide.
        let tab_area_w = (safe.width() - 2.0 * pad - 3.0 * gap).max(1.0);
        let tab_w = tab_area_w / 4.0;
        let tab_h = touch;
        let tabs_y = header_y + touch + gap;
        let mut tabs = [Rect::new(0.0, 0.0, 0.0, 0.0); 8];
        for (i, r) in tabs.iter_mut().enumerate() {
            let col = (i % 4) as f32;
            let row = (i / 4) as f32;
            let x = safe.min.x + pad + col * (tab_w + gap);
            let y = tabs_y + row * (tab_h + gap);
            *r = Rect::new(x, y, x + tab_w, y + tab_h);
        }
        let mut y = tabs_y + 2.0 * tab_h + gap + gap;

        // Search box under the tabs on Craft and Recipes.
        let search = tab.has_search().then(|| {
            let r = Rect::new(safe.min.x + pad, y, safe.max.x - pad, y + touch);
            y += touch + gap;
            r
        });

        // Bottom bar: big DROP button on the left, hint/selected text right.
        let bottom_h = touch;
        let bottom_y = safe.max.y - pad - bottom_h;
        let drop_w = ((safe.width() - 2.0 * pad) * 0.42).max(touch);
        let drop = Rect::new(safe.min.x + pad, bottom_y, safe.min.x + pad + drop_w, bottom_y + bottom_h);
        let bottom = Rect::new(safe.min.x + pad, bottom_y, safe.max.x - pad, bottom_y + bottom_h);

        // Viewport between the last header row and the bottom bar.
        let scrollbar_w = (8.0 * density).clamp(6.0, 24.0);
        let vp_x0 = safe.min.x + pad;
        let vp_x1 = safe.max.x - pad - scrollbar_w - gap;
        let vp_y0 = y;
        let vp_y1 = (bottom_y - gap).max(vp_y0 + 1.0);
        let viewport = Rect::new(vp_x0, vp_y0, vp_x1.max(vp_x0 + 1.0), vp_y1);

        // Grid: as many columns as fit while keeping slots at least 1.2 touch
        // widths wide, clamped to 4..=10 columns.
        let slot_gap = gap;
        let target = touch * 1.20;
        let cols = (((viewport.width() + slot_gap) / (target + slot_gap)).floor() as usize).clamp(4, 10);
        let slot_size = ((viewport.width() - (cols - 1) as f32 * slot_gap) / cols as f32).max(1.0);
        let row_h = touch;

        Self {
            size: Vec2::new(w, h),
            safe,
            density,
            close,
            tabs,
            search,
            viewport,
            drop,
            bottom,
            scrollbar_w,
            columns: cols,
            slot_size,
            slot_gap,
            row_h,
            touch,
        }
    }

    /// Tab button under `pos`.
    pub fn tab_at(&self, pos: Vec2<f32>) -> Option<BagTab> {
        self.tabs
            .iter()
            .position(|r| r.contains(pos))
            .map(|i| BagTab::ALL[i])
    }

    fn slot_pitch(&self) -> f32 { self.slot_size + self.slot_gap }

    /// Core slot size (without the extra overlap guard in the struct field).
    pub fn slot_cell(&self) -> f32 { self.slot_size }

    pub fn rows(&self, slots: usize) -> usize {
        slots.div_ceil(self.columns.max(1))
    }

    /// Height of the item grid content for `slots` slots.
    pub fn content_height(&self, slots: usize) -> f32 {
        let rows = self.rows(slots);
        if rows == 0 {
            0.0
        } else {
            rows as f32 * self.slot_cell() + (rows.saturating_sub(1)) as f32 * self.slot_gap
        }
    }

    /// Largest useful scroll offset for the item grid.
    pub fn max_scroll(&self, slots: usize) -> f32 {
        (self.content_height(slots) - self.viewport.height()).max(0.0)
    }

    /// Largest useful scroll offset for a recipe list of `len` rows.
    pub fn max_scroll_rows(&self, len: usize) -> f32 {
        (len as f32 * (self.row_h + self.slot_gap) - self.viewport.height()).max(0.0)
    }

    /// Rectangle of slot `idx` in window coordinates, for a scroll offset.
    pub fn slot_rect(&self, idx: usize, scroll: f32) -> Rect {
        let pitch = self.slot_pitch();
        let col = (idx % self.columns.max(1)) as f32;
        let row = (idx / self.columns.max(1)) as f32;
        let x = self.viewport.min.x + col * pitch;
        let y = self.viewport.min.y + row * pitch - scroll;
        Rect::new(x, y, x + self.slot_cell(), y + self.slot_cell())
    }

    /// Slot under `pos` (visible part of the viewport only).
    pub fn slot_at(&self, pos: Vec2<f32>, scroll: f32, slots: usize) -> Option<usize> {
        if !self.viewport.contains(pos) {
            return None;
        }
        let pitch = self.slot_pitch();
        let x = pos.x - self.viewport.min.x;
        let y = pos.y - self.viewport.min.y + scroll;
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let col = (x / pitch) as usize;
        let row = (y / pitch) as usize;
        if col >= self.columns {
            return None;
        }
        if x - col as f32 * pitch > self.slot_cell() || y - row as f32 * pitch > self.slot_cell() {
            return None;
        }
        let idx = row * self.columns + col;
        (idx < slots).then_some(idx)
    }

    /// Rectangle of recipe row `idx`, for a scroll offset.
    pub fn recipe_rect(&self, idx: usize, scroll: f32) -> Rect {
        let pitch = self.row_h + self.slot_gap;
        let y = self.viewport.min.y + idx as f32 * pitch - scroll;
        Rect::new(self.viewport.min.x, y, self.viewport.max.x, y + self.row_h)
    }

    /// Recipe row under `pos`.
    pub fn recipe_at(&self, pos: Vec2<f32>, scroll: f32, len: usize) -> Option<usize> {
        if !self.viewport.contains(pos) {
            return None;
        }
        let pitch = self.row_h + self.slot_gap;
        let y = pos.y - self.viewport.min.y + scroll;
        if y < 0.0 {
            return None;
        }
        let row = (y / pitch) as usize;
        let inside = y - row as f32 * pitch <= self.row_h;
        (inside && row < len).then_some(row)
    }

    /// Thumb of the scroll bar: returns (top, height) in window pixels.
    pub fn scroll_thumb(&self, scroll: f32, max_scroll: f32, content_h: f32) -> (f32, f32) {
        let vp_h = self.viewport.height();
        if content_h <= vp_h || max_scroll <= 0.0 {
            return (self.viewport.min.y, vp_h);
        }
        let thumb_h = (vp_h * vp_h / content_h).clamp(self.touch * 0.5, vp_h);
        let t = (scroll / max_scroll).clamp(0.0, 1.0);
        let top = self.viewport.min.y + t * (vp_h - thumb_h);
        (top, thumb_h)
    }
}

/// A stack held in the hand after a split (half of a stack).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picked {
    pub from: usize,
    pub amount: u32,
    /// True when the picked stack is half of the source stack.
    pub split: bool,
}

/// Touch action produced by the bag overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BagAction {
    Tab(BagTab),
    Close,
    /// Whole stack moved to another slot (move, swap or merge).
    Move { from: usize, to: usize },
    /// Half of the stack moved to another slot.
    Split { from: usize, to: usize },
    /// Drop button: drop a whole stack or half of it.
    Drop { slot: usize, split: bool },
    /// Search box tapped: open the phone keyboard for the search text.
    OpenSearch { tab: BagTab },
    /// Search text changed (from the phone keyboard).
    SearchChanged(String),
    /// Search box closed.
    CloseSearch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPress {
    Start,
    Move,
    End,
    Cancel,
}

#[derive(Clone, Debug)]
struct Press {
    id: u64,
    start: Vec2<f32>,
    last: Vec2<f32>,
    started_ms: u64,
    /// Slot under the press, or None when the gesture started on empty space
    /// (scroll) or outside the grid.
    slot: Option<usize>,
    /// The picked stack at the destination when the press started.
    placing: bool,
    moved: bool,
    scroll_start: f32,
    /// True while the finger is in a long-press split.
    split_now: bool,
}

/// Pure bag UI state. Tests drive `on_touch` with synthetic positions.
#[derive(Clone, Debug)]
pub struct TouchBag {
    pub tab: BagTab,
    pub scroll: f32,
    pub search: String,
    pub search_focus: bool,
    pub selected: Option<usize>,
    pub picked: Option<Picked>,
    /// Slot highlighted as the drag target while a stack is dragged.
    pub drag_target: Option<usize>,
    /// Recipe row selected in the Craft/Recipes list.
    pub selected_recipe: Option<usize>,
    press: Option<Press>,
}

impl Default for TouchBag {
    fn default() -> Self {
        Self {
            tab: BagTab::Items,
            scroll: 0.0,
            search: String::new(),
            search_focus: false,
            selected: None,
            picked: None,
            drag_target: None,
            selected_recipe: None,
            press: None,
        }
    }
}

impl TouchBag {
    pub fn reset(&mut self) {
        let search_focus = self.search_focus;
        *self = Self {
            search_focus,
            ..Self::default()
        };
    }

    /// Words of the search query, lower case.
    pub fn search_words(&self) -> Vec<String> {
        self.search.split_whitespace().map(|w| w.to_lowercase()).collect()
    }

    /// Indices of the recipes that match the current search text.
    pub fn visible_recipes(&self, data: &BagData) -> Vec<usize> {
        let words = self.search_words();
        data.recipes
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                let name = r.name.to_lowercase();
                let output = r.output.to_lowercase();
                words.iter().all(|w| name.contains(w) || output.contains(w))
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn max_scroll(&self, layout: &BagLayout, data: &BagData) -> f32 {
        if matches!(self.tab, BagTab::Craft | BagTab::Recipes) {
            let len = self.visible_recipes(data).len();
            layout.max_scroll_rows(len)
        } else if self.tab.has_slots() {
            layout.max_scroll(data.slots.len())
        } else {
            layout.max_scroll_rows(self.list_len(self.tab))
        }
    }

    /// Number of rows on the non-grid tabs.
    pub fn list_len(&self, tab: BagTab) -> usize {
        match tab {
            BagTab::Skills => 6,
            BagTab::Map => 1,
            BagTab::Mods => 2,
            BagTab::Setup => 4,
            _ => 0,
        }
    }

    pub fn set_scroll(&mut self, scroll: f32, layout: &BagLayout, data: &BagData) {
        self.scroll = scroll.clamp(0.0, self.max_scroll(layout, data));
    }

    /// Change the search text (from the phone keyboard) and restart the list.
    pub fn set_search(&mut self, text: String) -> BagAction {
        self.search = text;
        self.scroll = 0.0;
        self.selected_recipe = None;
        BagAction::SearchChanged(self.search.clone())
    }

    /// Keyboard closed on Done or Back.
    pub fn search_done(&mut self) -> BagAction {
        self.search_focus = false;
        BagAction::CloseSearch
    }

    /// One raw touch event. Returns the actions caused by it.
    pub fn on_touch(
        &mut self,
        id: u64,
        phase: TouchPress,
        pos: Vec2<f32>,
        now_ms: u64,
        layout: &BagLayout,
        data: &BagData,
    ) -> Vec<BagAction> {
        let mut actions = Vec::new();
        let slop = DRAG_SLOP_DP * layout.density;
        match phase {
            TouchPress::Start => {
                // Header buttons first.
                if layout.close.contains(pos) {
                    self.press = None;
                    self.drag_target = None;
                    actions.push(BagAction::Close);
                    return actions;
                }
                if layout.drop.contains(pos) {
                    self.press = None;
                    if let Some(p) = self.picked.take() {
                        self.selected = None;
                        actions.push(BagAction::Drop {
                            slot: p.from,
                            split: p.split,
                        });
                    } else if let Some(slot) = self.selected.take() {
                        actions.push(BagAction::Drop { slot, split: false });
                    }
                    return actions;
                }
                if let Some(tab) = layout.tab_at(pos) {
                    self.press = None;
                    self.drag_target = None;
                    if self.tab != tab {
                        self.tab = tab;
                        self.scroll = 0.0;
                        self.selected = None;
                        self.picked = None;
                        self.selected_recipe = None;
                        if self.search_focus {
                            self.search_focus = false;
                            actions.push(BagAction::CloseSearch);
                        }
                        actions.push(BagAction::Tab(tab));
                    }
                    return actions;
                }
                if let Some(search) = layout.search
                    && search.contains(pos)
                {
                    self.press = None;
                    self.search_focus = true;
                    actions.push(BagAction::OpenSearch { tab: self.tab });
                    return actions;
                }

                // Content area.
                if self.tab.has_slots() {
                    if let Some(slot) = layout.slot_at(pos, self.scroll, data.slots.len()) {
                        let placing = self.picked.is_some();
                        let has_stack = data.slots.get(slot).is_some_and(|s| !s.is_empty());
                        if placing || has_stack {
                            self.press = Some(Press {
                                id,
                                start: pos,
                                last: pos,
                                started_ms: now_ms,
                                slot: Some(slot),
                                placing,
                                moved: false,
                                scroll_start: self.scroll,
                                split_now: false,
                            });
                            return actions;
                        }
                    }
                    // Empty space or empty slot: one-finger drag scrolls.
                    self.press = Some(Press {
                        id,
                        start: pos,
                        last: pos,
                        started_ms: now_ms,
                        slot: None,
                        placing: false,
                        moved: false,
                        scroll_start: self.scroll,
                        split_now: false,
                    });
                    return actions;
                }

                // Recipe and list tabs: tap a row to select, drag to scroll.
                if matches!(self.tab, BagTab::Craft | BagTab::Recipes) {
                    let visible = self.visible_recipes(data);
                    if let Some(row) = layout.recipe_at(pos, self.scroll, visible.len()) {
                        self.selected_recipe = Some(visible[row]);
                    }
                }
                self.press = Some(Press {
                    id,
                    start: pos,
                    last: pos,
                    started_ms: now_ms,
                    slot: None,
                    placing: false,
                    moved: false,
                    scroll_start: self.scroll,
                    split_now: false,
                });
            },
            TouchPress::Move => {
                let Some(press) = self.press.as_mut() else {
                    return actions;
                };
                if press.id != id {
                    return actions;
                }
                press.last = pos;
                let dist = (pos - press.start).magnitude();
                if dist > slop {
                    press.moved = true;
                }
                match press.slot {
                    Some(from) => {
                        self.drag_target = layout
                            .slot_at(pos, self.scroll, data.slots.len())
                            .filter(|to| *to != from);
                        // Long press on a stack (held still or over a target)
                        // turns the drag into a split.
                        if !press.placing
                            && now_ms.saturating_sub(press.started_ms) >= SPLIT_HOLD_MS
                            && data.slots.get(from).is_some_and(|s| s.count >= 2)
                        {
                            press.split_now = true;
                        }
                    },
                    None => {
                        let dy = press.start.y - pos.y;
                        self.scroll = (press.scroll_start + dy)
                            .clamp(0.0, self.max_scroll(layout, data));
                    },
                }
            },
            TouchPress::End | TouchPress::Cancel => {
                let Some(press) = self.press.take() else {
                    return actions;
                };
                self.drag_target = None;
                if press.id != id {
                    return actions;
                }
                if phase == TouchPress::Cancel {
                    return actions;
                }
                match press.slot {
                    Some(from) => {
                        let held = now_ms.saturating_sub(press.started_ms);
                        if press.placing {
                            // Put a picked half onto a slot.
                            if let Some(p) = self.picked.clone() {
                                if let Some(to) = layout.slot_at(pos, self.scroll, data.slots.len()) {
                                    if to != p.from {
                                        if p.split {
                                            actions.push(BagAction::Split { from: p.from, to });
                                        } else {
                                            actions.push(BagAction::Move { from: p.from, to });
                                        }
                                        self.picked = None;
                                        self.selected = None;
                                    }
                                }
                            }
                        } else if press.moved {
                            if let Some(to) = layout.slot_at(pos, self.scroll, data.slots.len())
                                && to != from
                            {
                                counter_actions(&mut actions, from, to, press.split_now || held >= SPLIT_HOLD_MS);
                                self.selected = None;
                            }
                        } else if held >= SPLIT_HOLD_MS && data.slots.get(from).is_some_and(|s| s.count >= 2) {
                            // Long press: take half of the stack into the hand.
                            let count = data.slots[from].count;
                            let half = count - count / 2;
                            self.picked = Some(Picked {
                                from,
                                amount: half,
                                split: true,
                            });
                            self.selected = Some(from);
                        } else {
                            // Tap: select the stack or put a picked stack here.
                            if let Some(p) = self.picked.clone() {
                                if from != p.from {
                                    if p.split {
                                        actions.push(BagAction::Split { from: p.from, to: from });
                                    } else {
                                        actions.push(BagAction::Move { from: p.from, to: from });
                                    }
                                    self.picked = None;
                                    self.selected = None;
                                }
                            } else if self.selected == Some(from) {
                                self.selected = None;
                            } else {
                                self.selected = Some(from);
                            }
                        }
                    },
                    None => {},
                }
            },
        }
        actions
    }
}

fn counter_actions(actions: &mut Vec<BagAction>, from: usize, to: usize, split: bool) {
    if split {
        actions.push(BagAction::Split { from, to });
    } else {
        actions.push(BagAction::Move { from, to });
    }
}

/// Shared phone bag state: what the HUD sends in, and what the overlay draws.
#[derive(Debug, Default)]
struct SharedBag {
    data: BagData,
    ui: TouchBag,
    actions: Vec<BagAction>,
}

static SHARED: Mutex<Option<SharedBag>> = Mutex::new(None);

fn with_shared<R>(f: impl FnOnce(&mut SharedBag) -> R) -> R {
    let mut guard = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    let shared = guard.get_or_insert_with(SharedBag::default);
    f(shared)
}

/// Called by the HUD each frame while the bag is open.
pub fn set_data(data: BagData) {
    with_shared(|s| {
        if data.open && !s.data.open {
            s.ui.reset();
        }
        s.data = data;
    });
}

/// Open or close the phone bag from the HUD.
pub fn set_open(open: bool) {
    with_shared(|s| {
        if open && !s.data.open {
            s.ui.reset();
        }
        s.data.open = open;
    });
}

pub fn is_open() -> bool { with_shared(|s| s.data.open) }

/// Tab the phone bag is showing now (the HUD only builds recipe rows for
/// Craft and Recipes to keep other frames cheap).
pub fn active_tab() -> BagTab { with_shared(|s| s.ui.tab) }

pub fn current() -> (BagData, TouchBag) {
    with_shared(|s| (s.data.clone(), s.ui.clone()))
}

/// Handle one touch on the phone bag. Returns true when the bag took it.
pub fn handle_touch(
    id: u64,
    phase: TouchPress,
    pos: Vec2<f32>,
    now_ms: u64,
    size: Vec2<f32>,
    insets: Insets,
    density: f32,
) -> Vec<BagAction> {
    with_shared(|s| {
        if !s.data.open {
            return Vec::new();
        }
        let layout = BagLayout::compute(size, insets, density, s.ui.tab);
        let actions = s.ui.on_touch(id, phase, pos, now_ms, &layout, &s.data);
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
            s.ui.selected_recipe = None;
            s.actions.push(BagAction::SearchChanged(s.ui.search.clone()));
        }
    });
}

/// Keyboard closed on Done or Back.
pub fn search_done() {
    with_shared(|s| {
        if s.ui.search_focus {
            s.ui.search_focus = false;
            s.actions.push(BagAction::CloseSearch);
        }
    });
}

/// Actions produced by the overlay since the last call (drained by the HUD).
pub fn take_actions() -> Vec<BagAction> {
    with_shared(|s| std::mem::take(&mut s.actions))
}

/// Clear the shared state (tests and leaving the world).
pub fn reset_shared() {
    with_shared(|s| {
        *s = SharedBag::default();
    });
}

#[cfg(test)]
mod s13_tests {
    use super::*;

    fn insets_for(size: Vec2<f32>) -> Insets {
        if size.x < size.y {
            Insets::new(0.0, 24.0, 0.0, 24.0)
        } else {
            Insets::new(40.0, 0.0, 40.0, 16.0)
        }
    }

    fn both_sizes() -> [(Vec2<f32>, f32); 2] {
        [(Vec2::new(720.0, 1600.0), 2.0), (Vec2::new(1600.0, 720.0), 2.0)]
    }

    fn sample_data() -> BagData {
        BagData {
            open: true,
            slots: (0..60)
                .map(|i| {
                    if i % 3 == 0 {
                        BagSlot::empty()
                    } else {
                        BagSlot::filled(format!("ITEM{i}"), (i % 7 + 1) as u32)
                    }
                })
                .collect(),
            recipes: vec![
                RecipeRow { name: "Iron Sword".into(), output: "iron_sword".into() },
                RecipeRow { name: "Health Potion".into(), output: "potion".into() },
                RecipeRow { name: "Iron Pickaxe".into(), output: "iron_pickaxe".into() },
                RecipeRow { name: "Bread".into(), output: "bread".into() },
            ],
        }
    }

    #[test]
    fn eight_tabs_in_phone_order() {
        let labels: Vec<&str> = BagTab::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(labels, ["Items", "Craft", "Gear", "Recipes", "Skills", "Map", "Mods", "Setup"]);
        assert_eq!(BagTab::ALL.len(), 8);
        assert!(BagTab::Craft.has_search() && BagTab::Recipes.has_search());
        for tab in BagTab::ALL {
            if !matches!(tab, BagTab::Craft | BagTab::Recipes) {
                assert!(!tab.has_search(), "{tab:?}");
            }
        }
    }

    #[test]
    fn geometry_fits_720x1600_and_1600x720() {
        for (size, density) in both_sizes() {
            let insets = insets_for(size);
            for tab in BagTab::ALL {
                let l = BagLayout::compute(size, insets, density, tab);
                let touch = MIN_TOUCH_DP * density;
                assert!(l.safe.inside(&Rect::new(0.0, 0.0, size.x, size.y)));
                assert!(l.close.width() >= touch && l.close.height() >= touch);
                assert!(l.close.inside(&l.safe));
                assert!(l.drop.width() >= touch && l.drop.height() >= touch);
                assert!(l.drop.inside(&l.safe));
                assert!(l.bottom.inside(&l.safe));
                assert!(!l.close.overlaps(&l.bottom));
                // Every tab is big enough to tap and inside the safe area.
                for (i, r) in l.tabs.iter().enumerate() {
                    assert!(r.width() >= touch * 0.99, "tab {i} narrow at {size:?}: {}", r.width());
                    assert!(r.height() >= touch, "tab {i} low at {size:?}");
                    assert!(r.inside(&l.safe), "tab {i} outside safe at {size:?}");
                    assert!(r.width() > 0.0 && r.height() > 0.0);
                    for (j, o) in l.tabs.iter().enumerate().skip(i + 1) {
                        assert!(!r.overlaps(o), "tabs {i}/{j} overlap at {size:?}");
                    }
                    assert!(!r.overlaps(&l.close));
                }
                assert_eq!(l.search.is_some(), tab.has_search(), "{tab:?}");
                if let Some(s) = l.search {
                    assert!(s.height() >= touch);
                    assert!(s.width() >= touch * 4.0);
                    assert!(s.inside(&l.safe));
                    for r in l.tabs {
                        assert!(!s.overlaps(&r));
                    }
                    assert!(!s.overlaps(&l.drop));
                }
                // Viewport is below the tabs/search and above the bottom bar.
                assert!(l.viewport.height() >= touch * 1.5, "viewport too short at {size:?}: {}", l.viewport.height());
                assert!(l.viewport.width() > touch * 3.0);
                assert!(l.viewport.inside(&l.safe));
                for r in l.tabs {
                    assert!(!l.viewport.overlaps(&r));
                }
                if let Some(s) = l.search {
                    assert!(!l.viewport.overlaps(&s));
                }
                assert!(!l.viewport.overlaps(&l.drop));
                // Slots are thumb sized and fit the viewport width.
                assert!(l.columns >= 4 && l.columns <= 10);
                assert!(l.slot_cell() >= touch, "slots too small at {size:?}: {}", l.slot_cell());
                let last_col = l.slot_rect(l.columns - 1, 0.0);
                assert!(last_col.max.x <= l.viewport.max.x + 0.01, "{size:?} grid overflows");
                assert!(l.slot_rect(0, 0.0).min.x >= l.viewport.min.x - 0.01);
            }
        }
    }

    #[test]
    fn slot_hit_test_and_scroll_both_orientations() {
        let data = sample_data();
        for (size, density) in both_sizes() {
            let insets = insets_for(size);
            let l = BagLayout::compute(size, insets, density, BagTab::Items);
            // Every visible slot centre hits that slot at scroll 0.
            for idx in 0..l.columns * 2 {
                let r = l.slot_rect(idx, 0.0);
                let c = r.center();
                if l.viewport.contains(c) {
                    assert_eq!(l.slot_at(c, 0.0, data.slots.len()), Some(idx));
                }
            }
            let max = l.max_scroll(data.slots.len());
            assert!(max > 0.0, "grid must scroll at {size:?}");
            let mut ui = TouchBag::default();
            ui.set_scroll(max + 500.0, &l, &data);
            assert_eq!(ui.scroll, max);
            // After scrolling to the end the last slot is reachable and hits.
            let last = data.slots.len() - 1;
            let r = l.slot_rect(last, max);
            assert!(l.viewport.contains(r.center()));
            assert_eq!(l.slot_at(r.center(), max, data.slots.len()), Some(last));
            // A drag on empty viewport space scrolls the grid.
            let empty_data = BagData {
                open: true,
                slots: vec![BagSlot::empty(); 60],
                recipes: vec![],
            };
            let mut ui = TouchBag::default();
            let empty = l.viewport.center();
            let _ = ui.on_touch(1, TouchPress::Start, empty, 0, &l, &empty_data);
            let _ = ui.on_touch(1, TouchPress::Move, empty - Vec2::new(0.0, 120.0), 50, &l, &empty_data);
            assert!(ui.scroll > 0.0, "drag scroll at {size:?}");
            let _ = ui.on_touch(1, TouchPress::End, empty - Vec2::new(0.0, 120.0), 60, &l, &empty_data);
            // Scrolling clamps at both ends.
            let _ = ui.on_touch(2, TouchPress::Start, empty, 100, &l, &empty_data);
            let _ = ui.on_touch(2, TouchPress::Move, empty + Vec2::new(0.0, 5000.0), 150, &l, &empty_data);
            assert_eq!(ui.scroll, 0.0);
        }
    }

    #[test]
    fn tap_selects_and_drag_moves_between_slots() {
        for (size, density) in both_sizes() {
            let data = sample_data();
            let insets = insets_for(size);
            let l = BagLayout::compute(size, insets, density, BagTab::Items);
            let mut ui = TouchBag::default();
            let from = 1usize;
            let to = 2usize; // different stack
            let a = l.slot_rect(from, 0.0).center();
            let b = l.slot_rect(to, 0.0).center();
            // Tap selects the stack.
            let acts = ui.on_touch(1, TouchPress::Start, a, 0, &l, &data);
            assert!(acts.is_empty());
            let acts = ui.on_touch(1, TouchPress::End, a, 40, &l, &data);
            assert!(acts.is_empty());
            assert_eq!(ui.selected, Some(from));
            // Drag from slot to another slot emits a Move (swap or place).
            let acts = ui.on_touch(2, TouchPress::Start, a, 100, &l, &data);
            assert!(acts.is_empty());
            let acts = ui.on_touch(2, TouchPress::Move, (a + b) * 0.5, 130, &l, &data);
            assert!(acts.is_empty());
            let acts = ui.on_touch(2, TouchPress::End, b, 180, &l, &data);
            assert_eq!(acts, vec![BagAction::Move { from, to }]);
            // Drag to an empty slot as well.
            let empty = 0usize;
            let e = l.slot_rect(empty, 0.0).center();
            let _ = ui.on_touch(3, TouchPress::Start, a, 200, &l, &data);
            let _ = ui.on_touch(3, TouchPress::Move, e, 230, &l, &data);
            let acts = ui.on_touch(3, TouchPress::End, e, 260, &l, &data);
            assert_eq!(acts, vec![BagAction::Move { from, to: empty }]);
        }
    }

    #[test]
    fn long_press_splits_half_then_tap_places_it() {
        let data = sample_data();
        let (size, density) = both_sizes()[0];
        let l = BagLayout::compute(size, insets_for(size), density, BagTab::Items);
        let mut ui = TouchBag::default();
        // Slot 2 has count (2 % 7 + 1) = 3 -> half rounds up to 2.
        let from = 2usize;
        let to = 4usize;
        let a = l.slot_rect(from, 0.0).center();
        let b = l.slot_rect(to, 0.0).center();
        let _ = ui.on_touch(1, TouchPress::Start, a, 0, &l, &data);
        let _ = ui.on_touch(1, TouchPress::Move, a, 100, &l, &data);
        let acts = ui.on_touch(1, TouchPress::End, a, SPLIT_HOLD_MS + 50, &l, &data);
        assert!(acts.is_empty());
        let p = ui.picked.clone().expect("half stack picked");
        assert_eq!(p.from, from);
        assert_eq!(p.amount, 2, "odd stack rounds up");
        assert!(p.split);
        assert_eq!(ui.selected, Some(from));
        // Next tap on another slot places the half there.
        let _ = ui.on_touch(2, TouchPress::Start, b, 1000, &l, &data);
        let acts = ui.on_touch(2, TouchPress::End, b, 1040, &l, &data);
        assert_eq!(acts, vec![BagAction::Split { from, to }]);
        assert!(ui.picked.is_none());
        assert!(ui.selected.is_none());
    }

    #[test]
    fn drag_and_hold_splits_on_release_target() {
        let data = sample_data();
        let (size, density) = both_sizes()[1];
        let l = BagLayout::compute(size, insets_for(size), density, BagTab::Items);
        let mut ui = TouchBag::default();
        let from = 5usize;
        let to = 7usize;
        let a = l.slot_rect(from, 0.0).center();
        let b = l.slot_rect(to, 0.0).center();
        let _ = ui.on_touch(1, TouchPress::Start, a, 0, &l, &data);
        let _ = ui.on_touch(1, TouchPress::Move, b, SPLIT_HOLD_MS + 30, &l, &data);
        assert_eq!(ui.drag_target, Some(to));
        let acts = ui.on_touch(1, TouchPress::End, b, SPLIT_HOLD_MS + 80, &l, &data);
        assert_eq!(acts, vec![BagAction::Split { from, to }]);
        // A quick drag is a whole-stack move, not a split.
        let _ = ui.on_touch(2, TouchPress::Start, a, 2000, &l, &data);
        let _ = ui.on_touch(2, TouchPress::Move, b, 2030, &l, &data);
        let acts = ui.on_touch(2, TouchPress::End, b, 2070, &l, &data);
        assert_eq!(acts, vec![BagAction::Move { from, to }]);
    }

    #[test]
    fn drop_button_drops_selected_stack_or_picked_half() {
        let data = sample_data();
        let (size, density) = both_sizes()[0];
        let l = BagLayout::compute(size, insets_for(size), density, BagTab::Items);
        let mut ui = TouchBag::default();
        let slot = 2usize;
        let p = l.slot_rect(slot, 0.0).center();
        // Select the stack, then tap DROP.
        let _ = ui.on_touch(1, TouchPress::Start, p, 0, &l, &data);
        let _ = ui.on_touch(1, TouchPress::End, p, 40, &l, &data);
        assert_eq!(ui.selected, Some(slot));
        let d = l.drop.center();
        let acts = ui.on_touch(2, TouchPress::Start, d, 100, &l, &data);
        assert_eq!(acts, vec![BagAction::Drop { slot, split: false }]);
        assert!(ui.on_touch(2, TouchPress::End, d, 140, &l, &data).is_empty());
        assert!(ui.selected.is_none());
        // Long press takes half; DROP drops that half.
        let _ = ui.on_touch(3, TouchPress::Start, p, 200, &l, &data);
        let _ = ui.on_touch(3, TouchPress::Move, p, 230, &l, &data);
        let _ = ui.on_touch(3, TouchPress::End, p, 200 + SPLIT_HOLD_MS + 10, &l, &data);
        assert!(ui.picked.is_some());
        let acts = ui.on_touch(4, TouchPress::Start, d, 1000, &l, &data);
        assert_eq!(acts, vec![BagAction::Drop { slot, split: true }]);
        assert!(ui.on_touch(4, TouchPress::End, d, 1040, &l, &data).is_empty());
        assert!(ui.picked.is_none());
    }

    #[test]
    fn craft_and_recipes_have_search_box_that_opens_and_filters() {
        let data = sample_data();
        for (size, density) in both_sizes() {
            let l = BagLayout::compute(size, insets_for(size), density, BagTab::Items);
            let mut ui = TouchBag::default();
            // Tap the Recipes tab.
            let recipes_tab = l.tabs[BagTab::Recipes.index()].center();
            let acts = ui.on_touch(1, TouchPress::Start, recipes_tab, 0, &l, &data);
            assert_eq!(acts, vec![BagAction::Tab(BagTab::Recipes)]);
            assert!(ui.on_touch(1, TouchPress::End, recipes_tab, 30, &l, &data).is_empty());
            assert_eq!(ui.tab, BagTab::Recipes);
            let l2 = BagLayout::compute(size, insets_for(size), density, ui.tab);
            let search = l2.search.expect("Recipes has a search box");
            let acts = ui.on_touch(2, TouchPress::Start, search.center(), 100, &l2, &data);
            assert_eq!(acts, vec![BagAction::OpenSearch { tab: BagTab::Recipes }]);
            assert!(ui.on_touch(2, TouchPress::End, search.center(), 130, &l2, &data).is_empty());
            assert!(ui.search_focus);
            assert_eq!(ui.visible_recipes(&data), vec![0, 1, 2, 3]);
            let _ = ui.set_search("iron".into());
            assert_eq!(ui.visible_recipes(&data), vec![0, 2]);
            let _ = ui.set_search("iron sword".into());
            assert_eq!(ui.visible_recipes(&data), vec![0]);
            let _ = ui.set_search("nothing".into());
            assert!(ui.visible_recipes(&data).is_empty());
            assert_eq!(ui.search_done(), BagAction::CloseSearch);
            assert!(!ui.search_focus);
            // Switch to Craft: its search box works too and tab switching
            // closes an open search keyboard.
            ui.search_focus = true;
            let craft_tab = l.tabs[BagTab::Craft.index()].center();
            let acts = ui.on_touch(3, TouchPress::Start, craft_tab, 400, &l, &data);
            assert_eq!(acts, vec![BagAction::CloseSearch, BagAction::Tab(BagTab::Craft)]);
            assert!(ui.on_touch(3, TouchPress::End, craft_tab, 430, &l, &data).is_empty());
            let l3 = BagLayout::compute(size, insets_for(size), density, ui.tab);
            assert!(l3.search.is_some(), "Craft has a search box");
            // Search box is not shown on tabs other than Craft/Recipes.
            for tab in [BagTab::Items, BagTab::Gear, BagTab::Skills, BagTab::Map, BagTab::Mods, BagTab::Setup] {
                let lt = BagLayout::compute(size, insets_for(size), density, tab);
                assert!(lt.search.is_none(), "{tab:?}");
            }
        }
    }

    #[test]
    fn recipe_list_scrolls_and_rows_hit_at_both_sizes() {
        let mut data = sample_data();
        data.recipes = (0..30)
            .map(|i| RecipeRow { name: format!("Recipe {i}"), output: format!("item_{i}") })
            .collect();
        for (size, density) in both_sizes() {
            let l = BagLayout::compute(size, insets_for(size), density, BagTab::Recipes);
            let max = l.max_scroll_rows(data.recipes.len());
            assert!(max > 0.0, "recipe list must scroll at {size:?}");
            let mut ui = TouchBag::default();
            ui.tab = BagTab::Recipes;
            // Scroll with a drag inside the list.
            let p = l.recipe_rect(0, 0.0).center();
            let _ = ui.on_touch(1, TouchPress::Start, p, 0, &l, &data);
            let _ = ui.on_touch(1, TouchPress::Move, p - Vec2::new(0.0, 100.0), 40, &l, &data);
            let _ = ui.on_touch(1, TouchPress::End, p - Vec2::new(0.0, 100.0), 60, &l, &data);
            assert!(ui.scroll > 0.0);
            ui.set_scroll(max, &l, &data);
            let last = data.recipes.len() - 1;
            let r = l.recipe_rect(last, ui.scroll);
            assert!(l.viewport.contains(r.center()));
            assert_eq!(l.recipe_at(r.center(), ui.scroll, data.recipes.len()), Some(last));
            // Tap a recipe row selects it.
            let r = l.recipe_rect(last, ui.scroll).center();
            let _ = ui.on_touch(2, TouchPress::Start, r, 200, &l, &data);
            let _ = ui.on_touch(2, TouchPress::End, r, 230, &l, &data);
            assert_eq!(ui.selected_recipe, Some(last));
        }
    }

    #[test]
    fn close_button_and_shared_state_flow() {
        reset_shared();
        set_data(sample_data());
        assert!(is_open());
        let (size, density) = both_sizes()[0];
        let l = BagLayout::compute(size, insets_for(size), density, BagTab::Items);
        let actions = handle_touch(7, TouchPress::Start, l.close.center(), 0, size, insets_for(size), density);
        assert_eq!(actions, vec![BagAction::Close]);
        let drained = take_actions();
        assert_eq!(drained, vec![BagAction::Close]);
        assert!(take_actions().is_empty());
        // Search text from the phone keyboard lands in shared state.
        set_data(BagData { open: true, ..sample_data() });
        let (_, ui) = current();
        assert_eq!(ui.tab, BagTab::Items);
        set_search_text("iron".into());
        let acts = take_actions();
        assert_eq!(acts, vec![BagAction::SearchChanged("iron".into())]);
        let (_, ui) = current();
        assert_eq!(ui.search, "iron");
        set_open(false);
        assert!(!is_open());
        reset_shared();
    }
}
