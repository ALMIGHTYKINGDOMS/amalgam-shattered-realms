//! The five-tab settings page: Game, Graphics, Audio, Controls, Platform.
//!
//! Every one of the 38 rows reads the live `Settings` and writes it through
//! `SettingsChange::PageRow`. The search box lists matches and clicking a
//! match jumps to that tab and puts the row at the top with a highlight.
//! The page background is the dimmed page art, or a plain dark fill when the
//! art file is missing. The Controls tab embeds the keybinds widget.

mod keybinds;

use crate::{
    GlobalState,
    hud::{
        Show, TEXT_COLOR, img_ids::Imgs,
        ui_icons,
    },
    overworld_pages::{
        art::{self, PageArt},
        settings_page::{self, SettingRow, SettingsSearch},
        AMBER, BONE,
    },
    session::settings_change::SettingsChange,
    ui::fonts::Fonts,
};
use conrod_core::{
    Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon, color,
    position::Relative,
    widget::{self, Button, Image, Rectangle, Text, TextEdit},
    widget_ids,
};
use i18n::Localization;

pub use crate::overworld_pages::settings_page::SettingsTab;

const AMBER_C: conrod_core::Color = conrod_core::Color::Rgba(0.95, 0.74, 0.41, 1.0);
const BONE_C: conrod_core::Color = conrod_core::Color::Rgba(0.96, 0.94, 0.89, 1.0);

widget_ids! {
    struct Ids {
        background,
        frame,
        title,
        settings_close,
        search_bg,
        search_input,
        result_buttons[],
        result_labels[],
        search_placeholder,
        tabs[],
        tab_icons[],
        content_anchor,
        row_bgs[],
        row_labels[],
        row_values[],
        minus_buttons[],
        plus_buttons[],
        keybinds,
    }
}

const RESET_BUTTONS_HEIGHT: f64 = 34.0;
const RESET_BUTTONS_WIDTH: f64 = 155.0;

