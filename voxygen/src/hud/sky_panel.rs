use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::{
    sky_caves::{sky_item_card, SkyAction, SkyTab},
    ui::fonts::Fonts,
};
use common::sky_caves::{
    route_departure_in, AIRSHIP_UPGRADES, ISLAND_LOOKS, SKY_PIRATES, TRADE_ROUTES,
};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};

widget_ids! {
    struct Ids {
        bg,
        border,
        title,
        tab_btns[],
        lines[],
        row_btns[],
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct SkyPanel<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    tab: SkyTab,
    time: f64,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> SkyPanel<'a> {
    pub fn new(imgs: &'a Imgs, fonts: &'a Fonts, tab: SkyTab, time: f64) -> Self {
        Self {
            imgs,
            fonts,
            tab,
            time,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

pub enum Event {
    Action(SkyAction),
    Close,
}

fn item_label(id: &str) -> String {
    sky_item_card(id)
        .map(|(_, name)| name)
        .unwrap_or_else(|| id.to_owned())
}

impl Widget for SkyPanel<'_> {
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

        Rectangle::fill_with([900.0, 700.0], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([900.0, 700.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);
        Text::new("Sky Caves")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(24))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 12.0, 16.0)
            .set(state.ids.title, ui);

        for (i, tab) in SkyTab::ALL.iter().enumerate() {
            if Button::image(self.imgs.pixel)
                .w_h(160.0, 28.0)
                .top_left_with_margins_on(state.ids.bg, 48.0, 16.0 + i as f64 * 170.0)
                .label(tab.label())
                .image_color(if self.tab == *tab { UI_HIGHLIGHT_0 } else { UI_MAIN })
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(12))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.tab_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Action(SkyAction::Tab(*tab)));
            }
        }

        let mut lines: Vec<String> = Vec::new();
        let mut actions: Vec<(String, SkyAction)> = Vec::new();
        match self.tab {
            SkyTab::Shop => {
                for upg in AIRSHIP_UPGRADES {
                    lines.push(format!(
                        "{}: {} Cost: {} x{}",
                        upg.name,
                        upg.description,
                        item_label(upg.cost_item),
                        upg.cost_count
                    ));
                    actions.push((
                        format!("Fit {}", upg.name),
                        SkyAction::BuyUpgrade(upg.id),
                    ));
                }
            }
            SkyTab::Home => {
                for look in ISLAND_LOOKS {
                    let island = common::sky_caves::sky_island(look.island).map(|i| i.name).unwrap_or(look.island);
                    lines.push(format!(
                        "{}: ground {}, plant {} ({}), creatures {:?}",
                        island,
                        look.ground_art,
                        look.plant_name,
                        item_label(look.plant_item),
                        look.creatures
                    ));
                    actions.push((format!("Claim {}", island), SkyAction::ClaimHome(look.island)));
                    actions.push((format!("Chest {}", island), SkyAction::BuildHome("chest", look.island)));
                    actions.push((format!("Bed {}", island), SkyAction::BuildHome("bed", look.island)));
                    actions.push((format!("Waystone {}", island), SkyAction::BuildHome("waystone", look.island)));
                }
            }
            SkyTab::Dock => {
                for route in TRADE_ROUTES {
                    lines.push(format!(
                        "{}: {} -> {} | next {}s | trip {}s | cargo {} x{} ({} coins) | pay {} coins",
                        route.name,
                        route.from,
                        route.to,
                        route_departure_in(&route, self.time).round(),
                        route.duration_secs,
                        item_label(route.cargo_item),
                        route.cargo_amount,
                        route.cargo_price,
                        route.pay_coins
                    ));
                    actions.push((format!("Join {}", route.name), SkyAction::JoinRun(route.id)));
                }
            }
            SkyTab::Waystones => {
                for look in ISLAND_LOOKS {
                    let island = common::sky_caves::sky_island(look.island).map(|i| i.name).unwrap_or(look.island);
                    let cost = sky_item_card(common::sky_caves::WAYSTONE_ITEM)
                        .map(|(_, n)| n)
                        .unwrap_or_else(|| "Waystone".to_owned());
                    lines.push(format!("{}: travel with {} or a claimed home waystone", island, cost));
                    actions.push((format!("Travel {}", island), SkyAction::TravelWaystone(look.island)));
                }
            }
            SkyTab::Pirates => {
                for pirate in SKY_PIRATES {
                    lines.push(format!(
                        "{}: route {} | hull {} | board after hull drops below half",
                        pirate.name, pirate.route_id, pirate.hull_max
                    ));
                    actions.push((format!("Attack {}", pirate.name), SkyAction::PirateAttack(pirate.id)));
                    actions.push((format!("Board {}", pirate.name), SkyAction::PirateBoard(pirate.id)));
                    actions.push((format!("Take {}", pirate.name), SkyAction::PirateTake(pirate.id)));
                }
            }
        }

        let row_h = if actions.len() > 18 { 34.0 } else { 46.0 };
        let mut y = 86.0;
        for (i, line) in lines.iter().take(18).enumerate() {
            Text::new(line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(11))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, y + 4.0, 20.0)
                .w(840.0)
                .set(state.ids.lines[i], ui);
            y += row_h;
        }
        for (i, (label, action)) in actions.iter().take(36).enumerate() {
            let col = i % 4;
            let row = i / 4;
            if Button::image(self.imgs.pixel)
                .w_h(200.0, 24.0)
                .top_left_with_margins_on(
                    state.ids.bg,
                    100.0 + row as f64 * row_h * 2.5,
                    20.0 + col as f64 * 214.0,
                )
                .label(label)
                .image_color(UI_MAIN)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(10))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.row_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Action(action.clone()));
            }
        }

        if Button::image(self.imgs.pixel)
            .w_h(80.0, 28.0)
            .bottom_right_with_margins_on(state.ids.bg, 12.0, 16.0)
            .label("Close")
            .image_color(UI_MAIN)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(12))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.ids.close_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }
        events
    }
}
