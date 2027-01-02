use super::{FILL_FRAC_TWO, Imgs, Message, TEXT_COLOR};
use crate::{
    asset_packs::{
        self, DownloadGate, OPTIONAL_PACKS, PackManager, PackStatus, PackUsage, description,
        display_name, format_mb,
    },
    settings::Settings,
    ui::{
        fonts::IcedFonts as Fonts,
        ice::{
            Element,
            component::neat_button,
            style,
            widget::{
                BackgroundContainer, Padding,
                compound_graphic::{CompoundGraphic, Graphic},
            },
        },
    },
};
use i18n::Localization;
use iced::{
    Align, Column, Container, Length, Row, Scrollable, Space, Text, button, scrollable,
};
use vek::*;

/// Content packs screen: list optional packs, download with prompt and
/// progress, pause/cancel, resume, delete, Wi-Fi only switch and mobile data
/// warning.
#[derive(Default)]
pub struct Screen {
    back_button: button::State,
    refresh_button: button::State,
    wifi_button: button::State,
    action_buttons: Vec<button::State>,
    delete_yes: button::State,
    delete_no: button::State,
    download_yes: button::State,
    download_no: button::State,
    scroll: scrollable::State,

    pub pending_download: Option<String>,
    pub mobile_warning: bool,
    pub pending_delete: Option<String>,
    pub notice: Option<String>,
}

impl Screen {
    pub fn with_notice(notice: String) -> Self {
        Self {
            notice: Some(notice),
            ..Default::default()
        }
    }

    fn ensure_buttons(&mut self) {
        let action_count = OPTIONAL_PACKS.len() * 3;
        if self.action_buttons.len() != action_count {
            self.action_buttons = (0..action_count).map(|_| button::State::default()).collect();
        }
    }

    /// Called when the player taps Download: check the network gate first.
    pub fn request_download(&mut self, name: &str, _packs: &PackManager, settings: &Settings) {
        self.notice = None;
        self.pending_download = None;
        self.mobile_warning = false;
        let mobile = asset_packs::is_mobile_data_connection();
        match asset_packs::download_gate(settings.networking.wifi_only_packs, mobile) {
            DownloadGate::BlockedWifiOnly => {
                self.notice = Some(
                    "Wi-Fi only is on. Connect to Wi-Fi, or turn Wi-Fi only off on this screen."
                        .to_owned(),
                );
            },
            DownloadGate::WarnMobileData => {
                self.pending_download = Some(name.to_owned());
                self.mobile_warning = true;
            },
            DownloadGate::Allowed => {
                self.pending_download = Some(name.to_owned());
            },
        }
    }

