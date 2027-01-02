//! Searchable recipe browser for the inventory crafting tab.
//!
//! The panel shows every recipe in `RecipeBookManifest` (from
//! `common::crafting`), so it is a JEI-style helper: search, pick a recipe,
//! read the result, station and where each ingredient comes from, filter to
//! what you can make now, craft it, or pin up to eight recipes.
//!
//! All filtering, station and pin logic lives in plain functions so it can
//! be tested without a renderer.

use super::{
    TEXT_COLOR, TEXT_GRAY_COLOR, UI_MAIN,
    img_ids::Imgs,
    item_imgs::ItemImgs,
    motion::PanelMotion,
    ui_icons::{self, ICON_SIZE, IconSlot},
};
use crate::{
    GlobalState,
    ui::fonts::Fonts,
    window::MenuInput,
};
use common::{
    assets::AssetExt,
    comp::{
        inventory::{
            Inventory,
            item::{ItemDef, ItemDesc, ItemI18n, item_key::ItemKey},
        },
    },
    crafting::{
        CraftingStation, GatherSource, RecipeBookEntry, recipe_book_entries,
    },
    mounting::VolumePos,
    recipe::RecipeBookManifest,
    terrain::SpriteKind,
};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon, color,
    position::Relative,
    widget::{self, Button, Image, Rectangle, Scrollbar, Text, TextEdit},
    widget_ids,
};
use std::collections::HashMap;
use i18n::Localization;
use std::sync::Arc;

/// Maximum number of pinned recipes.
pub const PIN_LIMIT: usize = 8;

/// What the player can do with the recipe browser from the menu input layer.
/// Menu inputs come from both the keybind store and the controller map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    SelectPrev,
    SelectNext,
    CraftSelected,
    TogglePinSelected,
}

pub fn menu_action(input: MenuInput) -> MenuAction {
    match input {
        MenuInput::Up => MenuAction::SelectPrev,
        MenuInput::Down => MenuAction::SelectNext,
        MenuInput::Apply => MenuAction::CraftSelected,
        MenuInput::Right => MenuAction::TogglePinSelected,
        _ => MenuAction::None,
    }
}

/// Move a list selection by `delta`, wrapping at both ends.
pub fn move_selection(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let len_i = len as isize;
    Some(match current {
        None => {
            if delta >= 0 {
                0
            } else {
                len - 1
            }
        }
        Some(i) => ((i as isize + delta).rem_euclid(len_i)) as usize,
    })
}

/// True when the recipe name or its item id contains the search words.
/// All words must match. An empty search matches every recipe.
pub fn matches_search(name: &str, item_id: &str, query: &str) -> bool {
    let name = name.to_lowercase();
    let item_id = item_id.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| name.contains(word) || item_id.contains(word))
}

/// Indices of the recipes that pass the search and the "craftable now" filter.
pub fn filter_recipes(
    entries: &[RecipeBookEntry],
    names: &[String],
    query: &str,
    craftable_only: bool,
    craftable_now: &[bool],
) -> Vec<usize> {
    entries
        .iter()
        .enumerate()
        .filter(|(i, entry)| {
            let name = names.get(*i).map(String::as_str).unwrap_or("");
            matches_search(name, &entry.output, query)
                && (!craftable_only || craftable_now.get(*i).copied().unwrap_or(false))
        })
        .map(|(i, _)| i)
        .collect()
}

/// True when the nearby station allows this recipe. A recipe without a
/// station can be made anywhere.
pub fn station_allows(
    recipe_station: Option<CraftingStation>,
    nearby: Option<CraftingStation>,
) -> bool {
    match recipe_station {
        None => true,
        Some(station) => nearby == Some(station),
    }
}

/// The "craftable now" check: the player carries the ingredients and the
/// nearby station allows the recipe.
pub fn can_craft_now(has_ingredients: bool, station_ok: bool) -> bool {
    has_ingredients && station_ok
}

/// Where an ingredient comes from, in one line.
pub fn origin_line(
    item_id: &str,
    crafted_outputs: &HashMap<String, Option<CraftingStation>>,
    gathered: &HashMap<String, GatherSource>,
) -> String {
    if let Some(source) = gathered.get(item_id) {
        return match source {
            GatherSource::AnimalDrop
            | GatherSource::ForageDrop
            | GatherSource::LootDrop => format!("Drop: {}", source.name()),
            GatherSource::Trade => format!("Buy: {}", source.name()),
            _ => format!("Gather: {}", source.name()),
        };
    }
    if let Some(station) = crafted_outputs.get(item_id) {
        return match station {
            Some(station) => format!("Craft: made at {}", station.name()),
            None => "Craft: made by hand".to_owned(),
        };
    }
    "Source: unknown".to_owned()
}

