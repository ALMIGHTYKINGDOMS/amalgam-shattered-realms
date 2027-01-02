use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct Ids {
        bg,
        border,
        title,
        prices,
        sell_btn,
        buy_tool_btn,
        buy_food_btn,
        repair_btn,
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct TraderPage<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> TraderPage<'a> {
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
}

pub enum Event {
    Command(String, Vec<String>),
    Close,
}

impl Widget for TraderPage<'_> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();

        Rectangle::fill_with([460.0, 330.0], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([460.0, 330.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);

        let title = self.i18n.get_msg("hud-trader-title").to_string();
        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(22))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 12.0, 16.0)
            .set(state.ids.title, ui);

        let prices = format!(
            "Sell junk for coins: Twigs 1, Stones 1, Rock 1, Animal hide 3, Leather strips 4\n\
             Buy {} for {} coins. Buy {} for {} coins.\n\
             Repair a worn tool for {} coins.\n\
             Coins: {}",
            common::trader::TOOL_NAME,
            common::trader::TOOL_PRICE,
            common::trader::FOOD_NAME,
            common::trader::FOOD_PRICE,
            common::trader::REPAIR_PRICE,
            self.i18n.get_msg("hud-trader-coins_note"),
        );
        Text::new(&prices)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(13))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 46.0, 16.0)
            .set(state.ids.prices, ui);

        let mut control = |ui: &mut conrod_core::UiCell<'_>,
                           id: widget::Id,
                           key: &str,
                           y: f64,
                           cmd: &str,
                           args: &[&str]| {
            if Button::image(self.imgs.pixel)
                .w_h(420.0, 26.0)
                .top_left_with_margins_on(state.ids.bg, y, 18.0)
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

        control(ui, state.ids.sell_btn, "hud-trader-sell", 122.0, "trader", &["sell"]);
        control(
            ui,
            state.ids.buy_tool_btn,
            "hud-trader-buy_tool",
            154.0,
            "trader",
            &["buy", "tool"],
        );
        control(
            ui,
            state.ids.buy_food_btn,
            "hud-trader-buy_food",
            186.0,
            "trader",
            &["buy", "food"],
        );
        control(
            ui,
            state.ids.repair_btn,
            "hud-trader-repair",
            218.0,
            "trader",
            &["repair"],
        );

        if Button::image(self.imgs.pixel)
            .w_h(100.0, 26.0)
            .top_left_with_margins_on(state.ids.bg, 290.0, 18.0)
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
