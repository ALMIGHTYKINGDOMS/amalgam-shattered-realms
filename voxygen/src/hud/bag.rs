use super::{
    CRITICAL_HP_COLOR, HudInfo, LOW_HP_COLOR, Show, SlotGrid, TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN,
    cr_color,
    img_ids::{Imgs, ImgsRot},
    inventory_tabs::{HubAction, InventoryTab as BagTab, QuickAction, hub_buttons},
    item_imgs::ItemImgs,
    motion::{self, PanelMotion, PANEL_CLOSE_SECONDS, PIN_FADE_SECONDS},
    recipe_browser::{RecipeBrowser, RecipeBrowserEvent},
    ui_icons::{self, ICON_SIZE},
    slot_grid::SlotEvents,
    slots::{ArmorSlot, EquipSlot, SlotManager},
};
use crate::{
    GlobalState,
    game_input::GameInput,
    hud::{controller_icons as icon_utils, slot_grid::TabFilters},
    settings::{
        HudPositionSettings,
        hud_position::{
            DEFAULT_OTHER_BAG_HEIGHT, DEFAULT_OTHER_BAG_WIDTH, DEFAULT_OWN_BAG_HEIGHT,
            DEFAULT_OWN_BAG_WIDTH,
        },
    },
    ui::{
        ImageFrame, ItemTooltip, ItemTooltipManager, ItemTooltipable, RichText, Tooltip,
        TooltipManager, Tooltipable,
        fonts::Fonts,
        slot::{ContentSize, SlotMaker},
    },
    window::{LastInput, MenuInput},
};
use client::Client;
use common::{
    combat::{Damage, combat_rating, perception_dist_multiplier_from_stealth},
    comp::{
        Body, Energy, Health, Inventory, Poise, SkillSet, Stats,
        inventory::InventorySortOrder,
        item::{ItemDesc, ItemI18n, MaterialStatManifest, item_key::ItemKey},
    },
    crafting::CraftingStation,
    mounting::VolumePos,
    recipe::RecipeBookManifest,
    terrain::SpriteKind,
};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, UiCell, Widget, WidgetCommon,
    builder_methods, color,
    position::Relative,
    widget::{self, Button, Image, Rectangle, Scrollbar, State as ConrodState, Text},
    widget_ids,
};
use i18n::Localization;
use std::borrow::Cow;

use specs::Entity as EcsEntity;
use vek::{Vec2, approx::AbsDiffEq};

const STATS: [&str; 6] = [
    "Health",
    "Energy",
    "Protection",
    "Combat Rating",
    "Stun Resilience",
    "Stealth",
];

widget_ids! {
    pub struct InventoryScrollerIds {
        draggable_area,
        inv_alignment,
        spacing_above,
        slot_grid,
        //coin_ico,
        space_txt,
        //coin_txt,
        inventory_title,
        inventory_title_bg,
        scrollbar_bg,
        second_phase_scrollbar_bg,
        scrollbar_slots,
        left_scrollbar_slots,
    }
}

pub struct InventoryScrollerState {
    ids: InventoryScrollerIds,
}

pub enum InventoryScrollerEvent {
    Drag(Vec2<f64>),
    Close,
}

#[derive(WidgetCommon)]
pub struct InventoryScroller<'a> {
    client: &'a Client,
    imgs: &'a Imgs,
    item_imgs: &'a ItemImgs,
    fonts: &'a Fonts,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
    item_tooltip_manager: &'a mut ItemTooltipManager,
    slot_manager: &'a mut SlotManager,
    pulse: f32,
    menu_events: &'a Vec<MenuInput>,
    active_content: usize,
    localized_strings: &'a Localization,
    item_i18n: &'a ItemI18n,
    show_stats: bool,
    show_bag_inv: bool,
    on_right: bool,
    global_state: &'a GlobalState,
    item_tooltip: &'a ItemTooltip<'a>,
    playername: String,
    entity: EcsEntity,
    is_us: bool,
    inventory: &'a Inventory,
    bg_ids: &'a BackgroundIds,
    show_salvage: bool,
    details_mode: bool,
}

impl<'a> InventoryScroller<'a> {
    // InventoryScroller is only used by the trade screen now, and should be removed
    // sometime TODO: replace this with the new bag defined further below
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        client: &'a Client,
        global_state: &'a GlobalState,
        imgs: &'a Imgs,
        item_imgs: &'a ItemImgs,
        fonts: &'a Fonts,
        item_tooltip_manager: &'a mut ItemTooltipManager,
        slot_manager: &'a mut SlotManager,
        pulse: f32,
        menu_events: &'a Vec<MenuInput>,
        active_content: usize,
        localized_strings: &'a Localization,
        item_i18n: &'a ItemI18n,
        show_stats: bool,
        show_bag_inv: bool,
        on_right: bool,
        item_tooltip: &'a ItemTooltip<'a>,
        playername: String,
        entity: EcsEntity,
        is_us: bool,
        inventory: &'a Inventory,
        bg_ids: &'a BackgroundIds,
        show_salvage: bool,
        details_mode: bool,
    ) -> Self {
        InventoryScroller {
            client,
            imgs,
            item_imgs,
            fonts,
            common: widget::CommonBuilder::default(),
            item_tooltip_manager,
            slot_manager,
            pulse,
            menu_events,
            active_content,
            localized_strings,
            item_i18n,
            show_stats,
            show_bag_inv,
            on_right,
            global_state,
            item_tooltip,
            playername,
            entity,
            is_us,
            inventory,
            bg_ids,
            show_salvage,
            details_mode,
        }
    }

    fn background(&mut self, ui: &mut UiCell<'_>) {
        let bag_settings = &self.global_state.settings.hud_position;
        let bag_pos = if !self.on_right {
            bag_settings.bag.other
        } else {
            bag_settings.bag.own
        };

        let bg_id = if !self.on_right {
            self.imgs.inv_bg_bag
        } else {
            self.imgs.player_inv_bg_bag
        };

        let img_id = if !self.on_right {
            self.imgs.inv_frame_bag
        } else {
            self.imgs.player_inv_frame_bag
        };

        let page_art = crate::overworld_pages::art::choose_background(
            crate::overworld_pages::art::PageArt::Inventory,
            crate::overworld_pages::art::art_file_exists(crate::overworld_pages::art::PageArt::Inventory),
        );
        let art_draw = match &page_art {
            crate::overworld_pages::art::BackgroundChoice::Art { dim, .. } => {
                let c = crate::overworld_pages::art::dim_color([1.0, 1.0, 1.0, 1.0], *dim);
                Some(Color::Rgba(c[0], c[1], c[2], 1.0))
            },
            crate::overworld_pages::art::BackgroundChoice::Fallback { .. } => None,
        };
        let mut bg = Image::new(if art_draw.is_some() {
            self.imgs.page_bg_inventory
        } else if self.show_stats {
            self.imgs.inv_bg_stats
        } else if self.show_bag_inv {
            bg_id
        } else {
            self.imgs.inv_bg_armor
        })
        .w_h(
            424.0,
            if self.show_bag_inv && !self.on_right {
                548.0
            } else {
                708.0
            },
        );

        if self.on_right {
            bg = bg.bottom_right_with_margins_on(ui.window, bag_pos.y, bag_pos.x);
        } else {
            bg = bg.bottom_left_with_margins_on(ui.window, bag_pos.y, bag_pos.x);
        }

        bg.color(Some(art_draw.unwrap_or(UI_MAIN))).set(self.bg_ids.bg, ui);

        Image::new(if self.show_bag_inv {
            img_id
        } else {
            self.imgs.inv_frame
        })
        .w_h(
            424.0,
            if self.show_bag_inv && !self.on_right {
                548.0
            } else {
                708.0
            },
        )
        .middle_of(self.bg_ids.bg)
        .color(Some(UI_HIGHLIGHT_0))
        .set(self.bg_ids.bg_frame, ui);
    }

    fn title(&mut self, state: &ConrodState<'_, InventoryScrollerState>, ui: &mut UiCell<'_>) {
        Text::new(
            &self
                .localized_strings
                .get_msg_ctx("hud-bag-inventory", &i18n::fluent_args! {
                    "playername" => &*self.playername,
                }),
        )
        .mid_top_with_margin_on(self.bg_ids.bg_frame, 9.0)
        .font_id(self.fonts.cyri.conrod_id)
        .font_size(self.fonts.cyri.scale(22))
        .color(Color::Rgba(0.0, 0.0, 0.0, 1.0))
        .set(state.ids.inventory_title_bg, ui);
        Text::new(
            &self
                .localized_strings
                .get_msg_ctx("hud-bag-inventory", &i18n::fluent_args! {
                    "playername" => &*self.playername,
                }),
        )
        .top_left_with_margins_on(state.ids.inventory_title_bg, 2.0, 2.0)
        .font_id(self.fonts.cyri.conrod_id)
        .font_size(self.fonts.cyri.scale(22))
        .color(TEXT_COLOR)
        .set(state.ids.inventory_title, ui);
    }

    fn scrollbar_and_slots(
        &mut self,
        state: &mut ConrodState<'_, InventoryScrollerState>,
        events: &mut Vec<InventoryScrollerEvent>,
        ui: &mut UiCell<'_>,
    ) {
        // MENU INPUTS: change the inventory button/filter focus
        // Back: creates a close event
        if self.active_content == 1 {
            for event in self.menu_events {
                match *event {
                    MenuInput::Apply => {
                        // TODO
                    },
                    MenuInput::Back => {
                        events.push(InventoryScrollerEvent::Close);
                    },
                    _ => {},
                }
            }
        }

        let grid_width = 376.0;
        let grid_height = if self.show_bag_inv && !self.on_right {
            450.0 // This for the left bag
        } else if self.show_bag_inv && self.on_right {
            600.0 // This for the expanded right bag
        } else {
            200.0
        };

        // Alignment for Grid
        Rectangle::fill_with([grid_width, grid_height], color::TRANSPARENT)
            .mid_bottom_with_margin_on(self.bg_ids.bg_frame, 21.0)
            .scroll_kids_vertically()
            .set(state.ids.inv_alignment, ui);

        // Adds spacing above the slots to make scrolling feel a bit more natural
        Rectangle::fill_with([grid_width, 5.0], color::TRANSPARENT)
            .mid_top_of(state.ids.inv_alignment)
            .set(state.ids.spacing_above, ui);

        let mut space_max = 0;
        let compact_mode = self
            .global_state
            .settings
            .interface
            .toggle_compact_item_slots;
        let columns = if compact_mode { 9 } else { 6 };
        let spacing = if compact_mode { 2.0 } else { 5.8 };
        let slot_size = if compact_mode { 40.0 } else { 57.8 };

        // Bag Slots
        for event in SlotGrid::new(
            self.client,
            self.global_state,
            self.imgs,
            self.item_imgs,
            self.fonts,
            self.item_tooltip_manager,
            self.slot_manager,
            self.inventory,
            self.item_tooltip,
            self.localized_strings,
            self.item_i18n,
            self.entity,
            self.pulse,
            self.menu_events,
            self.is_us,
            self.details_mode,
            self.show_salvage,
        )
        .columns(columns)
        .spacing(if self.details_mode { 0.0 } else { spacing })
        .slot_size(if self.details_mode { 20.0 } else { slot_size })
        .w_of(state.ids.inv_alignment)
        .down_from(state.ids.spacing_above, 0.0)
        .set(state.ids.slot_grid, ui)
        {
            match event {
                SlotEvents::Close => {
                    events.push(InventoryScrollerEvent::Close);
                },
                SlotEvents::FilteredSize(size) => {
                    space_max = size;
                },
                _ => {},
            }
        }

        // Slots Scrollbar
        if space_max > 45 && !self.show_bag_inv {
            // Scrollbar-BG
            Image::new(self.imgs.scrollbar_bg)
                .w_h(9.0, 173.0)
                .bottom_right_with_margins_on(self.bg_ids.bg_frame, 42.0, 3.0)
                .color(Some(UI_HIGHLIGHT_0))
                .set(state.ids.scrollbar_bg, ui);
            // Scrollbar
            Scrollbar::y_axis(state.ids.inv_alignment)
                .thickness(5.0)
                .h(123.0)
                .color(UI_MAIN)
                .middle_of(state.ids.scrollbar_bg)
                .set(state.ids.scrollbar_slots, ui);
        } else if space_max > 135 && self.on_right {
            // Scrollbar-BG
            Image::new(self.imgs.scrollbar_bg_big)
                .w_h(9.0, 592.0)
                .bottom_right_with_margins_on(self.bg_ids.bg_frame, 42.0, 3.0)
                .color(Some(UI_HIGHLIGHT_0))
                .set(state.ids.scrollbar_bg, ui);
            // Scrollbar
            Scrollbar::y_axis(state.ids.inv_alignment)
                .thickness(5.0)
                .h(542.0)
                .color(UI_MAIN)
                .middle_of(state.ids.scrollbar_bg)
                .set(state.ids.scrollbar_slots, ui);
        };

        // This is just for the offeror inventory scrollbar
        if space_max >= 108 && !self.on_right && self.show_bag_inv {
            // Left bag scrollbar background
            Image::new(self.imgs.second_phase_scrollbar_bg)
                .w_h(9.0, 434.0)
                .bottom_right_with_margins_on(self.bg_ids.bg_frame, 42.0, 3.0)
                .color(Some(UI_HIGHLIGHT_0))
                .set(state.ids.second_phase_scrollbar_bg, ui);
            // Left bag scrollbar
            Scrollbar::y_axis(state.ids.inv_alignment)
                .thickness(5.0)
                .h(384.0)
                .color(UI_MAIN)
                .middle_of(state.ids.second_phase_scrollbar_bg)
                .set(state.ids.left_scrollbar_slots, ui);
        }
    }

    fn footer_metrics(
        &mut self,
        state: &ConrodState<'_, InventoryScrollerState>,
        ui: &mut UiCell<'_>,
    ) {
        let space_used = self.inventory.populated_slots();
        let space_max = self.inventory.slots().count();
        let bag_space = format!("{}/{}", space_used, space_max);
        let bag_space_percentage = space_used as f32 / space_max as f32;
        //let coin_itemdef =
        // Arc::<ItemDef>::load_expect_cloned("common.items.utility.coins"); let
        // coin_count = self.inventory.item_count(&coin_itemdef); TODO: Reuse
        // this to generally count a stackable item the player selected
        // let cheese_itemdef =
        // Arc::<ItemDef>::load_expect_cloned("common.items.food.cheese");
        // let cheese_count = self.inventory.item_count(&cheese_itemdef);

        // Coin Icon and Coin Text
        /*Image::new(self.imgs.coin_ico)
            .w_h(16.0, 17.0)
            .bottom_left_with_margins_on(self.bg_ids.bg_frame, 2.0, 43.0)
            .set(state.ids.coin_ico, ui);
        Text::new(&format!("{}", coin_count))
            .bottom_left_with_margins_on(self.bg_ids.bg_frame, 6.0, 64.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(Color::Rgba(0.871, 0.863, 0.05, 1.0))
            .set(state.ids.coin_txt, ui);*/
        // TODO: Add a customizable counter for stackable items here
        // TODO: Cheese is funny until it's real
        /*Image::new(self.imgs.cheese_ico)
            .w_h(16.0, 17.0)
            .bottom_left_with_margins_on(self.bg_ids.bg_frame, 2.0, 110.0)
            .set(state.ids.cheese_ico, ui);
        Text::new(&format!("{}", cheese_count))
            .bottom_left_with_margins_on(self.bg_ids.bg_frame, 6.0, 144.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(Color::Rgba(0.871, 0.863, 0.05, 1.0))
            .set(state.ids.cheese_txt, ui);*/
        //Free Bag-Space
        Text::new(&bag_space)
            .bottom_right_with_margins_on(self.bg_ids.bg_frame, 6.0, 43.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(if bag_space_percentage < 0.8 {
                TEXT_COLOR
            } else if bag_space_percentage < 1.0 {
                LOW_HP_COLOR
            } else {
                CRITICAL_HP_COLOR
            })
            .set(state.ids.space_txt, ui);
    }

    fn draggable_area(
        &self,
        state: &ConrodState<'_, InventoryScrollerState>,
        events: &mut Vec<InventoryScrollerEvent>,
        ui: &mut UiCell<'_>,
    ) {
        let bag_settings = &self.global_state.settings.hud_position;
        let bag_pos = if !self.on_right {
            bag_settings.bag.other
        } else {
            bag_settings.bag.own
        };

        let bag_size: Vec2<f64> = if !self.on_right {
            [DEFAULT_OTHER_BAG_WIDTH, DEFAULT_OTHER_BAG_HEIGHT].into()
        } else {
            [DEFAULT_OWN_BAG_WIDTH, DEFAULT_OWN_BAG_HEIGHT].into()
        };

        let pos_delta: Vec2<f64> = ui
            .widget_input(state.ids.draggable_area)
            .drags()
            .left()
            .map(|drag| Vec2::<f64>::from(drag.delta_xy))
            .sum();

        let pos_delta: Vec2<f64> = if !self.on_right {
            // Others (left side) bags use bottom_left_with_margins_on
            pos_delta
        } else {
            // Own (right side) bags use bottom_right_with_margins_on
            // which means we have to use positive margins to move left
            // so we have to invert the x value from the delta.
            pos_delta.with_x(-pos_delta.x)
        };

        let window_clamp = Vec2::new(ui.win_w, ui.win_h) - bag_size;

        let new_pos = (bag_pos + pos_delta)
            .map(|e| e.max(0.))
            .map2(window_clamp, |e, bounds| e.min(bounds));

        if new_pos.abs_diff_ne(&bag_pos, f64::EPSILON) {
            events.push(InventoryScrollerEvent::Drag(new_pos));
        }

        if ui
            .widget_input(state.ids.draggable_area)
            .clicks()
            .right()
            .count()
            == 1
        {
            events.push(InventoryScrollerEvent::Drag(if self.on_right {
                HudPositionSettings::default().bag.own
            } else {
                HudPositionSettings::default().bag.other
            }));
        }

        Rectangle::fill_with([424.0, 48.0], color::TRANSPARENT)
            .top_left_with_margin_on(self.bg_ids.bg_frame, 0.0)
            .set(state.ids.draggable_area, ui);
    }
}