/// Pin or unpin a recipe key. Returns true if the recipe is pinned after the
/// call. The pinned list never holds more than `PIN_LIMIT` recipes.
pub fn toggle_pin(pins: &mut Vec<String>, key: &str) -> bool {
    if let Some(pos) = pins.iter().position(|p| p == key) {
        pins.remove(pos);
        false
    } else if pins.len() >= PIN_LIMIT {
        false
    } else {
        pins.push(key.to_owned());
        true
    }
}

pub fn is_pinned(pins: &[String], key: &str) -> bool { pins.iter().any(|p| p == key) }

/// Shorten a label so it fits in the small panel columns.
pub fn shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_owned()
    } else {
        let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn item_name(item_id: &str, item_i18n: &ItemI18n, i18n: &Localization) -> String {
    if let Ok(def) = Arc::<ItemDef>::load_cloned(item_id) {
        let (title, _) = def.i18n(item_i18n);
        let name = i18n.get_content(&title).to_string();
        if !name.is_empty() {
            return name;
        }
    }
    // Fall back to a readable form of the item id.
    item_id
        .rsplit('.')
        .next()
        .unwrap_or(item_id)
        .replace('_', " ")
}

pub enum RecipeBrowserEvent {
    Craft {
        recipe_key: String,
        craft_sprite: Option<(VolumePos, SpriteKind)>,
    },
    TogglePin {
        recipe_key: String,
    },
}

widget_ids! {
    struct Ids {
        panel_anchor,
        search_bg,
        search_icon,
        craftable_icon,
        craft_icon,
        pin_icon,
        search_input,
        search_placeholder,
        craftable_toggle,
        count_label,
        hint_label,
        list_container,
        scroll_bg,
        list_scrollbar,
        recipe_buttons[],
        recipe_labels[],
        recipe_icons[],
        result_icon,
        result_name,
        result_quantity,
        station_line,
        category_line,
        ingredients_title,
        ingredient_icons[],
        ingredient_labels[],
        ingredient_sources[],
        status_text,
        craft_button,
        pin_button,
    }
}

#[derive(WidgetCommon)]
pub struct RecipeBrowser<'a> {
    global_state: &'a GlobalState,
    imgs: &'a Imgs,
    item_imgs: &'a ItemImgs,
    fonts: &'a Fonts,
    localized_strings: &'a Localization,
    item_i18n: &'a ItemI18n,
    inventory: &'a Inventory,
    rbm: &'a RecipeBookManifest,
    menu_events: &'a Vec<MenuInput>,
    bg_ids: &'a super::bag::BackgroundIds,
    pins: &'a [String],
    nearby_station: Option<CraftingStation>,
    craft_sprite: Option<(VolumePos, SpriteKind)>,
    select_request: Option<&'a str>,
    open: bool,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> RecipeBrowser<'a> {
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        global_state: &'a GlobalState,
        imgs: &'a Imgs,
        item_imgs: &'a ItemImgs,
        fonts: &'a Fonts,
        localized_strings: &'a Localization,
        item_i18n: &'a ItemI18n,
        inventory: &'a Inventory,
        rbm: &'a RecipeBookManifest,
        menu_events: &'a Vec<MenuInput>,
        bg_ids: &'a super::bag::BackgroundIds,
        pins: &'a [String],
        nearby_station: Option<CraftingStation>,
        craft_sprite: Option<(VolumePos, SpriteKind)>,
        select_request: Option<&'a str>,
        open: bool,
    ) -> Self {
        Self {
            global_state,
            imgs,
            item_imgs,
            fonts,
            localized_strings,
            item_i18n,
            inventory,
            rbm,
            menu_events,
            bg_ids,
            pins,
            nearby_station,
            craft_sprite,
            select_request,
            open,
            common: widget::CommonBuilder::default(),
        }
    }

    fn item_icon(&self, item_id: &str) -> conrod_core::image::Id {
        self.item_imgs
            .img_ids_or_not_found_img(ItemKey::Simple(item_id.to_owned()))
            .first()
            .copied()
            .unwrap_or(self.imgs.not_found)
    }
}

