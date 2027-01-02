//! Subpages opened from the overworld main menu: character creation, the
//! five-tab settings page, the mods page, the server join page and the quit
//! confirm page. Each view shares the same title font, back button and frame.

use super::{FILL_FRAC_TWO, Imgs, Message};
use crate::overworld_pages::{
    char_creation::{CharacterDraft, CreationStep, StarterClass, all_races},
    mods_page::ModsPage,
    settings_page::{self, SettingsTab},
};
use crate::settings::Settings;
use crate::ui::{
    fonts::IcedFonts,
    ice::{Element, component::neat_button, style, widget::Image as IceImage},
};
use common::mods;
use iced::{
    Align, Button, Column, Container, Length, Row, Scrollable, Space, Text, TextInput, button,
    scrollable, text_input,
};

fn title<'a>(fonts: &'a IcedFonts, text: &'a str) -> Element<'a, Message> {
    Text::new(text)
        .size(fonts.cyri.scale(34))
        .horizontal_alignment(iced::HorizontalAlignment::Center)
        .into()
}

fn back_row<'a>(
    back: &'a mut button::State,
    button_style: style::button::Style,
) -> Element<'a, Message> {
    Row::with_children(vec![
        Space::new(Length::Fill, Length::Units(40)).into(),
        Container::new(neat_button(
            back,
            "Back",
            FILL_FRAC_TWO,
            button_style,
            Some(Message::BackToHome),
        ))
        .width(Length::Units(160))
        .height(Length::Units(40))
        .into(),
        Space::new(Length::Fill, Length::Units(40)).into(),
    ])
    .width(Length::Fill)
    .into()
}

fn small_button<'a>(
    state: &'a mut button::State,
    label: impl Into<String>,
    size: u16,
    button_style: style::button::Style,
    message: Message,
) -> Element<'a, Message> {
    Button::new(state, Text::new(label).size(size))
        .on_press(message)
        .style(button_style)
        .into()
}

// ---------------------------------------------------------------- settings

pub struct SettingsScreen {
    pub tab: SettingsTab,
    back_button: button::State,
    tab_buttons: Vec<button::State>,
    minus: Vec<button::State>,
    plus: Vec<button::State>,
}

impl Default for SettingsScreen {
    fn default() -> Self { Self::new() }
}

impl SettingsScreen {
    pub fn new() -> Self {
        Self {
            tab: SettingsTab::Game,
            back_button: Default::default(),
            tab_buttons: vec![Default::default(); SettingsTab::ALL.len()],
            minus: vec![Default::default(); 16],
            plus: vec![Default::default(); 16],
        }
    }

    pub fn view<'a>(
        &'a mut self,
        fonts: &'a IcedFonts,
        button_style: style::button::Style,
        settings: &Settings,
    ) -> Element<'a, Message> {
        let active = self.tab;
        let mut children: Vec<Element<'a, Message>> = vec![title(fonts, "Settings")];
        children.push(back_row(&mut self.back_button, button_style));
        let tabs: Vec<Element<'a, Message>> = self
            .tab_buttons
            .iter_mut()
            .zip(SettingsTab::ALL.iter())
            .enumerate()
            .map(|(i, (state, tab))| {
                let label = if active == *tab {
                    format!("[{}]", tab.label())
                } else {
                    tab.label().to_string()
                };
                small_button(
                    state,
                    label,
                    fonts.cyri.scale(18),
                    button_style,
                    Message::SubSettingsTab(i),
                )
            })
            .collect();
        children.push(Row::with_children(tabs).spacing(8).align_items(Align::Center).into());

        let rows: Vec<_> = settings_page::all_rows(settings)
            .into_iter()
            .filter(|r| r.tab == active)
            .take(self.minus.len())
            .collect();
        let mut row_elements: Vec<Element<'a, Message>> = Vec::new();
        for ((row, minus), plus) in rows
            .iter()
            .zip(self.minus.iter_mut())
            .zip(self.plus.iter_mut())
        {
            let toggle = settings_page::is_toggle_row(row.id);
            let mut parts: Vec<Element<'a, Message>> = vec![
                Container::new(
                    Text::new(row.label)
                        .size(fonts.cyri.scale(17))
                        .width(Length::Units(300)),
                )
                .width(Length::Units(310))
                .into(),
                Container::new(Text::new(row.value.clone()).size(fonts.cyri.scale(17)))
                    .width(Length::Units(110))
                    .into(),
            ];
            if toggle {
                parts.push(small_button(
                    if row.value == "true" { &mut *plus } else { &mut *plus },
                    if row.value == "true" { "On" } else { "Off" },
                    fonts.cyri.scale(15),
                    button_style,
                    Message::SubSettingStep(row.id, 1),
                ));
            } else {
                parts.push(small_button(
                    minus,
                    "-",
                    fonts.cyri.scale(15),
                    button_style,
                    Message::SubSettingStep(row.id, -1),
                ));
                parts.push(small_button(
                    plus,
                    "+",
                    fonts.cyri.scale(15),
                    button_style,
                    Message::SubSettingStep(row.id, 1),
                ));
            }
            row_elements.push(
                Row::with_children(parts)
                    .spacing(10)
                    .align_items(Align::Center)
                    .into(),
            );
        }
        children.push(Column::with_children(row_elements).spacing(4).into());
        if active == SettingsTab::Controls {
            children.push(
                Text::new("Key and controller bindings are on the in-game Controls tab. Changes here are saved at once.")
                    .size(fonts.cyri.scale(15))
                    .into(),
            );
        }
        Container::new(
            Column::with_children(children)
                .spacing(6)
                .align_items(Align::Center)
                .width(Length::Fill),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x()
        .into()
    }
}