impl Widget for InventoryScroller<'_> {
    type Event = Vec<InventoryScrollerEvent>;
    type State = InventoryScrollerState;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        InventoryScrollerState {
            ids: InventoryScrollerIds::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(mut self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();
        self.background(ui);
        self.title(state, ui);
        self.scrollbar_and_slots(state, &mut events, ui);
        self.footer_metrics(state, ui);
        if self
            .global_state
            .settings
            .interface
            .toggle_draggable_windows
        {
            self.draggable_area(state, &mut events, ui);
        }
        events
    }
}

widget_ids! {
    pub struct BackgroundIds {
        bg,
        bg_frame,
    }
}

fn tab_icon(imgs: &Imgs, tab: BagTab) -> conrod_core::image::Id {
    ui_icons::inventory_tab_icon(imgs, tab)
}

fn hub_action_icon(imgs: &Imgs, action: HubAction) -> conrod_core::image::Id {
    match action {
        HubAction::OpenCrafting => imgs.crafting_ico,
        HubAction::OpenRepair => imgs.crafting_icon,
        HubAction::OpenDismantle => imgs.icon_dismantle,
        HubAction::OpenSeamcraft => imgs.icon_utility,
        HubAction::OpenSkills => imgs.skilltree_ico,
        HubAction::OpenDiary => imgs.spellbook_ico,
        HubAction::OpenKingdoms => imgs.icon_globe,
        HubAction::OpenMap => imgs.map_button,
        HubAction::OpenMods => imgs.spellbook_button,
        HubAction::OpenSettings => imgs.settings,
        HubAction::OpenKeybinds => imgs.settings_plus,
    }
}

const BAG_WINDOW_HEIGHT: f64 = 860.0;
const HUB_TOP: f64 = 182.0;

/// A collection of dependencies needed for tabs, intended to reduce parameter
/// bloat
pub struct TabPackage<'a> {
    global_state: &'a GlobalState,
    client: &'a Client,
    info: &'a HudInfo<'a>,
    imgs: &'a Imgs,
    item_imgs: &'a ItemImgs,
    fonts: &'a Fonts,
    localized_strings: &'a Localization,
    item_i18n: &'a ItemI18n,
    pulse: f32,
}

widget_ids! {
    pub struct BagManagerIds {
        primary_bag,
        secondary_bag,
    }
}

pub struct BagManagerState {
    ids: BagManagerIds,
    bg_ids_primary: BackgroundIds,
    bg_ids_secondary: BackgroundIds,
}

pub enum BagEvent {
    Close,
    MoveBag(Vec2<f64>),
    BagExpand,
    SetDetailsMode(bool),
    ChangeInventorySortOrder(InventorySortOrder),
    SortInventory(InventorySortOrder),
    SwapEquippedWeapons,
    HubAction(HubAction),
    QuickAction(QuickAction),
    CraftRecipe {
        recipe_key: String,
        craft_sprite: Option<(VolumePos, SpriteKind)>,
    },
    TogglePinRecipe(String),
}

#[derive(WidgetCommon)]
pub struct BagManager<'a> {
    global_state: &'a GlobalState,
    client: &'a Client,
    info: &'a HudInfo<'a>,
    imgs: &'a Imgs,
    item_imgs: &'a ItemImgs,
    fonts: &'a Fonts,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
    rot_imgs: &'a ImgsRot,
    tooltip_manager: &'a mut TooltipManager,
    item_tooltip_manager: &'a mut ItemTooltipManager,
    slot_manager: &'a mut SlotManager,
    pulse: f32,
    localized_strings: &'a Localization,
    item_i18n: &'a ItemI18n,
    stats: &'a Stats,
    skill_set: &'a SkillSet,
    health: &'a Health,
    energy: &'a Energy,
    show: &'a Show,
    body: &'a Body,
    msm: &'a MaterialStatManifest,
    rbm: &'a RecipeBookManifest,
    poise: &'a Poise,
    menu_events: &'a Vec<MenuInput>,
    nearby_craft_sprite: Option<(VolumePos, SpriteKind)>,
    panel_alpha: f32,
    panel_offset_y: f64,
}

impl<'a> BagManager<'a> {
    /// Manages the primary player inventory window, as well as the secondary
    /// split screen window. The secondary window only displays the gear tab,
    /// and will auto collapse when trading
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        global_state: &'a GlobalState,
        client: &'a Client,
        info: &'a HudInfo<'a>,
        imgs: &'a Imgs,
        item_imgs: &'a ItemImgs,
        fonts: &'a Fonts,
        rot_imgs: &'a ImgsRot,
        tooltip_manager: &'a mut TooltipManager,
        item_tooltip_manager: &'a mut ItemTooltipManager,
        slot_manager: &'a mut SlotManager,
        pulse: f32,
        localized_strings: &'a Localization,
        item_i18n: &'a ItemI18n,
        stats: &'a Stats,
        skill_set: &'a SkillSet,
        health: &'a Health,
        energy: &'a Energy,
        show: &'a Show,
        body: &'a Body,
        msm: &'a MaterialStatManifest,
        rbm: &'a RecipeBookManifest,
        poise: &'a Poise,
        menu_events: &'a Vec<MenuInput>,
        nearby_craft_sprite: Option<(VolumePos, SpriteKind)>,
        panel_alpha: f32,
        panel_offset_y: f64,
    ) -> Self {
        Self {
            global_state,
            client,
            info,
            imgs,
            item_imgs,
            fonts,
            common: widget::CommonBuilder::default(),
            rot_imgs,
            tooltip_manager,
            item_tooltip_manager,
            slot_manager,
            pulse,
            localized_strings,
            item_i18n,
            stats,
            skill_set,
            health,
            energy,
            show,
            body,
            msm,
            rbm,
            poise,
            menu_events,
            nearby_craft_sprite,
            panel_alpha,
            panel_offset_y,
        }
    }
}

