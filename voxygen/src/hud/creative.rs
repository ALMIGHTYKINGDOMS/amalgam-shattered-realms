use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text, TextEdit},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct Ids {
        bg,
        border,
        title,
        search_bg,
        search_input,
        item_btns[],
        time_day_btn,
        time_night_btn,
        weather_clear_btn,
        weather_rain_btn,
        weather_storm_btn,
        spawn_sheep_btn,
        spawn_wolf_btn,
        clone_btn,
        delete_btn,
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct CreativePalette<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> CreativePalette<'a> {
    pub fn new(imgs: &'a Imgs, fonts: &'a Fonts, i18n: &'a Localization) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
    search: String,
    assets: Option<Vec<String>>,
}

pub enum Event {
    Command(String, Vec<String>),
    Close,
}

impl Widget for CreativePalette<'_> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
            search: String::new(),
            assets: None,
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();

        Rectangle::fill_with([640.0, 500.0], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([640.0, 500.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);

        let title = self.i18n.get_msg("hud-creative-palette").to_string();
        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(22))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 14.0, 16.0)
            .set(state.ids.title, ui);

        // Search box
        Rectangle::fill([360.0, 24.0])
            .top_left_with_margins_on(state.ids.bg, 52.0, 18.0)
            .hsla(0.0, 0.0, 0.0, 0.7)
            .set(state.ids.search_bg, ui);
        if let Some(new_search) = TextEdit::new(&state.search)
            .top_left_with_margins_on(state.ids.search_bg, 2.0, 6.0)
            .w_h(348.0, 20.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(TEXT_COLOR)
            .set(state.ids.search_input, ui)
        {
            state.update(|s| s.search = new_search);
        }

        if state.assets.is_none() {
            let mut list = common::comp::inventory::item::try_all_item_defs().unwrap_or_default();
            list.sort();
            state.update(|s| s.assets = Some(list));
        }
        let assets = state.assets.as_deref().unwrap_or(&[]);
        let query = state
            .search
            .trim()
            .trim_start_matches("common.items.")
            .to_lowercase();
        let matches: Vec<&String> = assets
            .iter()
            .filter(|id| query.is_empty() || id.to_lowercase().contains(&query))
            .take(16)
            .collect();
        for (i, asset) in matches.iter().enumerate() {
            let label = asset.strip_prefix("common.items.").unwrap_or(asset);
            if Button::image(self.imgs.pixel)
                .w_h(360.0, 20.0)
                .top_left_with_margins_on(state.ids.bg, 84.0 + i as f64 * 21.0, 18.0)
                .label(label)
                .image_color(UI_MAIN)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(12))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.item_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Command(
                    "give_item".to_string(),
                    vec![(*asset).clone(), "64".to_string()],
                ));
            }
        }

        let mut control = |ui: &mut conrod_core::UiCell<'_>,
                           id: widget::Id,
                           key: &str,
                           x: f64,
                           y: f64,
                           cmd: &str,
                           args: &[&str]| {
            if Button::image(self.imgs.pixel)
                .w_h(210.0, 26.0)
                .top_left_with_margins_on(state.ids.bg, y, x)
                .label(self.i18n.get_msg(key).as_ref())
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(13))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(id, ui)
                .was_clicked()
            {
                events.push(Event::Command(
                    cmd.to_string(),
                    args.iter().map(|s| s.to_string()).collect(),
                ));
            }
        };

        control(ui, state.ids.time_day_btn, "hud-creative-time_day", 400.0, 52.0, "time", &["morning"]);
        control(ui, state.ids.time_night_btn, "hud-creative-time_night", 400.0, 82.0, "time", &["night"]);
        control(ui, state.ids.weather_clear_btn, "hud-creative-weather_clear", 400.0, 116.0, "weather_zone", &["clear", "500", "600"]);
        control(ui, state.ids.weather_rain_btn, "hud-creative-weather_rain", 400.0, 146.0, "weather_zone", &["rain", "500", "600"]);
        control(ui, state.ids.weather_storm_btn, "hud-creative-weather_storm", 400.0, 176.0, "weather_zone", &["storm", "500", "600"]);
        control(ui, state.ids.spawn_sheep_btn, "hud-creative-spawn", 400.0, 214.0, "spawn", &["enemy", "common.entity.wild.peaceful.sheep", "1"]);
        control(ui, state.ids.spawn_wolf_btn, "hud-creative-spawn", 400.0, 244.0, "spawn", &["enemy", "common.entity.wild.aggressive.wolf", "1"]);
        control(ui, state.ids.clone_btn, "hud-creative-clone", 400.0, 282.0, "clone_structure", &["0", "8", "0", "4"]);
        control(ui, state.ids.delete_btn, "hud-creative-delete", 400.0, 312.0, "delete_structure", &["4"]);

        if Button::image(self.imgs.pixel)
            .w_h(100.0, 26.0)
            .top_left_with_margins_on(state.ids.bg, 458.0, 18.0)
            .label(self.i18n.get_msg("common-close").as_ref())
            .image_color(UI_HIGHLIGHT_0)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(13))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.ids.close_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }

        events
    }
}