pub struct State {
    ids: Ids,
    entries: Vec<RecipeBookEntry>,
    names: Vec<String>,
    outputs: HashMap<String, Option<CraftingStation>>,
    query: String,
    craftable_only: bool,
    selected: Option<String>,
    last_select_request: Option<String>,
    motion: PanelMotion,
}

impl Widget for RecipeBrowser<'_> {
    type Event = Vec<RecipeBrowserEvent>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
            entries: Vec::new(),
            names: Vec::new(),
            outputs: HashMap::new(),
            query: String::new(),
            craftable_only: false,
            selected: None,
            last_select_request: None,
            motion: PanelMotion::new(),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        common_base::prof_span!("RecipeBrowser::update");
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();

        // Load the recipe list once. It comes from the shared recipe manifest,
        // so this panel never keeps a second recipe list.
        let manifest_len = self.rbm.iter().len();
        if state.entries.len() != manifest_len {
            let entries = recipe_book_entries(self.rbm);
            let names = entries
                .iter()
                .map(|entry| {
                    let mut name = item_name(&entry.output, self.item_i18n, self.localized_strings);
                    if entry.quantity > 1 {
                        name.push_str(&format!(" x{}", entry.quantity));
                    }
                    name
                })
                .collect();
            let mut outputs = HashMap::new();
            for entry in &entries {
                outputs
                    .entry(entry.output.clone())
                    .or_insert(entry.station);
            }
            state.update(|s| {
                s.entries = entries;
                s.names = names;
                s.outputs = outputs;
            });
        }

        // A pin click asks the panel to select that recipe.
        if let Some(request) = self.select_request
            && state.last_select_request.as_deref() != Some(request)
        {
            let request = request.to_owned();
            state.update(|s| {
                s.selected = Some(request.clone());
                s.last_select_request = Some(request);
            });
        } else if self.select_request.is_none() && state.last_select_request.is_some() {
            state.update(|s| s.last_select_request = None);
        }

        // A recipe needs its exact station sprite nearby. Recipes with no
        // station sprite can be made by hand anywhere.
        let station_ok_for = |entry: &RecipeBookEntry| {
            let mapped = station_allows(entry.station, self.nearby_station);
            let sprite_ok = self
                .rbm
                .get(&entry.key)
                .and_then(|recipe| recipe.craft_sprite)
                .is_none_or(|required| {
                    self.craft_sprite
                        .is_some_and(|(_, nearby)| nearby == required)
                });
            mapped && sprite_ok
        };

        // Craftable now: carried ingredients and the nearby station.
        let craftable_now: Vec<bool> = state
            .entries
            .iter()
            .map(|entry| {
                let has_ingredients = self
                    .rbm
                    .get(&entry.key)
                    .is_some_and(|recipe| {
                        recipe.inventory_contains_ingredients(self.inventory, 1).is_ok()
                    });
                can_craft_now(has_ingredients, station_ok_for(entry))
            })
            .collect();

        // Apply search and the craftable filter, and keep the selection on a
        // recipe that is in the list.
        let filtered: Vec<usize> = {
            let entries = &state.entries;
            let names = &state.names;
            filter_recipes(
                entries,
                names,
                &state.query,
                state.craftable_only,
                &craftable_now,
            )
        };

        let mut selected = state.selected.clone();
        if selected
            .as_ref()
            .is_none_or(|key| !state.entries.iter().any(|e| &e.key == key))
        {
            selected = filtered.first().map(|&i| state.entries[i].key.clone());
        }

        // Controller and keyboard menu inputs (from the keybind store).
        let typing = super::Hud::is_captured::<widget::TextEdit>(ui);
        if !typing {
            let entries = &state.entries;
            let current_pos = selected
                .as_ref()
                .and_then(|key| filtered.iter().position(|&i| &entries[i].key == key));
            for input in self.menu_events {
                match menu_action(*input) {
                    MenuAction::SelectPrev => {
                        selected = move_selection(current_pos, filtered.len(), -1)
                            .map(|pos| entries[filtered[pos]].key.clone());
                    },
                    MenuAction::SelectNext => {
                        selected = move_selection(current_pos, filtered.len(), 1)
                            .map(|pos| entries[filtered[pos]].key.clone());
                    },
                    MenuAction::CraftSelected => {
                        if let Some(key) = &selected
                            && let Some(pos) = entries.iter().position(|e| &e.key == key)
                            && craftable_now.get(pos).copied().unwrap_or(false)
                            && self.inventory.recipe_is_known(key)
                        {
                            events.push(RecipeBrowserEvent::Craft {
                                recipe_key: key.clone(),
                                craft_sprite: self.craft_sprite,
                            });
                        }
                    },
                    MenuAction::TogglePinSelected => {
                        if let Some(key) = &selected {
                            events.push(RecipeBrowserEvent::TogglePin {
                                recipe_key: key.clone(),
                            });
                        }
                    },
                    MenuAction::None => {},
                }
            }
        }
        if state.selected.as_deref() != selected.as_deref() {
            let new_selected = selected.clone();
            state.update(|s| s.selected = new_selected.clone());
        }

        // Resize widget id arrays (keep one id for the empty-list message).
        let n_recipes = filtered.len().max(1);
        if state.ids.recipe_buttons.len() < n_recipes {
            state.update(|s| {
                s.ids
                    .recipe_buttons
                    .resize(n_recipes, &mut ui.widget_id_generator());
                s.ids
                    .recipe_labels
                    .resize(n_recipes, &mut ui.widget_id_generator());
                s.ids
                    .recipe_icons
                    .resize(n_recipes, &mut ui.widget_id_generator());
            });
        }

        // Panel motion: slide in on open and out on close.
        let dt = self.global_state.clock.real_dt().as_secs_f32();
        let open = self.open;
        let reduce_motion = self.global_state.settings.interface.reduce_motion;
        state.update(|s| s.motion.update(dt, open, reduce_motion));
        let slide_y = state.motion.slide_y() as f64;
        let panel_alpha = state.motion.alpha();
        Rectangle::fill_with([424.0, 860.0], Color::Rgba(0.0, 0.0, 0.0, 0.0))
            .top_left_with_margins_on(self.bg_ids.bg_frame, slide_y, 0.0)
            .set(state.ids.panel_anchor, ui);
        let _ = panel_alpha;

        // --- Search row ---
        Rectangle::fill_with([240.0, 24.0], Color::Rgba(0.0, 0.0, 0.0, 0.7))
            .top_left_with_margins_on(state.ids.panel_anchor, 182.0, 12.0)
            .set(state.ids.search_bg, ui);
        Image::new(ui_icons::recipe_button_icon(self.imgs, IconSlot::RecipeSearch))
            .w_h(ICON_SIZE, ICON_SIZE)
            .top_left_with_margins_on(state.ids.search_bg, 2.0, 3.0)
            .set(state.ids.search_icon, ui);
        let query: String = state.query.clone();
        if let Some(new_query) = TextEdit::new(&query)
            .top_left_with_margins_on(state.ids.search_bg, 2.0, 26.0)
            .w_h(208.0, 20.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(TEXT_COLOR)
            .set(state.ids.search_input, ui)
            && new_query != state.query
        {
            state.update(|s| s.query = new_query);
        }
        if state.query.is_empty() {
            Text::new("Search recipes...")
                .top_left_with_margins_on(state.ids.search_bg, 4.0, 28.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(12))
                .color(TEXT_GRAY_COLOR)
                .set(state.ids.search_placeholder, ui);
        }

        // "Craftable now" filter button.
        let toggle_bg = if state.craftable_only {
            self.imgs.selection
        } else {
            self.imgs.button
        };
        if Button::image(toggle_bg)
            .w_h(154.0, 24.0)
            .hover_image(self.imgs.selection_hover)
            .press_image(self.imgs.selection_press)
            .top_left_with_margins_on(state.ids.panel_anchor, 182.0, 258.0)
            .label("Craftable now")
            .label_font_id(self.fonts.cyri.conrod_id)
            .label_font_size(self.fonts.cyri.scale(12))
            .label_color(TEXT_COLOR)
            .label_x(Relative::Scalar(10.0))
            .set(state.ids.craftable_toggle, ui)
            .was_clicked()
        {
            state.update(|s| s.craftable_only = !s.craftable_only);
        }
        Image::new(ui_icons::recipe_button_icon(self.imgs, IconSlot::RecipeCraftable))
            .w_h(ICON_SIZE - 4.0, ICON_SIZE - 4.0)
            .top_left_with_margins_on(state.ids.craftable_toggle, 3.0, 4.0)
            .set(state.ids.craftable_icon, ui);

        // Count and key/controller hints, read from the keybind store.
        let count_text = if state.craftable_only {
            format!("{} craftable recipes", filtered.len())
        } else {
            format!("{} recipes", state.entries.len())
        };
        Text::new(&count_text)
            .top_left_with_margins_on(state.ids.panel_anchor, 211.0, 14.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(11))
            .color(TEXT_COLOR)
            .set(state.ids.count_label, ui);
        let controls = &self.global_state.settings.controls;
        let key_name = |input: MenuInput, fallback: &str| {
            controls
                .get_menu_binding(input)
                .map(|key| key.display_string())
                .unwrap_or_else(|| fallback.to_owned())
        };
        let hint_text = format!(
            "{} / {} pick  |  {} craft  |  {} pin",
            key_name(MenuInput::Up, "Up"),
            key_name(MenuInput::Down, "Down"),
            key_name(MenuInput::Apply, "Apply"),
            key_name(MenuInput::Right, "Right"),
        );
        Text::new(&hint_text)
            .top_left_with_margins_on(state.ids.panel_anchor, 227.0, 14.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(10))
            .color(TEXT_GRAY_COLOR)
            .set(state.ids.hint_label, ui);

        // --- Recipe list ---
        Rectangle::fill_with([190.0, 596.0], color::TRANSPARENT)
            .top_left_with_margins_on(state.ids.panel_anchor, 246.0, 10.0)
            .scroll_kids_vertically()
            .set(state.ids.list_container, ui);
        Image::new(self.imgs.pixel)
            .w_h(7.0, 590.0)
            .top_left_with_margins_on(state.ids.panel_anchor, 249.0, 205.0)
            .color(Some(UI_MAIN))
            .set(state.ids.scroll_bg, ui);
        Scrollbar::y_axis(state.ids.list_container)
            .thickness(5.0)
            .h(560.0)
            .color(UI_MAIN)
            .middle_of(state.ids.scroll_bg)
            .set(state.ids.list_scrollbar, ui);

        let mut clicked_key: Option<String> = None;
        {
            let entries = &state.entries;
            let names = &state.names;
            let list_is_empty = filtered.is_empty();
            if list_is_empty {
                Text::new("No recipes match.")
                    .top_left_with_margins_on(state.ids.panel_anchor, 280.0, 20.0)
                    .font_id(self.fonts.cyri.conrod_id)
                    .font_size(self.fonts.cyri.scale(13))
                    .color(TEXT_COLOR)
                    .set(state.ids.recipe_buttons[0], ui);
            } else {
                for (row, &entry_idx) in filtered.iter().enumerate() {
                    let entry = &entries[entry_idx];
                    let name = names.get(entry_idx).map(String::as_str).unwrap_or("");
                    let label = shorten(name, 23);
                    let selected_row = selected.as_deref() == Some(entry.key.as_str());
                    let row_bg = if selected_row {
                        self.imgs.selection
                    } else {
                        self.imgs.button
                    };
                    let button = Button::image(row_bg)
                        .w_h(186.0, 24.0)
                        .hover_image(self.imgs.selection_hover)
                        .press_image(self.imgs.selection_press)
                        .label(&label)
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .label_font_size(self.fonts.cyri.scale(11))
                        .label_color(TEXT_COLOR)
                        .label_x(Relative::Scalar(22.0));
                    let placed = if row == 0 {
                        button.top_left_with_margins_on(state.ids.list_container, 2.0, 0.0)
                    } else {
                        button.down_from(state.ids.recipe_buttons[row - 1], 2.0)
                    };
                    if placed
                        .set(state.ids.recipe_buttons[row], ui)
                        .was_clicked()
                    {
                        clicked_key = Some(entry.key.clone());
                    }
                    Image::new(self.item_icon(&entry.output))
                        .w_h(16.0, 16.0)
                        .top_left_with_margins_on(state.ids.recipe_buttons[row], 4.0, 4.0)
                        .set(state.ids.recipe_icons[row], ui);
                }
            }
        }
        if let Some(key) = clicked_key {
            state.update(|s| s.selected = Some(key));
        }

        // --- Detail panel ---
        let selected_idx = state
            .selected
            .as_ref()
            .and_then(|key| state.entries.iter().position(|e| &e.key == key));
        if let Some(idx) = selected_idx {
            let entry = state.entries[idx].clone();
            let name = state.names.get(idx).cloned().unwrap_or_default();
            let is_known = self.inventory.recipe_is_known(&entry.key);
            let has_ingredients = self
                .rbm
                .get(&entry.key)
                .is_some_and(|recipe| {
                    recipe.inventory_contains_ingredients(self.inventory, 1).is_ok()
                });
            let station_ok = station_ok_for(&entry);
            let can_make = can_craft_now(has_ingredients, station_ok);
            let craftable = can_make && is_known;

            Image::new(self.item_icon(&entry.output))
                .w_h(40.0, 40.0)
                .top_left_with_margins_on(state.ids.panel_anchor, 250.0, 214.0)
                .set(state.ids.result_icon, ui);
            Text::new(&shorten(&name, 22))
                .top_left_with_margins_on(state.ids.panel_anchor, 250.0, 260.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(13))
                .color(TEXT_COLOR)
                .set(state.ids.result_name, ui);
            Text::new(&format!(
                "x{}  {}  {}",
                entry.quantity,
                entry.category.name(),
                entry.era.name()
            ))
            .top_left_with_margins_on(state.ids.panel_anchor, 269.0, 260.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(10))
            .color(TEXT_GRAY_COLOR)
            .set(state.ids.result_quantity, ui);

            let station_text = match entry.station {
                Some(station) => format!("Station: {}", station.name()),
                None => "Station: none (hand craft)".to_owned(),
            };
            Text::new(&station_text)
                .top_left_with_margins_on(state.ids.panel_anchor, 296.0, 214.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(11))
                .color(TEXT_COLOR)
                .set(state.ids.station_line, ui);
            let state_text = match self.nearby_station {
                Some(station) => format!("Nearby station: {}", station.name()),
                None => "Nearby station: none".to_owned(),
            };
            Text::new(&state_text)
                .top_left_with_margins_on(state.ids.panel_anchor, 311.0, 214.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(10))
                .color(TEXT_GRAY_COLOR)
                .set(state.ids.category_line, ui);

            Text::new("Ingredients")
                .top_left_with_margins_on(state.ids.panel_anchor, 330.0, 214.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(12))
                .color(TEXT_COLOR)
                .set(state.ids.ingredients_title, ui);

            let shown_ingredients = entry.ingredients.len().min(11);
            if state.ids.ingredient_icons.len() < shown_ingredients {
                state.update(|s| {
                    s.ids
                        .ingredient_icons
                        .resize(shown_ingredients, &mut ui.widget_id_generator());
                    s.ids
                        .ingredient_labels
                        .resize(shown_ingredients, &mut ui.widget_id_generator());
                    s.ids
                        .ingredient_sources
                        .resize(shown_ingredients, &mut ui.widget_id_generator());
                });
            }
            for (i, ing) in entry.ingredients.iter().take(shown_ingredients).enumerate() {
                let y = 350.0 + i as f64 * 34.0;
                let ing_name = item_name(&ing.item, self.item_i18n, self.localized_strings);
                let label = format!("{} x{}", shorten(&ing_name, 17), ing.amount);
                Image::new(self.item_icon(&ing.item))
                    .w_h(18.0, 18.0)
                    .top_left_with_margins_on(state.ids.panel_anchor, y, 214.0)
                    .set(state.ids.ingredient_icons[i], ui);
                Text::new(&label)
                    .top_left_with_margins_on(state.ids.panel_anchor, y - 1.0, 236.0)
                    .font_id(self.fonts.cyri.conrod_id)
                    .font_size(self.fonts.cyri.scale(11))
                    .color(TEXT_COLOR)
                    .set(state.ids.ingredient_labels[i], ui);
                let source = origin_line(
                    &ing.item,
                    &state.outputs,
                    common::crafting::overworld_sources(),
                );
                Text::new(&shorten(&source, 34))
                    .top_left_with_margins_on(state.ids.panel_anchor, y + 13.0, 236.0)
                    .font_id(self.fonts.cyri.conrod_id)
                    .font_size(self.fonts.cyri.scale(9))
                    .color(TEXT_GRAY_COLOR)
                    .set(state.ids.ingredient_sources[i], ui);
            }
            let status = if !is_known {
                "Recipe not learned yet".to_owned()
            } else if !station_ok {
                match entry.station {
                    Some(station) => format!("Need station: {}", station.name()),
                    None => String::new(),
                }
            } else if !has_ingredients {
                "Missing ingredients".to_owned()
            } else {
                "Ready to craft".to_owned()
            };
            Text::new(&status)
                .top_left_with_margins_on(state.ids.panel_anchor, 738.0, 214.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(11))
                .color(if craftable {
                    TEXT_COLOR
                } else {
                    TEXT_GRAY_COLOR
                })
                .set(state.ids.status_text, ui);

            if Button::image(self.imgs.button)
                .w_h(198.0, 32.0)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .top_left_with_margins_on(state.ids.panel_anchor, 760.0, 214.0)
                .label("Craft")
                .label_font_id(self.fonts.cyri.conrod_id)
                .label_font_size(self.fonts.cyri.scale(15))
                .label_color(if craftable {
                    TEXT_COLOR
                } else {
                    TEXT_GRAY_COLOR
                })
                .label_x(Relative::Scalar(14.0))
                .set(state.ids.craft_button, ui)
                .was_clicked()
                && craftable
            {
                events.push(RecipeBrowserEvent::Craft {
                    recipe_key: entry.key.clone(),
                    craft_sprite: self.craft_sprite,
                });
            }
            Image::new(ui_icons::recipe_button_icon(self.imgs, IconSlot::RecipeCraft))
                .w_h(ICON_SIZE, ICON_SIZE)
                .top_left_with_margins_on(state.ids.craft_button, 6.0, 10.0)
                .set(state.ids.craft_icon, ui);

            let pinned = is_pinned(self.pins, &entry.key);
            let pin_label = if pinned {
                "Unpin recipe"
            } else if self.pins.len() >= PIN_LIMIT {
                "Pinned list full"
            } else {
                "Pin recipe"
            };
            if Button::image(self.imgs.button)
                .w_h(198.0, 26.0)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .top_left_with_margins_on(state.ids.panel_anchor, 798.0, 214.0)
                .label(pin_label)
                .label_font_id(self.fonts.cyri.conrod_id)
                .label_font_size(self.fonts.cyri.scale(12))
                .label_color(TEXT_COLOR)
                .label_x(Relative::Scalar(12.0))
                .set(state.ids.pin_button, ui)
                .was_clicked()
            {
                events.push(RecipeBrowserEvent::TogglePin {
                    recipe_key: entry.key.clone(),
                });
            }
            Image::new(ui_icons::recipe_button_icon(self.imgs, IconSlot::RecipePin))
                .w_h(ICON_SIZE, ICON_SIZE)
                .top_left_with_margins_on(state.ids.pin_button, 6.0, 8.0)
                .set(state.ids.pin_icon, ui);
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{
        crafting::RecipeCategory,
        tech_era::EraId,
    };

    fn entry(key: &str, output: &str, station: Option<CraftingStation>) -> RecipeBookEntry {
        RecipeBookEntry {
            key: key.to_owned(),
            output: output.to_owned(),
            quantity: 1,
            category: RecipeCategory::Other,
            station,
            era: EraId::Stone,
            ingredients: Vec::new(),
        }
    }

    #[test]
    fn search_filters_by_name() {
        let entries = vec![
            entry("iron_sword", "common.items.weapons.sword.iron", None),
            entry("health_potion", "common.items.consumable.potion.health", None),
        ];
        let names = vec!["Iron Sword".to_owned(), "Health Potion".to_owned()];
        let all = [true, true];

        let found = filter_recipes(&entries, &names, "sword", false, &all);
        assert_eq!(found, vec![0]);

        let found = filter_recipes(&entries, &names, "POTION", false, &all);
        assert_eq!(found, vec![1]);

        let found = filter_recipes(&entries, &names, "common.items.consumable", false, &all);
        assert_eq!(found, vec![1]);

        let found = filter_recipes(&entries, &names, "", false, &all);
        assert_eq!(found, vec![0, 1]);

        let found = filter_recipes(&entries, &names, "nothing here", false, &all);
        assert!(found.is_empty());
    }

    #[test]
    fn craftable_filter_shows_only_makeable_recipes() {
        let entries = vec![
            entry("a", "common.items.a", None),
            entry("b", "common.items.b", None),
            entry("c", "common.items.c", None),
        ];
        let names = vec!["Alpha".to_owned(), "Beta".to_owned(), "Gamma".to_owned()];
        let craftable = [true, false, true];

        let found = filter_recipes(&entries, &names, "", true, &craftable);
        assert_eq!(found, vec![0, 2]);

        let found = filter_recipes(&entries, &names, "beta", true, &craftable);
        assert!(found.is_empty());
    }

    #[test]
    fn station_check_needs_matching_nearby_station() {
        // A recipe without a station works anywhere.
        assert!(station_allows(None, None));
        assert!(station_allows(None, Some(CraftingStation::CraftingTable)));

        // A station recipe needs that exact station nearby.
        assert!(!station_allows(
            Some(CraftingStation::SmithingAnvil),
            None
        ));
        assert!(!station_allows(
            Some(CraftingStation::SmithingAnvil),
            Some(CraftingStation::CraftingTable)
        ));
        assert!(station_allows(
            Some(CraftingStation::SmithingAnvil),
            Some(CraftingStation::SmithingAnvil)
        ));
    }

    #[test]
    fn craftable_now_needs_items_and_station() {
        assert!(can_craft_now(true, true));
        assert!(!can_craft_now(false, true));
        assert!(!can_craft_now(true, false));
    }

    #[test]
    fn pinned_list_caps_at_eight_and_ignores_duplicates() {
        let mut pins = Vec::new();
        assert!(toggle_pin(&mut pins, "a"));
        // Toggling the same key again removes it.
        assert!(!toggle_pin(&mut pins, "a"));
        assert!(pins.is_empty());

        for i in 0..PIN_LIMIT {
            let key = format!("recipe_{i}");
            assert!(toggle_pin(&mut pins, &key));
        }
        assert_eq!(pins.len(), PIN_LIMIT);
        assert!(!toggle_pin(&mut pins, "recipe_over_limit"));
        assert_eq!(pins.len(), PIN_LIMIT);
        assert!(!is_pinned(&pins, "recipe_over_limit"));

        // Unpin one and pin a new recipe.
        assert!(!toggle_pin(&mut pins, "recipe_0"));
        assert_eq!(pins.len(), PIN_LIMIT - 1);
        assert!(toggle_pin(&mut pins, "recipe_new"));
        assert!(is_pinned(&pins, "recipe_new"));
    }

    #[test]
    fn ingredient_origin_line_covers_gather_drop_craft() {
        let mut outputs = HashMap::new();
        outputs.insert(
            "common.items.crafting_ing.leather".to_owned(),
            Some(CraftingStation::Tannery),
        );
        outputs.insert("common.items.crafting_ing.handmade".to_owned(), None);
        let mut gathered = HashMap::new();
        gathered.insert(
            "common.items.mineral.ore.iron".to_owned(),
            GatherSource::OreDeposit,
        );
        gathered.insert("common.items.crafting_ing.hide".to_owned(), GatherSource::AnimalDrop);
        gathered.insert("common.items.utility.coins".to_owned(), GatherSource::Trade);

        assert_eq!(
            origin_line("common.items.mineral.ore.iron", &outputs, &gathered),
            "Gather: ore or gem deposit"
        );
        assert_eq!(
            origin_line("common.items.crafting_ing.hide", &outputs, &gathered),
            "Drop: animal drop"
        );
        assert_eq!(
            origin_line("common.items.crafting_ing.leather", &outputs, &gathered),
            "Craft: made at Tannery"
        );
        assert_eq!(
            origin_line("common.items.crafting_ing.handmade", &outputs, &gathered),
            "Craft: made by hand"
        );
        assert_eq!(
            origin_line("common.items.utility.coins", &outputs, &gathered),
            "Buy: trade"
        );
        assert_eq!(
            origin_line("common.items.unknown", &outputs, &gathered),
            "Source: unknown"
        );
    }

    #[test]
    fn menu_input_selects_and_crafts() {
        assert_eq!(menu_action(MenuInput::Up), MenuAction::SelectPrev);
        assert_eq!(menu_action(MenuInput::Down), MenuAction::SelectNext);
        assert_eq!(menu_action(MenuInput::Apply), MenuAction::CraftSelected);
        assert_eq!(menu_action(MenuInput::Right), MenuAction::TogglePinSelected);
        assert_eq!(menu_action(MenuInput::Back), MenuAction::None);

        // Down first selects the first recipe; Up wraps to the last one.
        assert_eq!(move_selection(None, 0, 1), None);
        assert_eq!(move_selection(None, 3, 1), Some(0));
        assert_eq!(move_selection(None, 3, -1), Some(2));
        assert_eq!(move_selection(Some(0), 3, -1), Some(2));
        assert_eq!(move_selection(Some(2), 3, 1), Some(0));
        assert_eq!(move_selection(Some(1), 3, 1), Some(2));
    }

    #[test]
    fn long_labels_are_shortened() {
        assert_eq!(shorten("Iron Sword", 22), "Iron Sword");
        let short = shorten("A very long recipe name that does not fit", 10);
        assert_eq!(short.chars().count(), 10);
        assert!(short.ends_with('…'));
    }
}