// -------------------------------------------------------------------- mods

pub struct ModsScreen {
    pub page: ModsPage,
    toggle_buttons: Vec<button::State>,
    folder_button: button::State,
    refresh_button: button::State,
    back_button: button::State,
    scroll: scrollable::State,
    pub note: Option<String>,
}

impl ModsScreen {
    pub fn new(settings: &Settings) -> Self {
        Self {
            page: ModsPage::new(mods::default_mods_dir(), settings.mods.clone()),
            toggle_buttons: Vec::new(),
            folder_button: Default::default(),
            refresh_button: Default::default(),
            back_button: Default::default(),
            scroll: Default::default(),
            note: None,
        }
    }

    pub fn view<'a>(
        &'a mut self,
        fonts: &'a IcedFonts,
        button_style: style::button::Style,
    ) -> Element<'a, Message> {
        let mut children: Vec<Element<'a, Message>> = vec![title(fonts, "Mods")];
        children.push(back_row(&mut self.back_button, button_style));
        children.push(
            Text::new(format!("Mods folder: {}", self.page.mods_dir().display()))
                .size(fonts.cyri.scale(15))
                .into(),
        );
        let mut top_buttons: Vec<Element<'a, Message>> = vec![
            small_button(
                &mut self.folder_button,
                "Open mods folder",
                fonts.cyri.scale(16),
                button_style,
                Message::ModsOpenFolder,
            ),
            small_button(
                &mut self.refresh_button,
                "Refresh",
                fonts.cyri.scale(16),
                button_style,
                Message::ModsRefresh,
            ),
        ];
        if let Some(note) = self.note.take() {
            top_buttons.push(Text::new(note.clone()).size(fonts.cyri.scale(15)).into());
            self.note = Some(note);
        }
        children.push(Row::with_children(top_buttons).spacing(12).align_items(Align::Center).into());

        let count = self.page.rows().len();
        if self.toggle_buttons.len() < count {
            self.toggle_buttons.resize_with(count, Default::default);
        }
        if self.page.is_empty() {
            children.push(
                Container::new(
                    Text::new(self.page.empty_state())
                        .size(fonts.cyri.scale(19))
                        .horizontal_alignment(iced::HorizontalAlignment::Center),
                )
                .padding(24)
                .into(),
            );
        } else {
            let rows: Vec<Element<'a, Message>> = self
                .page
                .rows()
                .iter()
                .zip(self.toggle_buttons.iter_mut())
                .enumerate()
                .map(|(i, (row, toggle))| {
                    Row::with_children(vec![
                        Container::new(
                            Text::new(format!("{}  {}", row.name, row.version))
                                .size(fonts.cyri.scale(18)),
                        )
                        .width(Length::FillPortion(4))
                        .into(),
                        Container::new(
                            Text::new(if row.enabled { "Enabled" } else { "Disabled" })
                                .size(fonts.cyri.scale(16)),
                        )
                        .width(Length::FillPortion(2))
                        .into(),
                        small_button(
                            toggle,
                            if row.enabled { "Disable" } else { "Enable" },
                            fonts.cyri.scale(16),
                            button_style,
                            Message::ModsToggle(i),
                        ),
                    ])
                    .spacing(8)
                    .align_items(Align::Center)
                    .width(Length::Fill)
                    .into()
                })
                .collect();
            children.push(
                Scrollable::new(&mut self.scroll)
                    .spacing(6)
                    .height(Length::Fill)
                    .push(Column::with_children(rows).spacing(6).width(Length::Fill))
                    .into(),
            );
        }
        Container::new(
            Column::with_children(children)
                .spacing(8)
                .align_items(Align::Center)
                .width(Length::Fill),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x()
        .into()
    }
}

