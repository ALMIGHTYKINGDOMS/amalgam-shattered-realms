//! Phone settings page (s9): five touch tabs with big rows.
//!
//! On Android the settings window uses this page instead of the PC window.
//! Every row is 68 logical pixels high (at least 48 dp), shows the value in
//! words, and changes with one tap on the left or right button. A one-finger
//! drag scrolls the list (the touch overlay turns drags into scroll events).

use crate::{
    GlobalState,
    hud::{TEXT_COLOR, img_ids::Imgs},
    phone_pages::{self, PhoneTab, Row},
    session::settings_change::{
        Accessibility as AccChange, Audio as AudioChange, Graphics as GraphicsChange,
        Interface as InterfaceChange, Language as LanguageChange, SettingsChange,
    },
    settings::audio::AudioVolume,
    settings::graphics::Fps,
    ui::fonts::Fonts,
};
use conrod_core::{
    Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon, color,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};
use std::rc::Rc;

widget_ids! {
    struct Ids {
        content,
        close,
        tabs[],
        labels[],
        values[],
        minus[],
        plus[],
    }
}

pub enum Event {
    Close,
    SettingsChange(SettingsChange),
    OpenKeybinds,
    HudScale(f32),
}

#[derive(WidgetCommon)]
pub struct PhoneSettings<'a> {
    global_state: &'a GlobalState,
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> PhoneSettings<'a> {
    pub fn new(global_state: &'a GlobalState, imgs: &'a Imgs, fonts: &'a Fonts) -> Self {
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
    tab: PhoneTab,
}