impl Widget for BagManager<'_> {
    type Event = Vec<BagEvent>;
    type State = BagManagerState;
    type Style = ();

    fn init_state(&self, mut id_gen: widget::id::Generator) -> Self::State {
        BagManagerState {
            bg_ids_primary: BackgroundIds {
                bg: id_gen.next(),
                bg_frame: id_gen.next(),
            },
            bg_ids_secondary: BackgroundIds {
                bg: id_gen.next(),
                bg_frame: id_gen.next(),
            },
            ids: BagManagerIds::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        common_base::prof_span!("Bag::update");
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();

        // The primary bag
        for event in BagWindow::new(
            self.global_state,
            self.client,
            self.info,
            self.imgs,
            self.item_imgs,
            self.fonts,
            self.rot_imgs,
            self.tooltip_manager,
            self.item_tooltip_manager,
            self.slot_manager,
            self.pulse,
            self.localized_strings,
            self.item_i18n,
            self.stats,
            self.skill_set,
            self.health,
            self.energy,
            self.show,
            self.body,
            self.msm,
            self.rbm,
            self.poise,
            self.menu_events,
            self.nearby_craft_sprite,
            self.panel_alpha,
            self.panel_offset_y,
            &state.bg_ids_primary,
        )
        .set(state.ids.primary_bag, ui)
        {
            events.push(event)
        }

        // This is the secondary bag, visibile in split screen mode to show gear next to
        // the inventory; should only be visible for the player, and should not be
        // visible when trading
        if self.show.bag_menu_split && !self.show.trade {
            for event in BagWindow::new(
                self.global_state,
                self.client,
                self.info,
                self.imgs,
                self.item_imgs,
                self.fonts,
                self.rot_imgs,
                self.tooltip_manager,
                self.item_tooltip_manager,
                self.slot_manager,
                self.pulse,
                self.localized_strings,
                self.item_i18n,
                self.stats,
                self.skill_set,
                self.health,
                self.energy,
                self.show,
                self.body,
                self.msm,
                self.rbm,
                self.poise,
                self.menu_events,
                self.nearby_craft_sprite,
                self.panel_alpha,
                self.panel_offset_y,
                &state.bg_ids_secondary,
            )
            .add_secondary(&state.bg_ids_primary)
            .set(state.ids.secondary_bag, ui)
            {
                events.push(event)
            }
        }

        events
    }
}

widget_ids! {
    pub struct BagWindowIds {
        bag_title_anchor,
        bag_title_dropshadow,
        bag_title,
        close_button,
        tab_anchor,
        gear_tab,
        inventory_tab,
        //ingredients_tab,
        //food_tab,
        //quest_tab,
        gear_tab_content,
        inventory_tab_content,
        //ingredients_tab_content,
        //food_tab_content,
        //quest_tab_content,
        left_button,
        right_button,
        draggable_area,
        tabs[],
        tab_icons[],
        quick_buttons[],
        quick_icons[],
        hub_title,
        hub_hint,
        hub_buttons[],
        hub_icons[],
        recipe_browser,
        pin_slots[],
        pin_icons[],
    }
}

pub struct BagWindowState {
    ids: BagWindowIds,
    active_tab: BagTab,
    pending_recipe: Option<String>,
    prev_tab: BagTab,
    recipe_close: f32,
    pin_fade: f32,
    shown_pins: Vec<String>,
}

#[derive(WidgetCommon)]
pub struct BagWindow<'a> {
    global_state: &'a GlobalState,
    client: &'a Client,
    info: &'a HudInfo<'a>,
    imgs: &'a Imgs,
    item_imgs: &'a ItemImgs,
    fonts: &'a Fonts,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
    rot_imgs: &'a ImgsRot,
    tooltip_manager: &'a mut TooltipManager,
    item_tooltip_manager: &'a mut ItemTooltipManager,
    slot_manager: &'a mut SlotManager,
    pulse: f32,
    localized_strings: &'a Localization,
    item_i18n: &'a ItemI18n,
    stats: &'a Stats,
    skill_set: &'a SkillSet,
    health: &'a Health,
    energy: &'a Energy,
    show: &'a Show,
    body: &'a Body,
    msm: &'a MaterialStatManifest,
    rbm: &'a RecipeBookManifest,
    poise: &'a Poise,
    menu_events: &'a Vec<MenuInput>,
    nearby_craft_sprite: Option<(VolumePos, SpriteKind)>,
    panel_alpha: f32,
    panel_offset_y: f64,
    bg_ids: &'a BackgroundIds,
    is_player: bool,
    primary_bg_ids: Option<&'a BackgroundIds>,
}

impl<'a> BagWindow<'a> {
    builder_methods! {
        is_player { is_player = bool }
        add_secondary { primary_bg_ids = Some(&'a BackgroundIds) }
    }

    /// Creates an inventory/bag window with multiple horizontal tabs used to
    /// filter the items down into more manageable groups
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        global_state: &'a GlobalState,
        client: &'a Client,
        info: &'a HudInfo<'a>,
        imgs: &'a Imgs,
        item_imgs: &'a ItemImgs,
        fonts: &'a Fonts,
        rot_imgs: &'a ImgsRot,
        tooltip_manager: &'a mut TooltipManager,
        item_tooltip_manager: &'a mut ItemTooltipManager,
        slot_manager: &'a mut SlotManager,
        pulse: f32,
        localized_strings: &'a Localization,
        item_i18n: &'a ItemI18n,
        stats: &'a Stats,
        skill_set: &'a SkillSet,
        health: &'a Health,
        energy: &'a Energy,
        show: &'a Show,
        body: &'a Body,
        msm: &'a MaterialStatManifest,
        rbm: &'a RecipeBookManifest,
        poise: &'a Poise,
        menu_events: &'a Vec<MenuInput>,
        nearby_craft_sprite: Option<(VolumePos, SpriteKind)>,
        panel_alpha: f32,
        panel_offset_y: f64,
        bg_ids: &'a BackgroundIds,
    ) -> Self {
        Self {
            global_state,
            client,
            info,
            imgs,
            item_imgs,
            fonts,
            common: widget::CommonBuilder::default(),
            rot_imgs,
            tooltip_manager,
            item_tooltip_manager,
            slot_manager,
            pulse,
            localized_strings,
            item_i18n,
            stats,
            skill_set,
            health,
            energy,
            show,
            body,
            msm,
            rbm,
            poise,
            menu_events,
            nearby_craft_sprite,
            panel_alpha,
            panel_offset_y,
            bg_ids,
            is_player: true,
            primary_bg_ids: None,
        }
    }

    fn draggable_area(
        &self,
        state: &ConrodState<'_, BagWindowState>,
        events: &mut Vec<BagEvent>,
        ui: &mut UiCell<'_>,
    ) {
        let bag_settings = &self.global_state.settings.hud_position;
        let bag_pos = if self.is_player {
            bag_settings.bag.own
        } else {
            bag_settings.bag.other
        };

        let bag_size: Vec2<f64> = if self.is_player {
            [DEFAULT_OWN_BAG_WIDTH, DEFAULT_OWN_BAG_HEIGHT].into()
        } else {
            [DEFAULT_OTHER_BAG_WIDTH, DEFAULT_OTHER_BAG_HEIGHT].into()
        };

        let pos_delta: Vec2<f64> = ui
            .widget_input(state.ids.draggable_area)
            .drags()
            .left()
            .map(|drag| Vec2::<f64>::from(drag.delta_xy))
            .sum();

        let pos_delta: Vec2<f64> = if self.is_player {
            // Own (right side) bags use bottom_right_with_margins_on
            // which means we have to use positive margins to move left
            // so we have to invert the x value from the delta
            pos_delta.with_x(-pos_delta.x)
        } else {
            // Others (left side) bags use bottom_left_with_margins_on
            pos_delta
        };

        let window_clamp = Vec2::new(ui.win_w, ui.win_h) - bag_size;

        let new_pos = (bag_pos + pos_delta)
            .map(|e| e.max(0.))
            .map2(window_clamp, |e, bounds| e.min(bounds));

        if new_pos.abs_diff_ne(&bag_pos, f64::EPSILON) {
            events.push(BagEvent::MoveBag(new_pos));
        }

        if ui
            .widget_input(state.ids.draggable_area)
            .clicks()
            .right()
            .count()
            == 1
        {
            events.push(BagEvent::MoveBag(if self.is_player {
                HudPositionSettings::default().bag.own
            } else {
                HudPositionSettings::default().bag.other
            }));
        }

        Rectangle::fill_with([424.0, 40.0], color::TRANSPARENT)
            .top_left_with_margin_on(self.bg_ids.bg_frame, 0.0)
            .set(state.ids.draggable_area, ui);
    }
}

impl Widget for BagWindow<'_> {
    type Event = Vec<BagEvent>;
    type State = BagWindowState;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        BagWindowState {
            ids: BagWindowIds::new(id_gen),
            active_tab: BagTab::Items,
            pending_recipe: None,
            prev_tab: BagTab::Items,
            recipe_close: 0.0,
            pin_fade: 0.0,
            shown_pins: Vec::new(),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        common_base::prof_span!("BagWindow::update");
        let widget::UpdateArgs { state, ui, .. } = args;
        let _i18n = &self.localized_strings;
        let mut events = Vec::new();

        // If no primary bag ids were passed in, assume it is secondary bag
        let is_primary = self.primary_bg_ids.is_none();
        // The gear tab should not be opened in the primary window if using split screen
        // When trading, split screen is temporarily minimized
        let block_gear_tab = self.show.bag_menu_split && !self.show.trade;

        // MENU INPUTS: change bag tabs
        // PageDown: previous tab (wrap)
        // PageUp: next tab (wrap)
        if !is_primary {
            // Secondary window is always the gear tab
            if state.active_tab != BagTab::Gear {
                state.update(|s| {
                    s.active_tab = BagTab::Gear;
                })
            }
        } else {
            // Changes tabs on primary window
            for event in self.menu_events {
                if matches!(event, MenuInput::PageUp | MenuInput::PageDown) {
                    state.update(|s| {
                        s.active_tab = s.active_tab.handle_menu_input(*event);
                        self.slot_manager.idle();
                    });
                }
            }
        }

        // Block any attempts to open the gear screen when it shouldn't be open (i.e.,
        // split screen is being used)
        if block_gear_tab && state.active_tab == BagTab::Gear && is_primary {
            state.update(|s| {
                s.active_tab = BagTab::Items;
            })
        }

        // Short fade of the recipe browser when the player leaves its tab.
        let dt = self.global_state.clock.real_dt().as_secs_f32();
        let reduce_motion = self.global_state.settings.interface.reduce_motion;
        if matches!(state.prev_tab, BagTab::Craft | BagTab::Recipes)
            && !matches!(state.active_tab, BagTab::Craft | BagTab::Recipes)
        {
            state.update(|s| s.recipe_close = PANEL_CLOSE_SECONDS);
        }
        if state.prev_tab != state.active_tab {
            let tab = state.active_tab;
            state.update(|s| s.prev_tab = tab);
        }
        let show_recipe = matches!(state.active_tab, BagTab::Craft | BagTab::Recipes)
            || state.recipe_close > 0.0;

        // Background image/frame
        let bag_pos = if self.is_player {
            &self.global_state.settings.hud_position.bag.own
        } else {
            &self.global_state.settings.hud_position.bag.other
        };
        let bg_img = if self.is_player {
            self.imgs.player_inv_bg_bag
        } else {
            // TODO: Create other background when InventoryScroller is removed
            self.imgs.player_inv_bg_bag
        };
        let bg_frame_img = self.imgs.player_inv_frame_bag;

        let slide_y = self.panel_offset_y;
        let panel_alpha = self.panel_alpha.clamp(0.0, 1.0);
        let mut bg = Image::new(bg_img)
            .w_h(424.0, BAG_WINDOW_HEIGHT)
            .color(Some(motion::with_alpha(UI_MAIN, panel_alpha)));
        if self.is_player && is_primary {
            bg = bg.bottom_right_with_margins_on(ui.window, bag_pos.y - slide_y, bag_pos.x);
        } else if !self.is_player {
            bg = bg.bottom_left_with_margins_on(ui.window, bag_pos.y - slide_y, bag_pos.x);
        } else {
            // Split window should be rendered left of the primary window
            if let Some(primary_ids) = self.primary_bg_ids {
                bg = bg.left_from(primary_ids.bg, 0.0);
            } else {
                // Fallback---shouldn't ever be called, but just in case
                // Only rendered next to players inventory, so always bottom right
                bg = bg.bottom_right_with_margins_on(ui.window, bag_pos.y - slide_y, bag_pos.x)
            }
        }
        bg.set(self.bg_ids.bg, ui);

        Image::new(bg_frame_img)
            .w_h(424.0, BAG_WINDOW_HEIGHT)
            .middle_of(self.bg_ids.bg)
            .color(Some(motion::with_alpha(UI_HIGHLIGHT_0, panel_alpha)))
            .set(self.bg_ids.bg_frame, ui);

        // Window title
        let title_txt: Cow<'_, str> = match state.active_tab {
            BagTab::Gear => self.localized_strings.get_msg("hud-bag-gear-tab"),
            BagTab::Items => self.localized_strings.get_msg("gameinput-inventory"),
            tab => Cow::Borrowed(tab.title()),
        };
        Rectangle::fill_with([0.0, 0.0], color::TRANSPARENT)
            .mid_top_with_margin_on(self.bg_ids.bg_frame, 16.5)
            .set(state.ids.bag_title_anchor, ui);
        Text::new(title_txt.as_ref())
            .x_y_relative_to(state.ids.bag_title_anchor, -2.0, -2.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(22))
            .color(Color::Rgba(0.0, 0.0, 0.0, 1.0))
            .set(state.ids.bag_title_dropshadow, ui);
        Text::new(title_txt.as_ref())
            .x_y_relative_to(state.ids.bag_title_dropshadow, 2.0, 2.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(22))
            .color(TEXT_COLOR)
            .set(state.ids.bag_title, ui);