// ------------------------------------------------------------------- join

pub struct ServerJoinScreen {
    pub address: String,
    pub error: Option<String>,
    input: text_input::State,
    join_button: button::State,
    back_button: button::State,
}

impl ServerJoinScreen {
    pub fn new(default_address: String) -> Self {
        Self {
            address: default_address,
            error: None,
            input: Default::default(),
            join_button: Default::default(),
            back_button: Default::default(),
        }
    }

    pub fn view<'a>(
        &'a mut self,
        fonts: &'a IcedFonts,
        button_style: style::button::Style,
    ) -> Element<'a, Message> {
        let mut children: Vec<Element<'a, Message>> = vec![title(fonts, "Join Server")];
        children.push(back_row(&mut self.back_button, button_style));
        children.push(
            Text::new("Enter the address of the server you want to join.")
                .size(fonts.cyri.scale(18))
                .into(),
        );
        children.push(
            Container::new(
                TextInput::new(
                    &mut self.input,
                    "Server address",
                    &self.address,
                    Message::JoinAddress,
                )
                .size(fonts.cyri.scale(20))
                .on_submit(Message::JoinSubmit),
            )
            .width(Length::Units(520))
            .into(),
        );
        if let Some(error) = &self.error {
            children.push(Text::new(error.clone()).size(fonts.cyri.scale(16)).into());
        }
        children.push(small_button(
            &mut self.join_button,
            "Join",
            fonts.cyri.scale(22),
            button_style,
            Message::JoinSubmit,
        ));
        children.push(
            Text::new("Your saved account name is used. The server asks for a password only if it needs one.")
                .size(fonts.cyri.scale(15))
                .into(),
        );
        Container::new(
            Column::with_children(children)
                .spacing(10)
                .align_items(Align::Center)
                .width(Length::Fill),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x()
        .into()
    }
}

// ------------------------------------------------------------------- quit

pub struct QuitConfirmScreen {
    yes_button: button::State,
    no_button: button::State,
}

impl Default for QuitConfirmScreen {
    fn default() -> Self { Self::new() }
}

impl QuitConfirmScreen {
    pub fn new() -> Self {
        Self {
            yes_button: Default::default(),
            no_button: Default::default(),
        }
    }

    pub fn view<'a>(
        &'a mut self,
        fonts: &'a IcedFonts,
        button_style: style::button::Style,
    ) -> Element<'a, Message> {
        let children: Vec<Element<'a, Message>> = vec![
            title(fonts, "Quit Game"),
            Text::new("Are you sure you want to quit?")
                .size(fonts.cyri.scale(22))
                .into(),
            Row::with_children(vec![
                small_button(
                    &mut self.yes_button,
                    "Yes, quit",
                    fonts.cyri.scale(20),
                    button_style,
                    Message::Quit,
                ),
                small_button(
                    &mut self.no_button,
                    "Cancel",
                    fonts.cyri.scale(20),
                    button_style,
                    Message::BackToHome,
                ),
            ])
            .spacing(24)
            .align_items(Align::Center)
            .into(),
        ];
        Container::new(
            Column::with_children(children)
                .spacing(18)
                .align_items(Align::Center)
                .width(Length::Fill),
        )
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x()
        .center_y()
        .into()
    }
}

// ------------------------------------------------------ character creation

