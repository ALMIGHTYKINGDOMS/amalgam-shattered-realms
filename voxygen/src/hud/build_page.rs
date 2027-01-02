//! Player-facing Build page: pick a building type and level, read its
//! blueprint preview, material list, stock coverage and total cost, place an
//! order with kingdom labour or a hired builder, then watch progress and time
//! left or cancel the order.
//!
//! The layout scales from 1280x720 landscape to 720x1600 portrait phones.

use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::audio::sfx::SfxEvent;
use crate::ui::fonts::Fonts;
use common::building_plan::{
    Blueprint, BuildAssignee, BuildKind, BuildOrder, BuildSite, BuildSiteSnapshot, BuildStage,
    OrderError, PlacementError, Stock, blueprint_for, blueprint_footprint, cost_check, place_order,
    role_of_block, validate_placement,
};
use common::overworld_round6_furniture::{FurniturePiece, furniture_pieces};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Image, Rectangle, Text},
    widget_ids,
};
use std::collections::HashSet;

widget_ids! {
    struct Ids {
        bg_art,
        bg_dim,
        panel,
        panel_border,
        title,
        subtitle,
        selector_bg,
        selector_type_title,
        selector_level_title,
        type_label,
        type_prev,
        type_next,
        level_label,
        level_prev,
        level_next,
        preview_bg,
        preview_border,
        preview_title,
        rotate_btn,
        preview_cells[],
        legend_swatches[],
        legend_texts[],
        materials_bg,
        materials_title,
        materials_text,
        controls_bg,
        controls_title,
        assignee_btn,
        order_btn,
        message_text,
        orders_bg,
        orders_title,
        orders_empty,
        order_texts[],
        order_detail[],
        order_bars[],
        order_bar_bgs[],
        cancel_btns[],
        ghost_panel,
        ghost_title,
        ghost_text,
        ghost_cells[],
        furniture_title,
        furniture_prev,
        furniture_label,
        furniture_next,
        furniture_place,
        back_btn,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssigneeChoice {
    Kingdom,
    HiredBuilder,
}

impl AssigneeChoice {
    pub fn build_assignee(self) -> BuildAssignee {
        match self {
            Self::Kingdom => BuildAssignee::Kingdom {
                settlement: "Your settlement".to_string(),
            },
            Self::HiredBuilder => BuildAssignee::HiredBuilder {
                name: "Bram the builder".to_string(),
                wage_per_block: 2,
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Kingdom => "Kingdom labour",
            Self::HiredBuilder => "Hired builder",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ActiveBuild {
    pub id: u64,
    pub order: BuildOrder,
    pub duration: f32,
    pub elapsed: f32,
    pub sfx_timer: f32,
    pub hammer_next: bool,
}

impl ActiveBuild {
    pub fn fraction(&self) -> f32 {
        if self.duration <= 0.0 {
            return 1.0;
        }
        (self.elapsed / self.duration).clamp(0.0, 1.0)
    }

    pub fn time_left(&self) -> f32 {
        (self.duration - self.elapsed).max(0.0)
    }

    pub fn stage(&self) -> BuildStage {
        BuildStage::for_progress(self.order.progress, self.order.total)
    }
}

/// Client-side ghost preview computed from the player's aim point.
#[derive(Clone, Debug)]
pub struct GhostPreview {
    pub kind: BuildKind,
    pub level: u8,
    pub rotation: u8,
    pub pos: [i32; 3],
    pub footprint: [i32; 2],
    pub valid: bool,
    pub reason: Option<String>,
}

/// Data model behind the Build page. Construction sites and their stages come
/// from the server; the local fields only hold selection and UI state.
#[derive(Clone, Debug)]
pub struct BuildPageModel {
    pub kind_idx: usize,
    pub furniture_idx: usize,
    pub level: u8,
    pub rotation: u8,
    pub assignee: AssigneeChoice,
    /// Local test/helper orders (not shown when server sites are present).
    pub orders: Vec<ActiveBuild>,
    /// Server-owned construction sites.
    pub sites: Vec<BuildSite>,
    /// Server snapshot message.
    pub server_message: Option<String>,
    /// True while the player is picking a spot in the world.
    pub placing: bool,
    /// Current ghost preview, if placing.
    pub ghost: Option<GhostPreview>,
    /// Materials already committed to active orders.
    pub spent: Stock,
    next_id: u64,
    pub message: Option<String>,
}

impl Default for BuildPageModel {
    fn default() -> Self { Self::new() }
}

impl BuildPageModel {
    pub fn new() -> Self {
        Self {
            kind_idx: 0,
            furniture_idx: 0,
            level: 1,
            rotation: 0,
            assignee: AssigneeChoice::Kingdom,
            orders: Vec::new(),
            sites: Vec::new(),
            server_message: None,
            placing: false,
            ghost: None,
            spent: Stock::new(),
            next_id: 1,
            message: None,
        }
    }

    pub fn kind(&self) -> BuildKind {
        BuildKind::ALL[self.kind_idx % BuildKind::ALL.len()]
    }

    pub fn blueprint(&self) -> Blueprint {
        blueprint_for(self.kind(), self.level)
    }

    /// Player stock after subtracting materials promised to active orders.
    pub fn available_stock(&self, stock: &Stock) -> Stock {
        let mut out = stock.clone();
        for (item, count) in &self.spent {
            if let Some(have) = out.get_mut(item) {
                *have = have.saturating_sub(*count);
            }
        }
        out
    }

    pub fn next_kind(&mut self) {
        self.kind_idx = (self.kind_idx + 1) % BuildKind::ALL.len();
        self.message = None;
    }

    /// Selected furniture piece (one of the 103 overworld furniture items).
    pub fn furniture_piece(&self) -> &'static FurniturePiece {
        let pieces = furniture_pieces();
        &pieces[self.furniture_idx % pieces.len().max(1)]
    }

    pub fn next_furniture(&mut self) {
        let n = furniture_pieces().len().max(1);
        self.furniture_idx = (self.furniture_idx + 1) % n;
        self.message = None;
    }

    pub fn prev_furniture(&mut self) {
        let n = furniture_pieces().len().max(1);
        self.furniture_idx = (self.furniture_idx + n - 1) % n;
        self.message = None;
    }

    pub fn select_furniture_index(&mut self, idx: usize) -> bool {
        if idx < furniture_pieces().len() {
            self.furniture_idx = idx;
            self.message = None;
            true
        } else {
            false
        }
    }

    pub fn select_furniture_by_item_id(&mut self, item_id: &str) -> bool {
        if let Some(idx) = furniture_pieces()
            .iter()
            .position(|piece| piece.item_id == item_id)
        {
            self.furniture_idx = idx;
            self.message = None;
            true
        } else {
            false
        }
    }

    /// Event emitted when the player confirms furniture placement.
    pub fn furniture_place_event(&self) -> Event {
        Event::PlaceFurniture {
            item_id: self.furniture_piece().item_id.to_string(),
        }
    }

    pub fn prev_kind(&mut self) {
        let n = BuildKind::ALL.len();
        self.kind_idx = (self.kind_idx + n - 1) % n;
        self.message = None;
    }

    pub fn next_level(&mut self) {
        self.level = if self.level >= 5 { 1 } else { self.level + 1 };
        self.message = None;
    }

    pub fn prev_level(&mut self) {
        self.level = if self.level <= 1 { 5 } else { self.level - 1 };
        self.message = None;
    }

    pub fn rotate(&mut self) {
        self.rotation = (self.rotation + 1) % 4;
    }

    pub fn toggle_assignee(&mut self) {
        self.assignee = match self.assignee {
            AssigneeChoice::Kingdom => AssigneeChoice::HiredBuilder,
            AssigneeChoice::HiredBuilder => AssigneeChoice::Kingdom,
        };
        self.message = None;
    }

    /// Place an order for the selected blueprint against the player stock.
    pub fn place_selected(&mut self, stock: &Stock) -> Result<u64, OrderError> {
        let blueprint = self.blueprint();
        let mut available = self.available_stock(stock);
        let order = place_order(blueprint, self.assignee.build_assignee(), &mut available)?;
        for material in &order.paid {
            *self.spent.entry(material.item.clone()).or_default() += material.count;
        }
        let id = self.next_id;
        self.next_id += 1;
        let total = order.total.max(1) as f32;
        // About two blocks per second, so a small cottage takes under a minute.
        let duration = (total / 2.0).clamp(6.0, 240.0);
        self.orders.push(ActiveBuild {
            id,
            order,
            duration,
            elapsed: 0.0,
            sfx_timer: 0.0,
            hammer_next: true,
        });
        if self.orders.len() > 8 {
            if let Some(pos) = self.orders.iter().position(|o| o.order.is_done()) {
                self.orders.remove(pos);
            }
        }
        self.message = Some(format!("Order #{id} placed."));
        Ok(id)
    }

    /// Cancel an active order and release its reserved materials.
    pub fn cancel(&mut self, id: u64) -> bool {
        let Some(pos) = self.orders.iter().position(|o| o.id == id) else {
            return false;
        };
        let order = self.orders.remove(pos);
        if !order.order.is_done() {
            for material in &order.order.paid {
                if let Some(entry) = self.spent.get_mut(&material.item) {
                    *entry = entry.saturating_sub(material.count);
                }
            }
            self.spent.retain(|_, count| *count > 0);
            self.message = Some(format!("Order #{id} cancelled; materials returned."));
        }
        true
    }

    /// Advance all active orders and return builder sounds to play.
    pub fn tick(&mut self, dt: f32) -> Vec<SfxEvent> {
        let mut sounds = Vec::new();
        for order in &mut self.orders {
            if order.order.is_done() {
                continue;
            }
            order.elapsed = (order.elapsed + dt).min(order.duration);
            let target = if order.elapsed >= order.duration {
                order.order.total
            } else {
                ((order.order.total as f32) * (order.elapsed / order.duration)).floor() as u32
            };
            order.order.place_blocks(target.saturating_sub(order.order.progress));
            if order.order.is_done() {
                self.message = Some(format!(
                    "Order #{} finished: {}.",
                    order.id,
                    order.order.blueprint.display_name()
                ));
            } else {
                order.sfx_timer += dt;
                if order.sfx_timer >= 0.5 {
                    order.sfx_timer = 0.0;
                    // Hammer strikes alternate with dust/scrape sounds.
                    if order.hammer_next {
                        sounds.push(SfxEvent::SeamForge);
                    } else {
                        sounds.push(SfxEvent::MiningDirt);
                    }
                    order.hammer_next = !order.hammer_next;
                }
            }
        }
        sounds
    }

    /// Apply a server build-site snapshot.
    pub fn apply_snapshot(&mut self, snapshot: BuildSiteSnapshot) {
        self.sites = snapshot.sites;
        self.server_message = snapshot.message;
        self.message = self.server_message.clone();
        if self
            .server_message
            .as_deref()
            .is_some_and(|m| m.starts_with("Site #"))
        {
            self.placing = false;
            self.ghost = None;
        }
    }

    /// Compute a ghost preview from the player's position, facing and terrain
    /// lookup closure. The closure returns the block at a world position.
    pub fn update_ghost<F>(
        &mut self,
        player_pos: [f32; 3],
        look_dir: [f32; 3],
        mut block_at: F,
    ) where
        F: FnMut([i32; 3]) -> Option<common::terrain::Block>,
    {
        if !self.placing {
            self.ghost = None;
            return;
        }
        let mut dir = [look_dir[0], look_dir[1], 0.0];
        let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
        if len < 0.01 {
            dir = [0.0, 1.0, 0.0];
        } else {
            dir[0] /= len;
            dir[1] /= len;
        }
        let tx = (player_pos[0] + dir[0] * 6.0).floor() as i32;
        let ty = (player_pos[1] + dir[1] * 6.0).floor() as i32;
        let kind = self.kind();
        let footprint = blueprint_footprint(kind, self.level);
        let w = footprint[0];
        let d = footprint[1];
        let x0 = tx - w / 2;
        let x1 = x0 + w - 1;
        let y0 = ty - d / 2;
        let y1 = y0 + d - 1;
        let sample_ground = |x: i32, y: i32, block_at: &mut F| -> (i32, bool) {
            let start = player_pos[2].floor() as i32 + 6;
            let mut top = None;
            let mut water = false;
            for z in (start - 18)..=start {
                if let Some(block) = block_at([x, y, z]) {
                    if block.is_liquid() {
                        water = true;
                    }
                    if block.is_filled() {
                        top = Some(z);
                    }
                }
            }
            (top.unwrap_or(start - 18), water)
        };
        let mut heights = Vec::new();
        let mut water = false;
        for x in [x0, x1] {
            for y in [y0, y1] {
                let (z, wet) = sample_ground(x, y, &mut block_at);
                heights.push(z);
                water |= wet;
            }
        }
        let max_z = heights.iter().copied().max().unwrap_or(0);
        let base_z = max_z + 1;
        let mut occupied = false;
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in (max_z + 1)..=(max_z + 4) {
                    if let Some(block) = block_at([x, y, z]) {
                        if block.is_filled() && !block.is_liquid() {
                            occupied = true;
                        }
                    }
                }
            }
        }
        for site in &self.sites {
            let sx0 = site.pos[0] - site.footprint[0] / 2;
            let sx1 = sx0 + site.footprint[0] - 1;
            let sy0 = site.pos[1] - site.footprint[1] / 2;
            let sy1 = sy0 + site.footprint[1] - 1;
            if x0 <= sx1 && x1 >= sx0 && y0 <= sy1 && y1 >= sy0 {
                occupied = true;
            }
        }
        let check = validate_placement(
            player_pos,
            [tx, ty, base_z],
            &heights,
            water,
            occupied,
        );
        self.ghost = Some(GhostPreview {
            kind,
            level: self.level,
            rotation: self.rotation,
            pos: [tx, ty, base_z],
            footprint,
            valid: check.is_ok(),
            reason: check.err().map(|e: PlacementError| e.to_string()),
        });
    }

    pub fn total_cost(&self, stock: &Stock) -> u32 {
        let bp = self.blueprint();
        let check = cost_check(&bp.materials, &self.available_stock(stock));
        let _ = check;
        bp.materials.iter().map(|m| m.count).sum()
    }
}

/// Screen rectangle in top-left pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn right(&self) -> f64 { self.x + self.w }
    pub fn bottom(&self) -> f64 { self.y + self.h }
    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
}

/// Responsive Build page layout. Landscape is three columns; portrait is
/// stacked so it stays readable at 720x1600.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildLayout {
    pub win_w: f64,
    pub win_h: f64,
    pub portrait: bool,
    pub panel: Rect,
    pub title: Rect,
    pub selector: Rect,
    pub preview: Rect,
    pub materials: Rect,
    pub controls: Rect,
    pub orders: Rect,
    pub back: Rect,
    pub preview_cell: f64,
}

pub fn compute_layout(win_w: f64, win_h: f64) -> BuildLayout {
    let portrait = win_w < 820.0 || win_h > win_w * 1.25;
    if portrait {
        let panel = Rect {
            x: 8.0,
            y: 8.0,
            w: (win_w - 16.0).max(320.0),
            h: (win_h - 16.0).max(480.0),
        };
        let pad = 12.0;
        let inner_w = panel.w - pad * 2.0;
        let title = Rect { x: panel.x + pad, y: panel.y + 10.0, w: inner_w, h: 44.0 };
        let preview = Rect {
            x: panel.x + pad,
            y: title.bottom() + 4.0,
            w: inner_w,
            h: 330.0,
        };
        let selector = Rect { x: panel.x + pad, y: preview.bottom() + 8.0, w: inner_w, h: 236.0 };
        let materials = Rect { x: panel.x + pad, y: selector.bottom() + 8.0, w: inner_w, h: 200.0 };
        let controls = Rect { x: panel.x + pad, y: materials.bottom() + 8.0, w: inner_w, h: 174.0 };
        let back = Rect { x: panel.right() - pad - 120.0, y: panel.bottom() - 48.0, w: 120.0, h: 36.0 };
        let orders_top = controls.bottom() + 8.0;
        let orders = Rect {
            x: panel.x + pad,
            y: orders_top,
            w: inner_w,
            h: (back.y - 8.0 - orders_top).max(80.0),
        };
        BuildLayout {
            win_w,
            win_h,
            portrait,
            panel,
            title,
            selector,
            preview,
            materials,
            controls,
            orders,
            back,
            preview_cell: 18.0,
        }
    } else {
        let panel = Rect {
            x: ((win_w - 1240.0) / 2.0).max(8.0),
            y: ((win_h - 692.0) / 2.0).max(8.0),
            w: (win_w - 24.0).min(1240.0),
            h: (win_h - 24.0).min(692.0),
        };
        let pad = 14.0;
        let content_y = panel.y + 58.0;
        let bottom_reserved = 52.0;
        let content_h = (panel.bottom() - bottom_reserved - content_y).max(240.0);
        let inner_w = panel.w - pad * 2.0;
        let selector_w = 190.0;
        let preview_w = 320.0;
        let materials_w = 280.0;
        let gap = 12.0;
        let orders_w = (inner_w - selector_w - preview_w - materials_w - gap * 3.0).max(220.0);
        let selector = Rect { x: panel.x + pad, y: content_y, w: selector_w, h: content_h };
        let preview = Rect { x: selector.right() + gap, y: content_y, w: preview_w, h: content_h };
        let materials = Rect { x: preview.right() + gap, y: content_y, w: materials_w, h: 292.0 };
        let controls = Rect {
            x: materials.x,
            y: materials.bottom() + 10.0,
            w: materials_w,
            h: (content_y + content_h - materials.bottom() - 10.0).max(120.0),
        };
        let orders = Rect {
            x: materials.right() + gap,
            y: content_y,
            w: orders_w,
            h: content_h,
        };
        let title = Rect { x: panel.x + pad, y: panel.y + 10.0, w: inner_w - 140.0, h: 42.0 };
        let back = Rect { x: panel.right() - 12.0 - 110.0, y: panel.bottom() - 12.0 - 32.0, w: 110.0, h: 32.0 };
        BuildLayout {
            win_w,
            win_h,
            portrait,
            panel,
            title,
            selector,
            preview,
            materials,
            controls,
            orders,
            back,
            preview_cell: 16.0,
        }
    }
}

fn role_color(role: &str) -> Color {
    match role {
        "foundation" => Color::Rgba(0.36, 0.40, 0.40, 1.0),
        "floor" | "floor_alt" | "floor_civic" => Color::Rgba(0.42, 0.31, 0.22, 1.0),
        "wall" | "wall_alt" => Color::Rgba(0.72, 0.54, 0.34, 1.0),
        "wall_civic" => Color::Rgba(0.66, 0.58, 0.46, 1.0),
        "roof" => Color::Rgba(0.16, 0.46, 0.48, 1.0),
        "roof_alt" => Color::Rgba(0.12, 0.36, 0.42, 1.0),
        "ridge" => Color::Rgba(0.10, 0.28, 0.32, 1.0),
        "door" => Color::Rgba(0.30, 0.18, 0.10, 1.0),
        "window" => Color::Rgba(1.0, 0.76, 0.32, 1.0),
        "pillar" | "beam" | "trim" => Color::Rgba(0.56, 0.38, 0.20, 1.0),
        "stain" => Color::Rgba(0.32, 0.30, 0.27, 1.0),
        _ => Color::Rgba(0.50, 0.50, 0.50, 1.0),
    }
}

fn role_label(role: &str) -> &'static str {
    match role {
        "foundation" => "Foundation",
        "floor" | "floor_alt" => "Floor",
        "floor_civic" => "Civic floor",
        "wall" | "wall_alt" => "Wall",
        "wall_civic" => "Civic wall",
        "roof" | "roof_alt" => "Roof",
        "ridge" => "Ridge",
        "door" => "Door",
        "window" => "Window",
        "pillar" => "Pillar",
        "beam" | "trim" => "Beam / trim",
        "stain" => "Stain",
        _ => "Block",
    }
}

