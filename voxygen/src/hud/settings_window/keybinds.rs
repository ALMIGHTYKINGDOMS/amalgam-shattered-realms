//! Simple Keybinds page: every action with its current key.
//!
//! Click a key button and press a new key to change it. If the new key is
//! already in use, the two actions swap and a warning shows what changed.

use super::{RESET_BUTTONS_HEIGHT, RESET_BUTTONS_WIDTH};

use crate::{
    GlobalState,
    game_input::GameInput,
    hud::{
        TEXT_BIND_CONFLICT_COLOR, TEXT_COLOR, img_ids::Imgs,
        ui_icons::{self, ICON_SIZE, IconSlot},
    },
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
        reset_button,
        helper,
        warning,
        bottom_spacer,
        key_labels[],
        key_buttons[],
        key_icons[],
        reset_icon,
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
        State {
            ids: Ids::new(id_gen),
        }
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

        // Grouped by category: actions come in category order so every group
        // stays together on the page.
        let sorted_inputs: Vec<GameInput> = crate::overworld_pages::keybinds_page::grouped_actions()
            .into_iter()
            .flat_map(|(_, actions)| actions)
            .collect();
        if state.ids.key_labels.len() < sorted_inputs.len()
            || state.ids.key_buttons.len() < sorted_inputs.len()
            || state.ids.key_icons.len() < sorted_inputs.len()
        {
            state.update(|s| {
                let len = sorted_inputs.len();
                s.ids
                    .key_labels
                    .resize(len, &mut ui.widget_id_generator());
                s.ids
                    .key_buttons
                    .resize(len, &mut ui.widget_id_generator());
                s.ids
                    .key_icons
                    .resize(len, &mut ui.widget_id_generator());
            });
        }

        // Helper text and the swap warning at the top of the page.
        Text::new("Click a key, then press a new key. A key already in use swaps with the other action.")
            .color(TEXT_COLOR)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(15))
            .top_left_with_margins_on(state.ids.window, 8.0, 8.0)
            .set(state.ids.helper, ui);

        let warning_text = if let RemappingMode::RemapKeyboard(waiting) =
            self.global_state.window.remapping_mode
        {
            Some(format!(
                "Press the new key for {} ...",
                self.localized_strings.get_msg(waiting.get_localization_key())
            ))
        } else if let Some((new_input, replaced)) =
            self.global_state.settings.controls.last_swap
        {
            Some(format!(
                "{} took that key. {} now uses the old key of {}.",
                self.localized_strings.get_msg(new_input.get_localization_key()),
                self.localized_strings.get_msg(replaced.get_localization_key()),
                self.localized_strings.get_msg(new_input.get_localization_key()),
            ))
        } else {
            None
        };
        // Any shared key that cannot be shared gets its own conflict line,
        // even when it came from a loaded settings file rather than a swap.
        let conflict_text = crate::overworld_pages::keybinds_page::conflict_lines(
            &self.global_state.settings.controls,
            |input| self.localized_strings.get_msg(input.get_localization_key()).into_owned(),
        )
        .into_iter()
        .next();
        let warning_text = match (warning_text, conflict_text) {
            (Some(a), Some(b)) => Some(format!("{a}  {b}")),
            (a, b) => a.or(b),
        };
        let mut previous_element_id = Some(state.ids.helper);
        if let Some(text) = warning_text {
            Text::new(&text)
                .color(TEXT_BIND_CONFLICT_COLOR)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(15))
                .down_from(state.ids.helper, 8.0)
                .set(state.ids.warning, ui);
            previous_element_id = Some(state.ids.warning);
        }

        let controls = &self.global_state.settings.controls;
        for (game_input, ((&text_id, &button_id), &icon_id)) in sorted_inputs.iter().zip(
            state
                .ids
                .key_labels
                .iter()
                .zip(state.ids.key_buttons.iter())
                .zip(state.ids.key_icons.iter()),
        ) {
            let (key_string, key_color) = if let RemappingMode::RemapKeyboard(r_input) =
                self.global_state.window.remapping_mode
                && r_input == *game_input
            {
                (
                    self.localized_strings
                        .get_msg("hud-settings-awaitingkey")
                        .into_owned(),
                    TEXT_COLOR,
                )
            } else if let Some(key) = controls.get_binding(*game_input) {
                (
                    format!(
                        "{} {}",
                        key.display_string(),
                        key.try_shortened()
                            .map_or("".to_owned(), |short| format!("({})", short))
                    ),
                    if controls.has_conflicting_bindings(key) {
                        TEXT_BIND_CONFLICT_COLOR
                    } else {
                        TEXT_COLOR
                    },
                )
            } else {
                (
                    self.localized_strings
                        .get_msg("hud-settings-unbound")
                        .into_owned(),
                    TEXT_COLOR,
                )
            };
            let loc_key = self
                .localized_strings
                .get_msg(game_input.get_localization_key());
            let text_widget = Text::new(&loc_key)
                .color(TEXT_COLOR)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(18));
            let button_widget = Button::image(self.imgs.button)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .label(&key_string)
                .label_color(key_color)
                .label_font_id(self.fonts.cyri.conrod_id)
                .label_font_size(self.fonts.cyri.scale(15))
                .w_h(150.0, 28.0)
                .label_x(Relative::Scalar(14.0))
                .label_y(Relative::Scalar(3.0));
            let text_widget = match previous_element_id {
                None => text_widget.top_left_with_margins_on(state.ids.window, 10.0, 5.0),
                Some(prev_id) => text_widget.down_from(prev_id, 10.0),
            };
            let text_width = text_widget.get_w(ui).unwrap_or(0.0);
            text_widget.set(text_id, ui);
            button_widget
                .right_from(text_id, 350.0 - text_width)
                .set(button_id, ui);
            Image::new(ui_icons::keybind_icon(self.imgs, IconSlot::KeybindKey))
                .w_h(ICON_SIZE - 4.0, ICON_SIZE - 4.0)
                .top_left_with_margins_on(button_id, 4.0, 4.0)
                .set(icon_id, ui);

            for _ in ui.widget_input(button_id).clicks().left() {
                events.push(ChangeBindingKeyboard(*game_input));
            }
            for _ in ui.widget_input(button_id).clicks().right() {
                events.push(RemoveBindingKeyboard(*game_input));
            }
            previous_element_id = Some(text_id);
        }

        if let Some(prev_id) = previous_element_id {
            if Button::image(self.imgs.button)
                .w_h(RESET_BUTTONS_WIDTH, RESET_BUTTONS_HEIGHT)
                .hover_image(self.imgs.button_hover)
                .press_image(self.imgs.button_press)
                .down_from(prev_id, 20.0)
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
