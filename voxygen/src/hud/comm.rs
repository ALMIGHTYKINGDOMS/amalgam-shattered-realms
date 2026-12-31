use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::player_comm::{CommChannel, Emote};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct HudIds {
        bg,
        label,
    }
}

#[derive(WidgetCommon)]
pub struct CommHud<'a> {
    fonts: &'a Fonts,
    i18n: &'a Localization,
    channel: CommChannel,
    local_talking: bool,
    voice_active: bool,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> CommHud<'a> {
    pub fn new(
        fonts: &'a Fonts,
        i18n: &'a Localization,
        channel: CommChannel,
        local_talking: bool,
        voice_active: bool,
    ) -> Self {
        Self {
            fonts,
            i18n,
            channel,
            local_talking,
            voice_active,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct HudState {
    ids: HudIds,
}

impl Widget for CommHud<'_> {
    type Event = ();
    type State = HudState;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        HudState {
            ids: HudIds::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let channel = self.i18n.get_msg(self.channel.name_key()).to_string();
        let line = self
            .i18n
            .get_msg_ctx(
                "hud-comm-current_channel",
                &i18n::fluent_args! {
                    "channel" => channel,
                },
            )
            .to_string();
        let suffix = if self.local_talking {
            format!("  -  {}", self.i18n.get_msg("hud-comm-talking"))
        } else if !self.voice_active {
            format!("  -  {}", self.i18n.get_msg("hud-comm-voice_off"))
        } else {
            String::new()
        };
        let width = 300.0;
        Rectangle::fill_with([width, 26.0], Color::Rgba(0.07, 0.06, 0.09, 0.78))
            .mid_top_with_margin_on(ui.window, 10.0)
            .set(state.ids.bg, ui);
        Text::new(&format!("{line}{suffix}"))
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(if self.local_talking {
                UI_HIGHLIGHT_0
            } else {
                TEXT_COLOR
            })
            .mid_top_with_margin_on(state.ids.bg, 5.0)
            .set(state.ids.label, ui);
    }
}

widget_ids! {
    struct WheelIds {
        bg,
        border,
        title,
        emote_btns[],
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct EmoteWheel<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> EmoteWheel<'a> {
    pub fn new(imgs: &'a Imgs, fonts: &'a Fonts, i18n: &'a Localization) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct WheelState {
    ids: WheelIds,
}

pub enum Event {
    Emote(Emote),
    Close,
}

impl Widget for EmoteWheel<'_> {
    type Event = Vec<Event>;
    type State = WheelState;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        WheelState {
            ids: WheelIds::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();
        Rectangle::fill_with([520.0, 260.0], Color::Rgba(0.07, 0.06, 0.09, 0.94))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([520.0, 260.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);
        Text::new(self.i18n.get_msg("hud-comm-emote_wheel").as_ref())
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(20))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 12.0, 16.0)
            .set(state.ids.title, ui);

        for (i, emote) in Emote::ALL.iter().enumerate() {
            let col = (i % 4) as f64;
            let row = (i / 4) as f64;
            let label = format!(
                "{}  {}",
                i + 1,
                self.i18n.get_msg(emote.name_key())
            );
            if Button::image(self.imgs.pixel)
                .w_h(116.0, 42.0)
                .top_left_with_margins_on(
                    state.ids.bg,
                    58.0 + row * 54.0,
                    16.0 + col * 124.0,
                )
                .label(&label)
                .label_font_id(self.fonts.cyri.conrod_id)
                .label_font_size(self.fonts.cyri.scale(14))
                .label_color(TEXT_COLOR)
                .image_color(UI_MAIN)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .set(state.ids.emote_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Emote(*emote));
            }
        }
        if Button::image(self.imgs.pixel)
            .w_h(90.0, 26.0)
            .bottom_right_with_margins_on(state.ids.bg, 14.0, 16.0)
            .label(self.i18n.get_msg("hud-comm-close").as_ref())
            .label_font_id(self.fonts.cyri.conrod_id)
            .label_font_size(self.fonts.cyri.scale(13))
            .label_color(TEXT_COLOR)
            .image_color(UI_MAIN)
            .set(state.ids.close_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }
        events
    }
}