impl Widget for PhoneSettings<'_> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
            tab: PhoneTab::Graphics,
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();
        let settings = &self.global_state.settings;
        let lang_list = i18n::list_localizations();
        let lang_name = lang_list
            .iter()
            .find(|l| l.language_identifier == settings.language.selected_language)
            .map(|l| l.language_name.clone())
            .unwrap_or_else(|| settings.language.selected_language.clone());
        let checks = self.global_state.window.touch_checks();
        let conv = |s: crate::touch::CheckState| match s {
            crate::touch::CheckState::Pending => phone_pages::CheckState::Pending,
            crate::touch::CheckState::Ok => phone_pages::CheckState::Ok,
            crate::touch::CheckState::Failed => phone_pages::CheckState::Failed,
        };
        let pc_checks = phone_pages::StartupChecks {
            settings: conv(checks.settings),
            graphics: conv(checks.graphics),
            assets: conv(checks.assets),
            save: conv(checks.save),
        };
        let heat = if settings.graphics.battery_saver {
            "On, battery saver is on"
        } else {
            "On, watches slow frames"
        };

        // Tabs: Game, Graphics, Audio, Controls, Phone (big targets).
        let tab_count = PhoneTab::ALL.len();
        if state.ids.tabs.len() < tab_count {
            state.update(|s| {
                s.ids
                    .tabs
                    .resize(tab_count, &mut ui.widget_id_generator())
            });
        }
        let tab_w = ((ui.win_w - 24.0 - 110.0 - 4.0 * 6.0) / 5.0).max(60.0);
        for (i, tab) in PhoneTab::ALL.iter().enumerate() {
            let active = state.tab == *tab;
            let button = Button::new()
                .w_h(tab_w, 64.0)
                .label(tab.label())
                .color(if active {
                    color::rgba(0.62, 0.45, 0.18, 1.0)
                } else {
                    color::rgba(0.14, 0.17, 0.21, 0.95)
                })
                .hover_color(color::rgba(0.30, 0.30, 0.28, 1.0))
                .press_color(color::rgba(0.75, 0.58, 0.25, 1.0))
                .label_font_id(self.fonts.cyri.conrod_id)
                .label_font_size(self.fonts.cyri.scale(20))
                .label_color(TEXT_COLOR);
            let placed = if i == 0 {
                button.top_left_with_margins_on(ui.window, 24.0, 12.0)
            } else {
                button.right_from(state.ids.tabs[i - 1], 6.0)
            };
            if placed.set(state.ids.tabs[i], ui).was_clicked() {
                state.update(|s| s.tab = *tab);
            }
        }
        if Button::new()
            .w_h(96.0, 64.0)
            .label("Close")
            .color(color::rgba(0.42, 0.20, 0.18, 0.95))
            .hover_color(color::rgba(0.60, 0.28, 0.24, 0.95))
            .press_color(color::rgba(0.75, 0.35, 0.30, 0.95))
            .label_font_id(self.fonts.cyri.conrod_id)
            .label_font_size(self.fonts.cyri.scale(18))
            .label_color(TEXT_COLOR)
            .top_right_with_margins_on(ui.window, 24.0, 12.0)
            .set(state.ids.close, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }

        let content_h = (ui.win_h - 112.0).max(100.0);
        Rectangle::fill_with([ui.win_w - 24.0, content_h], color::TRANSPARENT)
            .top_left_with_margins_on(ui.window, 102.0, 12.0)
            .scroll_kids()
            .scroll_kids_vertically()
            .set(state.ids.content, ui);

        let hud_scale = self.global_state.window.touch_hud_scale();
        let mut rows = phone_pages::rows_for(
            state.tab,
            settings,
            settings.interface.touch_look_sensitivity,
            heat,
            &pc_checks,
            &lang_name,
        );
        for row in &mut rows {
            if row.key == "hud_scale" {
                row.value = format!("{} %", (hud_scale * 100.0).round() as i32);
            }
        }
        let n = rows.len();
        if state.ids.labels.len() < n {
            state.update(|s| {
                s.ids.labels.resize(n, &mut ui.widget_id_generator());
                s.ids.values.resize(n, &mut ui.widget_id_generator());
                s.ids.minus.resize(n, &mut ui.widget_id_generator());
                s.ids.plus.resize(n, &mut ui.widget_id_generator());
            });
        }
        let win_w = ui.win_w;
        let row_h = phone_pages::ROW_HEIGHT as f64;
        for (i, row) in rows.iter().enumerate() {
            let y = i as f64 * row_h;
            Text::new(&row.label)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(20))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.content, y + 18.0, 18.0)
                .set(state.ids.labels[i], ui);
            Text::new(&row.value)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(20))
                .color(color::rgba(0.95, 0.86, 0.62, 1.0))
                .top_left_with_margins_on(state.ids.content, y + 18.0, win_w * 0.40)
                .set(state.ids.values[i], ui);

            let editable = !matches!(
                row.key,
                "heat_guard"
                    | "volume_placeholder"
                    | "voice"
                    | "startup_time"
                    | "world_load"
                    | "chunk_streaming"
            ) || row.key == "voice";
            if row.key == "edit_keybinds" {
                if Button::new()
                    .w_h(110.0, 56.0)
                    .label("Open")
                    .color(color::rgba(0.18, 0.42, 0.44, 0.95))
                    .hover_color(color::rgba(0.25, 0.55, 0.58, 0.95))
                    .press_color(color::rgba(0.35, 0.70, 0.72, 0.95))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .label_font_size(self.fonts.cyri.scale(18))
                    .label_color(TEXT_COLOR)
                    .top_left_with_margins_on(state.ids.content, y + 5.0, win_w - 340.0)
                    .set(state.ids.minus[i], ui)
                    .was_clicked()
                {
                    events.push(Event::OpenKeybinds);
                }
                continue;
            }
            let is_self_test = row.label.starts_with("Self-test");
            if !editable || is_self_test {
                continue;
            }
            let btn_color = color::rgba(0.20, 0.24, 0.28, 0.95);
            for (plus, id, label) in [
                (false, state.ids.minus[i], "<"),
                (true, state.ids.plus[i], ">"),
            ] {
                let x = if plus { win_w - 210.0 } else { win_w - 316.0 };
                if Button::new()
                    .w_h(96.0, 56.0)
                    .label(label)
                    .color(btn_color)
                    .hover_color(color::rgba(0.32, 0.36, 0.40, 0.95))
                    .press_color(color::rgba(0.62, 0.45, 0.18, 0.95))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .label_font_size(self.fonts.cyri.scale(22))
                    .label_color(TEXT_COLOR)
                    .top_left_with_margins_on(state.ids.content, y + 5.0, x)
                    .set(id, ui)
                    .was_clicked()
                {
                    let sign = if plus { 1.0 } else { -1.0 };
                    if row.key == "hud_scale" {
                        events.push(Event::HudScale((hud_scale + sign * 0.05).clamp(0.8, 1.3)));
                    } else if let Some(change) =
                        row_change(row, plus, settings, &lang_list, &lang_name)
                    {
                        events.push(Event::SettingsChange(change));
                    }
                }
            }
        }
        events
    }
}