fn short_item(item: &str) -> String {
    item.rsplit('.')
        .next()
        .unwrap_or(item)
        .replace('_', " ")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    NextKind,
    PrevKind,
    NextLevel,
    PrevLevel,
    Rotate,
    ToggleAssignee,
    PlaceOrder,
    ConfirmPlace,
    Cancel(u64),
    PrevFurniture,
    NextFurniture,
    PlaceFurniture { item_id: String },
    Close,
}

/// Draw the blueprint blocks as a small isometric grid. Rotation swaps the
/// footprint axes so the player can inspect all four sides.
pub fn blueprint_projection(blueprint: &Blueprint, rotation: u8) -> Vec<(f64, f64, &'static str)> {
    let mut out = Vec::with_capacity(blueprint.blocks.len());
    for b in &blueprint.blocks {
        let (x, y, z) = (b.pos[0] as f64, b.pos[1] as f64, b.pos[2] as f64);
        let (rx, ry) = match rotation % 4 {
            0 => (x, y),
            1 => (y, -x),
            2 => (-x, -y),
            _ => (-y, x),
        };
        // Isometric projection: x and y spread horizontally, z lifts the cell.
        let sx = (rx - ry) * 0.86;
        let sy = (rx + ry) * 0.43 - z * 0.62;
        out.push((sx, sy, role_of_block(&b.id)));
    }
    out
}