        // Draggable window space
        if self
            .global_state
            .settings
            .interface
            .toggle_draggable_windows
        {
            self.draggable_area(state, &mut events, ui);
        }

        if is_primary {
            // Close button
            if Button::image(self.imgs.close_btn)
                .w_h(24.0, 25.0)
                .hover_image(self.imgs.close_btn_hover)
                .press_image(self.imgs.close_btn_press)
                .top_right_of(self.bg_ids.bg_frame)
                .set(state.ids.close_button, ui)
                .was_clicked()
            {
                events.push(BagEvent::Close);
            }

            // Tab strip: one row of eight tabs that fits the 424 wide panel.
            let tab_len = BagTab::ALL.len();
            if state.ids.tabs.len() < tab_len {
                state.update(|s| {
                    s.ids.tabs.resize(tab_len, &mut ui.widget_id_generator());
                    s.ids.tab_icons.resize(tab_len, &mut ui.widget_id_generator());
                });
            }
            for (i, tab) in BagTab::ALL.iter().enumerate() {
                let col = i as f64;
                let row = 0.0;
                let tab_bg = if state.active_tab == *tab {
                    self.imgs.selection
                } else {
                    self.imgs.button
                };
                let button = Button::image(tab_bg)
                    .w_h(49.0, 34.0)
                    .hover_image(self.imgs.selection_hover)
                    .press_image(self.imgs.selection_press)
                    .top_left_with_margins_on(
                        self.bg_ids.bg_frame,
                        44.0 + row * 37.0,
                        8.0 + col * 51.0,
                    )
                    .label(tab.title())
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .label_font_size(self.fonts.cyri.scale(10))
                    .label_color(TEXT_COLOR)
                    .label_x(Relative::Scalar(7.0));
                if button.set(state.ids.tabs[i], ui).was_clicked() {
                    let blocked = block_gear_tab && *tab == BagTab::Gear;
                    if !blocked {
                        state.update(|s| s.active_tab = *tab);
                        self.slot_manager.idle();
                    }
                }
                Image::new(tab_icon(self.imgs, *tab))
                    .w_h(ICON_SIZE - 4.0, ICON_SIZE - 4.0)
                    .top_left_with_margins_on(state.ids.tabs[i], 6.0, 3.0)
                    .set(state.ids.tab_icons[i], ui);
            }

            // Quick bar: the most used actions, one click away.
            let quick_actions = [
                (QuickAction::Craft, "Craft"),
                (QuickAction::Repair, "Repair"),
                (QuickAction::EquipGear, "Wear gear"),
                (QuickAction::Drop, "Drop"),
                (QuickAction::OpenMap, "Map"),
            ];
            if state.ids.quick_buttons.len() < quick_actions.len() {
                state.update(|s| {
                    s.ids
                        .quick_buttons
                        .resize(quick_actions.len(), &mut ui.widget_id_generator());
                    s.ids
                        .quick_icons
                        .resize(quick_actions.len(), &mut ui.widget_id_generator());
                });
            }
            for (i, (action, label)) in quick_actions.iter().enumerate() {
                if Button::image(self.imgs.button)
                    .w_h(78.0, 48.0)
                    .hover_image(self.imgs.button_hover)
                    .press_image(self.imgs.button_press)
                    .top_left_with_margins_on(
                        self.bg_ids.bg_frame,
                        126.0,
                        9.0 + i as f64 * 81.0,
                    )
                    .label(label)
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .label_font_size(self.fonts.cyri.scale(10))
                    .label_color(TEXT_COLOR)
                    .label_y(Relative::Scalar(11.0))
                    .set(state.ids.quick_buttons[i], ui)
                    .was_clicked()
                {
                    if *action == QuickAction::EquipGear {
                        state.update(|s| s.active_tab = BagTab::Gear);
                        self.slot_manager.idle();
                    } else {
                        events.push(BagEvent::QuickAction(*action));
                    }
                }
                Image::new(ui_icons::quick_action_icon(self.imgs, *action))
                    .w_h(ICON_SIZE, ICON_SIZE)
                    .mid_top_with_margin_on(state.ids.quick_buttons[i], 4.0)
                    .set(state.ids.quick_icons[i], ui);
            }

            // Pinned recipe strip: up to eight recipes on the left side of the
            // inventory window. Click one to show it, right-click to unpin.
            let pins_now = &self.show.recipe_pins;
            let target_fade = if pins_now.is_empty() { 0.0 } else { 1.0 };
            let pin_fade = motion::fade_step(
                state.pin_fade,
                target_fade,
                dt,
                reduce_motion,
                PIN_FADE_SECONDS,
            );
            if (pin_fade - state.pin_fade).abs() > f32::EPSILON {
                let pins_snapshot = if pins_now.is_empty() {
                    None
                } else {
                    Some(pins_now.clone())
                };
                state.update(|s| {
                    s.pin_fade = pin_fade;
                    if let Some(pins) = pins_snapshot {
                        s.shown_pins = pins;
                    }
                });
            }
            if pin_fade > 0.01 {
                let pins = if pins_now.is_empty() {
                    state.shown_pins.clone()
                } else {
                    pins_now.clone()
                };
                if state.ids.pin_slots.len() < pins.len() {
                    let len = pins.len();
                    state.update(|s| {
                        s.ids
                            .pin_slots
                            .resize(len, &mut ui.widget_id_generator());
                        s.ids
                            .pin_icons
                            .resize(len, &mut ui.widget_id_generator());
                    });
                }
                for (i, key) in pins.iter().enumerate() {
                    let icon_color = Color::Rgba(1.0, 1.0, 1.0, pin_fade);
                    let slot = Button::image(self.imgs.button)
                        .w_h(38.0, 38.0)
                        .hover_image(self.imgs.button_hover)
                        .press_image(self.imgs.button_press)
                        .image_color(icon_color)
                        .top_left_with_margins_on(
                            self.bg_ids.bg_frame,
                            44.0 + i as f64 * 42.0,
                            -44.0,
                        );
                    if slot.set(state.ids.pin_slots[i], ui).was_clicked() {
                        let key = key.clone();
                        state.update(|s| {
                            s.active_tab = BagTab::Craft;
                            s.pending_recipe = Some(key);
                        });
                        self.slot_manager.idle();
                    }
                    if ui
                        .widget_input(state.ids.pin_slots[i])
                        .clicks()
                        .right()
                        .count()
                        > 0
                    {
                        events.push(BagEvent::TogglePinRecipe(key.clone()));
                    }
                    let icon = self
                        .item_imgs
                        .img_ids_or_not_found_img(ItemKey::Simple(key.clone()))
                        .first()
                        .copied()
                        .unwrap_or(self.imgs.not_found);
                    Image::new(icon)
                        .w_h(26.0, 26.0)
                        .middle_of(state.ids.pin_slots[i])
                        .color(Some(icon_color))
                        .set(state.ids.pin_icons[i], ui);
                }
            }
        }