/// Change for moving a row's slider to `fraction` (0..1). Used by the s13
/// touch settings page; `None` when the row is not a slider.
pub(crate) fn slider_change(
    key: &str,
    fraction: f32,
    settings: &crate::settings::Settings,
) -> Option<SettingsChange> {
    let f = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
    let g = &settings.graphics;
    match key {
        "volume" => {
            let _ = g;
            Some(AudioChange::AdjustMasterVolume(f).into())
        }
        "music" => Some(AudioChange::AdjustMusicVolume(f).into()),
        "render_scale" => {
            let new = 50.0 + f * 50.0;
            Some(
                GraphicsChange::ChangeGraphicsSettings(Rc::new(move |mut g: crate::settings::GraphicsSettings| {
                    g.render_scale = new;
                    g
                }))
                .into(),
            )
        }
        "look_sensitivity" => {
            let new = 0.2 + f * 2.8;
            Some(InterfaceChange::TouchLookSensitivity(new).into())
        }
        "button_size" => {
            let new = 0.6 + f * 1.2;
            Some(InterfaceChange::TouchButtonSize(new).into())
        }
        "fov" => {
            let new = (40.0 + f * 70.0).round().clamp(40.0, 110.0) as u16;
            Some(GraphicsChange::ChangeFOV(new).into())
        }
        "hud_scale" => {
            let new = 0.8 + f * 0.5;
            Some(InterfaceChange::HudScale(new).into())
        }
        _ => None,
    }
}

/// Current slider fraction (0..1) for a row, or `None` for non-slider rows.
pub(crate) fn row_fraction(
    key: &str,
    settings: &crate::settings::Settings,
    hud_scale: f32,
) -> Option<f32> {
    let g = &settings.graphics;
    let a = &settings.audio;
    let f = match key {
        "volume" => a.master_volume.volume,
        "music" => a.music_volume.volume,
        "render_scale" => (g.render_scale - 50.0) / 50.0,
        "look_sensitivity" => (settings.interface.touch_look_sensitivity - 0.2) / 2.8,
        "button_size" => (settings.interface.touch_button_size - 0.6) / 1.2,
        "fov" => (g.fov as f32 - 40.0) / 70.0,
        "hud_scale" => (hud_scale.clamp(0.8, 1.3) - 0.8) / 0.5,
        _ => return None,
    };
    Some(if f.is_finite() { f.clamp(0.0, 1.0) } else { 0.0 })
}