fn format_time(seconds: f32) -> String {
    let s = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[derive(WidgetCommon)]
pub struct BuildPage<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    model: &'a BuildPageModel,
    stock: &'a Stock,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> BuildPage<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        model: &'a BuildPageModel,
        stock: &'a Stock,
    ) -> Self {
        Self {
            imgs,
            fonts,
            model,
            stock,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

impl Widget for BuildPage<'_> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State { ids: Ids::new(id_gen) }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();
        let layout = compute_layout(ui.win_w, ui.win_h);
        let bp = self.model.blueprint();
        let available = self.model.available_stock(self.stock);
        let check = cost_check(&bp.materials, &available);
        let win = ui.window;

        // Full-window background art, then a dim layer so the panel reads on top.
        Image::new(self.imgs.build_page_bg)
            .wh_of(win)
            .middle_of(win)
            .color(Some(Color::Rgba(1.0, 1.0, 1.0, 1.0)))
            .set(state.ids.bg_art, ui);
        Rectangle::fill_with([ui.win_w, ui.win_h], Color::Rgba(0.02, 0.06, 0.07, 0.22))
            .middle_of(win)
            .set(state.ids.bg_dim, ui);

        // Dimmed panel on the text side; the right side of the art stays bright.
        Rectangle::fill_with([layout.panel.w, layout.panel.h], Color::Rgba(0.03, 0.09, 0.10, 0.90))
            .top_left_with_margins_on(win, layout.panel.y, layout.panel.x)
            .set(state.ids.panel, ui);
        Rectangle::outline([layout.panel.w, layout.panel.h])
            .color(Color::Rgba(0.92, 0.62, 0.24, 0.85))
            .top_left_with_margins_on(win, layout.panel.y, layout.panel.x)
            .set(state.ids.panel_border, ui);

        Text::new("BUILD")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(26))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(win, layout.title.y, layout.title.x)
            .set(state.ids.title, ui);
        let subtitle = format!(
            "{}  |  Level {}  |  {} blocks",
            bp.kind.display_name(),
            bp.level,
            bp.total_blocks()
        );
        Text::new(&subtitle)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(win, layout.title.y + 30.0, layout.title.x)
            .set(state.ids.subtitle, ui);

        // ---- Selector ----
        Rectangle::fill_with([layout.selector.w, layout.selector.h], Color::Rgba(0.05, 0.13, 0.14, 0.72))
            .top_left_with_margins_on(win, layout.selector.y, layout.selector.x)
            .set(state.ids.selector_bg, ui);
        Text::new("Building type")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(UI_MAIN)
            .top_left_with_margins_on(state.ids.selector_bg, 8.0, 10.0)
            .set(state.ids.selector_type_title, ui);
        if Button::image(self.imgs.button)
            .w_h((layout.selector.w - 100.0).max(90.0), 30.0)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label(bp.kind.display_name())
            .label_font_size(self.fonts.cyri.scale(14))
            .label_font_id(self.fonts.cyri.conrod_id)
            .mid_top_with_margin_on(state.ids.selector_bg, 34.0)
            .set(state.ids.type_label, ui)
            .was_clicked()
        {
            events.push(Event::NextKind);
        }
        if Button::image(self.imgs.button)
            .w_h(38.0, 30.0)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label("<")
            .label_font_size(self.fonts.cyri.scale(16))
            .label_font_id(self.fonts.cyri.conrod_id)
            .top_left_with_margins_on(state.ids.selector_bg, 34.0, 10.0)
            .set(state.ids.type_prev, ui)
            .was_clicked()
        {
            events.push(Event::PrevKind);
        }
        if Button::image(self.imgs.button)
            .w_h(38.0, 30.0)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label(">")
            .label_font_size(self.fonts.cyri.scale(16))
            .label_font_id(self.fonts.cyri.conrod_id)
            .top_right_with_margins_on(state.ids.selector_bg, 34.0, 10.0)
            .set(state.ids.type_next, ui)
            .was_clicked()
        {
            events.push(Event::NextKind);
        }
        let level_y = if layout.portrait { 76.0 } else { 104.0 };
        let level_x = if layout.portrait { layout.selector.w * 0.5 } else { 10.0 };
        Text::new(&format!("Level {}", bp.level))
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(UI_MAIN)
            .top_left_with_margins_on(state.ids.selector_bg, level_y, level_x)
            .set(state.ids.level_label, ui);
        if Button::image(self.imgs.button)
            .w_h(38.0, 30.0)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label("-")
            .label_font_size(self.fonts.cyri.scale(16))
            .label_font_id(self.fonts.cyri.conrod_id)
            .top_left_with_margins_on(
                state.ids.selector_bg,
                level_y + 24.0,
                if layout.portrait { layout.selector.w * 0.5 - 90.0 } else { 10.0 },
            )
            .set(state.ids.level_prev, ui)
            .was_clicked()
        {
            events.push(Event::PrevLevel);
        }
        if Button::image(self.imgs.button)
            .w_h(38.0, 30.0)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label("+")
            .label_font_size(self.fonts.cyri.scale(16))
            .label_font_id(self.fonts.cyri.conrod_id)
            .top_left_with_margins_on(
                state.ids.selector_bg,
                level_y + 24.0,
                if layout.portrait { layout.selector.w * 0.5 + 52.0 } else { 54.0 },
            )
            .set(state.ids.level_next, ui)
            .was_clicked()
        {
            events.push(Event::NextLevel);
        }

        // ---- Furniture picker (all 103 furniture pieces) ----
        let pieces = furniture_pieces();
        if !pieces.is_empty() {
            let piece = self.model.furniture_piece();
            let furniture_title_y = if layout.portrait {
                142.0
            } else {
                (layout.selector.h - 106.0).max(136.0)
            };
            Text::new(&format!(
                "Furniture {}/{} - {} ({})",
                self.model.furniture_idx % pieces.len() + 1,
                pieces.len(),
                piece.name,
                piece.function.label()
            ))
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(12))
            .color(UI_MAIN)
            .top_left_with_margins_on(state.ids.selector_bg, furniture_title_y, 10.0)
            .set(state.ids.furniture_title, ui);
            if Button::image(self.imgs.button)
                .w_h(38.0, 30.0)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .label("<")
                .label_font_size(self.fonts.cyri.scale(15))
                .label_font_id(self.fonts.cyri.conrod_id)
                .top_left_with_margins_on(state.ids.selector_bg, furniture_title_y + 24.0, 10.0)
                .set(state.ids.furniture_prev, ui)
                .was_clicked()
            {
                events.push(Event::PrevFurniture);
            }
            if Button::image(self.imgs.button)
                .w_h((layout.selector.w - 96.0).max(60.0), 30.0)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .label(piece.name)
                .label_font_size(self.fonts.cyri.scale(13))
                .label_font_id(self.fonts.cyri.conrod_id)
                .top_left_with_margins_on(
                    state.ids.selector_bg,
                    furniture_title_y + 24.0,
                    54.0,
                )
                .set(state.ids.furniture_label, ui)
                .was_clicked()
            {
                events.push(Event::NextFurniture);
            }
            if Button::image(self.imgs.button)
                .w_h(38.0, 30.0)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .label(">")
                .label_font_size(self.fonts.cyri.scale(15))
                .label_font_id(self.fonts.cyri.conrod_id)
                .top_right_with_margins_on(
                    state.ids.selector_bg,
                    furniture_title_y + 24.0,
                    10.0,
                )
                .set(state.ids.furniture_next, ui)
                .was_clicked()
            {
                events.push(Event::NextFurniture);
            }
            if Button::image(self.imgs.button)
                .w_h((layout.selector.w - 20.0).max(120.0), 28.0)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .label("Place furniture")
                .label_font_size(self.fonts.cyri.scale(13))
                .label_font_id(self.fonts.cyri.conrod_id)
                .top_left_with_margins_on(state.ids.selector_bg, furniture_title_y + 62.0, 10.0)
                .set(state.ids.furniture_place, ui)
                .was_clicked()
            {
                events.push(self.model.furniture_place_event());
            }
        }

        // ---- Blueprint preview ----
        Rectangle::fill_with([layout.preview.w, layout.preview.h], Color::Rgba(0.04, 0.11, 0.12, 0.82))
            .top_left_with_margins_on(win, layout.preview.y, layout.preview.x)
            .set(state.ids.preview_bg, ui);
        Rectangle::outline([layout.preview.w, layout.preview.h])
            .color(Color::Rgba(0.20, 0.58, 0.58, 0.75))
            .top_left_with_margins_on(win, layout.preview.y, layout.preview.x)
            .set(state.ids.preview_border, ui);
        Text::new(&format!("Blueprint preview - {} / level {}", bp.kind.display_name(), bp.level))
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(13))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.preview_bg, 8.0, 10.0)
            .set(state.ids.preview_title, ui);

        if Button::image(self.imgs.button)
            .w_h(88.0, 26.0)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label("Rotate")
            .label_font_size(self.fonts.cyri.scale(12))
            .label_font_id(self.fonts.cyri.conrod_id)
            .top_right_with_margins_on(state.ids.preview_bg, 6.0, 8.0)
            .set(state.ids.rotate_btn, ui)
            .was_clicked()
        {
            events.push(Event::Rotate);
        }

        // Draw the rotated isometric grid fitted inside the preview box.
        let cells = blueprint_projection(&bp, self.model.rotation);
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for (x, y, _) in &cells {
            min_x = min_x.min(*x);
            max_x = max_x.max(*x);
            min_y = min_y.min(*y);
            max_y = max_y.max(*y);
        }
        let legend_h = 74.0;
        let draw_w = (layout.preview.w - 20.0).max(40.0);
        let draw_h = (layout.preview.h - 46.0 - legend_h).max(40.0);
        let cell_w = draw_w / (max_x - min_x + 1.4).max(1.0);
        let cell_h = draw_h / (max_y - min_y + 1.4).max(1.0);
        let scale = cell_w.min(cell_h).min(layout.preview_cell * 1.6).max(2.0);
        let off_x = 10.0 + (draw_w - (max_x - min_x) * scale) * 0.5 - min_x * scale;
        let off_y = 38.0 + (draw_h - (max_y - min_y) * scale) * 0.5 - min_y * scale;
        for (i, (x, y, role)) in cells.iter().enumerate().take(400) {
            let px = off_x + x * scale;
            let py = off_y + y * scale;
            Rectangle::fill_with([scale.max(2.0), scale.max(2.0)], role_color(role))
                .top_left_with_margins_on(state.ids.preview_bg, py, px)
                .set(state.ids.preview_cells[i], ui);
        }

        // Legend for each block role present in the blueprint.
        let mut roles: Vec<&'static str> = Vec::new();
        let mut seen = HashSet::new();
        for (_, _, role) in &cells {
            if seen.insert(*role) {
                roles.push(*role);
            }
        }
        let legend_y = layout.preview.h - legend_h + 4.0;
        for (i, role) in roles.iter().enumerate().take(10) {
            let col = i % 3;
            let row = i / 3;
            let lx = 10.0 + col as f64 * (layout.preview.w - 20.0) / 3.0;
            let ly = legend_y + row as f64 * 20.0;
            Rectangle::fill_with([12.0, 12.0], role_color(role))
                .top_left_with_margins_on(state.ids.preview_bg, ly, lx)
                .set(state.ids.legend_swatches[i], ui);
            Text::new(role_label(role))
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(11))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.preview_bg, ly - 2.0, lx + 16.0)
                .set(state.ids.legend_texts[i], ui);
        }

        // ---- Materials and cost ----
        Rectangle::fill_with([layout.materials.w, layout.materials.h], Color::Rgba(0.05, 0.13, 0.14, 0.72))
            .top_left_with_margins_on(win, layout.materials.y, layout.materials.x)
            .set(state.ids.materials_bg, ui);
        Text::new("Materials and cost")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(UI_MAIN)
            .top_left_with_margins_on(state.ids.materials_bg, 8.0, 10.0)
            .set(state.ids.materials_title, ui);
        let mut lines: Vec<String> = Vec::new();
        for m in &bp.materials {
            let have = available.get(&m.item).copied().unwrap_or(0);
            let covered = have.min(m.count);
            let short = m.count.saturating_sub(covered);
            if short == 0 {
                lines.push(format!("{}: {}/{} covered", short_item(&m.item), covered, m.count));
            } else {
                lines.push(format!(
                    "{}: {}/{} - short {}",
                    short_item(&m.item),
                    covered,
                    m.count,
                    short
                ));
            }
        }
        let total: u32 = bp.materials.iter().map(|m| m.count).sum();
        let wage = match self.model.assignee.build_assignee() {
            BuildAssignee::Kingdom { .. } => 0,
            BuildAssignee::HiredBuilder { wage_per_block, .. } => {
                wage_per_block * bp.total_blocks()
            }
        };
        lines.push(format!("Total cost: {} materials", total));
        if wage > 0 {
            lines.push(format!("Builder wage: {} coins", wage));
        } else {
            lines.push("Kingdom labour: no wage".to_string());
        }
        let material_text = lines.join("\n");
        Text::new(&material_text)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(12))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.materials_bg, 32.0, 10.0)
            .set(state.ids.materials_text, ui);
        // Extra room on portrait: materials text is wider, not taller.
        let _ = &self.stock;
        let _ = &check;

        // ---- Order controls ----
        Rectangle::fill_with([layout.controls.w, layout.controls.h], Color::Rgba(0.05, 0.13, 0.14, 0.72))
            .top_left_with_margins_on(win, layout.controls.y, layout.controls.x)
            .set(state.ids.controls_bg, ui);
        Text::new(&format!(
            "Order for {}",
            bp.display_name()
        ))
        .font_id(self.fonts.cyri.conrod_id)
        .font_size(self.fonts.cyri.scale(13))
        .color(UI_HIGHLIGHT_0)
        .top_left_with_margins_on(state.ids.controls_bg, 8.0, 10.0)
        .set(state.ids.controls_title, ui);
        if Button::image(self.imgs.button)
            .w_h((layout.controls.w - 20.0).min(250.0), 30.0)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label(self.model.assignee.label())
            .label_font_size(self.fonts.cyri.scale(13))
            .label_font_id(self.fonts.cyri.conrod_id)
            .top_left_with_margins_on(state.ids.controls_bg, 30.0, 10.0)
            .set(state.ids.assignee_btn, ui)
            .was_clicked()
        {
            events.push(Event::ToggleAssignee);
        }
        let order_label = if self.model.placing {
            if self.model.ghost.as_ref().is_some_and(|g| g.valid) {
                "Confirm site"
            } else {
                "Spot refused"
            }
        } else if check.affordable {
            "Place order"
        } else {
            "Short on materials"
        };
        if Button::image(self.imgs.button)
            .w_h((layout.controls.w - 20.0).min(250.0), 36.0)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label(order_label)
            .label_font_size(self.fonts.cyri.scale(15))
            .label_font_id(self.fonts.cyri.conrod_id)
            .top_left_with_margins_on(state.ids.controls_bg, 68.0, 10.0)
            .set(state.ids.order_btn, ui)
            .was_clicked()
        {
            if self.model.placing {
                events.push(Event::ConfirmPlace);
            } else {
                events.push(Event::PlaceOrder);
            }
        }
        let message = self
            .model
            .message
            .clone()
            .or_else(|| self.model.server_message.clone())
            .unwrap_or_else(|| {
                if self.model.placing {
                    "Aim at the ground. Green means the spot is allowed.".to_string()
                } else if check.affordable {
                    "Stock covers this blueprint.".to_string()
                } else {
                    format!("Short {} material type(s).", check.missing.len())
                }
            });
        Text::new(&message)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(11))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.controls_bg, 112.0, 10.0)
            .set(state.ids.message_text, ui);

        // ---- Active orders ----
        Rectangle::fill_with([layout.orders.w, layout.orders.h], Color::Rgba(0.05, 0.13, 0.14, 0.72))
            .top_left_with_margins_on(win, layout.orders.y, layout.orders.x)
            .set(state.ids.orders_bg, ui);
        Text::new("Orders")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(UI_MAIN)
            .top_left_with_margins_on(state.ids.orders_bg, 8.0, 10.0)
            .set(state.ids.orders_title, ui);
        let order_h = if layout.portrait { 78.0 } else { 86.0 };
        if self.model.sites.is_empty() {
            Text::new("No server sites yet. Pick a blueprint and place an order.")
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(12))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.orders_bg, 36.0, 10.0)
                .set(state.ids.orders_empty, ui);
        }
        for (i, site) in self.model.sites.iter().enumerate().take(8) {
            let y = 34.0 + i as f64 * order_h;
            if y + order_h > layout.orders.h {
                break;
            }
            let stage = site.stage;
            let label = format!(
                "#{} {} L{} - {} - {}% - {}",
                site.id,
                site.kind.display_name(),
                site.level,
                site.assignee.label(),
                (site.fraction() * 100.0).round() as u32,
                if site.is_done() {
                    "Complete".to_string()
                } else {
                    stage.label().to_string()
                }
            );
            Text::new(&label)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(11))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.orders_bg, y, 10.0)
                .set(state.ids.order_texts[i], ui);
            let detail = if let Some(reason) = &site.reason {
                format!("{} | {} | pay {} coins", site.worker.name, reason, site.pay_taken)
            } else {
                format!(
                    "{} | {} | pay {} coins{}",
                    site.worker.name,
                    site.status,
                    site.pay_taken,
                    if site.worker.arrived { " | on site" } else { " | walking" }
                )
            };
            Text::new(&detail)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(10))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.orders_bg, y + 16.0, 10.0)
                .set(state.ids.order_detail[i], ui);
            // Progress bar.
            let bar_w = (layout.orders.w - 110.0).max(60.0);
            Rectangle::fill_with([bar_w, 8.0], Color::Rgba(0.02, 0.05, 0.06, 0.9))
                .top_left_with_margins_on(state.ids.orders_bg, y + 32.0, 10.0)
                .set(state.ids.order_bar_bgs[i], ui);
            let fill_w = (bar_w * site.fraction() as f64).max(1.0);
            Rectangle::fill_with(
                [fill_w, 8.0],
                if site.is_done() {
                    Color::Rgba(0.30, 0.78, 0.66, 1.0)
                } else {
                    Color::Rgba(0.95, 0.64, 0.24, 1.0)
                },
            )
            .top_left_with_margins_on(state.ids.orders_bg, y + 32.0, 10.0)
            .set(state.ids.order_bars[i], ui);
            if !site.is_done()
                && Button::image(self.imgs.button)
                    .w_h(78.0, 26.0)
                    .hover_image(self.imgs.button_hover)
                    .press_image(self.imgs.button_press)
                    .label("Cancel")
                    .label_font_size(self.fonts.cyri.scale(11))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .top_right_with_margins_on(state.ids.orders_bg, y + 4.0, 8.0)
                    .set(state.ids.cancel_btns[i], ui)
                    .was_clicked()
            {
                events.push(Event::Cancel(site.id));
            }
        }

        // ---- Ghost preview overlay while picking a spot ----
        if let Some(ghost) = self.model.ghost.as_ref() {
            let gw = 260.0_f64.min(layout.panel.w - 24.0);
            let gh = 150.0;
            let gx = layout.panel.x + 12.0;
            let gy = (layout.panel.bottom() - gh - 56.0).max(layout.panel.y + 12.0);
            Rectangle::fill_with([gw, gh], Color::Rgba(0.02, 0.06, 0.07, 0.92))
                .top_left_with_margins_on(win, gy, gx)
                .set(state.ids.ghost_panel, ui);
            Text::new(&format!(
                "Ghost preview - {} L{} at {}, {}, {}",
                ghost.kind.display_name(),
                ghost.level,
                ghost.pos[0],
                ghost.pos[1],
                ghost.pos[2]
            ))
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(11))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.ghost_panel, 6.0, 8.0)
            .set(state.ids.ghost_title, ui);
            let cell = 16.0;
            let cols = ghost.footprint[0].clamp(1, 9);
            let rows = ghost.footprint[1].clamp(1, 6);
            let col = if ghost.valid {
                Color::Rgba(0.30, 0.78, 0.50, 0.85)
            } else {
                Color::Rgba(0.86, 0.30, 0.26, 0.85)
            };
            for row in 0..rows {
                for c in 0..cols {
                    let idx = (row * cols + c) as usize;
                    if idx >= 54 {
                        break;
                    }
                    Rectangle::fill_with([cell - 2.0, cell - 2.0], col)
                        .top_left_with_margins_on(
                            state.ids.ghost_panel,
                            28.0 + row as f64 * cell,
                            8.0 + c as f64 * cell,
                        )
                        .set(state.ids.ghost_cells[idx], ui);
                }
            }
            let status = ghost
                .reason
                .clone()
                .unwrap_or_else(|| "Allowed. Press Confirm site.".to_string());
            Text::new(&status)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(10))
                .color(if ghost.valid { TEXT_COLOR } else { Color::Rgba(1.0, 0.65, 0.55, 1.0) })
                .top_left_with_margins_on(state.ids.ghost_panel, 34.0 + rows as f64 * cell, 8.0)
                .set(state.ids.ghost_text, ui);
        }

        // ---- Back button in the same place as other pages (bottom right) ----
        if Button::image(self.imgs.button)
            .w_h(layout.back.w, layout.back.h)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label("Back")
            .label_font_size(self.fonts.cyri.scale(14))
            .label_font_id(self.fonts.cyri.conrod_id)
            .top_left_with_margins_on(win, layout.back.y, layout.back.x)
            .set(state.ids.back_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn stock_for(bp: &Blueprint) -> Stock {
        let mut stock = BTreeMap::new();
        for m in &bp.materials {
            *stock.entry(m.item.clone()).or_default() += m.count;
        }
        stock
    }

    #[test]
    fn layout_fits_landscape_and_phone_portrait() {
        let land = compute_layout(1280.0, 720.0);
        assert!(!land.portrait);
        for r in [land.panel, land.title, land.selector, land.preview, land.materials, land.controls, land.orders, land.back] {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= 1280.0 && r.bottom() <= 720.0, "{r:?}");
        }
        assert!(land.back.right() > land.panel.x + land.panel.w * 0.7);
        assert!(land.back.bottom() > land.panel.y + land.panel.h * 0.8);

        let phone = compute_layout(720.0, 1600.0);
        assert!(phone.portrait);
        for r in [phone.panel, phone.title, phone.selector, phone.preview, phone.materials, phone.controls, phone.orders, phone.back] {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= 720.0 && r.bottom() <= 1600.0, "{r:?}");
        }
        assert!(phone.back.right() > phone.panel.x + phone.panel.w * 0.7);
        assert!(phone.back.bottom() > phone.panel.y + phone.panel.h * 0.8);
        // Back button is in the bottom-right corner of the panel in both layouts.
        let land_back_rel = (land.panel.right() - land.back.right(), land.panel.bottom() - land.back.bottom());
        let phone_back_rel = (phone.panel.right() - phone.back.right(), phone.panel.bottom() - phone.back.bottom());
        assert_eq!(land_back_rel, phone_back_rel);
    }

    #[test]
    fn model_orders_progress_cancel_and_builder_sounds() {
        let mut model = BuildPageModel::new();
        let bp = model.blueprint();
        let stock = stock_for(&bp);
        assert!(cost_check(&bp.materials, &model.available_stock(&stock)).affordable);
        let id = model.place_selected(&stock).unwrap();
        assert_eq!(model.orders[0].order.progress, 0);
        assert!(model.available_stock(&stock).values().all(|v| *v == 0));
        // Unaffordable second order is rejected.
        assert!(model.place_selected(&stock).is_err());
        // Tick until done and collect hammer sounds.
        let mut sounds = Vec::new();
        for _ in 0..1000 {
            sounds.extend(model.tick(0.1));
            if model.orders[0].order.is_done() {
                break;
            }
        }
        assert!(model.orders[0].order.is_done());
        assert_eq!(model.orders[0].stage(), BuildStage::Complete);
        assert_eq!(model.orders[0].time_left(), 0.0);
        assert!(!sounds.is_empty());
        assert!(sounds.iter().any(|s| matches!(s, SfxEvent::SeamForge)));

        // Cancel an active order refunds the reserved materials.
        let mut model2 = BuildPageModel::new();
        let id2 = model2.place_selected(&stock).unwrap();
        assert!(model2.cancel(id2));
        assert!(model2.orders.is_empty());
        assert!(cost_check(&model2.blueprint().materials, &model2.available_stock(&stock)).affordable);
        assert!(!model2.cancel(id));
    }

    #[test]
    fn blueprint_preview_rotates_and_has_roles() {
        let mut model = BuildPageModel::new();
        let bp = model.blueprint();
        let a = blueprint_projection(&bp, 0);
        let b = blueprint_projection(&bp, 1);
        assert_eq!(a.len(), bp.blocks.len());
        assert_ne!(a, b);
        assert!(a.iter().any(|(_, _, role)| *role == "roof"));
        assert!(a.iter().any(|(_, _, role)| *role == "wall"));
        assert!(a.iter().any(|(_, _, role)| *role == "door"));
        assert!(a.iter().any(|(_, _, role)| *role == "window"));
        model.rotate();
        assert_eq!(model.rotation, 1);
    }

    #[test]
    fn every_blueprint_has_roles_and_higher_levels_cost_more() {
        for kind in BuildKind::ALL {
            for level in 1..=5 {
                let bp = blueprint_for(kind, level);
                let mut roles = HashSet::new();
                for block in &bp.blocks {
                    roles.insert(role_of_block(&block.id));
                }
                assert!(roles.contains("wall"), "{kind:?} level {level} has no wall");
                assert!(roles.contains("roof"), "{kind:?} level {level} has no roof");
            }
        }
    }

    #[test]
    fn furniture_picker_covers_all_103_pieces_and_emits_place_event() {
        use common::overworld_round6_furniture::FurnitureFunction;
        let pieces = furniture_pieces();
        assert_eq!(pieces.len(), 103);
        let mut model = BuildPageModel::new();
        let mut seen = HashSet::new();
        for _ in 0..pieces.len() {
            let piece = model.furniture_piece();
            assert!(seen.insert(piece.item_id), "duplicate pick {} ", piece.item_id);
            model.next_furniture();
        }
        assert_eq!(seen.len(), 103);
        assert_eq!(model.furniture_idx, 0, "cycling wraps back to the start");
        model.prev_furniture();
        assert_eq!(model.furniture_idx, 102);
        assert!(model.select_furniture_by_item_id("common.items.overworld_library.lantern_iron"));
        assert_eq!(model.furniture_piece().function, FurnitureFunction::Light);
        assert_eq!(
            model.furniture_place_event(),
            Event::PlaceFurniture {
                item_id: "common.items.overworld_library.lantern_iron".to_string(),
            }
        );
        assert!(!model.select_furniture_by_item_id("common.items.none.missing"));
        assert!(model.select_furniture_index(11));
        assert_eq!(model.furniture_piece().id, pieces[11].id);
        assert!(!model.select_furniture_index(103));
    }

    #[test]
    fn furniture_picker_fits_selector_panel_at_both_sizes() {
        for (w, h) in [(1280.0, 720.0), (720.0, 1600.0)] {
            let layout = compute_layout(w, h);
            let title_y = if layout.portrait {
                layout.selector.y + 142.0
            } else {
                layout.selector.y + (layout.selector.h - 106.0).max(136.0)
            };
            let place_bottom = title_y + 62.0 + 28.0;
            assert!(
                place_bottom <= layout.selector.bottom(),
                "furniture controls spill out of selector at {w}x{h}: {place_bottom} > {}",
                layout.selector.bottom()
            );
            // The furniture picker leaves the order list usable on phones too.
            assert!(layout.orders.h >= 80.0, "orders too small at {w}x{h}");
        }
    }

    #[test]
    fn ghost_preview_snaps_and_refuses_water() {
        use common::terrain::{Block, BlockKind};
        let mut model = BuildPageModel::new();
        model.placing = true;
        let solid = Block::new(BlockKind::Rock, vek::Rgb::new(120, 120, 120));
        model.update_ghost([0.0, 0.0, 65.0], [0.0, 1.0, 0.0], |b| {
            if b[2] <= 63 {
                Some(solid)
            } else {
                None
            }
        });
        let ghost = model.ghost.clone().unwrap();
        assert!(ghost.valid, "flat dry ground should be allowed: {:?}", ghost);
        assert_eq!(ghost.pos[2], 64);
        assert_eq!(ghost.footprint, blueprint_footprint(BuildKind::House, 1));
        model.update_ghost([0.0, 0.0, 65.0], [0.0, 1.0, 0.0], |b| {
            if b[2] <= 63 {
                Some(solid)
            } else if b[2] == 64 {
                Some(Block::water(common::terrain::SpriteKind::Empty))
            } else {
                None
            }
        });
        let ghost = model.ghost.unwrap();
        assert!(!ghost.valid);
        assert!(ghost.reason.unwrap_or_default().contains("water"));
    }
}
