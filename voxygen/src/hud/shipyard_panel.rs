use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::navy::{ShipKind, ShipyardView};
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
        treasury,
        offers[],
        offer_texts[],
        build_btns[],
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct ShipyardPanel<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    view: Option<&'a ShipyardView>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> ShipyardPanel<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        i18n: &'a Localization,
        view: Option<&'a ShipyardView>,
    ) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            view,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

pub enum Event {
    Build(ShipKind),
    Close,
}

fn ship_name(kind: ShipKind) -> &'static str {
    match kind {
        ShipKind::Sloop => "Sloop",
        ShipKind::TradeCog => "Trade Cog",
        ShipKind::Warship => "Warship",
    }
}

fn short_item(item: &str) -> String {
    item.rsplit('.')
        .next()
        .unwrap_or(item)
        .replace('_', " ")
}

impl Widget for ShipyardPanel<'_> {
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
        let view = self.view;

        Rectangle::fill_with([620.0, 420.0], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([620.0, 420.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);
        Text::new("Shipyard")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(26))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 18.0, 18.0)
            .set(state.ids.title, ui);
        let treasury_line = match view {
            Some(view) if view.has_kingdom => {
                format!(
                    "Kingdom treasury: {} coins | Fleet: {}/{}",
                    view.treasury, view.fleet_size, view.max_fleet
                )
            },
            _ => "No kingdom. Join or found a kingdom to build ships.".to_string(),
        };
        Text::new(&treasury_line)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(15))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 54.0, 18.0)
            .set(state.ids.treasury, ui);

        let offers = view.map(|view| view.offers.as_slice()).unwrap_or(&[]);
        let mut y = 88.0;
        offers.iter().enumerate().for_each(|(i, offer)| {
            let costs = offer
                .goods
                .iter()
                .map(|stack| format!("{} {}", stack.amount, short_item(&stack.item)))
                .collect::<Vec<_>>()
                .join(", ");
            let status = if offer.can_build {
                "Ready to build".to_string()
            } else {
                offer
                    .reason
                    .clone()
                    .unwrap_or_else(|| "Cannot build now".to_string())
            };
            let line = format!(
                "{} - {} coins + {}\n{}",
                ship_name(offer.kind),
                offer.coins,
                costs,
                status
            );
            Rectangle::fill_with([584.0, 74.0], Color::Rgba(0.12, 0.11, 0.15, 0.9))
                .top_left_with_margins_on(state.ids.bg, y, 18.0)
                .set(state.ids.offers[i], ui);
            Text::new(&line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(14))
                .color(if offer.can_build { UI_HIGHLIGHT_0 } else { TEXT_COLOR })
                .mid_left_with_margin_on(state.ids.offers[i], 8.0)
                .set(state.ids.offer_texts[i], ui);
            if Button::image(self.imgs.button)
                .w_h(130.0, 30.0)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .label("Build")
                .label_font_size(self.fonts.cyri.scale(14))
                .label_font_id(self.fonts.cyri.conrod_id)
                .right(6.0)
                .middle_of(state.ids.offers[i])
                .set(state.ids.build_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Build(offer.kind));
            }
            y += 82.0;
        });

        if Button::image(self.imgs.button)
            .w_h(110.0, 30.0)
            .hover_image(self.imgs.button_hover)
            .press_image(self.imgs.button_press)
            .label(self.i18n.get_msg("hud-kingdom-close").as_ref())
            .label_font_size(self.fonts.cyri.scale(14))
            .label_font_id(self.fonts.cyri.conrod_id)
            .bottom_right_with_margins_on(state.ids.bg, 12.0, 12.0)
            .set(state.ids.close_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }
        events
    }
}