pub(crate) fn row_change(
    row: &Row,
    plus: bool,
    settings: &crate::settings::Settings,
    langs: &[i18n::LanguageMetadata],
    lang_name: &str,
) -> Option<SettingsChange> {
    let sign = if plus { 1.0 } else { -1.0 };
    let g = &settings.graphics;
    match row.key {
        "view_distance" => {
            let cur = g.terrain_view_distance as i32;
            let new = (cur + if plus { 1 } else { -1 })
                .clamp(1, client::MAX_SELECTABLE_VIEW_DISTANCE as i32) as u32;
            Some(GraphicsChange::AdjustTerrainViewDistance(new).into())
        },
        "frame_cap" => {
            let cur = match g.max_fps {
                Fps::Max(n) => n,
                _ => 60,
            };
            let hz = crate::quality::display_hz().unwrap_or(60);
            let new = phone_pages::step_frame_cap(cur, plus, hz);
            Some(GraphicsChange::ChangeMaxFPS(Fps::Max(new)).into())
        }
        "button_size" => {
            let cur = settings.interface.touch_button_size;
            let new = (cur + sign * 0.1).clamp(0.6, 1.8);
            Some(InterfaceChange::TouchButtonSize(new).into())
        },
        "render_scale" => {
            let new = (g.render_scale + sign * 5.0).clamp(50.0, 100.0);
            Some(
                GraphicsChange::ChangeGraphicsSettings(Rc::new(move |mut g: crate::settings::GraphicsSettings| {
                    g.render_scale = new;
                    g
                }))
                .into(),
            )
        },
        "battery_saver" => {
            let new = !g.battery_saver;
            Some(
                GraphicsChange::ChangeGraphicsSettings(Rc::new(move |mut g: crate::settings::GraphicsSettings| {
                    g.battery_saver = new;
                    g
                }))
                .into(),
            )
        },
        "low_memory" => {
            let new = !g.low_memory;
            Some(
                GraphicsChange::ChangeGraphicsSettings(Rc::new(move |mut g: crate::settings::GraphicsSettings| {
                    g.low_memory = new;
                    // Recompute the view distance: Low memory halves it.
                    g.apply_phone_graphics();
                    g
                }))
                .into(),
            )
        },
        "fov" => {
            let cur = g.fov as i32;
            let new = (cur + if plus { 5 } else { -5 }).clamp(40, 110) as u16;
            Some(GraphicsChange::ChangeFOV(new).into())
        },
        "look_sensitivity" => {
            let cur = settings.interface.touch_look_sensitivity;
            let new = (cur + sign * 0.2).clamp(0.2, 3.0);
            Some(InterfaceChange::TouchLookSensitivity(new).into())
        },
        "volume" => {
            let cur = settings.audio.master_volume.volume;
            let new = (cur + sign * 0.1).clamp(0.0, 1.0);
            Some(AudioChange::AdjustMasterVolume(new).into())
        },
        "music" => {
            let cur = settings.audio.music_volume.volume;
            let new = (cur + sign * 0.1).clamp(0.0, 1.0);
            Some(AudioChange::AdjustMusicVolume(new).into())
        },
        "voice" => Some(AudioChange::SetVoiceEnabled(!settings.voice.voice_enabled).into()),
        "subtitles" => Some(AccChange::SetSubtitles(!settings.audio.subtitles).into()),
        "language" => {
            if langs.is_empty() {
                return None;
            }
            let cur = langs
                .iter()
                .position(|l| l.language_name == lang_name || l.language_identifier == settings.language.selected_language)
                .unwrap_or(0);
            let n = langs.len();
            let next = if plus {
                (cur + 1) % n
            } else {
                (cur + n - 1) % n
            };
            Some(LanguageChange::ChangeLanguage(Box::new(langs[next].clone())).into())
        },
        "hud_scale" => {
            let cur = settings.interface.hud_scale.clamp(0.8, 1.3);
            let new = (cur + sign * 0.05).clamp(0.8, 1.3);
            Some(InterfaceChange::HudScale(new).into())
        },
        "hide_hud" => Some(InterfaceChange::HideHud(!settings.interface.hide_hud).into()),
        "readout" => Some(InterfaceChange::ShowReadout(!settings.interface.show_readout).into()),
        "left_handed" => Some(InterfaceChange::TouchLeftHanded(!settings.interface.touch_left_handed).into()),
        _ => {
            let _ = (sign, AudioVolume::new(0.0, false));
            None
        },
    }
}
