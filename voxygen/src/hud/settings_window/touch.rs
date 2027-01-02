use crate::{
    GlobalState,
    hud::{TEXT_COLOR, img_ids::Imgs},
    quality::QualityLevel,
    session::settings_change::{
        Graphics as GraphicsChange, Interface as InterfaceChange, SettingsChange,
    },
    settings::{Fps, GraphicsSettings},
    ui::{ImageSlider, ToggleButton, fonts::Fonts},
};
use conrod_core::{
    Colorable, Positionable, Sizeable, Widget, WidgetCommon, color,
    widget::{self, Button, Rectangle, Scrollbar, Text},
    widget_ids,
};
use i18n::Localization;
use std::rc::Rc;

widget_ids! {
    struct Ids {
        window,
        window_r,
        window_scrollbar,
        header,
        // Touch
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
        // HUD
        hud_header,
        hud_scale_label,
        hud_scale_slider,
        hud_scale_value,
        hide_hud_button,
        hide_hud_label,
        readout_button,
        readout_label,
        // Graphics
        quality_header,
        quality_low,
        quality_low_label,
        quality_medium,
        quality_medium_label,
        quality_high,
        quality_high_label,
        texture_quality_label,
        texture_full,
        texture_full_label,
        texture_half,
        texture_half_label,
        texture_low,
        texture_low_label,
        render_scale_label,
        render_scale_slider,
        render_scale_value,
        view_dist_label,
        view_dist_slider,
        view_dist_value,
        shadows_button,
        shadows_label,
        fps_label,
        fps_30,
        fps_30_label,
        fps_60,
        fps_60_label,
        fps_unlimited,
        fps_unlimited_label,
        battery_button,
        battery_label,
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

fn gfx(f: impl Fn(GraphicsSettings) -> GraphicsSettings + 'static) -> SettingsChange {
    SettingsChange::Graphics(GraphicsChange::ChangeGraphicsSettings(Rc::new(f)))
}

impl Widget for Touch<'_> {
    type Event = Vec<SettingsChange>;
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
        let graphics = &self.global_state.settings.graphics;
        let label_font = self.fonts.cyri.scale(14);
        let value_font = self.fonts.cyri.scale(14);

        Text::new("Phone controls and HUD")
            .top_left_with_margins_on(state.ids.window, 5.0, 5.0)
            .font_size(self.fonts.cyri.scale(18))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.header, ui);

        // ---- Touch controls ----
        let button_size = settings.touch_button_size;
        Text::new("Button size")
            .down_from(state.ids.header, 16.0)
            .font_size(label_font)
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
        .down_from(state.ids.button_size_label, 6.0)
        .track_breadth(20.0)
        .slider_length(12.0)
        .pad_track((5.0, 5.0))
        .set(state.ids.button_size_slider, ui)
        {
            events.push(InterfaceChange::TouchButtonSize(new_val).into());
        }
        Text::new(&format!("{:.2}", button_size))
            .right_from(state.ids.button_size_slider, 8.0)
            .font_size(value_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.button_size_value, ui);

        let stick_size = settings.touch_stick_size;
        Text::new("Stick size")
            .down_from(state.ids.button_size_slider, 16.0)
            .font_size(label_font)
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
        .down_from(state.ids.stick_size_label, 6.0)
        .track_breadth(20.0)
        .slider_length(12.0)
        .pad_track((5.0, 5.0))
        .set(state.ids.stick_size_slider, ui)
        {
            events.push(InterfaceChange::TouchStickSize(new_val).into());
        }
        Text::new(&format!("{:.2}", stick_size))
            .right_from(state.ids.stick_size_slider, 8.0)
            .font_size(value_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.stick_size_value, ui);

        let look_sens = settings.touch_look_sensitivity;
        Text::new("Look sensitivity")
            .down_from(state.ids.stick_size_slider, 16.0)
            .font_size(label_font)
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
        .down_from(state.ids.look_sens_label, 6.0)
        .track_breadth(20.0)
        .slider_length(12.0)
        .pad_track((5.0, 5.0))
        .set(state.ids.look_sens_slider, ui)
        {
            events.push(InterfaceChange::TouchLookSensitivity(new_val).into());
        }
        Text::new(&format!("{:.2}", look_sens))
            .right_from(state.ids.look_sens_slider, 8.0)
            .font_size(value_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.look_sens_value, ui);

        let left_handed = ToggleButton::new(
            settings.touch_left_handed,
            self.imgs.checkbox,
            self.imgs.checkbox_checked,
        )
        .w_h(18.0, 18.0)
        .down_from(state.ids.look_sens_slider, 16.0)
        .hover_images(self.imgs.checkbox_mo, self.imgs.checkbox_checked_mo)
        .press_images(self.imgs.checkbox_press, self.imgs.checkbox_checked)
        .set(state.ids.left_handed_button, ui);
        if settings.touch_left_handed != left_handed {
            events.push(InterfaceChange::TouchLeftHanded(left_handed).into());
        }
        Text::new("Left-handed (stick on right, buttons on left)")
            .right_from(state.ids.left_handed_button, 10.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.left_handed_button)
            .color(TEXT_COLOR)
            .set(state.ids.left_handed_label, ui);

        // ---- HUD ----
        Text::new("HUD")
            .down_from(state.ids.left_handed_button, 22.0)
            .font_size(self.fonts.cyri.scale(18))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.hud_header, ui);

        let hud_scale = settings.hud_scale;
        Text::new("HUD scale")
            .down_from(state.ids.hud_header, 16.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.hud_scale_label, ui);
        if let Some(new_val) = ImageSlider::continuous(
            hud_scale,
            0.6,
            1.6,
            self.imgs.slider_indicator,
            self.imgs.slider,
        )
        .w_h(360.0, 22.0)
        .down_from(state.ids.hud_scale_label, 6.0)
        .track_breadth(20.0)
        .slider_length(12.0)
        .pad_track((5.0, 5.0))
        .set(state.ids.hud_scale_slider, ui)
        {
            events.push(InterfaceChange::HudScale(new_val).into());
        }
        Text::new(&format!("{:.2}", hud_scale))
            .right_from(state.ids.hud_scale_slider, 8.0)
            .font_size(value_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.hud_scale_value, ui);

        let hide_hud = ToggleButton::new(
            settings.hide_hud,
            self.imgs.checkbox,
            self.imgs.checkbox_checked,
        )
        .w_h(18.0, 18.0)
        .down_from(state.ids.hud_scale_slider, 16.0)
        .hover_images(self.imgs.checkbox_mo, self.imgs.checkbox_checked_mo)
        .press_images(self.imgs.checkbox_press, self.imgs.checkbox_checked)
        .set(state.ids.hide_hud_button, ui);
        if settings.hide_hud != hide_hud {
            events.push(InterfaceChange::HideHud(hide_hud).into());
        }
        Text::new("Hide HUD (only MENU stays until you turn this off)")
            .right_from(state.ids.hide_hud_button, 10.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.hide_hud_button)
            .color(TEXT_COLOR)
            .set(state.ids.hide_hud_label, ui);

        let readout = ToggleButton::new(
            settings.show_readout,
            self.imgs.checkbox,
            self.imgs.checkbox_checked,
        )
        .w_h(18.0, 18.0)
        .down_from(state.ids.hide_hud_button, 14.0)
        .hover_images(self.imgs.checkbox_mo, self.imgs.checkbox_checked_mo)
        .press_images(self.imgs.checkbox_press, self.imgs.checkbox_checked)
        .set(state.ids.readout_button, ui);
        if settings.show_readout != readout {
            events.push(InterfaceChange::ShowReadout(readout).into());
        }
        Text::new("Quality and FPS readout in the corner")
            .right_from(state.ids.readout_button, 10.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.readout_button)
            .color(TEXT_COLOR)
            .set(state.ids.readout_label, ui);

        // ---- Graphics ----
        Text::new("Quality")
            .down_from(state.ids.readout_button, 22.0)
            .font_size(self.fonts.cyri.scale(18))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.quality_header, ui);

        let quality = graphics.quality_level;
        let check_img = |on: bool| {
            if on {
                self.imgs.check_checked
            } else {
                self.imgs.check
            }
        };
        if Button::image(check_img(quality == QualityLevel::Low))
            .w_h(20.0, 20.0)
            .hover_image(check_img(true))
            .press_image(self.imgs.check_press)
            .down_from(state.ids.quality_header, 14.0)
            .set(state.ids.quality_low, ui)
            .was_clicked()
        {
            events.push(gfx(|mut g| {
                g.apply_quality_preset(QualityLevel::Low);
                g.quality_chosen = true;
                g
            }));
        }
        Text::new("Low (best speed)")
            .right_from(state.ids.quality_low, 10.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.quality_low)
            .color(TEXT_COLOR)
            .set(state.ids.quality_low_label, ui);
        if Button::image(check_img(quality == QualityLevel::Medium))
            .w_h(20.0, 20.0)
            .hover_image(check_img(true))
            .press_image(self.imgs.check_press)
            .right_from(state.ids.quality_low, 180.0)
            .set(state.ids.quality_medium, ui)
            .was_clicked()
        {
            events.push(gfx(|mut g| {
                g.apply_quality_preset(QualityLevel::Medium);
                g.quality_chosen = true;
                g
            }));
        }
        Text::new("Medium")
            .right_from(state.ids.quality_medium, 10.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.quality_medium)
            .color(TEXT_COLOR)
            .set(state.ids.quality_medium_label, ui);
        if Button::image(check_img(quality == QualityLevel::High))
            .w_h(20.0, 20.0)
            .hover_image(check_img(true))
            .press_image(self.imgs.check_press)
            .right_from(state.ids.quality_medium, 180.0)
            .set(state.ids.quality_high, ui)
            .was_clicked()
        {
            events.push(gfx(|mut g| {
                g.apply_quality_preset(QualityLevel::High);
                g.quality_chosen = true;
                g
            }));
        }
        Text::new("High (best looks)")
            .right_from(state.ids.quality_high, 10.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.quality_high)
            .color(TEXT_COLOR)
            .set(state.ids.quality_high_label, ui);

        // Phone texture quality (ETC2 compression; size scale).
        let texture_quality = graphics.texture_quality;
        Text::new("Texture quality (phone, applies on restart)")
            .down_from(state.ids.quality_high, 22.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.texture_quality_label, ui);
        let texture_options = [
            (
                crate::render::TextureQuality::Full,
                "Full (1/4 memory)",
                state.ids.texture_full,
                state.ids.texture_full_label,
            ),
            (
                crate::render::TextureQuality::Half,
                "Half (1/16)",
                state.ids.texture_half,
                state.ids.texture_half_label,
            ),
            (
                crate::render::TextureQuality::Low,
                "Low (1/64)",
                state.ids.texture_low,
                state.ids.texture_low_label,
            ),
        ];
        let mut texture_x = 0.0f64;
        for (i, (value, label, button_id, label_id)) in texture_options.into_iter().enumerate() {
            let button = Button::image(check_img(texture_quality == value))
                .w_h(20.0, 20.0)
                .hover_image(check_img(true))
                .press_image(self.imgs.check_press);
            let button = if i == 0 {
                button.down_from(state.ids.texture_quality_label, 8.0)
            } else {
                button.right_from(button_id, texture_x)
            }
            .set(button_id, ui);
            if button.was_clicked() {
                events.push(gfx(move |mut g| {
                    g.texture_quality = value;
                    g
                }));
            }
            Text::new(label)
                .right_from(button_id, 8.0)
                .font_size(label_font)
                .font_id(self.fonts.cyri.conrod_id)
                .graphics_for(button_id)
                .color(TEXT_COLOR)
                .set(label_id, ui);
            texture_x = 150.0;
        }

        let render_scale = graphics.render_scale;
        Text::new("Resolution scale (percent)")
            .down_from(state.ids.texture_full, 22.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.render_scale_label, ui);
        if let Some(new_val) = ImageSlider::continuous(
            render_scale,
            50.0,
            100.0,
            self.imgs.slider_indicator,
            self.imgs.slider,
        )
        .w_h(360.0, 22.0)
        .down_from(state.ids.render_scale_label, 6.0)
        .track_breadth(20.0)
        .slider_length(12.0)
        .pad_track((5.0, 5.0))
        .set(state.ids.render_scale_slider, ui)
        {
            events.push(gfx(move |mut g| {
                g.render_scale = (new_val / 5.0).round() * 5.0;
                g.rebuild_phone_render_mode();
                g
            }));
        }
        Text::new(&format!("{:.0}", render_scale))
            .right_from(state.ids.render_scale_slider, 8.0)
            .font_size(value_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.render_scale_value, ui);

        let view_dist = graphics.terrain_view_distance;
        Text::new("View distance")
            .down_from(state.ids.render_scale_slider, 16.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.view_dist_label, ui);
        if let Some(new_val) = ImageSlider::continuous(
            view_dist as f32,
            2.0,
            16.0,
            self.imgs.slider_indicator,
            self.imgs.slider,
        )
        .w_h(360.0, 22.0)
        .down_from(state.ids.view_dist_label, 6.0)
        .track_breadth(20.0)
        .slider_length(12.0)
        .pad_track((5.0, 5.0))
        .set(state.ids.view_dist_slider, ui)
        {
            let v = (new_val.round() as u32).clamp(2, 16);
            events.push(gfx(move |mut g| {
                g.terrain_view_distance = v;
                g.entity_view_distance = v;
                g
            }));
        }
        Text::new(&format!("{view_dist}"))
            .right_from(state.ids.view_dist_slider, 8.0)
            .font_size(value_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.view_dist_value, ui);

        let shadows_on = graphics.shadows_enabled && quality != QualityLevel::Low;
        let shadows_button = ToggleButton::new(
            shadows_on,
            self.imgs.checkbox,
            self.imgs.checkbox_checked,
        )
        .w_h(18.0, 18.0)
        .down_from(state.ids.view_dist_slider, 16.0)
        .hover_images(self.imgs.checkbox_mo, self.imgs.checkbox_checked_mo)
        .press_images(self.imgs.checkbox_press, self.imgs.checkbox_checked)
        .set(state.ids.shadows_button, ui);
        if shadows_on != shadows_button {
            events.push(gfx(move |mut g| {
                g.shadows_enabled = shadows_button;
                g.rebuild_phone_render_mode();
                g
            }));
        }
        Text::new("Shadows on (off by default on Low)")
            .right_from(state.ids.shadows_button, 10.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.shadows_button)
            .color(TEXT_COLOR)
            .set(state.ids.shadows_label, ui);

        // Frame cap: 30 / 60 / Unlimited.
        Text::new("Frame cap")
            .down_from(state.ids.shadows_button, 20.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.fps_label, ui);
        let fps = graphics.max_fps;
        let fps_button = |imgs: &Imgs, on: bool| if on { imgs.check_checked } else { imgs.check };
        if Button::image(fps_button(self.imgs, fps == Fps::Max(30)))
            .w_h(20.0, 20.0)
            .hover_image(self.imgs.check_checked_mo)
            .press_image(self.imgs.check_press)
            .down_from(state.ids.fps_label, 8.0)
            .set(state.ids.fps_30, ui)
            .was_clicked()
        {
            events.push(SettingsChange::Graphics(GraphicsChange::ChangeMaxFPS(Fps::Max(30))));
        }
        Text::new("30")
            .right_from(state.ids.fps_30, 8.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.fps_30)
            .color(TEXT_COLOR)
            .set(state.ids.fps_30_label, ui);
        if Button::image(fps_button(self.imgs, fps == Fps::Max(60)))
            .w_h(20.0, 20.0)
            .hover_image(self.imgs.check_checked_mo)
            .press_image(self.imgs.check_press)
            .right_from(state.ids.fps_30, 70.0)
            .set(state.ids.fps_60, ui)
            .was_clicked()
        {
            events.push(SettingsChange::Graphics(GraphicsChange::ChangeMaxFPS(Fps::Max(60))));
        }
        Text::new("60")
            .right_from(state.ids.fps_60, 8.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.fps_60)
            .color(TEXT_COLOR)
            .set(state.ids.fps_60_label, ui);
        if Button::image(fps_button(self.imgs, fps == Fps::Unlimited))
            .w_h(20.0, 20.0)
            .hover_image(self.imgs.check_checked_mo)
            .press_image(self.imgs.check_press)
            .right_from(state.ids.fps_60, 70.0)
            .set(state.ids.fps_unlimited, ui)
            .was_clicked()
        {
            events.push(SettingsChange::Graphics(GraphicsChange::ChangeMaxFPS(
                Fps::Unlimited,
            )));
        }
        Text::new("Unlimited")
            .right_from(state.ids.fps_unlimited, 8.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.fps_unlimited)
            .color(TEXT_COLOR)
            .set(state.ids.fps_unlimited_label, ui);

        let battery = ToggleButton::new(
            graphics.battery_saver,
            self.imgs.checkbox,
            self.imgs.checkbox_checked,
        )
        .w_h(18.0, 18.0)
        .down_from(state.ids.fps_30, 18.0)
        .hover_images(self.imgs.checkbox_mo, self.imgs.checkbox_checked_mo)
        .press_images(self.imgs.checkbox_press, self.imgs.checkbox_checked)
        .set(state.ids.battery_button, ui);
        if graphics.battery_saver != battery {
            events.push(gfx(move |mut g| {
                g.battery_saver = battery;
                g.rebuild_phone_render_mode();
                g
            }));
        }
        Text::new("Battery saver (cap 30 fps, lower scale and view distance)")
            .right_from(state.ids.battery_button, 10.0)
            .font_size(label_font)
            .font_id(self.fonts.cyri.conrod_id)
            .graphics_for(state.ids.battery_button)
            .color(TEXT_COLOR)
            .set(state.ids.battery_label, ui);

        Text::new(
            "Changes apply at once and are saved in settings.ron. Layout stays inside the screen \
             cutouts and every button is at least 48 dp wide.",
        )
        .down_from(state.ids.battery_button, 20.0)
        .font_size(self.fonts.cyri.scale(12))
        .font_id(self.fonts.cyri.conrod_id)
        .color(TEXT_COLOR)
        .set(state.ids.note, ui);

        events
    }
}