        // Display tab contents in remaining space
        if let Some(inventory) = self.client.inventories().get(self.info.viewpoint_entity) {
            // Tooltips
            let tooltip = Tooltip::new({
                // Edge images [t, b, r, l]
                // Corner images [tr, tl, br, bl]
                let edge = &self.rot_imgs.tt_side;
                let corner = &self.rot_imgs.tt_corner;
                ImageFrame::new(
                    [edge.cw180, edge.none, edge.cw270, edge.cw90],
                    [corner.none, corner.cw270, corner.cw90, corner.cw180],
                    Color::Rgba(0.08, 0.07, 0.04, 1.0),
                    5.0,
                )
            })
            .title_font_size(self.fonts.cyri.scale(15))
            .parent(ui.window)
            .desc_font_size(self.fonts.cyri.scale(12))
            .font_id(self.fonts.cyri.conrod_id)
            .desc_text_color(TEXT_COLOR);

            let bag_tooltip = Tooltip::new({
                // Edge images [t, b, r, l]
                // Corner images [tr, tl, br, bl]
                let edge = &self.rot_imgs.tt_side;
                let corner = &self.rot_imgs.tt_corner;
                ImageFrame::new(
                    [edge.cw180, edge.none, edge.cw270, edge.cw90],
                    [corner.none, corner.cw270, corner.cw90, corner.cw180],
                    Color::Rgba(0.08, 0.07, 0.04, 1.0),
                    5.0,
                )
            })
            .title_font_size(self.fonts.cyri.scale(15))
            .parent(ui.window)
            .desc_font_size(self.fonts.cyri.scale(12))
            .font_id(self.fonts.cyri.conrod_id)
            .desc_text_color(TEXT_COLOR);

            let item_tooltip = ItemTooltip::new(
                {
                    // Edge images [t, b, r, l]
                    // Corner images [tr, tl, br, bl]
                    let edge = &self.rot_imgs.tt_side;
                    let corner = &self.rot_imgs.tt_corner;
                    ImageFrame::new(
                        [edge.cw180, edge.none, edge.cw270, edge.cw90],
                        [corner.none, corner.cw270, corner.cw90, corner.cw180],
                        Color::Rgba(0.08, 0.07, 0.04, 1.0),
                        5.0,
                    )
                },
                self.client,
                self.info,
                self.imgs,
                self.item_imgs,
                self.pulse,
                self.msm,
                self.rbm,
                Some(inventory),
                self.localized_strings,
                self.item_i18n,
            )
            .title_font_size(self.fonts.cyri.scale(20))
            .parent(ui.window)
            .desc_font_size(self.fonts.cyri.scale(12))
            .font_id(self.fonts.cyri.conrod_id)
            .desc_text_color(TEXT_COLOR);

            let tab_package = TabPackage {
                global_state: self.global_state,
                client: self.client,
                info: self.info,
                imgs: self.imgs,
                item_imgs: self.item_imgs,
                fonts: self.fonts,
                localized_strings: self.localized_strings,
                item_i18n: self.item_i18n,
                pulse: self.pulse,
            };

            match state.active_tab {
                BagTab::Gear => {
                    // Gear tab
                    for event in GearMenu::new(
                        &tab_package,
                        inventory,
                        &tooltip,
                        &bag_tooltip,
                        &item_tooltip,
                        self.tooltip_manager,
                        self.item_tooltip_manager,
                        self.slot_manager,
                        self.stats,
                        self.skill_set,
                        self.health,
                        self.energy,
                        self.show,
                        self.body,
                        self.msm,
                        self.poise,
                        self.menu_events,
                        self.bg_ids,
                    )
                    .set(state.ids.gear_tab_content, ui)
                    {
                        match event {
                            GearMenuEvent::Close => events.push(BagEvent::Close),
                            GearMenuEvent::SwapEquippedWeapons => {
                                events.push(BagEvent::SwapEquippedWeapons)
                            },
                        }
                    }
                },
                BagTab::Items => {
                    // Inventory tab
                    for event in InventoryMenu::new(
                        &tab_package,
                        inventory,
                        &tooltip,
                        &bag_tooltip,
                        &item_tooltip,
                        self.tooltip_manager,
                        self.item_tooltip_manager,
                        self.slot_manager,
                        self.menu_events,
                        self.bg_ids,
                        self.show.bag_details,
                        self.show.crafting_fields.salvage,
                    )
                    .expanded_window(self.show.bag_menu_split)
                    .trading(self.show.trade)
                    .set(state.ids.inventory_tab_content, ui)
                    {
                        match event {
                            InventoryMenuEvent::Close => events.push(BagEvent::Close),
                            InventoryMenuEvent::BagExpand => events.push(BagEvent::BagExpand),
                            InventoryMenuEvent::SetDetailsMode => {
                                events.push(BagEvent::SetDetailsMode(!self.show.bag_details))
                            },
                            InventoryMenuEvent::ChangeInventorySortOrder => {
                                events.push(BagEvent::ChangeInventorySortOrder(
                                    self.global_state.settings.inventory.sort_order.next(),
                                ))
                            },
                            InventoryMenuEvent::SortInventory => {
                                events.push(BagEvent::SortInventory(
                                    self.global_state.settings.inventory.sort_order,
                                ));
                            },
                        }
                    }
                },
                tab if show_recipe => {
                    // Searchable recipe browser panel. It also fades out for a
                    // short time after the player leaves its tab.
                    let open = matches!(tab, BagTab::Craft | BagTab::Recipes);
                    let select_request = state.pending_recipe.clone();
                    let craft_sprite = self.nearby_craft_sprite;
                    let nearby_station = craft_sprite
                        .and_then(|(_, sprite)| CraftingStation::from_sprite(sprite));
                    for event in RecipeBrowser::new(
                        self.global_state,
                        self.imgs,
                        self.item_imgs,
                        self.fonts,
                        self.localized_strings,
                        self.item_i18n,
                        inventory,
                        self.rbm,
                        self.menu_events,
                        self.bg_ids,
                        &self.show.recipe_pins,
                        nearby_station,
                        craft_sprite,
                        select_request.as_deref(),
                        open,
                    )
                    .set(state.ids.recipe_browser, ui)
                    {
                        match event {
                            RecipeBrowserEvent::Craft { recipe_key, .. } => {
                                events.push(BagEvent::CraftRecipe {
                                    recipe_key,
                                    craft_sprite,
                                });
                            },
                            RecipeBrowserEvent::TogglePin { recipe_key } => {
                                events.push(BagEvent::TogglePinRecipe(recipe_key));
                            },
                        }
                    }
                    if select_request.is_some() {
                        state.update(|s| s.pending_recipe = None);
                    }
                    if !open {
                        let left = (state.recipe_close - dt).max(0.0);
                        state.update(|s| s.recipe_close = left);
                    }
                },
                tab => {
                    // Hub tabs: big buttons with an icon and a label for every
                    // action of this tab.
                    let buttons = hub_buttons(tab);
                    if state.ids.hub_buttons.len() < buttons.len() {
                        state.update(|s| {
                            s.ids
                                .hub_buttons
                                .resize(buttons.len(), &mut ui.widget_id_generator());
                            s.ids
                                .hub_icons
                                .resize(buttons.len(), &mut ui.widget_id_generator());
                        });
                    }
                    Text::new(tab.title())
                        .mid_top_with_margin_on(self.bg_ids.bg_frame, HUB_TOP)
                        .font_id(self.fonts.cyri.conrod_id)
                        .font_size(self.fonts.cyri.scale(20))
                        .color(TEXT_COLOR)
                        .set(state.ids.hub_title, ui);
                    Text::new("Everything is one click away.")
                        .mid_top_with_margin_on(state.ids.hub_title, -26.0)
                        .font_id(self.fonts.cyri.conrod_id)
                        .font_size(self.fonts.cyri.scale(13))
                        .color(TEXT_COLOR)
                        .set(state.ids.hub_hint, ui);
                    for (i, button) in buttons.iter().enumerate() {
                        let button_widget = Button::image(self.imgs.button)
                            .w_h(340.0, 58.0)
                            .hover_image(self.imgs.button_hover)
                            .press_image(self.imgs.button_press)
                            .label(button.label)
                            .label_font_id(self.fonts.cyri.conrod_id)
                            .label_font_size(self.fonts.cyri.scale(18))
                            .label_color(TEXT_COLOR)
                            .label_x(Relative::Scalar(20.0));
                        let placed = if i == 0 {
                            button_widget.top_left_with_margins_on(
                                self.bg_ids.bg_frame,
                                HUB_TOP + 44.0,
                                42.0,
                            )
                        } else {
                            button_widget.down_from(state.ids.hub_buttons[i - 1], 12.0)
                        };
                        if placed.set(state.ids.hub_buttons[i], ui).was_clicked() {
                            events.push(BagEvent::HubAction(button.action));
                        }
                        Image::new(hub_action_icon(self.imgs, button.action))
                            .w_h(26.0, 26.0)
                            .top_left_with_margins_on(state.ids.hub_buttons[i], 14.0, 12.0)
                            .set(state.ids.hub_icons[i], ui);
                    }
                },
            }
        }

        events
    }
}

widget_ids! {
    pub struct InventoryMenuIds {
        scrollbar_bg,
        scrollbar_slots,
        inv_alignment,
        slot_grid,
        bag_details_btn,
        inventory_sort,
        inventory_sort_selected,
        bag_expand_btn,
        space_txt,
        scroll_divider,
        spacing_above,
    }
}

pub struct InventoryMenuState {
    ids: InventoryMenuIds,
}

pub enum InventoryMenuEvent {
    Close,
    BagExpand,
    SetDetailsMode,
    ChangeInventorySortOrder,
    SortInventory,
}

#[derive(WidgetCommon)]
pub struct InventoryMenu<'a> {
    tab_package: &'a TabPackage<'a>,
    inventory: &'a Inventory,
    tooltip: &'a Tooltip<'a>,
    bag_tooltip: &'a Tooltip<'a>,
    item_tooltip: &'a ItemTooltip<'a>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
    tooltip_manager: &'a mut TooltipManager,
    item_tooltip_manager: &'a mut ItemTooltipManager,
    slot_manager: &'a mut SlotManager,
    menu_events: &'a Vec<MenuInput>,
    bag_ids: &'a BackgroundIds,
    details_mode: bool,
    show_salvage: bool,
    filter: TabFilters,
    expanded_window: bool,
    trading: bool,
}

impl<'a> InventoryMenu<'a> {
    builder_methods! {
        pub filter { filter = TabFilters }
        pub expanded_window { expanded_window = bool }
        pub trading { trading = bool }
    }

    /// Displays the contents of an inventory, can be filtered
    pub fn new(
        tab_package: &'a TabPackage<'a>,
        inventory: &'a Inventory,
        tooltip: &'a Tooltip<'a>,
        bag_tooltip: &'a Tooltip<'a>,
        item_tooltip: &'a ItemTooltip<'a>,
        tooltip_manager: &'a mut TooltipManager,
        item_tooltip_manager: &'a mut ItemTooltipManager,
        slot_manager: &'a mut SlotManager,
        menu_events: &'a Vec<MenuInput>,
        bag_ids: &'a BackgroundIds,
        details_mode: bool,
        show_salvage: bool,
    ) -> Self {
        Self {
            tab_package,
            inventory,
            tooltip,
            bag_tooltip,
            item_tooltip,
            common: widget::CommonBuilder::default(),
            tooltip_manager,
            item_tooltip_manager,
            slot_manager,
            menu_events,
            bag_ids,
            details_mode,
            show_salvage,
            filter: TabFilters::None,
            expanded_window: false,
            trading: false,
        }
    }
}

