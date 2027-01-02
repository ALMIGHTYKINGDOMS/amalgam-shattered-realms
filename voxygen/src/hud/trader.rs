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
        info,
        sell_btn,
        repair_btn,
        buy_btns[],
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct TraderPage<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    player_level: u32,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> TraderPage<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        i18n: &'a Localization,
        player_level: u32,
    ) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            player_level,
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

        let dim = ui.window_dim();
        let panel_w = (dim[0] * 0.96).min(680.0).max(360.0);
        let panel_h = 336.0;
        Rectangle::fill_with([panel_w, panel_h], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([panel_w, panel_h])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);

        let shop_len = common::trader::SHOP.len().max(1);
        if state.ids.buy_btns.len() < shop_len {
            state.update(|state| {
                state
                    .ids
                    .buy_btns
                    .resize(shop_len, &mut ui.widget_id_generator());
            });
        }

        let title = self.i18n.get_msg("hud-trader-title").to_string();
        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(20))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 8.0, 14.0)
            .set(state.ids.title, ui);

        let sell_list = common::trader::JUNK
            .iter()
            .map(|(_, name, price)| format!("{name} {price}"))
            .collect::<Vec<_>>()
            .join(", ");
        let info = format!(
            "{} {}  |  {}\n{}: {}",
            self.i18n.get_msg("hud-trader-level"),
            self.player_level,
            self.i18n.get_msg("hud-trader-coins_note"),
            self.i18n.get_msg("hud-trader-sell_list"),
            sell_list,
        );
        Text::new(&info)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(10))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 36.0, 14.0)
            .w((panel_w - 28.0) as f64)
            .wrap_by_word()
            .set(state.ids.info, ui);

        let half_w = (panel_w - 44.0) / 2.0;
        let mut control = |ui: &mut conrod_core::UiCell<'_>,
                           id: widget::Id,
                           label: &str,
                           x: f64,
                           y: f64,
                           w: f64,
                           cmd: &str,
                           args: &[&str]| {
            if Button::image(self.imgs.pixel)
                .w_h(w, 24.0)
                .top_left_with_margins_on(state.ids.bg, y, x)
                .label(label)
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(12))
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

        control(
            ui,
            state.ids.sell_btn,
            self.i18n.get_msg("hud-trader-sell").as_ref(),
            14.0,
            92.0,
            half_w as f64,
            "trader",
            &["sell"],
        );
        control(
            ui,
            state.ids.repair_btn,
            self.i18n.get_msg("hud-trader-repair").as_ref(),
            14.0 + half_w as f64 + 12.0,
            92.0,
            half_w as f64,
            "trader",
            &["repair"],
        );

        let buy_label = self.i18n.get_msg("hud-trader-buy");
        let coins_label = self.i18n.get_msg("hud-trader-coins");
        let locked_label = self.i18n.get_msg("hud-trader-locked");
        let level_label = self.i18n.get_msg("hud-trader-level");
        let col_w = half_w as f64;
        for (index, entry) in common::trader::SHOP.iter().enumerate() {
            let col = index % 2;
            let row = index / 2;
            let x = 14.0 + col as f64 * (col_w + 12.0);
            let y = 126.0 + row as f64 * 27.0;
            let locked = entry.level_req > self.player_level;
            let label = if locked {
                format!(
                    "{}: {} - {} {}",
                    locked_label, entry.name, level_label, entry.level_req
                )
            } else {
                format!(
                    "{} {} ({} {})",
                    buy_label, entry.name, entry.price, coins_label
                )
            };
            if Button::image(self.imgs.pixel)
                .w_h(col_w, 24.0)
                .top_left_with_margins_on(state.ids.bg, y, x)
                .label(&label)
                .image_color(if locked { UI_MAIN } else { UI_HIGHLIGHT_0 })
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(11))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.buy_btns[index], ui)
                .was_clicked()
            {
                events.push(Event::Command(
                    "trader".to_string(),
                    vec!["buy".to_string(), entry.key.to_string()],
                ));
            }
        }

        if Button::image(self.imgs.pixel)
            .w_h(100.0, 24.0)
            .top_left_with_margins_on(state.ids.bg, panel_h - 30.0, 14.0)
            .label(self.i18n.get_msg("common-close").as_ref())
            .image_color(UI_HIGHLIGHT_0)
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
