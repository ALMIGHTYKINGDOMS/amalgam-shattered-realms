//! Keybinds page: every action grouped by category.
//!
//! Click a key button, then press a new key. The next key press is captured
//! for that action (no swap), conflicts get a warning line, right click clears
//! a binding, every category has a reset button, and Reset all restores the
//! stock table. Changes are saved to settings.ron when the page closes and
//! right after every reset or clear.

use super::{RESET_BUTTONS_HEIGHT, RESET_BUTTONS_WIDTH};

use crate::{
    GlobalState,
    game_input::GameInput,
    hud::{
        TEXT_BIND_CONFLICT_COLOR, TEXT_COLOR, img_ids::Imgs,
        ui_icons::{self, ICON_SIZE, IconSlot},
    },
    overworld_pages::keybinds_page::{self, KeyCategory},
    session::settings_change::Control::{self as ControlChange, *},
    ui::fonts::Fonts,
    window::RemappingMode,
};
use conrod_core::{
    Borderable, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon, color,
    position::Relative,
    widget::{self, Button, Image, Rectangle, Scrollbar, Text},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct Ids {
        window,
        window_scrollbar,
        helper,
        warning,
        bottom_spacer,
        reset_button,
        reset_icon,
        headers[],
        header_resets[],
        key_labels[],
        key_buttons[],
        key_icons[],
        controller_heading,
        controller_labels[],
        controller_buttons[],
        controller_reset_button,
    }
}