impl Widget for InventoryMenu<'_> {
    type Event = Vec<InventoryMenuEvent>;
    type State = InventoryMenuState;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        InventoryMenuState {
            ids: InventoryMenuIds::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        common_base::prof_span!("InventoryMenu::update");
        let widget::UpdateArgs { state, ui, .. } = args;
        let i18n = &self.tab_package.localized_strings;
        let mut events = Vec::new();

        // MENU INPUTS:
        /*
        for event in self.menu_events {
            if *event == MenuInput::Back {
                events.push(InventoryMenuEvent::Close);
            }
        }*/

        // The grid width and item slot size are all pixel perferct in their alignment
        // However, the slot spacing has a few pixel mismatches, but shouldn't be
        // noticable
        let grid_width = 376.0;
        let grid_height = 586.0;

        // Alignment for Grid
        Rectangle::fill_with([grid_width, grid_height], color::TRANSPARENT)
            .mid_bottom_with_margin_on(self.bag_ids.bg_frame, 3.5)
            .scroll_kids_vertically()
            .set(state.ids.inv_alignment, ui);

        // Adds spacing above the slots to make scrolling feel a bit more natural
        Rectangle::fill_with([grid_width, 5.0], color::TRANSPARENT)
            .mid_top_of(state.ids.inv_alignment)
            .set(state.ids.spacing_above, ui);

        let mut space_max = 0;
        let compact_mode = self
            .tab_package
            .global_state
            .settings
            .interface
            .toggle_compact_item_slots;
        let columns = if compact_mode { 9 } else { 6 };
        let spacing = if compact_mode { 2.0 } else { 5.8 };
        let slot_size = if compact_mode { 40.0 } else { 57.8 };
        let scroll_size = if compact_mode { 117 } else { 54 };

        // Bag Slots
        for event in SlotGrid::new(
            self.tab_package.client,
            self.tab_package.global_state,
            self.tab_package.imgs,
            self.tab_package.item_imgs,
            self.tab_package.fonts,
            self.item_tooltip_manager,
            self.slot_manager,
            self.inventory,
            self.item_tooltip,
            self.tab_package.localized_strings,
            self.tab_package.item_i18n,
            self.tab_package.info.viewpoint_entity,
            self.tab_package.pulse,
            self.menu_events,
            true, // is_us
            self.details_mode,
            self.show_salvage,
        )
        .columns(columns)
        .spacing(if self.details_mode { 0.0 } else { spacing })
        .slot_size(if self.details_mode { 20.0 } else { slot_size })
        .filter(self.filter)
        .w_of(state.ids.inv_alignment)
        .down_from(state.ids.spacing_above, 0.0)
        .set(state.ids.slot_grid, ui)
        {
            match event {
                SlotEvents::Close => events.push(InventoryMenuEvent::Close),
                SlotEvents::FilteredSize(size) => {
                    space_max = size;
                },
                _ => {},
            }
        }

        // Slots scrollbar
        if space_max > scroll_size {
            // Scrollbar-BG
            Image::new(self.tab_package.imgs.scrollbar_bg_big)
                .w_h(9.0, 577.0)
                .bottom_right_with_margins_on(self.bag_ids.bg_frame, 24.0, 3.0)
                .color(Some(UI_HIGHLIGHT_0))
                .set(state.ids.scrollbar_bg, ui);
            // Scrollbar
            Scrollbar::y_axis(state.ids.inv_alignment)
                .thickness(6.0)
                .h(530.0)
                .color(UI_MAIN)
                .middle_of(state.ids.scrollbar_bg)
                .set(state.ids.scrollbar_slots, ui);
        };

        // A visual divider above the item grid
        Rectangle::fill_with([grid_width, 1.5], Color::Rgba(0.314, 0.443, 0.443, 1.0))
            .up_from(state.ids.inv_alignment, 0.0)
            .set(state.ids.scroll_divider, ui);

        // Top buttons
        //
        // Toggle the split screen gear|inventory window
        if !self.trading {
            // Don't show button when trading
            if Button::image(if self.expanded_window {
                self.tab_package.imgs.expand_btn
            } else {
                self.tab_package.imgs.collapse_btn
            })
            .w_h(30.0, 17.0)
            .hover_image(if self.expanded_window {
                self.tab_package.imgs.expand_btn_hover
            } else {
                self.tab_package.imgs.collapse_btn_hover
            })
            .press_image(if self.expanded_window {
                self.tab_package.imgs.expand_btn_press
            } else {
                self.tab_package.imgs.collapse_btn_press
            })
            .align_left_of(state.ids.scroll_divider)
            .up_from(state.ids.scroll_divider, 5.0)
            .with_tooltip(
                self.tooltip_manager,
                &i18n.get_msg("hud-bag-toggle-expanded-window"),
                "",
                self.tooltip,
                color::WHITE,
            )
            .set(state.ids.bag_expand_btn, ui)
            .was_clicked()
            {
                events.push(InventoryMenuEvent::BagExpand);
            }
        }

        // Sort inventory button with selected mode -- middle button
        if Button::image(self.tab_package.imgs.inv_sort_selected_btn)
            .w_h(30.0, 17.0)
            .hover_image(self.tab_package.imgs.inv_sort_selected_btn_hover)
            .press_image(self.tab_package.imgs.inv_sort_selected_btn_press)
            .align_middle_x_of(state.ids.scroll_divider)
            .up_from(state.ids.scroll_divider, 5.0)
            .with_tooltip(
                self.tooltip_manager,
                &(match self.tab_package.global_state.settings.inventory.sort_order {
                    InventorySortOrder::Name => i18n.get_msg("hud-bag-sort_by_name"),
                    InventorySortOrder::Quality => i18n.get_msg("hud-bag-sort_by_quality"),
                    InventorySortOrder::Category => i18n.get_msg("hud-bag-sort_by_category"),
                    InventorySortOrder::Tag => i18n.get_msg("hud-bag-sort_by_tag"),
                    InventorySortOrder::Amount => i18n.get_msg("hud-bag-sort_by_quantity"),
                }),
                "",
                self.tooltip,
                color::WHITE,
            )
            .set(state.ids.inventory_sort_selected, ui)
            .was_clicked()
        {
            events.push(InventoryMenuEvent::SortInventory);
        }

        // Sort mode inventory button -- left button
        if Button::image(self.tab_package.imgs.inv_sort_btn)
            .w_h(30.0, 17.0)
            .hover_image(self.tab_package.imgs.inv_sort_btn_hover)
            .press_image(self.tab_package.imgs.inv_sort_btn_press)
            .left_from(state.ids.inventory_sort_selected, 10.0)
            .with_tooltip(
                self.tooltip_manager,
                &(match self
                    .tab_package
                    .global_state
                    .settings
                    .inventory
                    .sort_order
                    .next()
                {
                    InventorySortOrder::Name => i18n.get_msg("hud-bag-change_to_sort_by_name"),
                    InventorySortOrder::Quality => {
                        i18n.get_msg("hud-bag-change_to_sort_by_quality")
                    },
                    InventorySortOrder::Category => {
                        i18n.get_msg("hud-bag-change_to_sort_by_category")
                    },
                    InventorySortOrder::Tag => i18n.get_msg("hud-bag-change_to_sort_by_tag"),
                    InventorySortOrder::Amount => {
                        i18n.get_msg("hud-bag-change_to_sort_by_quantity")
                    },
                }),
                "",
                self.tooltip,
                color::WHITE,
            )
            .set(state.ids.inventory_sort, ui)
            .was_clicked()
        {
            events.push(InventoryMenuEvent::ChangeInventorySortOrder);
        }

        // Button to toggle grid/list mode -- right button
        let (txt, btn, hover, press) = if self.details_mode {
            (
                "Grid mode",
                self.tab_package.imgs.grid_btn,
                self.tab_package.imgs.grid_btn_hover,
                self.tab_package.imgs.grid_btn_press,
            )
        } else {
            (
                "List mode",
                self.tab_package.imgs.list_btn,
                self.tab_package.imgs.list_btn_hover,
                self.tab_package.imgs.list_btn_press,
            )
        };
        if Button::image(btn)
            .w_h(32.0, 17.0)
            .hover_image(hover)
            .press_image(press)
            .right_from(state.ids.inventory_sort_selected, 10.0)
            .with_tooltip(self.tooltip_manager, txt, "", self.bag_tooltip, TEXT_COLOR)
            .set(state.ids.bag_details_btn, ui)
            .was_clicked()
        {
            events.push(InventoryMenuEvent::SetDetailsMode);
        }

        // Inventory space text
        let space_used = self.inventory.populated_slots();
        let space_max = self.inventory.slots().count();
        let bag_space = format!("{}/{}", space_used, space_max);
        let bag_space_percentage = space_used as f32 / space_max as f32;
        Text::new(&bag_space)
            .align_right_of(state.ids.scroll_divider)
            .up_from(state.ids.scroll_divider, 7.5)
            .font_id(self.tab_package.fonts.cyri.conrod_id)
            .font_size(self.tab_package.fonts.cyri.scale(14))
            .color(if bag_space_percentage < 0.8 {
                TEXT_COLOR
            } else if bag_space_percentage < 1.0 {
                LOW_HP_COLOR
            } else {
                CRITICAL_HP_COLOR
            })
            .set(state.ids.space_txt, ui);

        events
    }
}

widget_ids! {
    pub struct GearMenuIds {
        inv_alignment,
        slot_grid,
        scrollbar_bg,
        scrollbar_slots,
        scroll_divider,
        spacing_above,
        // Armor slots
        head_slot,
        neck_slot,
        chest_slot,
        shoulders_slot,
        hands_slot,
        legs_slot,
        belt_slot,
        lantern_slot,
        ring1_slot,
        ring2_slot,
        feet_slot,
        back_slot,
        tabard_slot,
        glider_slot,
        active_mainhand_slot,
        active_offhand_slot,
        inactive_mainhand_slot,
        inactive_offhand_slot,
        swap_equipped_weapons_btn,
        bag1_slot,
        bag2_slot,
        bag3_slot,
        bag4_slot,
        // Stats
        stat_icons[],
        stat_txts[],
    }
}

pub struct GearMenuState {
    ids: GearMenuIds,
    is_focused: bool,
    active_gear_slot: usize,
}

pub enum GearMenuEvent {
    Close,
    SwapEquippedWeapons,
}

#[derive(WidgetCommon)]
pub struct GearMenu<'a> {
    tab_package: &'a TabPackage<'a>,
    inventory: &'a Inventory,
    tooltip: &'a Tooltip<'a>,
    bag_tooltip: &'a Tooltip<'a>,
    item_tooltip: &'a ItemTooltip<'a>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
    tooltip_manager: &'a mut TooltipManager,
    item_tooltip_manager: &'a mut ItemTooltipManager,
    slot_manager: &'a mut SlotManager,
    stats: &'a Stats,
    skill_set: &'a SkillSet,
    health: &'a Health,
    energy: &'a Energy,
    show: &'a Show,
    body: &'a Body,
    msm: &'a MaterialStatManifest,
    poise: &'a Poise,
    menu_events: &'a Vec<MenuInput>,
    bag_ids: &'a BackgroundIds,
}

impl<'a> GearMenu<'a> {
    /// Displays an entities equipped gear, while showing their stats (and gear
    /// inventory as well if viewed as a bag tab)
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        tab_package: &'a TabPackage,
        inventory: &'a Inventory,
        tooltip: &'a Tooltip<'a>,
        bag_tooltip: &'a Tooltip<'a>,
        item_tooltip: &'a ItemTooltip<'a>,
        tooltip_manager: &'a mut TooltipManager,
        item_tooltip_manager: &'a mut ItemTooltipManager,
        slot_manager: &'a mut SlotManager,
        stats: &'a Stats,
        skill_set: &'a SkillSet,
        health: &'a Health,
        energy: &'a Energy,
        show: &'a Show,
        body: &'a Body,
        msm: &'a MaterialStatManifest,
        poise: &'a Poise,
        menu_events: &'a Vec<MenuInput>,
        bag_ids: &'a BackgroundIds,
    ) -> Self {
        Self {
            tab_package,
            inventory,
            tooltip,
            bag_tooltip,
            item_tooltip,
            common: widget::CommonBuilder::default(),
            tooltip_manager,
            item_tooltip_manager,
            slot_manager,
            stats,
            skill_set,
            health,
            energy,
            show,
            body,
            msm,
            poise,
            menu_events,
            bag_ids,
        }
    }
}