    pub fn view<'a>(
        &'a mut self,
        fonts: &Fonts,
        imgs: &Imgs,
        i18n: &Localization,
        settings: &Settings,
        packs: &PackManager,
        button_style: style::button::Style,
    ) -> Element<'a, Message> {
        self.ensure_buttons();

        let title = Text::new("Content packs")
            .size(fonts.cyri.scale(30))
            .color(TEXT_COLOR);
        let back = Container::new(neat_button(
            &mut self.back_button,
            "Back",
            FILL_FRAC_TWO,
            button_style,
            Some(Message::Back),
        ))
        .width(Length::Units(150))
        .height(Length::Units(44));

        let mut header_children: Vec<Element<'a, Message>> = vec![
            Container::new(title).width(Length::Fill).into(),
            back.into(),
        ];
        if let Some(notice) = &self.notice {
            header_children.push(
                Text::new(notice.clone())
                    .size(fonts.cyri.scale(16))
                    .color(iced::Color::from_rgb8(0xff, 0xc0, 0x70))
                    .into(),
            );
        }
        let header = Row::with_children(header_children)
            .align_items(Align::Center)
            .width(Length::Fill);

        let used = format!(
            "Packs use {} in the app files folder.",
            format_mb(packs.used_bytes())
        );
        let used_text = Text::new(used).size(fonts.cyri.scale(16)).color(TEXT_COLOR);

        let wifi_label = if settings.networking.wifi_only_packs {
            "Wi-Fi only: On"
        } else {
            "Wi-Fi only: Off"
        };
        let wifi_row = Row::with_children(vec![
            Container::new(
                Text::new(wifi_label)
                    .size(fonts.cyri.scale(16))
                    .color(TEXT_COLOR),
            )
            .width(Length::Fill)
            .into(),
            Container::new(neat_button(
                &mut self.wifi_button,
                "Change",
                FILL_FRAC_TWO,
                button_style,
                Some(Message::PackToggleWifiOnly),
            ))
            .width(Length::Units(150))
            .height(Length::Units(40))
            .into(),
        ])
        .align_items(Align::Center)
        .width(Length::Fill);

        let mut items: Vec<Element<'a, Message>> = Vec::new();
        items.push(header.into());
        items.push(used_text.into());
        items.push(wifi_row.into());

        match packs.manifest_state() {
            asset_packs::ManifestState::NotLoaded | asset_packs::ManifestState::Loading => {
                items.push(
                    Text::new("Loading download list...")
                        .size(fonts.cyri.scale(16))
                        .color(TEXT_COLOR)
                        .into(),
                );
            },
            asset_packs::ManifestState::Error(message) => {
                let row = Row::with_children(vec![
                    Container::new(
                        Text::new(message)
                            .size(fonts.cyri.scale(16))
                            .color(iced::Color::from_rgb8(0xff, 0xc0, 0x70)),
                    )
                    .width(Length::Fill)
                    .into(),
                    Container::new(neat_button(
                        &mut self.refresh_button,
                        "Try again",
                        FILL_FRAC_TWO,
                        button_style,
                        Some(Message::PackRefresh),
                    ))
                    .width(Length::Units(150))
                    .height(Length::Units(40))
                    .into(),
                ])
                .align_items(Align::Center)
                .width(Length::Fill);
                items.push(row.into());
            },
            asset_packs::ManifestState::Loaded(_) => {},
        }

        if let Some(name) = self.pending_delete.clone() {
            let question = format!(
                "{} is in use. Delete it anyway?",
                display_name(&name)
            );
            let row = Row::with_children(vec![
                Container::new(
                    Text::new(question)
                        .size(fonts.cyri.scale(17))
                        .color(iced::Color::from_rgb8(0xff, 0xc0, 0x70)),
                )
                .width(Length::Fill)
                .into(),
                Container::new(neat_button(
                    &mut self.delete_yes,
                    "Delete anyway",
                    FILL_FRAC_TWO,
                    button_style,
                    Some(Message::PackDeleteConfirm),
                ))
                .width(Length::Units(160))
                .height(Length::Units(42))
                .into(),
                Space::new(Length::Units(8), Length::Units(0)).into(),
                Container::new(neat_button(
                    &mut self.delete_no,
                    "Keep",
                    FILL_FRAC_TWO,
                    button_style,
                    Some(Message::PackDeleteCancel),
                ))
                .width(Length::Units(100))
                .height(Length::Units(42))
                .into(),
            ])
            .align_items(Align::Center)
            .width(Length::Fill);
            items.push(row.into());
        }

        if let Some(name) = self.pending_download.clone() {
            let size = packs
                .pack_size(&name)
                .map(format_mb)
                .unwrap_or_else(|| "unknown size".to_owned());
            let prompt = if self.mobile_warning {
                format!(
                    "Mobile data warning: download {} ({}) using mobile data?",
                    display_name(&name),
                    size
                )
            } else {
                format!("Download {} ({})?", display_name(&name), size)
            };
            let row = Row::with_children(vec![
                Container::new(
                    Text::new(prompt)
                        .size(fonts.cyri.scale(17))
                        .color(iced::Color::from_rgb8(0xff, 0xc0, 0x70)),
                )
                .width(Length::Fill)
                .into(),
                Container::new(neat_button(
                    &mut self.download_yes,
                    "Download",
                    FILL_FRAC_TWO,
                    button_style,
                    Some(Message::PackConfirmDownload),
                ))
                .width(Length::Units(150))
                .height(Length::Units(42))
                .into(),
                Space::new(Length::Units(8), Length::Units(0)).into(),
                Container::new(neat_button(
                    &mut self.download_no,
                    "Cancel",
                    FILL_FRAC_TWO,
                    button_style,
                    Some(Message::PackCancelPrompt),
                ))
                .width(Length::Units(110))
                .height(Length::Units(42))
                .into(),
            ])
            .align_items(Align::Center)
            .width(Length::Fill);
            items.push(row.into());
        }

        for (name, buttons) in OPTIONAL_PACKS
            .iter()
            .zip(self.action_buttons.chunks_mut(3))
        {
            let size_text = match packs.pack_size(name) {
                Some(size) => format_mb(size),
                None => "size unknown".to_owned(),
            };
            let status = packs.status(name);
            let entry_ready = packs.entry(name).is_some();

            let title = format!("{}  ({})", display_name(name), size_text);
            let mut row_children: Vec<Element<'a, Message>> = vec![
                Container::new(
                    Column::with_children(vec![
                        Text::new(title)
                            .size(fonts.cyri.scale(19))
                            .color(TEXT_COLOR)
                            .into(),
                        Text::new(description(name))
                            .size(fonts.cyri.scale(14))
                            .color(TEXT_COLOR)
                            .into(),
                    ])
                    .spacing(2)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .into(),
            ];

            let mut status_text: Option<String> = None;
            let mut progress: Option<f32> = None;
            let (first, rest) = buttons.split_at_mut(1);
            let (second, third) = rest.split_at_mut(1);
            let b0 = &mut first[0];
            let b1 = &mut second[0];
            let b2 = &mut third[0];

            match status.clone() {
                PackStatus::NotInstalled => {
                    let message = if entry_ready {
                        Some(Message::PackDownload((*name).to_owned()))
                    } else {
                        None
                    };
                    row_children.push(
                        Container::new(neat_button(
                            b0,
                            "Download",
                            FILL_FRAC_TWO,
                            button_style,
                            message,
                        ))
                        .width(Length::Units(130))
                        .height(Length::Units(42))
                        .into(),
                    );
                },
                PackStatus::Downloading { downloaded, total } => {
                    let fraction = status.progress_fraction();
                    status_text = Some(format!(
                        "{:.0}%  ({} / {})",
                        fraction * 100.0,
                        format_mb(downloaded),
                        format_mb(total)
                    ));
                    progress = Some(fraction);
                    row_children.push(
                        Container::new(neat_button(
                            b1,
                            "Pause",
                            FILL_FRAC_TWO,
                            button_style,
                            Some(Message::PackPause((*name).to_owned())),
                        ))
                        .width(Length::Units(100))
                        .height(Length::Units(42))
                        .into(),
                    );
                    row_children.push(
                        Container::new(neat_button(
                            b2,
                            "Cancel",
                            FILL_FRAC_TWO,
                            button_style,
                            Some(Message::PackCancel((*name).to_owned())),
                        ))
                        .width(Length::Units(100))
                        .height(Length::Units(42))
                        .into(),
                    );
                },
                PackStatus::Paused { downloaded, total } => {
                    status_text = Some(format!(
                        "Paused at {} of {}",
                        format_mb(downloaded),
                        format_mb(total)
                    ));
                    row_children.push(
                        Container::new(neat_button(
                            b0,
                            "Resume",
                            FILL_FRAC_TWO,
                            button_style,
                            Some(Message::PackResume((*name).to_owned())),
                        ))
                        .width(Length::Units(100))
                        .height(Length::Units(42))
                        .into(),
                    );
                    row_children.push(
                        Container::new(neat_button(
                            b2,
                            "Cancel",
                            FILL_FRAC_TWO,
                            button_style,
                            Some(Message::PackCancel((*name).to_owned())),
                        ))
                        .width(Length::Units(100))
                        .height(Length::Units(42))
                        .into(),
                    );
                },
                PackStatus::Installing => {
                    status_text = Some("Installing...".to_owned());
                },
                PackStatus::Installed => {
                    status_text = Some("Installed".to_owned());
                    row_children.push(
                        Container::new(neat_button(
                            b1,
                            "Delete",
                            FILL_FRAC_TWO,
                            button_style,
                            Some(Message::PackDelete((*name).to_owned())),
                        ))
                        .width(Length::Units(110))
                        .height(Length::Units(42))
                        .into(),
                    );
                },
                PackStatus::Failed {
                    message,
                    downloaded,
                    total,
                } => {
                    status_text = Some(format!(
                        "{}  ({} / {})",
                        message,
                        format_mb(downloaded),
                        format_mb(total)
                    ));
                    row_children.push(
                        Container::new(neat_button(
                            b0,
                            "Retry",
                            FILL_FRAC_TWO,
                            button_style,
                            Some(Message::PackResume((*name).to_owned())),
                        ))
                        .width(Length::Units(100))
                        .height(Length::Units(42))
                        .into(),
                    );
                    row_children.push(
                        Container::new(neat_button(
                            b2,
                            "Cancel",
                            FILL_FRAC_TWO,
                            button_style,
                            Some(Message::PackCancel((*name).to_owned())),
                        ))
                        .width(Length::Units(100))
                        .height(Length::Units(42))
                        .into(),
                    );
                },
            }

            let row = Row::with_children(row_children)
                .align_items(Align::Center)
                .width(Length::Fill)
                .spacing(6);
            items.push(row.into());
            if let Some(text) = status_text {
                let color = if matches!(status, PackStatus::Failed { .. }) {
                    iced::Color::from_rgb8(0xff, 0x90, 0x70)
                } else {
                    TEXT_COLOR
                };
                items.push(
                    Text::new(text)
                        .size(fonts.cyri.scale(15))
                        .color(color)
                        .into(),
                );
            }
            if let Some(fraction) = progress {
                items.push(progress_bar(fraction));
            }
            items.push(Space::new(Length::Fill, Length::Units(6)).into());
        }

        // Keep the i18n guard alive for the screen's lifetime.
        let _ = i18n;
        let _ = imgs;

        let list = Scrollable::new(&mut self.scroll)
            .spacing(8)
            .height(Length::Fill)
            .width(Length::Fill)
            .push(Column::with_children(items).width(Length::Fill));

        let panel = BackgroundContainer::new(
            CompoundGraphic::from_graphics(vec![
                Graphic::rect(Rgba::new(0, 0, 0, 220), [400, 300], [0, 0]),
            ])
            .height(Length::Fill),
            Container::new(list)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(12),
        )
        .max_width(760)
        .padding(Padding::new().horizontal(18).vertical(14));

        Container::new(panel)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x()
            .center_y()
            .padding(8)
            .into()
    }
}

fn progress_bar<'a>(fraction: f32) -> Element<'a, Message> {
    let filled = ((fraction.clamp(0.0, 1.0) * 100.0).round() as u16).clamp(1, 100);
    let rest = 100u16.saturating_sub(filled).max(1);
    let fill = Container::new(Space::new(Length::Fill, Length::Units(12)))
        .width(Length::FillPortion(filled))
        .height(Length::Units(12))
        .style(style::container::Style::color(Rgba::new(120, 200, 120, 255)));
    let background = Container::new(Space::new(Length::Fill, Length::Units(12)))
        .width(Length::FillPortion(rest))
        .height(Length::Units(12))
        .style(style::container::Style::color(Rgba::new(80, 70, 60, 220)));
    Row::with_children(vec![fill.into(), background.into()])
        .width(Length::Fill)
        .height(Length::Units(12))
        .into()
}

/// Usage flags for the delete check, from current settings.
pub fn usage_from_settings(settings: &Settings) -> PackUsage {
    PackUsage {
        music_enabled: settings.audio.output.is_enabled()
            && settings.audio.music_volume.get_checked() > 0.0,
        non_english_language: settings.language.selected_language != i18n::REFERENCE_LANG,
        in_world: false,
    }
}

