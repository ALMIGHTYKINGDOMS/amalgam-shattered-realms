use crate::{
    GlobalState,
    hud::{TEXT_COLOR, img_ids::Imgs},
    session::settings_change::{Interface as InterfaceChange, Interface::*},
    ui::{ImageSlider, ToggleButton, fonts::Fonts},
};
use conrod_core::{
    Colorable, Positionable, Sizeable, Widget, WidgetCommon, color,
    widget::{self, Rectangle, Scrollbar, Text},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct Ids {
        window,
        window_r,
        window_scrollbar,
        header,
        button_size_label,
        button_size_slider,
        button_size_value,
        stick_size_label,
        stick_size_slider,
        stick_size_value,
        look_sens_label,
        look_sens_slider,
        look_sens_value,
        left_handed_button,
        left_handed_label,
        note,
    }
}

#[derive(WidgetCommon)]
pub struct Touch<'a> {
    global_state: &'a GlobalState,
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> Touch<'a> {
    pub fn new(
        global_state: &'a GlobalState,
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        _localized_strings: &'a Localization,
    ) -> Self {
        Self {
            global_state,
            imgs,
            fonts,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

impl Widget for Touch<'_> {
    type Event = Vec<InterfaceChange>;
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

        Rectangle::fill_with(args.rect.dim(), color::TRANSPARENT)
            .xy(args.rect.xy())
            .graphics_for(args.id)
            .scroll_kids()
            .scroll_kids_vertically()
            .set(state.ids.window, ui);
        Rectangle::fill_with([args.rect.w() / 2.0, args.rect.h()], color::TRANSPARENT)
            .top_right()
            .parent(state.ids.window)
            .set(state.ids.window_r, ui);
        Scrollbar::y_axis(state.ids.window)
            .thickness(5.0)
            .rgba(0.33, 0.33, 0.33, 1.0)
            .set(state.ids.window_scrollbar, ui);

        let settings = &self.global_state.settings.interface;
        let button_size = settings.touch_button_size;
        let stick_size = settings.touch_stick_size;
        let look_sens = settings.touch_look_sensitivity;

        Text::new("Touch controls")
            .top_left_with_margins_on(state.ids.window, 5.0, 5.0)
            .font_size(self.fonts.cyri.scale(18))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.header, ui);

        // Button size
        Text::new("Button size")
            .down_from(state.ids.header, 20.0)
            .font_size(self.fonts.cyri.scale(14))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.button_size_label, ui);

        if let Some(new_val) = ImageSlider::continuous(
            button_size,
            0.6,
            1.8,
            self.imgs.slider_indicator,
            self.imgs.slider,
        )
        .w_h(360.0, 22.0)
        .down_from(state.ids.button_size_label, 8.0)
        .track_breadth(20.0)
        .slider_length(12.0)
        .pad_track((5.0, 5.0))
        .set(state.ids.button_size_slider, ui)
        {
            events.push(TouchButtonSize(new_val));
        }

        Text::new(&format!("{:.2}", button_size))
            .right_from(state.ids.button_size_slider, 8.0)
            .font_size(self.fonts.cyri.scale(14))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.button_size_value, ui);

        // Stick size
        Text::new("Stick size")
            .down_from(state.ids.button_size_slider, 20.0)
            .font_size(self.fonts.cyri.scale(14))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.stick_size_label, ui);

        if let Some(new_val) = ImageSlider::continuous(
            stick_size,
            0.6,
            1.8,
            self.imgs.slider_indicator,
            self.imgs.slider,
        )
        .w_h(360.0, 22.0)
        .down_from(state.ids.stick_size_label, 8.0)
        .track_breadth(20.0)
        .slider_length(12.0)
        .pad_track((5.0, 5.0))
        .set(state.ids.stick_size_slider, ui)
        {
            events.push(TouchStickSize(new_val));
        }

        Text::new(&format!("{:.2}", stick_size))
            .right_from(state.ids.stick_size_slider, 8.0)
            .font_size(self.fonts.cyri.scale(14))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.stick_size_value, ui);

        // Look sensitivity
        Text::new("Look sensitivity")
            .down_from(state.ids.stick_size_slider, 20.0)
            .font_size(self.fonts.cyri.scale(14))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.look_sens_label, ui);

        if let Some(new_val) = ImageSlider::continuous(
            look_sens,
            0.2,
            3.0,
            self.imgs.slider_indicator,
            self.imgs.slider,
        )
        .w_h(360.0, 22.0)
        .down_from(state.ids.look_sens_label, 8.0)
        .track_breadth(20.0)
        .slider_length(12.0)
        .pad_track((5.0, 5.0))
        .set(state.ids.look_sens_slider, ui)
        {
            events.push(TouchLookSensitivity(new_val));
        }

        Text::new(&format!("{:.2}", look_sens))
            .right_from(state.ids.look_sens_slider, 8.0)
            .font_size(self.fonts.cyri.scale(14))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.look_sens_value, ui);

        // Left handed
        let left_handed = ToggleButton::new(
            settings.touch_left_handed,
            self.imgs.checkbox,
            self.imgs.checkbox_checked,
        )
        .w_h(18.0, 18.0)
        .down_from(state.ids.look_sens_slider, 20.0)
        .hover_images(self.imgs.checkbox_mo, self.imgs.checkbox_checked_mo)
        .press_images(self.imgs.checkbox_press, self.imgs.checkbox_checked)
        .set(state.ids.left_handed_button, ui);

        if settings.touch_left_handed != left_handed {
            events.push(TouchLeftHanded(left_handed));
        }

        Text::new("Left-handed (stick on right, buttons on left)")
            .right_from(state.ids.left_handed_button, 10.0)
            .font_size(self.fonts.cyri.scale(14))
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.left_handed_button)
            .color(TEXT_COLOR)
            .set(state.ids.left_handed_label, ui);

        Text::new("Changes apply at once and are saved in settings.ron. They also apply on restart.")
            .down_from(state.ids.left_handed_button, 20.0)
            .font_size(self.fonts.cyri.scale(12))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.note, ui);

        events
    }
}