impl Widget for GearMenu<'_> {
    type Event = Vec<GearMenuEvent>;
    type State = GearMenuState;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        GearMenuState {
            ids: GearMenuIds::new(id_gen),
            is_focused: false,
            active_gear_slot: 2,
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        common_base::prof_span!("GearMenu::update");
        let widget::UpdateArgs { state, ui, .. } = args;
        let i18n = &self.tab_package.localized_strings;
        let mut events = Vec::new();

        // MENU INPUTS: manage equipped gear
        // Up: try to go up one
        // Down: try to go down one
        // Left: try to go left one
        // Right: try to move right one
        // Apply: select highlighed gear slot
        // Back: closes the bag
        if state.is_focused {
            for event in self.menu_events {
                match *event {
                    MenuInput::Up => state.update(|s| {
                        // So many values to manual set...
                        match s.active_gear_slot {
                            // weapon switch button
                            0 => {},
                            // primary weapon left
                            1 => s.active_gear_slot = 5,
                            // secondary weapon left
                            2 => s.active_gear_slot = 6,
                            // secondary weapon right
                            3 => s.active_gear_slot = 6,
                            // primary weapon right
                            4 => s.active_gear_slot = 7,
                            // back
                            5 => s.active_gear_slot = 8,
                            // pants
                            6 => s.active_gear_slot = 9,
                            // shoes
                            7 => s.active_gear_slot = 10,
                            // jewelry left
                            8 => s.active_gear_slot = 11,
                            // belt
                            9 => s.active_gear_slot = 12,
                            // jewelry right
                            10 => s.active_gear_slot = 13,
                            // shoulder
                            11 => s.active_gear_slot = 14,
                            // chest
                            12 => s.active_gear_slot = 14,
                            // hands/gloves
                            13 => s.active_gear_slot = 14,
                            // jewelry center
                            14 => s.active_gear_slot = 15,
                            // hat
                            15 => {},
                            // tabard
                            16 => s.active_gear_slot = 17,
                            // glider
                            17 => s.active_gear_slot = 18,
                            // lantern
                            18 => {},
                            // Bag 1
                            19 => s.active_gear_slot = 16,
                            // Bag 2
                            20 => s.active_gear_slot = 19,
                            // Bag 3
                            21 => s.active_gear_slot = 20,
                            // Bag 4
                            22 => s.active_gear_slot = 21,
                            // reset to 1 if unexpected
                            _ => s.active_gear_slot = 1,
                        }
                    }),
                    MenuInput::Down => state.update(|s| {
                        match s.active_gear_slot {
                            // weapon switch button
                            0 => s.is_focused = false,
                            // primary weapon 1
                            1 => s.is_focused = false,
                            // secondary weapon 1
                            2 => s.is_focused = false,
                            // secondary weapon 2
                            3 => s.is_focused = false,
                            // primary weapon 2
                            4 => s.is_focused = false,
                            // back
                            5 => s.active_gear_slot = 1,
                            // pants
                            6 => s.active_gear_slot = 2,
                            // shoes
                            7 => s.active_gear_slot = 4,
                            // jewelry left
                            8 => s.active_gear_slot = 5,
                            // belt
                            9 => s.active_gear_slot = 6,
                            // jewelry right
                            10 => s.active_gear_slot = 7,
                            // shoulder
                            11 => s.active_gear_slot = 8,
                            // chest
                            12 => s.active_gear_slot = 9,
                            // hands/gloves
                            13 => s.active_gear_slot = 10,
                            // jewelry center
                            14 => s.active_gear_slot = 12,
                            // hat
                            15 => s.active_gear_slot = 14,
                            // tabard
                            16 => s.active_gear_slot = 19,
                            // glider
                            17 => s.active_gear_slot = 16,
                            // lantern
                            18 => s.active_gear_slot = 17,
                            // Bag 1
                            19 => s.active_gear_slot = 20,
                            // Bag 2
                            20 => s.active_gear_slot = 21,
                            // Bag 3
                            21 => s.active_gear_slot = 22,
                            // Bag 4
                            22 => s.is_focused = false,
                            // reset to 1 if unexpected
                            _ => s.active_gear_slot = 1,
                        }
                    }),
                    MenuInput::Left => state.update(|s| {
                        match s.active_gear_slot {
                            // weapon switch button
                            0 => {},
                            // primary weapon 1
                            1 => s.active_gear_slot = 0 + 1,
                            // secondary weapon 1
                            2 => s.active_gear_slot = 1,
                            // secondary weapon 2
                            3 => s.active_gear_slot = 2,
                            // primary weapon 2
                            4 => s.active_gear_slot = 3,
                            // back
                            5 => {},
                            // pants
                            6 => s.active_gear_slot = 5,
                            // shoes
                            7 => s.active_gear_slot = 6,
                            // jewelry left
                            8 => {},
                            // belt
                            9 => s.active_gear_slot = 8,
                            // jewelry right
                            10 => s.active_gear_slot = 9,
                            // shoulder
                            11 => {},
                            // chest
                            12 => s.active_gear_slot = 11,
                            // hands/gloves
                            13 => s.active_gear_slot = 12,
                            // jewelry center
                            14 => {},
                            // hat
                            15 => {},
                            // tabard
                            16 => s.active_gear_slot = 13,
                            // glider
                            17 => s.active_gear_slot = 14,
                            // lantern
                            18 => s.active_gear_slot = 15,
                            // Bag 1
                            19 => s.active_gear_slot = 13,
                            // Bag 2
                            20 => s.active_gear_slot = 10,
                            // Bag 3
                            21 => s.active_gear_slot = 7,
                            // Bag 4
                            22 => s.active_gear_slot = 4,
                            // reset to 1 if unexpected
                            _ => s.active_gear_slot = 1,
                        }
                    }),
                    MenuInput::Right => state.update(|s| {
                        match s.active_gear_slot {
                            // weapon switch button
                            0 => s.active_gear_slot = 1,
                            // primary weapon 1
                            1 => s.active_gear_slot = 2,
                            // secondary weapon 1
                            2 => s.active_gear_slot = 3,
                            // secondary weapon 2
                            3 => s.active_gear_slot = 4,
                            // primary weapon 1
                            4 => s.active_gear_slot = 22,
                            // back
                            5 => s.active_gear_slot = 6,
                            // pants
                            6 => s.active_gear_slot = 7,
                            // shoes
                            7 => s.active_gear_slot = 21,
                            // jewelry left
                            8 => s.active_gear_slot = 9,
                            // belt
                            9 => s.active_gear_slot = 10,
                            // jewelry right
                            10 => s.active_gear_slot = 20,
                            // shoulder
                            11 => s.active_gear_slot = 12,
                            // chest
                            12 => s.active_gear_slot = 13,
                            // hands/gloves
                            13 => s.active_gear_slot = 19,
                            // jewelry center
                            14 => s.active_gear_slot = 17,
                            // hat
                            15 => s.active_gear_slot = 18,
                            // tabard
                            16 => {},
                            // glider
                            17 => {},
                            // lantern
                            18 => {},
                            // Bag 1
                            19 => {},
                            // Bag 2
                            20 => {},
                            // Bag 3
                            21 => {},
                            // Bag 4
                            22 => {},
                            // reset to 1 if unexpected
                            _ => s.active_gear_slot = 1,
                        }
                    }),
                    MenuInput::Apply => {
                        // TODO
                    },
                    MenuInput::Back => events.push(GearMenuEvent::Close),
                    _ => {},
                }
            }
        }

        // Inventory slots (filtered to equipment only)
        let grid_width = 376.0;
        let grid_height = 200.0;

        Rectangle::fill_with([grid_width, grid_height], color::TRANSPARENT)
            .mid_bottom_with_margin_on(self.bag_ids.bg_frame, 3.5)
            .scroll_kids_vertically()
            .set(state.ids.inv_alignment, ui);

        if !self.show.bag_menu_split || self.show.trade {
            // Adds spacing above the slots to make scrolling feel a bit more natural
            Rectangle::fill_with([grid_width, 5.0], color::TRANSPARENT)
                .mid_top_of(state.ids.inv_alignment)
                .set(state.ids.spacing_above, ui);

            let mut space_max = 0;
            let compact_mode = self
                .tab_package
                .global_state
                .settings
                .interface
                .toggle_compact_item_slots;
            let columns = if compact_mode { 9 } else { 6 };
            let spacing = if compact_mode { 2.0 } else { 5.8 };
            let slot_size = if compact_mode { 40.0 } else { 57.8 };
            let scroll_size = if compact_mode { 36 } else { 24 };

            // Bag slots
            for event in SlotGrid::new(
                self.tab_package.client,
                self.tab_package.global_state,
                self.tab_package.imgs,
                self.tab_package.item_imgs,
                self.tab_package.fonts,
                self.item_tooltip_manager,
                self.slot_manager,
                self.inventory,
                self.item_tooltip,
                self.tab_package.localized_strings,
                self.tab_package.item_i18n,
                self.tab_package.info.viewpoint_entity,
                self.tab_package.pulse,
                self.menu_events,
                true,                  // is_us
                self.show.bag_details, // details_mode
                self.show.crafting_fields.salvage,
            )
            .columns(columns)
            .spacing(if self.show.bag_details { 0.0 } else { spacing })
            // If the items are in focused, then gear is not (and vice-versa)
            .is_focused(!state.is_focused)
            .slot_size(if self.show.bag_details {
                20.0
            } else {
                slot_size
            })
            .filter(TabFilters::Gear)
            .w_of(state.ids.inv_alignment)
            .down_from(state.ids.spacing_above, 0.0)
            .set(state.ids.slot_grid, ui)
            {
                match event {
                    SlotEvents::Close => events.push(GearMenuEvent::Close),
                    SlotEvents::ExitUp => {
                        // User went up, out of the item list
                        // Switch focus to this widget---gear slots
                        state.update(|s| {
                            s.is_focused = true;
                        })
                    },
                    SlotEvents::FilteredSize(size) => {
                        space_max = size;
                    },
                    _ => {},
                }
            }

            // Scrollbar
            if space_max > scroll_size {
                // Scrollbar-BG
                Image::new(self.tab_package.imgs.scrollbar_bg)
                    .w_h(9.0, 180.0)
                    .bottom_right_with_margins_on(self.bag_ids.bg_frame, 24.0, 3.0)
                    .color(Some(UI_HIGHLIGHT_0))
                    .set(state.ids.scrollbar_bg, ui);
                // Scrollbar
                Scrollbar::y_axis(state.ids.inv_alignment)
                    .thickness(6.0)
                    .h(133.0)
                    .color(UI_MAIN)
                    .middle_of(state.ids.scrollbar_bg)
                    .set(state.ids.scrollbar_slots, ui);
            };
        }

        // A visual divider above the item grid
        Rectangle::fill_with([grid_width, 1.5], Color::Rgba(0.314, 0.443, 0.443, 1.0))
            .up_from(state.ids.inv_alignment, 0.0)
            .set(state.ids.scroll_divider, ui);

        // Armor slots
        let mut slot_maker = SlotMaker {
            empty_slot: self.tab_package.imgs.armor_slot_empty,
            hovered_slot: self.tab_package.imgs.skillbar_index,
            filled_slot: self.tab_package.imgs.armor_slot,
            selected_slot: self.tab_package.imgs.armor_slot_sel,
            background_color: Some(UI_HIGHLIGHT_0),
            content_size: ContentSize {
                width_height_ratio: 1.0,
                max_fraction: 0.75, /* Changes the item image size by setting a maximum
                                     * fraction
                                     * of either the width or height */
            },
            selected_content_scale: 1.067,
            amount_font: self.tab_package.fonts.cyri.conrod_id,
            amount_margins: Vec2::new(-4.0, 0.0),
            amount_font_size: self.tab_package.fonts.cyri.scale(12),
            amount_text_color: TEXT_COLOR,
            content_source: self.inventory,
            image_source: self.tab_package.item_imgs,
            slot_manager: Some(self.slot_manager),
            global_state: self.tab_package.global_state,
            pulse: self.tab_package.pulse,
        };

        // NOTE: Yes, macros considered harmful.
        // Though, this code mutably captures two different fields of `self`
        // This works because it's different branches of if-let
        // so in reality borrow checker allows you to do this as you
        // capture only one field.
        //
        // The less impossible, but still tricky part is denote type of
        // `$slot_maker` which has 1 lifetype parameter and 3 type parameters
        // in such way that it implements all traits conrod needs.
        //
        // And final part is that this uses that much of arguments
        // that just by passing all of them, you will get about the same
        // amount of lines this macro has or even more.
        //
        // So considering how many times we copy-paste this code
        // and how easy this macro looks it sounds like lawful evil.
        //
        // What this actually does is checks if we have equipped item on this slot
        // and if we do, display item tooltip for it.
        // If not, just show text of slot name.
        macro_rules! set_tooltip {
            ($slot_maker:expr, $slot_id:expr, $slot:expr, $desc:expr) => {
                if let Some(item) = self.inventory.equipped($slot) {
                    let manager = &mut *self.item_tooltip_manager;
                    $slot_maker
                        .with_item_tooltip(
                            manager,
                            core::iter::once(item as &dyn ItemDesc),
                            &None,
                            self.item_tooltip,
                        )
                        .set($slot_id, ui)
                } else {
                    let manager = &mut *self.tooltip_manager;
                    $slot_maker
                        .with_tooltip(
                            manager,
                            &i18n.get_msg($desc),
                            "",
                            self.tooltip,
                            color::WHITE,
                        )
                        .set($slot_id, ui)
                }
            };
        }

        let filled_slot = self.tab_package.imgs.armor_slot;
        // Stat icons and text
        state.update(|s| {
            s.ids
                .stat_icons
                .resize(STATS.len(), &mut ui.widget_id_generator())
        });
        state.update(|s| {
            s.ids
                .stat_txts
                .resize(STATS.len(), &mut ui.widget_id_generator())
        });
        // Stats
        let block_gear_tab = self.show.bag_menu_split && !self.show.trade;
        let combat_rating = combat_rating(
            self.inventory,
            self.health,
            self.energy,
            self.poise,
            self.skill_set,
            *self.body,
            self.msm,
        )
        .min(999.9);
        let indicator_col = cr_color(combat_rating);
        let img_size = if block_gear_tab { 25.0 } else { 20.0 };
        for i in STATS.iter().copied().enumerate() {
            let btn = Button::image(match i.1 {
                "Health" => self.tab_package.imgs.health_ico,
                "Energy" => self.tab_package.imgs.energy_ico,
                "Combat Rating" => self.tab_package.imgs.combat_rating_ico,
                "Protection" => self.tab_package.imgs.protection_ico,
                "Stun Resilience" => self.tab_package.imgs.stun_res_ico,
                "Stealth" => self.tab_package.imgs.stealth_rating_ico,
                _ => self.tab_package.imgs.nothing,
            })
            .w_h(img_size, img_size)
            .image_color(if i.1 == "Combat Rating" {
                indicator_col
            } else {
                TEXT_COLOR
            });
            let protection_txt = format!(
                "{}%",
                (100.0
                    * Damage::compute_damage_reduction(
                        None,
                        Some(self.inventory),
                        Some(self.stats),
                        self.msm
                    )) as i32
            );
            let health_txt = format!("{}", self.health.maximum().round() as usize);
            let energy_txt = format!("{}", self.energy.maximum().round() as usize);
            let combat_rating_txt = format!("{}", (combat_rating * 10.0) as usize);
            let stun_res_txt = format!(
                "{}",
                (100.0
                    * Poise::compute_poise_damage_reduction(
                        Some(self.inventory),
                        self.msm,
                        None,
                        Some(self.stats),
                    )) as i32
            );
            let stealth_txt = format!(
                "{:.1}%",
                ((1.0
                    - perception_dist_multiplier_from_stealth(
                        Some(self.inventory),
                        None,
                        self.msm
                    ))
                    * 100.0)
            );
            let btn = if i.0 == 0 {
                if !self.show.bag_menu_split || self.show.trade {
                    // Top left corner of gear tab
                    btn.top_left_with_margins_on(self.bag_ids.bg_frame, 265.0, 10.0)
                } else {
                    // Bottom of gear tab
                    btn.top_left_with_margins_on(state.ids.inv_alignment, 10.0, 25.0)
                }
            } else {
                if !self.show.bag_menu_split || self.show.trade {
                    // Top left corner of gear tab
                    btn.down_from(state.ids.stat_icons[i.0 - 1], 7.0)
                } else {
                    // Bottom of gear tab
                    if i.0 % 2 != 0 {
                        // If odd, place beneath previous stat
                        btn.down_from(state.ids.stat_icons[i.0 - 1], 15.0)
                    } else {
                        // If even
                        btn.right_from(state.ids.stat_icons[i.0 - 2], 90.0)
                    }
                }
            };
            let tooltip_head = match i.1 {
                "Health" => i18n.get_msg("hud-bag-health"),
                "Energy" => i18n.get_msg("hud-bag-energy"),
                "Combat Rating" => i18n.get_msg("hud-bag-combat_rating"),
                "Protection" => i18n.get_msg("hud-bag-protection"),
                "Stun Resilience" => i18n.get_msg("hud-bag-stun_res"),
                "Stealth" => i18n.get_msg("hud-bag-stealth"),
                _ => Cow::Borrowed(""),
            };
            let tooltip_txt = match i.1 {
                "Combat Rating" => i18n.get_msg("hud-bag-combat_rating_desc"),
                "Protection" => i18n.get_msg("hud-bag-protection_desc"),
                "Stun Resilience" => i18n.get_msg("hud-bag-stun_res_desc"),
                _ => Cow::Borrowed(""),
            };
            btn.with_tooltip(
                self.tooltip_manager,
                &tooltip_head,
                &tooltip_txt,
                self.bag_tooltip,
                TEXT_COLOR,
            )
            .set(state.ids.stat_icons[i.0], ui);
            Text::new(match i.1 {
                "Health" => &health_txt,
                "Energy" => &energy_txt,
                "Combat Rating" => &combat_rating_txt,
                "Protection" => &protection_txt,
                "Stun Resilience" => &stun_res_txt,
                "Stealth" => &stealth_txt,
                _ => "",
            })
            .right_from(state.ids.stat_icons[i.0], 10.0)
            .font_id(self.tab_package.fonts.cyri.conrod_id)
            .font_size(if block_gear_tab {
                self.tab_package.fonts.cyri.scale(20)
            } else {
                self.tab_package.fonts.cyri.scale(14)
            })
            .color(TEXT_COLOR)
            .graphics_for(state.ids.stat_icons[i.0])
            .set(state.ids.stat_txts[i.0], ui);
        }
        // Loadout Slots
        // Head
        let item_slot = EquipSlot::Armor(ArmorSlot::Head);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 15 && state.is_focused,
                false,
            )
            .mid_top_with_margin_on(self.bag_ids.bg_frame, 270.0)
            .with_icon(
                self.tab_package.imgs.head_bg,
                Vec2::new(32.0, 40.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.head_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-head");

        // Necklace
        let item_slot = EquipSlot::Armor(ArmorSlot::Neck);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 14 && state.is_focused,
                false,
            )
            .mid_bottom_with_margin_on(state.ids.head_slot, -50.0)
            .with_icon(
                self.tab_package.imgs.necklace_bg,
                Vec2::new(40.0, 31.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.neck_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-neck");

        // Chest
        //Image::new(self.imgs.armor_slot) // different graphics for empty/non empty
        let item_slot = EquipSlot::Armor(ArmorSlot::Chest);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [80.0; 2],
                state.active_gear_slot == 12 && state.is_focused,
                false,
            )
            .mid_bottom_with_margin_on(state.ids.neck_slot, -90.0)
            .with_icon(
                self.tab_package.imgs.chest_bg,
                Vec2::new(64.0, 42.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.chest_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-chest");

        // Shoulders
        let item_slot = EquipSlot::Armor(ArmorSlot::Shoulders);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [65.0; 2],
                state.active_gear_slot == 11 && state.is_focused,
                false,
            )
            .bottom_left_with_margins_on(state.ids.chest_slot, 0.0, -80.0)
            .with_icon(
                self.tab_package.imgs.shoulders_bg,
                Vec2::new(60.0, 36.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.shoulders_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-shoulders");

        // Hands
        let item_slot = EquipSlot::Armor(ArmorSlot::Hands);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [65.0; 2],
                state.active_gear_slot == 13 && state.is_focused,
                false,
            )
            .bottom_right_with_margins_on(state.ids.chest_slot, 0.0, -80.0)
            .with_icon(
                self.tab_package.imgs.hands_bg,
                Vec2::new(55.0, 60.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.hands_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-hands");

        // Belt
        let item_slot = EquipSlot::Armor(ArmorSlot::Belt);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 9 && state.is_focused,
                false,
            )
            .mid_bottom_with_margin_on(state.ids.chest_slot, -50.0)
            .with_icon(
                self.tab_package.imgs.belt_bg,
                Vec2::new(40.0, 23.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.belt_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-belt");

        // Legs
        let item_slot = EquipSlot::Armor(ArmorSlot::Legs);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [80.0; 2],
                state.active_gear_slot == 6 && state.is_focused,
                false,
            )
            .mid_bottom_with_margin_on(state.ids.belt_slot, -90.0)
            .with_icon(
                self.tab_package.imgs.legs_bg,
                Vec2::new(48.0, 70.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.legs_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-legs");

        // Ring right
        let item_slot = EquipSlot::Armor(ArmorSlot::Ring1);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 10 && state.is_focused,
                false,
            )
            .bottom_left_with_margins_on(state.ids.hands_slot, -50.0, 0.0)
            .with_icon(
                self.tab_package.imgs.ring_bg,
                Vec2::new(36.0, 40.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.ring1_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-ring");

        // Ring left
        let item_slot = EquipSlot::Armor(ArmorSlot::Ring2);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 8 && state.is_focused,
                false,
            )
            .bottom_right_with_margins_on(state.ids.shoulders_slot, -50.0, 0.0)
            .with_icon(
                self.tab_package.imgs.ring_bg,
                Vec2::new(36.0, 40.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.ring2_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-ring");

        // Back
        let item_slot = EquipSlot::Armor(ArmorSlot::Back);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 5 && state.is_focused,
                false,
            )
            .down_from(state.ids.ring2_slot, 10.0)
            .with_icon(
                self.tab_package.imgs.back_bg,
                Vec2::new(33.0, 40.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.back_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-back");

        // Foot
        let item_slot = EquipSlot::Armor(ArmorSlot::Feet);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 7 && state.is_focused,
                false,
            )
            .down_from(state.ids.ring1_slot, 10.0)
            .with_icon(
                self.tab_package.imgs.feet_bg,
                Vec2::new(32.0, 40.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.feet_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-feet");

        // Lantern
        let item_slot = EquipSlot::Lantern;
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 18 && state.is_focused,
                false,
            )
            .top_right_with_margins_on(self.bag_ids.bg_frame, 270.0, 5.0)
            .with_icon(
                self.tab_package.imgs.lantern_bg,
                Vec2::new(24.0, 38.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.lantern_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-lantern");

        // Glider
        let item_slot = EquipSlot::Glider;
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 17 && state.is_focused,
                false,
            )
            .down_from(state.ids.lantern_slot, 5.0)
            .with_icon(
                self.tab_package.imgs.glider_bg,
                Vec2::new(38.0, 38.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.glider_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-glider");

        // Tabard
        let item_slot = EquipSlot::Armor(ArmorSlot::Tabard);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 16 && state.is_focused,
                false,
            )
            .down_from(state.ids.glider_slot, 5.0)
            .with_icon(
                self.tab_package.imgs.tabard_bg,
                Vec2::new(38.0, 38.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.tabard_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-tabard");

        // Active Mainhand/Left-Slot
        let item_slot = EquipSlot::ActiveMainhand;
        let slot = slot_maker
            .fabricate(
                item_slot,
                [80.0; 2],
                state.active_gear_slot == 1 && state.is_focused,
                false,
            )
            .bottom_right_with_margins_on(state.ids.back_slot, -90.0, 0.0)
            .with_icon(
                self.tab_package.imgs.mainhand_bg,
                Vec2::new(75.0, 75.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.active_mainhand_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-mainhand");

        // Active Offhand/Right-Slot
        let item_slot = EquipSlot::ActiveOffhand;
        let slot = slot_maker
            .fabricate(
                item_slot,
                [80.0; 2],
                state.active_gear_slot == 4 && state.is_focused,
                false,
            )
            .bottom_left_with_margins_on(state.ids.feet_slot, -90.0, 0.0)
            .with_icon(
                self.tab_package.imgs.offhand_bg,
                Vec2::new(75.0, 75.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.active_offhand_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-offhand");

        // Inactive Mainhand/Left-Slot
        let item_slot = EquipSlot::InactiveMainhand;
        let slot = slot_maker
            .fabricate(
                item_slot,
                [35.0; 2],
                state.active_gear_slot == 2 && state.is_focused,
                false,
            )
            .bottom_right_with_margins_on(state.ids.active_mainhand_slot, 0.0, -47.0)
            .with_icon(
                self.tab_package.imgs.mainhand_bg,
                Vec2::new(35.0, 35.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.inactive_mainhand_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-inactive_mainhand");

        // Inactive Offhand/Right-Slot
        let item_slot = EquipSlot::InactiveOffhand;
        let slot = slot_maker
            .fabricate(
                item_slot,
                [35.0; 2],
                state.active_gear_slot == 3 && state.is_focused,
                false,
            )
            .bottom_left_with_margins_on(state.ids.active_offhand_slot, 0.0, -47.0)
            .with_icon(
                self.tab_package.imgs.offhand_bg,
                Vec2::new(35.0, 35.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.inactive_offhand_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-inactive_offhand");

        if Button::image(self.tab_package.imgs.swap_equipped_weapons_btn)
            .hover_image(self.tab_package.imgs.swap_equipped_weapons_btn_hover)
            .press_image(self.tab_package.imgs.swap_equipped_weapons_btn_press)
            .w_h(32.0, 40.0)
            .bottom_left_with_margins_on(self.bag_ids.bg_frame, 0.0, 23.3)
            .align_middle_y_of(state.ids.active_mainhand_slot)
            .with_tooltip(
                self.tooltip_manager,
                &i18n.get_msg("hud-bag-swap_equipped_weapons_title"),
                &(if let Some(key) = self
                    .tab_package
                    .global_state
                    .settings
                    .controls
                    .get_binding(GameInput::SwapLoadout)
                {
                    i18n.get_msg_ctx("hud-bag-swap_equipped_weapons_desc", &i18n::fluent_args! {
                        "key" => key.display_string()
                    })
                } else {
                    Cow::Borrowed("")
                }),
                self.tooltip,
                color::WHITE,
            )
            .set(state.ids.swap_equipped_weapons_btn, ui)
            .was_clicked()
        {
            events.push(GearMenuEvent::SwapEquippedWeapons);
        }

        // Bag 1
        let item_slot = EquipSlot::Armor(ArmorSlot::Bag1);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 19 && state.is_focused,
                false,
            )
            .down_from(state.ids.tabard_slot, 25.0)
            .with_icon(
                self.tab_package.imgs.bag_bg,
                Vec2::new(28.0, 24.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.bag1_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-bag");

        // Bag 2
        let item_slot = EquipSlot::Armor(ArmorSlot::Bag2);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 20 && state.is_focused,
                false,
            )
            .down_from(state.ids.bag1_slot, 5.0)
            .with_icon(
                self.tab_package.imgs.bag_bg,
                Vec2::new(28.0, 24.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.bag2_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-bag");

        // Bag 3
        let item_slot = EquipSlot::Armor(ArmorSlot::Bag3);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 21 && state.is_focused,
                false,
            )
            .down_from(state.ids.bag2_slot, 5.0)
            .with_icon(
                self.tab_package.imgs.bag_bg,
                Vec2::new(28.0, 24.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.bag3_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-bag");

        // Bag 4
        let item_slot = EquipSlot::Armor(ArmorSlot::Bag4);
        let slot = slot_maker
            .fabricate(
                item_slot,
                [40.0; 2],
                state.active_gear_slot == 22 && state.is_focused,
                false,
            )
            .down_from(state.ids.bag3_slot, 2.0)
            .with_icon(
                self.tab_package.imgs.bag_bg,
                Vec2::new(28.0, 24.0),
                Some(UI_MAIN),
            )
            .filled_slot(filled_slot);

        let slot_id = state.ids.bag4_slot;
        set_tooltip!(slot, slot_id, item_slot, "hud-bag-bag");

        events
    }
}