#[derive(WidgetCommon)]
pub struct SettingsWindow<'a> {
    global_state: &'a GlobalState,
    show: &'a Show,
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    localized_strings: &'a Localization,
    server_view_distance_limit: Option<u32>,
    fps: f32,
    panel_alpha: f32,
    panel_offset_y: f64,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> SettingsWindow<'a> {
    pub fn new(
        global_state: &'a GlobalState,
        show: &'a Show,
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        localized_strings: &'a Localization,
        server_view_distance_limit: Option<u32>,
        fps: f32,
        panel_alpha: f32,
        panel_offset_y: f64,
    ) -> Self {
        Self {
            global_state,
            show,
            imgs,
            fonts,
            localized_strings,
            server_view_distance_limit,
            fps,
            panel_alpha,
            panel_offset_y,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
    query: String,
    search: SettingsSearch,
    /// Row to put first and highlight after a search jump.
    focus_row: Option<&'static str>,
}

pub enum Event {
    ChangeTab(SettingsTab),
    Close,
    SettingsChange(SettingsChange),
    ResetBindingMode,
}

#[derive(Clone)]
pub enum ScaleChange {
    ToAbsolute,
    ToRelative,
    Adjust(f64),
}

fn page_art(tab: SettingsTab) -> PageArt {
    match tab {
        SettingsTab::Game => PageArt::Settings,
        SettingsTab::Graphics => PageArt::Settings,
        SettingsTab::Audio => PageArt::Settings,
        SettingsTab::Controls => PageArt::Keybinds,
        SettingsTab::Platform => PageArt::Settings,
    }
}

impl Widget for SettingsWindow<'_> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
            query: String::new(),
            search: SettingsSearch::default(),
            focus_row: None,
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        common_base::prof_span!("SettingsWindow::update");
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();
        let alpha = self.panel_alpha.clamp(0.0, 1.0);
        let tab = self.show.settings_tab;

        // ---- Page background: dimmed art, or plain dark fallback ----
        let art_page = page_art(tab);
        let available = art::art_file_exists(art_page);
        match art::choose_background(art_page, available) {
            art::BackgroundChoice::Art { dim, .. } => {
                let image_id = match art_page {
                    PageArt::Keybinds => self.imgs.page_bg_keybinds,
                    _ => self.imgs.page_bg_settings,
                };
                let c = art::dim_color([1.0, 1.0, 1.0, 1.0], dim);
                Image::new(image_id)
                    .wh_of(ui.window)
                    .color(Some(color::rgba(c[0], c[1], c[2], alpha)))
                    .set(state.ids.background, ui);
            },
            art::BackgroundChoice::Fallback { color: c } => {
                Rectangle::fill_with([1280.0, 720.0], color::rgba(c[0], c[1], c[2], alpha))
                    .wh_of(ui.window)
                    .middle_of(ui.window)
                    .set(state.ids.background, ui);
            },
        }

        // ---- Frame sized for 1280x720 and above ----
        let frame_w = 1180.0;
        let frame_h = 660.0;
        Rectangle::fill_with([frame_w, frame_h], color::rgba(0.03, 0.07, 0.11, 0.86))
            .mid_top_with_margin_on(ui.window, 14.0 - self.panel_offset_y)
            .set(state.ids.frame, ui);

        Text::new("Settings")
            .mid_top_with_margin_on(state.ids.frame, 8.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(28))
            .color(BONE_C)
            .set(state.ids.title, ui);

        if Button::image(self.imgs.close_btn)
            .w_h(24.0, 25.0)
            .hover_image(self.imgs.close_btn_hover)
            .press_image(self.imgs.close_btn_press)
            .top_right_with_margins_on(state.ids.frame, 8.0, 8.0)
            .set(state.ids.settings_close, ui)
            .was_clicked()
        {
            events.push(Event::Close);
            events.push(Event::ResetBindingMode);
        }

        // ---- Tabs (five) ----
        if state.ids.tabs.len() < SettingsTab::ALL.len() {
            state.update(|s| {
                let len = SettingsTab::ALL.len();
                let mut id_gen = ui.widget_id_generator();
                s.ids.tabs.resize(len, &mut id_gen);
                s.ids.tab_icons.resize(len, &mut id_gen);
            });
        }
        for (i, settings_tab) in SettingsTab::ALL.iter().enumerate() {
            let mut button = Button::image(if tab == *settings_tab {
                self.imgs.selection
            } else {
                self.imgs.nothing
            })
            .w_h(200.0, 42.0)
            .hover_image(self.imgs.selection_hover)
            .press_image(self.imgs.selection_press)
            .label(settings_tab.label())
            .label_font_size(self.fonts.cyri.scale(17))
            .label_font_id(self.fonts.cyri.conrod_id)
            .label_color(TEXT_COLOR)
            .label_x(Relative::Scalar(12.0));
            button = if i == 0 {
                button.top_left_with_margins_on(state.ids.frame, 56.0, 14.0)
            } else {
                button.down_from(state.ids.tabs[i - 1], 2.0)
            };
            if button.set(state.ids.tabs[i], ui).was_clicked() {
                events.push(Event::ChangeTab(*settings_tab));
                events.push(Event::ResetBindingMode);
            }
            Image::new(ui_icons::settings_tab_icon(self.imgs, *settings_tab))
                .w_h(24.0, 24.0)
                .top_left_with_margins_on(state.ids.tabs[i], 9.0, 10.0)
                .set(state.ids.tab_icons[i], ui);
        }

        // ---- Search box ----
        Rectangle::fill_with([790.0, 30.0], color::rgba(0.0, 0.0, 0.0, 0.55))
            .top_left_with_margins_on(state.ids.frame, 54.0, 230.0)
            .set(state.ids.search_bg, ui);
        let query = state.query.clone();
        if let Some(new_query) = TextEdit::new(&query)
            .top_left_with_margins_on(state.ids.search_bg, 4.0, 8.0)
            .w_h(770.0, 22.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(15))
            .color(TEXT_COLOR)
            .set(state.ids.search_input, ui)
            && new_query != state.query
        {
            let rows = settings_page::all_rows(&self.global_state.settings);
            state.update(|s| {
                s.query = new_query;
                s.search.set_query(&s.query, &rows);
                s.focus_row = None;
            });
        }
        if state.query.is_empty() {
            Text::new("Search settings...")
                .top_left_with_margins_on(state.ids.search_bg, 6.0, 12.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(14))
                .color(color::rgba(0.75, 0.75, 0.72, 0.8))
                .set(state.ids.search_placeholder, ui);
        }

        Rectangle::fill_with([790.0, 566.0], color::TRANSPARENT)
            .top_left_with_margins_on(state.ids.frame, 88.0, 230.0)
            .set(state.ids.content_anchor, ui);

        // ---- Rows for the active tab ----
        let all_rows: Vec<SettingRow> = settings_page::all_rows(&self.global_state.settings);
        let mut visible: Vec<SettingRow> = all_rows
            .iter()
            .filter(|r| r.tab == tab)
            .cloned()
            .collect();
        if let Some(focus) = state.focus_row {
            if let Some(pos) = visible.iter().position(|r| r.id == focus) {
                let row = visible.remove(pos);
                visible.insert(0, row);
            }
        }

        // Search results: up to 4 hits shown as clickable buttons that jump.
        let hits: Vec<SettingRow> = if state.query.trim().is_empty() {
            Vec::new()
        } else {
            state
                .search
                .hits()
                .iter()
                .take(4)
                .filter_map(|&i| all_rows.get(i).cloned())
                .collect()
        };
        if state.ids.result_buttons.len() < hits.len().max(1) {
            state.update(|s| {
                let len = hits.len().max(1);
                let mut id_gen = ui.widget_id_generator();
                s.ids.result_buttons.resize(len, &mut id_gen);
                s.ids.result_labels.resize(len, &mut id_gen);
            });
        }
        let mut content_top = 0.0;
        if !hits.is_empty() {
            for (i, hit) in hits.iter().enumerate() {
                let label = format!("{}  ->  {}: {}", hit.tab.label(), hit.label, hit.value);
                let y = 6.0 + i as f64 * 26.0;
                if Button::image(self.imgs.button)
                    .w_h(760.0, 24.0)
                    .hover_image(self.imgs.button_hover)
                    .press_image(self.imgs.button_press)
                    .label(&label)
                    .label_color(AMBER_C)
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .label_font_size(self.fonts.cyri.scale(13))
                    .label_x(Relative::Scalar(8.0))
                    .top_left_with_margins_on(state.ids.content_anchor, y, 0.0)
                    .set(state.ids.result_buttons[i], ui)
                    .was_clicked()
                {
                    if hit.tab != tab {
                        events.push(Event::ChangeTab(hit.tab));
                    }
                    let id = hit.id;
                    state.update(|s| s.focus_row = Some(id));
                }
            }
            content_top = hits.len() as f64 * 26.0 + 10.0;
        }

        let row_count = visible.len();
        if state.ids.row_bgs.len() < row_count {
            state.update(|s| {
                let mut id_gen = ui.widget_id_generator();
                s.ids.row_bgs.resize(row_count, &mut id_gen);
                s.ids.row_labels.resize(row_count, &mut id_gen);
                s.ids.row_values.resize(row_count, &mut id_gen);
                s.ids.minus_buttons.resize(row_count, &mut id_gen);
                s.ids.plus_buttons.resize(row_count, &mut id_gen);
            });
        }
        let row_h = 31.0;
        for (i, row) in visible.iter().enumerate() {
            let y = content_top + i as f64 * row_h;
            let focused = state.focus_row == Some(row.id);
            Rectangle::fill_with(
                [780.0, row_h - 2.0],
                if focused {
                    color::rgba(0.95, 0.74, 0.41, 0.22)
                } else {
                    color::rgba(0.0, 0.0, 0.0, 0.28)
                },
            )
            .top_left_with_margins_on(state.ids.content_anchor, y, 0.0)
            .set(state.ids.row_bgs[i], ui);
            Text::new(row.label)
                .top_left_with_margins_on(state.ids.row_bgs[i], 6.0, 12.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(15))
                .color(if focused { AMBER_C } else { TEXT_COLOR })
                .set(state.ids.row_labels[i], ui);
            Text::new(&row.value)
                .top_left_with_margins_on(state.ids.row_bgs[i], 6.0, 430.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(15))
                .color(BONE_C)
                .set(state.ids.row_values[i], ui);
            if settings_page::is_toggle_row(row.id) {
                if Button::image(self.imgs.button)
                    .w_h(70.0, 25.0)
                    .hover_image(self.imgs.button_hover)
                    .press_image(self.imgs.button_press)
                    .label("Toggle")
                    .label_color(TEXT_COLOR)
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .label_font_size(self.fonts.cyri.scale(13))
                    .top_left_with_margins_on(state.ids.row_bgs[i], 2.0, 700.0)
                    .set(state.ids.plus_buttons[i], ui)
                    .was_clicked()
                {
                    events.push(Event::SettingsChange(SettingsChange::PageRow(row.id, 1)));
                }
                // Park the minus button off row when not needed.
                Rectangle::fill_with([1.0, 1.0], color::TRANSPARENT)
                    .top_left_with_margins_on(state.ids.row_bgs[i], 0.0, 0.0)
                    .set(state.ids.minus_buttons[i], ui);
            } else {
                if Button::image(self.imgs.button)
                    .w_h(28.0, 25.0)
                    .hover_image(self.imgs.button_hover)
                    .press_image(self.imgs.button_press)
                    .label("-")
                    .label_color(TEXT_COLOR)
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .label_font_size(self.fonts.cyri.scale(15))
                    .top_left_with_margins_on(state.ids.row_bgs[i], 2.0, 676.0)
                    .set(state.ids.minus_buttons[i], ui)
                    .was_clicked()
                {
                    events.push(Event::SettingsChange(SettingsChange::PageRow(row.id, -1)));
                }
                if Button::image(self.imgs.button)
                    .w_h(28.0, 25.0)
                    .hover_image(self.imgs.button_hover)
                    .press_image(self.imgs.button_press)
                    .label("+")
                    .label_color(TEXT_COLOR)
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .label_font_size(self.fonts.cyri.scale(15))
                    .top_left_with_margins_on(state.ids.row_bgs[i], 2.0, 708.0)
                    .set(state.ids.plus_buttons[i], ui)
                    .was_clicked()
                {
                    events.push(Event::SettingsChange(SettingsChange::PageRow(row.id, 1)));
                }
            }
        }

        // Controls tab: embed the keybinds widget under the four rows.
        if tab == SettingsTab::Controls {
            let kb_top = content_top + row_count as f64 * row_h + 12.0;
            for change in keybinds::Keybinds::new(
                self.global_state,
                self.imgs,
                self.fonts,
                self.localized_strings,
            )
            .top_left_with_margins_on(state.ids.content_anchor, kb_top, 0.0)
            .w_h(780.0, 540.0 - kb_top)
            .set(state.ids.keybinds, ui)
            {
                events.push(Event::SettingsChange(change.into()));
            }
        }

        // Keep unused values live so the fields stay part of the UI contract.
        let _ = (self.server_view_distance_limit, self.fps);
        events
    }
}