#[derive(WidgetCommon)]
pub struct Keybinds<'a> {
    global_state: &'a GlobalState,
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    localized_strings: &'a Localization,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> Keybinds<'a> {
    pub fn new(
        global_state: &'a GlobalState,
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        localized_strings: &'a Localization,
    ) -> Self {
        Self {
            global_state,
            imgs,
            fonts,
            localized_strings,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

impl Widget for Keybinds<'_> {
    type Event = Vec<ControlChange>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State { ids: Ids::new(id_gen) }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        common_base::prof_span!("Keybinds::update");
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();

        Rectangle::fill_with(args.rect.dim(), color::TRANSPARENT)
            .xy(args.rect.xy())
            .graphics_for(args.id)
            .scroll_kids()
            .scroll_kids_vertically()
            .set(state.ids.window, ui);
        Scrollbar::y_axis(state.ids.window)
            .thickness(5.0)
            .rgba(0.33, 0.33, 0.33, 1.0)
            .set(state.ids.window_scrollbar, ui);

        let groups = keybinds_page::grouped_actions();
        let action_count: usize = groups.iter().map(|(_, a)| a.len()).sum();
        let group_count = groups.len();
        if state.ids.key_labels.len() < action_count
            || state.ids.key_buttons.len() < action_count
            || state.ids.key_icons.len() < action_count
            || state.ids.headers.len() < group_count
            || state.ids.header_resets.len() < group_count
        {
            state.update(|s| {
                let mut id_gen = ui.widget_id_generator();
                s.ids.key_labels.resize(action_count, &mut id_gen);
                s.ids.key_buttons.resize(action_count, &mut id_gen);
                s.ids.key_icons.resize(action_count, &mut id_gen);
                s.ids.headers.resize(group_count, &mut id_gen);
                s.ids.header_resets.resize(group_count, &mut id_gen);
            });
        }

        Text::new("Click a key or controller button, then press the new one. Right click clears. Reset saves at once.")
            .color(TEXT_COLOR)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .top_left_with_margins_on(state.ids.window, 6.0, 6.0)
            .set(state.ids.helper, ui);
        let mut previous_element_id = Some(state.ids.helper);

        let waiting = match self.global_state.window.remapping_mode {
            RemappingMode::RemapKeyboard(action) => Some((action, "Press the new key for")),
            RemappingMode::RemapGamepadButtons(action) => {
                Some((action, "Press the new controller button for"))
            }
            _ => None,
        };
        let warning_text = if let Some((waiting, prompt)) = waiting {
            Some(format!(
                "{prompt} {} ...  (Esc cancels)",
                self.localized_strings.get_msg(waiting.get_localization_key())
            ))
        } else {
            keybinds_page::conflict_lines(&self.global_state.settings.controls, |input| {
                self.localized_strings
                    .get_msg(input.get_localization_key())
                    .into_owned()
            })
            .into_iter()
            .next()
            .or_else(|| {
                keybinds_page::controller_conflict_lines(
                    &self.global_state.settings.controller,
                    |input| {
                        self.localized_strings
                            .get_msg(input.get_localization_key())
                            .into_owned()
                    },
                )
                .into_iter()
                .next()
            })
        };
        if let Some(text) = warning_text {
            Text::new(&text)
                .color(TEXT_BIND_CONFLICT_COLOR)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(14))
                .down_from(state.ids.helper, 6.0)
                .set(state.ids.warning, ui);
            previous_element_id = Some(state.ids.warning);
        }

        let controls = &self.global_state.settings.controls;
        let mut action_index = 0usize;
        for (group_i, (category, actions)) in groups.iter().enumerate() {
            let header_id = state.ids.headers[group_i];
            let reset_id = state.ids.header_resets[group_i];
            let header = Text::new(category.label())
                .color(color::rgba(0.95, 0.74, 0.41, 1.0))
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(17));
            match previous_element_id {
                None => header.top_left_with_margins_on(state.ids.window, 12.0, 6.0),
                Some(prev) => header.down_from(prev, 12.0),
            }
            .set(header_id, ui);
            if Button::image(self.imgs.button)
                .w_h(92.0, 24.0)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .label("Reset group")
                .label_color(TEXT_COLOR)
                .label_font_id(self.fonts.cyri.conrod_id)
                .label_font_size(self.fonts.cyri.scale(12))
                .right_from(header_id, 20.0)
                .set(reset_id, ui)
                .was_clicked()
            {
                events.push(ResetKeyCategory(*category));
                events.push(SaveKeybindings);
            }
            previous_element_id = Some(header_id);

            for &game_input in actions {
                let text_id = state.ids.key_labels[action_index];
                let button_id = state.ids.key_buttons[action_index];
                let icon_id = state.ids.key_icons[action_index];
                action_index += 1;

                let is_waiting = matches!(waiting, Some((action, _)) if action == game_input);
                let (key_string, key_color) = if is_waiting {
                    ("Press a key ...".to_string(), color::rgba(1.0, 0.82, 0.27, 1.0))
                } else {
                    match controls.get_binding(game_input) {
                        Some(binding) => (binding.display_shortest(), TEXT_COLOR),
                        None => ("Unbound".to_string(), TEXT_BIND_CONFLICT_COLOR),
                    }
                };
                let loc_key = self.localized_strings.get_msg(game_input.get_localization_key());
                let text_widget = Text::new(&loc_key)
                    .color(TEXT_COLOR)
                    .font_id(self.fonts.cyri.conrod_id)
                    .font_size(self.fonts.cyri.scale(15));
                let text_widget = match previous_element_id {
                    None => text_widget.top_left_with_margins_on(state.ids.window, 6.0, 18.0),
                    Some(prev_id) => text_widget.down_from(prev_id, 4.0),
                };
                let text_width = text_widget.get_w(ui).unwrap_or(0.0);
                text_widget.set(text_id, ui);
                Button::image(if is_waiting { self.imgs.selection } else { self.imgs.button })
                    .hover_image(self.imgs.selection_hover)
                    .press_image(self.imgs.selection_press)
                    .label(&key_string)
                    .label_color(key_color)
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .label_font_size(self.fonts.cyri.scale(14))
                    .w_h(190.0, 26.0)
                    .label_x(Relative::Scalar(14.0))
                    .label_y(Relative::Scalar(3.0))
                    .right_from(text_id, 350.0 - text_width)
                    .set(button_id, ui);
                Image::new(ui_icons::keybind_icon(self.imgs, IconSlot::KeybindKey))
                    .w_h(ICON_SIZE - 4.0, ICON_SIZE - 4.0)
                    .top_left_with_margins_on(button_id, 4.0, 4.0)
                    .set(icon_id, ui);

                for _ in ui.widget_input(button_id).clicks().left() {
                    events.push(ChangeBindingKeyboard(game_input));
                }
                for _ in ui.widget_input(button_id).clicks().right() {
                    events.push(RemoveBindingKeyboard(game_input));
                    events.push(SaveKeybindings);
                }
                previous_element_id = Some(text_id);
            }
        }

        // ---- Controller bindings: same click-then-press flow ----
        let controller_actions = keybinds_page::controller_actions();
        let controller_count = controller_actions.len();
        if state.ids.controller_labels.len() < controller_count
            || state.ids.controller_buttons.len() < controller_count
        {
            state.update(|s| {
                let mut id_gen = ui.widget_id_generator();
                s.ids.controller_labels.resize(controller_count, &mut id_gen);
                s.ids.controller_buttons.resize(controller_count, &mut id_gen);
            });
        }
        if let Some(prev_id) = previous_element_id {
            Text::new("Controller buttons")
                .color(color::rgba(0.95, 0.74, 0.41, 1.0))
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(17))
                .down_from(prev_id, 16.0)
                .set(state.ids.controller_heading, ui);
            previous_element_id = Some(state.ids.controller_heading);
        }
        let controller = &self.global_state.settings.controller;
        for (i, game_input) in controller_actions.iter().enumerate() {
            let text_id = state.ids.controller_labels[i];
            let button_id = state.ids.controller_buttons[i];
            let action_label = self
                .localized_strings
                .get_msg(game_input.get_localization_key())
                .into_owned();
            let text_widget = Text::new(action_label.as_str())
            .color(TEXT_COLOR)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(15));
            let text_widget = match previous_element_id {
                None => text_widget.top_left_with_margins_on(state.ids.window, 6.0, 18.0),
                Some(prev_id) => text_widget.down_from(prev_id, 4.0),
            };
            let text_width = text_widget.get_w(ui).unwrap_or(0.0);
            text_widget.set(text_id, ui);
            let is_waiting = matches!(
                self.global_state.window.remapping_mode,
                RemappingMode::RemapGamepadButtons(action) if action == *game_input
            );
            let key_string = controller
                .get_game_button_binding(*game_input)
                .map(|button| {
                    button
                        .try_shortened()
                        .unwrap_or_else(|| button.display_string(self.localized_strings))
                })
                .unwrap_or_else(|| "Unbound".to_string());
            Button::image(if is_waiting { self.imgs.selection } else { self.imgs.button })
                .hover_image(self.imgs.selection_hover)
                .press_image(self.imgs.selection_press)
                .label(&key_string)
                .label_color(TEXT_COLOR)
                .label_font_id(self.fonts.cyri.conrod_id)
                .label_font_size(self.fonts.cyri.scale(14))
                .w_h(190.0, 26.0)
                .label_x(Relative::Scalar(14.0))
                .label_y(Relative::Scalar(3.0))
                .right_from(text_id, 350.0 - text_width)
                .set(button_id, ui);
            for _ in ui.widget_input(button_id).clicks().left() {
                events.push(ChangeBindingGamepadButton(*game_input));
            }
            for _ in ui.widget_input(button_id).clicks().right() {
                events.push(RemoveBindingGamepadButton(*game_input));
                events.push(SaveKeybindings);
            }
            previous_element_id = Some(text_id);
        }
        if let Some(prev_id) = previous_element_id {
            if Button::image(self.imgs.button)
                .w_h(RESET_BUTTONS_WIDTH, RESET_BUTTONS_HEIGHT)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .down_from(prev_id, 10.0)
                .label("Reset controller")
                .label_font_size(self.fonts.cyri.scale(14))
                .label_color(TEXT_COLOR)
                .label_font_id(self.fonts.cyri.conrod_id)
                .label_x(Relative::Scalar(12.0))
                .label_y(Relative::Scalar(2.0))
                .set(state.ids.controller_reset_button, ui)
                .was_clicked()
            {
                events.push(ResetKeyBindingsGamepad);
                events.push(SaveKeybindings);
            }
            previous_element_id = Some(state.ids.controller_reset_button);
        }

        if let Some(prev_id) = previous_element_id {
            if Button::image(self.imgs.button)
                .w_h(RESET_BUTTONS_WIDTH, RESET_BUTTONS_HEIGHT)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .down_from(prev_id, 18.0)
                .label(&self.localized_strings.get_msg("hud-settings-reset_keybinds"))
                .label_font_size(self.fonts.cyri.scale(14))
                .label_color(TEXT_COLOR)
                .label_font_id(self.fonts.cyri.conrod_id)
                .label_x(Relative::Scalar(12.0))
                .label_y(Relative::Scalar(2.0))
                .set(state.ids.reset_button, ui)
                .was_clicked()
            {
                events.push(ResetKeyBindingsKeyboard);
                events.push(ResetKeyBindingsGamepad);
                events.push(SaveKeybindings);
            }
            Image::new(ui_icons::keybind_icon(self.imgs, IconSlot::KeybindReset))
                .w_h(ICON_SIZE, ICON_SIZE)
                .top_left_with_margins_on(state.ids.reset_button, 7.0, 8.0)
                .set(state.ids.reset_icon, ui);
            Rectangle::fill_with([1.0, 1.0], color::TRANSPARENT)
                .down_from(state.ids.reset_button, 10.0)
                .set(state.ids.bottom_spacer, ui);
        }

        events
    }
}
