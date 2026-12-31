use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::kingdom::{KingdomRole, KingdomView};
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
        texts[],
        recruit_btn,
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct KingdomPanel<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    view: Option<&'a KingdomView>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> KingdomPanel<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        i18n: &'a Localization,
        view: Option<&'a KingdomView>,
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
    RecruitVillager,
    Close,
}

fn role_label(i18n: &Localization, role: Option<KingdomRole>) -> String {
    i18n.get_msg(match role {
        Some(KingdomRole::Owner) => "hud-kingdom-role-owner",
        Some(KingdomRole::Officer) => "hud-kingdom-role-officer",
        Some(KingdomRole::Member) => "hud-kingdom-role-member",
        None => "hud-kingdom-role-none",
    })
    .to_string()
}

impl Widget for KingdomPanel<'_> {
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

        Rectangle::fill_with([560.0, 470.0], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([560.0, 470.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);

        let mut lines: Vec<String> = Vec::new();
        let title = if let Some(view) = self.view {
            self.i18n
                .get_msg_ctx(
                    "hud-kingdom-title",
                    &i18n::fluent_args! {
                        "name" => view.name.clone(),
                    },
                )
                .to_string()
        } else {
            self.i18n.get_msg("hud-kingdom-title-none").to_string()
        };
        if let Some(view) = self.view {
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-owner",
                        &i18n::fluent_args! {
                            "owner" => view.owner_alias.clone(),
                        },
                    )
                    .to_string(),
            );
            lines.push(format!(
                "{}: {}",
                self.i18n.get_msg("hud-kingdom-role-label"),
                role_label(self.i18n, view.viewer_role)
            ));
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-stats",
                        &i18n::fluent_args! {
                            "level" => view.level.to_string(),
                            "treasury" => view.treasury.to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-claim",
                        &i18n::fluent_args! {
                            "size" => view.claim.side_length().to_string(),
                            "x" => view.claim.center.x.to_string(),
                            "y" => view.claim.center.y.to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-farms",
                        &i18n::fluent_args! {
                            "farms" => view.farm_count.to_string(),
                            "max_farms" => view.max_farms.to_string(),
                            "villagers" => view.villagers.to_string(),
                            "max_villagers" => view.max_villagers.to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-members",
                        &i18n::fluent_args! {
                            "count" => (1 + view.members.len()).to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(format!("- {} ({})", view.owner_alias, role_label(self.i18n, Some(KingdomRole::Owner))));
            for member in &view.members {
                lines.push(format!(
                    "- {} ({})",
                    member.alias,
                    role_label(self.i18n, Some(member.role))
                ));
            }
            let storehouse = if view.storehouse.is_empty() {
                self.i18n.get_msg("hud-kingdom-storehouse-empty").to_string()
            } else {
                let items = view
                    .storehouse
                    .iter()
                    .map(|(item, amount)| format!("{item} x{amount}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-storehouse",
                        &i18n::fluent_args! {
                            "items" => items,
                        },
                    )
                    .to_string()
            };
            lines.push(storehouse);
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-yield",
                        &i18n::fluent_args! {
                            "coins" => view.farm_yield_treasury.to_string(),
                            "amount" => view.farm_yield_item_amount.to_string(),
                            "item" => view.farm_yield_item.clone(),
                        },
                    )
                    .to_string(),
            );
        } else {
            lines.push(self.i18n.get_msg("hud-kingdom-no-kingdom").to_string());
            lines.push(self.i18n.get_msg("hud-kingdom-banner-hint").to_string());
        }
        lines.push(self.i18n.get_msg("hud-kingdom-hint").to_string());

        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(24))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 20.0, 14.0)
            .set(state.ids.title, ui);

        for (i, line) in lines.iter().enumerate() {
            let y = 54.0 + i as f64 * 23.0;
            if y > 400.0 {
                break;
            }
            let color = if i == lines.len() - 1 {
                Color::Rgba(0.75, 0.78, 0.85, 1.0)
            } else {
                TEXT_COLOR
            };
            Text::new(line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(14))
                .color(color)
                .top_left_with_margins_on(state.ids.bg, 22.0, y)
                .w(516.0)
                .set(state.ids.texts[i], ui);
        }

        if self
            .view
            .is_some_and(|view| matches!(view.viewer_role, Some(KingdomRole::Owner | KingdomRole::Officer)))
            && Button::image(self.imgs.pixel)
                .w_h(190.0, 28.0)
                .bottom_left_with_margins_on(state.ids.bg, 14.0, 14.0)
                .label(self.i18n.get_msg("hud-kingdom-recruit").as_ref())
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(14))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.recruit_btn, ui)
                .was_clicked()
        {
            events.push(Event::RecruitVillager);
        }

        if Button::image(self.imgs.pixel)
            .w_h(90.0, 28.0)
            .bottom_right_with_margins_on(state.ids.bg, 14.0, 14.0)
            .label(self.i18n.get_msg("hud-kingdom-close").as_ref())
            .image_color(UI_HIGHLIGHT_0)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(14))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.ids.close_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }

        events
    }
}