pub struct CharacterCreationScreen {
    pub draft: CharacterDraft,
    name_input: text_input::State,
    back_button: button::State,
    option_buttons: Vec<button::State>,
    prev_button: button::State,
    next_button: button::State,
    start_button: button::State,
    hardcore_button: button::State,
    female_button: button::State,
    male_button: button::State,
    minus_buttons: Vec<button::State>,
    plus_buttons: Vec<button::State>,
    scroll: scrollable::State,
}

impl Default for CharacterCreationScreen {
    fn default() -> Self { Self::new() }
}

impl CharacterCreationScreen {
    pub fn new() -> Self {
        Self {
            draft: CharacterDraft::new(),
            name_input: Default::default(),
            back_button: Default::default(),
            option_buttons: vec![Default::default(); 8],
            prev_button: Default::default(),
            next_button: Default::default(),
            start_button: Default::default(),
            hardcore_button: Default::default(),
            female_button: Default::default(),
            male_button: Default::default(),
            minus_buttons: vec![Default::default(); 8],
            plus_buttons: vec![Default::default(); 8],
            scroll: Default::default(),
        }
    }

    pub fn view<'a>(
        &'a mut self,
        fonts: &'a IcedFonts,
        button_style: style::button::Style,
        imgs: &Imgs,
    ) -> Element<'a, Message> {
        let step = self.draft.step;
        let mut children: Vec<Element<'a, Message>> = vec![title(fonts, "Create Character")];
        children.push(back_row(&mut self.back_button, button_style));
        children.push(
            Text::new(format!(
                "{}  (step {} of {})",
                step.title(),
                step.index() + 1,
                CreationStep::ALL.len()
            ))
            .size(fonts.cyri.scale(24))
            .into(),
        );

        match step {
            CreationStep::Race => {
                let races = all_races();
                let selected = self.draft.species_index;
                let buttons: Vec<Element<'a, Message>> = self
                    .option_buttons
                    .iter_mut()
                    .zip(races.iter())
                    .enumerate()
                    .map(|(i, (state, race))| {
                        let label = if selected == i {
                            format!("[{}]", race.name)
                        } else {
                            race.name.to_string()
                        };
                        small_button(
                            state,
                            label,
                            fonts.cyri.scale(18),
                            button_style,
                            Message::SubCharRace(i),
                        )
                    })
                    .collect();
                children.push(Row::with_children(buttons).spacing(8).into());
                let race = self.draft.race();
                let preview_id = match selected {
                    0 => imgs.portrait_human,
                    1 => imgs.portrait_orc,
                    2 => imgs.portrait_elf,
                    3 => imgs.portrait_dwarf,
                    4 => imgs.portrait_danari,
                    _ => imgs.portrait_draugr,
                };
                children.push(
                    Row::with_children(vec![
                        Container::new(IceImage::new(preview_id).width(Length::Units(110)))
                            .width(Length::Units(130))
                            .into(),
                        Container::new(
                            Text::new(format!("{}\n\n{}", race.name, race.description))
                                .size(fonts.cyri.scale(18))
                                .width(Length::Units(520)),
                        )
                        .into(),
                    ])
                    .spacing(16)
                    .align_items(Align::Center)
                    .into(),
                );
            }
            CreationStep::Class => {
                let selected = self.draft.class_index;
                let buttons: Vec<Element<'a, Message>> = self
                    .option_buttons
                    .iter_mut()
                    .zip(StarterClass::ALL.iter())
                    .enumerate()
                    .map(|(i, (state, class))| {
                        let label = if selected == i {
                            format!("[{}]", class.name())
                        } else {
                            class.name().to_string()
                        };
                        small_button(
                            state,
                            label,
                            fonts.cyri.scale(18),
                            button_style,
                            Message::SubCharClass(i),
                        )
                    })
                    .collect();
                children.push(Row::with_children(buttons).spacing(8).into());
                let class = self.draft.class();
                children.push(
                    Text::new(format!("{}\n\n{}", class.name(), class.description()))
                        .size(fonts.cyri.scale(18))
                        .into(),
                );
            }
            CreationStep::Body => {
                children.push(
                    Row::with_children(vec![
                        small_button(
                            &mut self.female_button,
                            "Female body",
                            fonts.cyri.scale(17),
                            button_style,
                            Message::SubCharBodyType(0),
                        ),
                        small_button(
                            &mut self.male_button,
                            "Male body",
                            fonts.cyri.scale(17),
                            button_style,
                            Message::SubCharBodyType(1),
                        ),
                    ])
                    .spacing(12)
                    .into(),
                );
                let sliders: [(&'static str, &'static str, u8); 8] = [
                    ("hair_style", "Hair style", self.draft.hair_style),
                    ("beard", "Beard", self.draft.beard),
                    ("eyes", "Eyes", self.draft.eyes),
                    ("accessory", "Accessory", self.draft.accessory),
                    ("hair_color", "Hair color", self.draft.hair_color),
                    ("skin", "Skin tone", self.draft.skin),
                    ("eye_color", "Eye color", self.draft.eye_color),
                    ("height_scale", "Height", self.draft.height_scale),
                ];
                let rows: Vec<Element<'a, Message>> = sliders
                    .iter()
                    .zip(self.minus_buttons.iter_mut())
                    .zip(self.plus_buttons.iter_mut())
                    .map(|(((key, label, value), minus), plus)| {
                        Row::with_children(vec![
                            Container::new(Text::new(*label).size(fonts.cyri.scale(17)))
                                .width(Length::Units(170))
                                .into(),
                            small_button(
                                minus,
                                "-",
                                fonts.cyri.scale(16),
                                button_style,
                                Message::SubCharSlide(key, -1),
                            ),
                            Container::new(Text::new(value.to_string()).size(fonts.cyri.scale(17)))
                                .width(Length::Units(52))
                                .center_x()
                                .into(),
                            small_button(
                                plus,
                                "+",
                                fonts.cyri.scale(16),
                                button_style,
                                Message::SubCharSlide(key, 1),
                            ),
                        ])
                        .spacing(8)
                        .align_items(Align::Center)
                        .into()
                    })
                    .collect();
                children.push(Column::with_children(rows).spacing(5).into());
            }
            CreationStep::Name => {
                children.push(
                    Container::new(
                        TextInput::new(
                            &mut self.name_input,
                            "Character name",
                            &self.draft.name,
                            Message::SubCharName,
                        )
                        .size(fonts.cyri.scale(22))
                        .padding(8)
                        .on_submit(Message::SubCharNext),
                    )
                    .width(Length::Units(420))
                    .into(),
                );
                children.push(
                    Text::new(format!(
                        "Name: {} / 20 characters",
                        self.draft.name.chars().count()
                    ))
                    .size(fonts.cyri.scale(15))
                    .into(),
                );
                children.push(small_button(
                    &mut self.hardcore_button,
                    if self.draft.hardcore {
                        "Hardcore mode: ON"
                    } else {
                        "Hardcore mode: OFF"
                    },
                    fonts.cyri.scale(17),
                    button_style,
                    Message::SubCharHardcore,
                ));
                if let Some(error) = &self.draft.error {
                    children.push(Text::new(error.clone()).size(fonts.cyri.scale(16)).into());
                }
            }
            CreationStep::Summary => {
                let lines: Vec<Element<'a, Message>> = self
                    .draft
                    .summary_lines()
                    .into_iter()
                    .map(|line| Text::new(line).size(fonts.cyri.scale(19)).into())
                    .collect();
                children.push(Column::with_children(lines).spacing(4).into());
                children.push(small_button(
                    &mut self.start_button,
                    "Start",
                    fonts.cyri.scale(24),
                    button_style,
                    Message::SubCharStart,
                ));
            }
        }

        let mut nav: Vec<Element<'a, Message>> = Vec::new();
        if step != CreationStep::Race {
            nav.push(small_button(
                &mut self.prev_button,
                "Previous",
                fonts.cyri.scale(18),
                button_style,
                Message::SubCharPrev,
            ));
        }
        if step != CreationStep::Summary {
            nav.push(small_button(
                &mut self.next_button,
                if step == CreationStep::Name { "Review" } else { "Next" },
                fonts.cyri.scale(18),
                button_style,
                Message::SubCharNext,
            ));
        }
        children.push(Row::with_children(nav).spacing(16).into());

        let form = Scrollable::new(&mut self.scroll)
            .spacing(8)
            .height(Length::Fill)
            .push(
                Column::with_children(children)
                    .spacing(10)
                    .align_items(Align::Center)
                    .width(Length::Fill),
            );
        Container::new(form)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x()
            .into()
    }
}
