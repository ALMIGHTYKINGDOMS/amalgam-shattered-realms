//! The single social page: friends, party, requests, blocked/ignored lists,
//! invite code and voice options.
//!
//! The page uses the dark ink background with amber and teal accents shared
//! with the other new pages (`assets/voxygen/background/pages/social.png`).
//! It works with mouse, keyboard (TextEdit fields, Esc/Social key) and
//! controller (`MenuInput`), see [`PageModel`].
//!
//! Phone pass note: the current layout constants (`MIN_PAGE_WIDTH`,
//! `MIN_PAGE_HEIGHT`) fit 1280x720. A later phone pass must reflow the two
//! columns into one column to fit `PHONE_WIDTH` x `PHONE_HEIGHT` (360x640).

use super::{TEXT_COLOR, img_ids::Imgs};
use crate::{GlobalState, ui::fonts::Fonts, window::MenuInput};
use client::Client;
use common::social::{MAX_NAME_CHARS, SocialClientMsg};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, UiCell, Widget, WidgetCommon, color,
    widget::{self, Button, Image, Rectangle, Text, TextEdit},
    widget_ids,
};
use i18n::Localization;
use uuid::Uuid;

/// Dark ink page background.
pub const INK: [f32; 4] = [0.03, 0.07, 0.11, 1.0];
/// Amber accent used for headers and highlights.
pub const AMBER: [f32; 4] = [0.95, 0.74, 0.41, 1.0];
/// Teal accent used for online state, health and speaking.
pub const TEAL: [f32; 4] = [0.18, 0.85, 0.78, 1.0];
/// Bone text colour.
pub const BONE: [f32; 4] = [0.96, 0.94, 0.89, 1.0];
/// Dim bone colour for secondary text.
pub const BONE_DIM: [f32; 4] = [0.68, 0.67, 0.62, 1.0];
/// Red used for low health and destructive actions.
pub const DANGER: [f32; 4] = [0.92, 0.32, 0.28, 1.0];

/// Smallest window size the two-column layout fits without overlap.
pub const MIN_PAGE_WIDTH: f64 = 960.0;
pub const MIN_PAGE_HEIGHT: f64 = 640.0;
/// Phone pass target; the page must later fit this size in one column.
pub const PHONE_WIDTH: f64 = 360.0;
pub const PHONE_HEIGHT: f64 = 640.0;

pub const MAX_FRIEND_ROWS: usize = 7;
pub const MAX_REQUEST_ROWS: usize = 4;
pub const MAX_BLOCKED_ROWS: usize = 3;
pub const MAX_MEMBER_ROWS: usize = 8;
pub const MAX_PLAYER_ROWS: usize = 5;

/// True when the two-column social page fits the given window size.
pub fn page_fits(width: f64, height: f64) -> bool {
    width.is_finite() && height.is_finite() && width >= MIN_PAGE_WIDTH && height >= MIN_PAGE_HEIGHT
}

/// Shorten a string to at most `max` characters, ending in `~` when cut.
pub fn truncate_chars(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('~');
        out
    }
}

/// Health bar colour for a health percentage in 0.0..=1.0.
pub fn health_color(pct: f32) -> [f32; 4] {
    let p = if pct.is_finite() {
        pct.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if p > 0.6 {
        TEAL
    } else if p > 0.3 {
        AMBER
    } else {
        DANGER
    }
}

/// Keep only ASCII letters/digits, upper-cased, at most 8 characters.
pub fn filter_code_input(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .take(8)
        .collect()
}

/// Keep printable name characters (no controls, no command prefix) up to the
/// server name length limit.
pub fn filter_name_input(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\')
        .take(MAX_NAME_CHARS)
        .collect::<String>()
        .trim_start()
        .to_string()
}

/// Sections of the social page, in controller left/right order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Friends,
    Party,
    Requests,
    Blocked,
    Players,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Self::Friends,
        Self::Party,
        Self::Requests,
        Self::Blocked,
        Self::Players,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Friends => 0,
            Self::Party => 1,
            Self::Requests => 2,
            Self::Blocked => 3,
            Self::Players => 4,
        }
    }

    pub fn next(self) -> Self { Self::ALL[(self.index() + 1) % Self::ALL.len()] }

    pub fn prev(self) -> Self { Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()] }

    pub fn title(self) -> &'static str {
        match self {
            Self::Friends => "FRIENDS",
            Self::Party => "PARTY",
            Self::Requests => "REQUESTS",
            Self::Blocked => "BLOCKED / IGNORED",
            Self::Players => "ONLINE PLAYERS",
        }
    }
}

/// Result of one controller/keyboard menu input on the social page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuOutcome {
    None,
    /// Primary action on the selected entry of a section.
    Activate(Section, usize),
    Close,
}

/// Keyboard/controller cursor over the social page sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageModel {
    pub section: Section,
    pub selected: usize,
}

impl Default for PageModel {
    fn default() -> Self { Self::new() }
}

impl PageModel {
    pub fn new() -> Self {
        Self {
            section: Section::Friends,
            selected: 0,
        }
    }

    /// Apply one menu input. `counts` holds the number of actions in each
    /// section in [`Section::ALL`] order.
    pub fn apply(&mut self, input: MenuInput, counts: [usize; 5]) -> MenuOutcome {
        match input {
            MenuInput::Left => {
                self.section = self.section.prev();
                self.selected = 0;
            },
            MenuInput::Right => {
                self.section = self.section.next();
                self.selected = 0;
            },
            MenuInput::Up => self.selected = self.selected.saturating_sub(1),
            MenuInput::Down => {
                let cur = counts[self.section.index()];
                if cur > 0 {
                    self.selected = (self.selected + 1).min(cur - 1);
                }
            },
            MenuInput::Apply => {
                let cur = counts[self.section.index()];
                if cur > 0 {
                    return MenuOutcome::Activate(self.section, self.selected.min(cur - 1));
                }
                return MenuOutcome::None;
            },
            MenuInput::Back => return MenuOutcome::Close,
            _ => {},
        }
        let cur = counts[self.section.index()];
        self.selected = if cur == 0 {
            0
        } else {
            self.selected.min(cur - 1)
        };
        MenuOutcome::None
    }
}

/// Local voice settings actions handled by the HUD.
#[derive(Clone, Debug, PartialEq)]
pub enum VoiceAction {
    ToggleVoiceEnabled,
    ToggleTarget,
    ToggleMuteAll,
    ToggleMuted(String),
    VolumeDown(String),
    VolumeUp(String),
}

pub enum Event {
    Close,
    Focus(widget::Id),
    Request(SocialClientMsg),
    Voice(VoiceAction),
}

widget_ids! {
    struct Ids {
        bg, page_bg, header_bar,
        title, subheader, close_btn,
        left_panel, right_panel,
        friends_header, friend_rows[], friends_empty,
        add_label, add_type_btn, add_input_bg, add_input, add_send_btn,
        friend_action_btns[],
        requests_header, request_rows[], request_empty, request_action_btns[],
        blocked_header, blocked_rows[], blocked_empty, blocked_action_btns[],
        party_header, member_rows[], member_names[], member_bar_bg[], member_bar_fill[],
        no_party_text, no_party_text2,
        member_action_btns[],
        quest_text, invite_text, invite_action_btns[],
        join_label, join_type_btn, join_input_bg, join_input, join_btn,
        players_header, player_rows[], players_empty, player_action_btns[],
        voice_header, voice_btns[],
        hint,
    }
}

#[derive(WidgetCommon)]
pub struct SocialPage<'a> {
    pub client: &'a Client,
    pub imgs: &'a Imgs,
    pub fonts: &'a Fonts,
    pub localized_strings: &'a Localization,
    pub global_state: &'a GlobalState,
    pub menu_events: &'a [MenuInput],
    /// Lower-case names of players currently speaking.
    pub speaking: &'a [String],
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> SocialPage<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        client: &'a Client,
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        localized_strings: &'a Localization,
        global_state: &'a GlobalState,
        menu_events: &'a [MenuInput],
        speaking: &'a [String],
    ) -> Self {
        Self {
            client,
            imgs,
            fonts,
            localized_strings,
            global_state,
            menu_events,
            speaking,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
    invite_code: String,
    add_friend: String,
    selected_friend: Option<Uuid>,
    selected_request: Option<(Uuid, RequestKind)>,
    selected_blocked: Option<(Uuid, BlockKind)>,
    selected_member: Option<Uuid>,
    selected_player: Option<Uuid>,
    nav: PageModel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequestKind {
    Incoming,
    Outgoing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlockKind {
    Blocked,
    Ignored,
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    ui: &mut UiCell,
    id: widget::Id,
    parent: widget::Id,
    fonts: &Fonts,
    x: f64,
    y: f64,
    s: &str,
    size: u32,
    color: Color,
) {
    Text::new(s)
        .top_left_with_margins_on(parent, y, x)
        .font_id(fonts.cyri.conrod_id)
        .font_size(fonts.cyri.scale(size))
        .color(color)
        .set(id, ui);
}

#[allow(clippy::too_many_arguments)]
fn menu_button(
    ui: &mut UiCell,
    id: widget::Id,
    parent: widget::Id,
    imgs: &Imgs,
    fonts: &Fonts,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    label: &str,
    enabled: bool,
    selected: bool,
    label_color: Color,
) -> bool {
    if enabled {
        Button::image(if selected {
            imgs.selection
        } else {
            imgs.nothing
        })
        .top_left_with_margins_on(parent, y, x)
        .w_h(w, h)
        .hover_image(imgs.selection_hover)
        .press_image(imgs.selection_press)
        .label(label)
        .label_font_size(fonts.cyri.scale(12))
        .label_font_id(fonts.cyri.conrod_id)
        .label_color(label_color)
        .set(id, ui)
        .was_clicked()
    } else {
        Button::image(imgs.nothing)
            .top_left_with_margins_on(parent, y, x)
            .w_h(w, h)
            .label(label)
            .label_font_size(fonts.cyri.scale(12))
            .label_font_id(fonts.cyri.conrod_id)
            .label_color(Color::Rgba(0.55, 0.55, 0.55, 0.6))
            .set(id, ui);
        false
    }
}

#[allow(clippy::too_many_arguments)]
fn text_field(
    ui: &mut UiCell,
    bg_id: widget::Id,
    id: widget::Id,
    parent: widget::Id,
    fonts: &Fonts,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    value: &str,
) -> Option<String> {
    Rectangle::fill([w, h])
        .rgba(0.01, 0.03, 0.05, 0.92)
        .top_left_with_margins_on(parent, y, x)
        .set(bg_id, ui);
    TextEdit::new(value)
        .top_left_with_margins_on(bg_id, 4.0, 6.0)
        .w_h((w - 12.0).max(10.0), (h - 6.0).max(10.0))
        .font_id(fonts.cyri.conrod_id)
        .font_size(fonts.cyri.scale(12))
        .color(TEXT_COLOR)
        .set(id, ui)
}

impl State {
    fn new(id_gen: widget::id::Generator) -> Self {
        Self {
            ids: Ids::new(id_gen),
            invite_code: String::new(),
            add_friend: String::new(),
            selected_friend: None,
            selected_request: None,
            selected_blocked: None,
            selected_member: None,
            selected_player: None,
            nav: PageModel::new(),
        }
    }
}

impl<'a> Widget for SocialPage<'a> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State { State::new(id_gen) }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();

        let snapshot = self
            .client
            .social_snapshot()
            .cloned()
            .or_else(|| self.global_state.profile.social.clone());

        // Make sure all widget id arrays exist with their fixed maximum sizes.
        macro_rules! ensure_ids {
            ($($field:ident => $n:expr),* $(,)?) => {
                if $(state.ids.$field.len() < $n)||* {
                    state.update(|s| {
                        $(
                            if s.ids.$field.len() < $n {
                                s.ids.$field.resize($n, &mut ui.widget_id_generator());
                            }
                        )*
                    });
                }
            };
        }
        ensure_ids! {
            friend_rows => MAX_FRIEND_ROWS,
            friend_action_btns => 6,
            request_rows => MAX_REQUEST_ROWS,
            request_action_btns => 3,
            blocked_rows => MAX_BLOCKED_ROWS,
            blocked_action_btns => 2,
            member_rows => MAX_MEMBER_ROWS,
            member_names => MAX_MEMBER_ROWS,
            member_bar_bg => MAX_MEMBER_ROWS,
            member_bar_fill => MAX_MEMBER_ROWS,
            member_action_btns => 3,
            invite_action_btns => 2,
            player_rows => MAX_PLAYER_ROWS,
            player_action_btns => 4,
            voice_btns => 5,
        }

        // Page frame.
        let win_w = ui.win_w.max(1.0);
        let win_h = ui.win_h.max(1.0);
        let page_w = (win_w - 48.0).clamp(320.0, 1232.0);
        let page_h = (win_h - 48.0).clamp(240.0, 672.0);
        Rectangle::fill([page_w, page_h])
            .rgba(INK[0], INK[1], INK[2], 0.97)
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Image::new(self.imgs.page_bg_social)
            .wh_of(state.ids.bg)
            .middle_of(state.ids.bg)
            .color(Some(Color::Rgba(1.0, 1.0, 1.0, 0.72)))
            .set(state.ids.page_bg, ui);
        Rectangle::fill([page_w, 42.0])
            .rgba(AMBER[0] * 0.35, AMBER[1] * 0.35, AMBER[2] * 0.35, 0.65)
            .top_left_with_margins_on(state.ids.bg, 0.0, 0.0)
            .depth(0.1)
            .set(state.ids.header_bar, ui);

        let title = self.localized_strings.get_msg("hud-social");
        draw_text(
            ui,
            state.ids.title,
            state.ids.bg,
            self.fonts,
            18.0,
            7.0,
            &title,
            24,
            Color::Rgba(AMBER[0], AMBER[1], AMBER[2], 1.0),
        );

        let Some(snapshot) = snapshot else {
            draw_text(
                ui,
                state.ids.subheader,
                state.ids.bg,
                self.fonts,
                120.0,
                16.0,
                "Waiting for server social data...",
                13,
                Color::Rgba(BONE_DIM[0], BONE_DIM[1], BONE_DIM[2], 1.0),
            );
            if menu_button(
                ui,
                state.ids.close_btn,
                state.ids.bg,
                self.imgs,
                self.fonts,
                page_w - 108.0,
                8.0,
                98.0,
                26.0,
                "Close",
                true,
                false,
                TEXT_COLOR,
            ) {
                events.push(Event::Close);
            }
            return events;
        };

        let subtitle = format!(
            "{}  |  {}  /  {}",
            truncate_chars(&snapshot.self_name, 20),
            truncate_chars(&snapshot.server, 24),
            truncate_chars(&snapshot.world, 24),
        );
        draw_text(
            ui,
            state.ids.subheader,
            state.ids.bg,
            self.fonts,
            128.0,
            15.0,
            &subtitle,
            13,
            Color::Rgba(BONE_DIM[0], BONE_DIM[1], BONE_DIM[2], 1.0),
        );
        if menu_button(
            ui,
            state.ids.close_btn,
            state.ids.bg,
            self.imgs,
            self.fonts,
            page_w - 108.0,
            8.0,
            98.0,
            26.0,
            "Close [Esc]",
            true,
            false,
            Color::Rgba(AMBER[0], AMBER[1], AMBER[2], 1.0),
        ) {
            events.push(Event::Close);
        }

        // Two columns.
        let col_w = ((page_w - 36.0) / 2.0).max(220.0);
        let col_h = (page_h - 58.0).max(200.0);
        Rectangle::fill([col_w, col_h])
            .rgba(0.02, 0.04, 0.07, 0.62)
            .top_left_with_margins_on(state.ids.bg, 46.0, 12.0)
            .depth(0.2)
            .set(state.ids.left_panel, ui);
        Rectangle::fill([col_w, col_h])
            .rgba(0.02, 0.04, 0.07, 0.62)
            .top_left_with_margins_on(state.ids.bg, 46.0, 24.0 + col_w)
            .depth(0.2)
            .set(state.ids.right_panel, ui);
        let lw = col_w - 16.0;

        let voice = &self.global_state.settings.voice;
        let self_uuid = snapshot.self_uuid;
        let speaking_lower: Vec<String> = self.speaking.to_vec();

        let is_selected = |sec: Section, i: usize, nav: PageModel| -> bool {
            nav.section == sec && nav.selected == i
        };

        // ================= LEFT COLUMN =================

        // --- Friends ---
        let friends_header = format!("FRIENDS ({})", snapshot.friends.len());
        draw_text(
            ui,
            state.ids.friends_header,
            state.ids.left_panel,
            self.fonts,
            8.0,
            6.0,
            &friends_header,
            14,
            Color::Rgba(AMBER[0], AMBER[1], AMBER[2], 1.0),
        );
        let shown_friends = &snapshot.friends[..snapshot.friends.len().min(MAX_FRIEND_ROWS)];
        if shown_friends.is_empty() {
            draw_text(
                ui,
                state.ids.friends_empty,
                state.ids.left_panel,
                self.fonts,
                8.0,
                28.0,
                "No friends yet. Send a request below.",
                12,
                Color::Rgba(BONE_DIM[0], BONE_DIM[1], BONE_DIM[2], 1.0),
            );
        }
        for (i, friend) in shown_friends.iter().enumerate() {
            let speaking = speaking_lower.contains(&friend.name.to_lowercase());
            let muted = voice.is_player_muted(&friend.name);
            let mut label = format!(
                "{} {}  {}",
                if speaking { "~" } else { "-" },
                truncate_chars(&friend.name, 16),
                truncate_chars(&friend.status.label(), 30),
            );
            if muted {
                label.push_str(" [muted]");
            }
            let selected = is_selected(Section::Friends, i, state.nav)
                || state.selected_friend == Some(friend.uuid);
            let label_color = if speaking || friend.status.is_online() {
                Color::Rgba(TEAL[0], TEAL[1], TEAL[2], 1.0)
            } else {
                Color::Rgba(BONE_DIM[0], BONE_DIM[1], BONE_DIM[2], 1.0)
            };
            if menu_button(
                ui,
                state.ids.friend_rows[i],
                state.ids.left_panel,
                self.imgs,
                self.fonts,
                8.0,
                28.0 + i as f64 * 22.0,
                lw,
                22.0,
                &label,
                true,
                selected,
                label_color,
            ) {
                state.update(|s| {
                    s.selected_friend = Some(friend.uuid);
                    s.nav.section = Section::Friends;
                    s.nav.selected = i;
                });
            }
        }

        // Add friend row.
        let add_y = 28.0 + MAX_FRIEND_ROWS as f64 * 22.0 + 6.0;
        draw_text(
            ui,
            state.ids.add_label,
            state.ids.left_panel,
            self.fonts,
            8.0,
            add_y + 5.0,
            "Add friend",
            12,
            Color::Rgba(BONE[0], BONE[1], BONE[2], 1.0),
        );
        if menu_button(
            ui,
            state.ids.add_type_btn,
            state.ids.left_panel,
            self.imgs,
            self.fonts,
            74.0,
            add_y,
            44.0,
            24.0,
            "Type",
            true,
            false,
            TEXT_COLOR,
        ) {
            events.push(Event::Focus(state.ids.add_input));
        }
        let add_val = state.add_friend.clone();
        let field_w = (lw - 128.0 - 72.0).max(60.0);
        if let Some(new) = text_field(
            ui,
            state.ids.add_input_bg,
            state.ids.add_input,
            state.ids.left_panel,
            self.fonts,
            122.0,
            add_y,
            field_w,
            24.0,
            &add_val,
        ) {
            state.update(|s| s.add_friend = filter_name_input(&new));
        }
        let add_name = state.add_friend.trim().to_string();
        if menu_button(
            ui,
            state.ids.add_send_btn,
            state.ids.left_panel,
            self.imgs,
            self.fonts,
            lw - 66.0,
            add_y,
            62.0,
            24.0,
            "Send",
            !add_name.is_empty(),
            false,
            TEXT_COLOR,
        ) {
            events.push(Event::Request(SocialClientMsg::SendFriendRequest {
                name: add_name,
            }));
            state.update(|s| s.add_friend.clear());
        }

        // Friend actions.
        let fa_y = add_y + 32.0;
        let fa_w = (lw - 5.0 * 4.0) / 6.0;
        let selected_friend = state
            .selected_friend
            .filter(|u| snapshot.friend(*u).is_some());
        let fa_labels = ["Invite", "Join", "Remove", "Block", "Ignore", "Report"];
        for (i, label) in fa_labels.iter().enumerate() {
            let clicked = menu_button(
                ui,
                state.ids.friend_action_btns[i],
                state.ids.left_panel,
                self.imgs,
                self.fonts,
                8.0 + i as f64 * (fa_w + 4.0),
                fa_y,
                fa_w,
                24.0,
                label,
                selected_friend.is_some(),
                false,
                TEXT_COLOR,
            );
            if clicked && let Some(uuid) = selected_friend {
                match i {
                    0 => events.push(Event::Request(SocialClientMsg::PartyInvite { uuid })),
                    1 => events.push(Event::Request(SocialClientMsg::JoinFriend { uuid })),
                    2 => {
                        events.push(Event::Request(SocialClientMsg::RemoveFriend { uuid }));
                        state.update(|s| s.selected_friend = None);
                    },
                    3 => {
                        events.push(Event::Request(SocialClientMsg::Block { uuid }));
                        state.update(|s| s.selected_friend = None);
                    },
                    4 => {
                        events.push(Event::Request(SocialClientMsg::Ignore { uuid }));
                        state.update(|s| s.selected_friend = None);
                    },
                    5 => events.push(Event::Request(SocialClientMsg::Report {
                        uuid,
                        reason: "reported from social page".to_string(),
                    })),
                    _ => {},
                }
            }
        }

        // --- Requests ---
        let rq_header_y = fa_y + 32.0;
        let rq_header = format!(
            "REQUESTS  (in {} / out {})",
            snapshot.incoming_requests.len(),
            snapshot.outgoing_requests.len(),
        );
        draw_text(
            ui,
            state.ids.requests_header,
            state.ids.left_panel,
            self.fonts,
            8.0,
            rq_header_y,
            &rq_header,
            14,
            Color::Rgba(AMBER[0], AMBER[1], AMBER[2], 1.0),
        );
        let total_requests = snapshot.incoming_requests.len() + snapshot.outgoing_requests.len();
        let shown_requests = total_requests.min(MAX_REQUEST_ROWS);
        if shown_requests == 0 {
            draw_text(
                ui,
                state.ids.request_empty,
                state.ids.left_panel,
                self.fonts,
                8.0,
                rq_header_y + 22.0,
                "No pending requests.",
                12,
                Color::Rgba(BONE_DIM[0], BONE_DIM[1], BONE_DIM[2], 1.0),
            );
        }
        for i in 0..shown_requests {
            let mut entries: Vec<(String, Uuid, RequestKind)> = Vec::new();
            for (j, p) in snapshot.incoming_requests.iter().enumerate() {
                entries.push((
                    format!("+ {}  (incoming)", truncate_chars(&p.name, 16)),
                    p.uuid,
                    RequestKind::Incoming,
                ));
                if j + 1 > MAX_REQUEST_ROWS {
                    break;
                }
            }
            for p in &snapshot.outgoing_requests {
                entries.push((
                    format!("> {}  (sent)", truncate_chars(&p.name, 16)),
                    p.uuid,
                    RequestKind::Outgoing,
                ));
            }
            entries.truncate(MAX_REQUEST_ROWS);
            let (label, uuid, kind) = &entries[i];
            let selected = is_selected(Section::Requests, i, state.nav)
                || state.selected_request == Some((*uuid, *kind));
            if menu_button(
                ui,
                state.ids.request_rows[i],
                state.ids.left_panel,
                self.imgs,
                self.fonts,
                8.0,
                rq_header_y + 22.0 + i as f64 * 22.0,
                lw,
                22.0,
                label,
                true,
                selected,
                TEXT_COLOR,
            ) {
                state.update(|s| {
                    s.selected_request = Some((*uuid, *kind));
                    s.nav.section = Section::Requests;
                    s.nav.selected = i;
                });
            }
        }
        let rqa_y = rq_header_y + 22.0 + MAX_REQUEST_ROWS as f64 * 22.0 + 4.0;
        let selected_request = state.selected_request;
        let rqa_w = (lw - 8.0) / 3.0;
        let rqa_labels = ["Accept", "Decline", "Cancel"];
        for (i, label) in rqa_labels.iter().enumerate() {
            let enabled = match (i, selected_request) {
                (0 | 1, Some((_, RequestKind::Incoming))) => true,
                (2, Some((_, RequestKind::Outgoing))) => true,
                _ => false,
            };
            if menu_button(
                ui,
                state.ids.request_action_btns[i],
                state.ids.left_panel,
                self.imgs,
                self.fonts,
                8.0 + i as f64 * (rqa_w + 4.0),
                rqa_y,
                rqa_w,
                24.0,
                label,
                enabled,
                false,
                TEXT_COLOR,
            ) && let Some((uuid, _)) = selected_request
            {
                match i {
                    0 => events.push(Event::Request(SocialClientMsg::AcceptFriend { uuid })),
                    1 | 2 => events.push(Event::Request(SocialClientMsg::DeclineFriend { uuid })),
                    _ => {},
                }
                state.update(|s| s.selected_request = None);
            }
        }

        // --- Blocked / ignored ---
        let bk_header_y = rqa_y + 32.0;
        let bk_header = format!(
            "BLOCKED / IGNORED  ({} / {})",
            snapshot.blocked.len(),
            snapshot.ignored.len(),
        );
        draw_text(
            ui,
            state.ids.blocked_header,
            state.ids.left_panel,
            self.fonts,
            8.0,
            bk_header_y,
            &bk_header,
            14,
            Color::Rgba(AMBER[0], AMBER[1], AMBER[2], 1.0),
        );
        let mut blocked_entries: Vec<(String, Uuid, BlockKind)> = Vec::new();
        for p in &snapshot.blocked {
            blocked_entries.push((
                format!("Blocked: {}", truncate_chars(&p.name, 20)),
                p.uuid,
                BlockKind::Blocked,
            ));
        }
        for p in &snapshot.ignored {
            blocked_entries.push((
                format!("Ignored: {}", truncate_chars(&p.name, 20)),
                p.uuid,
                BlockKind::Ignored,
            ));
        }
        let shown_blocked = blocked_entries.len().min(MAX_BLOCKED_ROWS);
        if shown_blocked == 0 {
            draw_text(
                ui,
                state.ids.blocked_empty,
                state.ids.left_panel,
                self.fonts,
                8.0,
                bk_header_y + 22.0,
                "Nobody blocked or ignored.",
                12,
                Color::Rgba(BONE_DIM[0], BONE_DIM[1], BONE_DIM[2], 1.0),
            );
        }
        for (i, (label, uuid, kind)) in blocked_entries.iter().take(MAX_BLOCKED_ROWS).enumerate() {
            let selected = is_selected(Section::Blocked, i, state.nav)
                || state.selected_blocked == Some((*uuid, *kind));
            if menu_button(
                ui,
                state.ids.blocked_rows[i],
                state.ids.left_panel,
                self.imgs,
                self.fonts,
                8.0,
                bk_header_y + 22.0 + i as f64 * 22.0,
                lw,
                22.0,
                label,
                true,
                selected,
                TEXT_COLOR,
            ) {
                state.update(|s| {
                    s.selected_blocked = Some((*uuid, *kind));
                    s.nav.section = Section::Blocked;
                    s.nav.selected = i;
                });
            }
        }
        let bka_y = bk_header_y + 22.0 + MAX_BLOCKED_ROWS as f64 * 22.0 + 4.0;
        let selected_blocked = state.selected_blocked;
        let bka_w = (lw - 4.0) / 2.0;
        for (i, label) in ["Unblock", "Unignore"].iter().enumerate() {
            let enabled = match (i, selected_blocked) {
                (0, Some((_, BlockKind::Blocked))) => true,
                (1, Some((_, BlockKind::Ignored))) => true,
                _ => false,
            };
            if menu_button(
                ui,
                state.ids.blocked_action_btns[i],
                state.ids.left_panel,
                self.imgs,
                self.fonts,
                8.0 + i as f64 * (bka_w + 4.0),
                bka_y,
                bka_w,
                24.0,
                label,
                enabled,
                false,
                TEXT_COLOR,
            ) && let Some((uuid, kind)) = selected_blocked
            {
                match (i, kind) {
                    (0, BlockKind::Blocked) => {
                        events.push(Event::Request(SocialClientMsg::Unblock { uuid }))
                    },
                    (1, BlockKind::Ignored) => {
                        events.push(Event::Request(SocialClientMsg::Unignore { uuid }))
                    },
                    _ => {},
                }
                state.update(|s| s.selected_blocked = None);
            }
        }
        draw_text(
            ui,
            state.ids.hint,
            state.ids.left_panel,
            self.fonts,
            8.0,
            (col_h - 24.0).max(bka_y + 30.0),
            "Mouse: click. Keyboard: Tab/Type fields, Esc close. Controller: D-pad, A, B.",
            10,
            Color::Rgba(BONE_DIM[0], BONE_DIM[1], BONE_DIM[2], 0.9),
        );

        // ================= RIGHT COLUMN =================

        let party = snapshot.party.as_ref();
        let party_header = if let Some(p) = party {
            format!(
                "PARTY  -  Code: {}  ({}/{})",
                p.code,
                p.members.len(),
                common::social::MAX_PARTY_SIZE,
            )
        } else {
            "PARTY  -  no party".to_string()
        };
        draw_text(
            ui,
            state.ids.party_header,
            state.ids.right_panel,
            self.fonts,
            8.0,
            6.0,
            &party_header,
            14,
            Color::Rgba(
                if party.is_some() { TEAL[0] } else { AMBER[0] },
                if party.is_some() { TEAL[1] } else { AMBER[1] },
                if party.is_some() { TEAL[2] } else { AMBER[2] },
                1.0,
            ),
        );

        let mut join_y = 0.0;
        let mut quest_text: Option<String> = None;
        if let Some(q) = &snapshot.party_quest {
            let mut text = format!(
                "Party quest: {}  {}/{}",
                truncate_chars(&q.title, 28),
                q.progress,
                q.goal,
            );
            if q.completed {
                text.push_str("  [done");
                if let Some(by) = &q.completed_by {
                    text.push_str(" by ");
                    text.push_str(&truncate_chars(by, 16));
                }
                text.push(']');
            }
            quest_text = Some(text);
        }

        if let Some(p) = party {
            let shown_members =
                &p.members[..p.members.len().min(MAX_MEMBER_ROWS)];
            for (i, member) in shown_members.iter().enumerate() {
                let y = 28.0 + i as f64 * 22.0;
                let selected = is_selected(Section::Party, i, state.nav)
                    || state.selected_member == Some(member.uuid);
                let speaking = speaking_lower.contains(&member.name.to_lowercase());
                let muted = voice.is_player_muted(&member.name);
                let name_label = format!(
                    "{} {}{}{}",
                    if member.is_leader { "[L]" } else { "   " },
                    truncate_chars(&member.name, 18),
                    if speaking { "  ~" } else { "" },
                    if muted { "  [muted]" } else { "" },
                );
                if menu_button(
                    ui,
                    state.ids.member_rows[i],
                    state.ids.right_panel,
                    self.imgs,
                    self.fonts,
                    8.0,
                    y,
                    lw,
                    22.0,
                    &name_label,
                    true,
                    selected,
                    if speaking {
                        Color::Rgba(TEAL[0], TEAL[1], TEAL[2], 1.0)
                    } else {
                        TEXT_COLOR
                    },
                ) {
                    state.update(|s| {
                        s.selected_member = Some(member.uuid);
                        s.nav.section = Section::Party;
                        s.nav.selected = i;
                    });
                }
                let health = if member.health_percent.is_finite() {
                    member.health_percent.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let bar_w = 86.0;
                let bar_x = lw - bar_w - 4.0;
                Rectangle::fill([bar_w, 10.0])
                    .rgba(0.0, 0.0, 0.0, 0.75)
                    .top_left_with_margins_on(state.ids.right_panel, y + 6.0, bar_x)
                    .depth(0.5)
                    .set(state.ids.member_bar_bg[i], ui);
                let hc = health_color(health);
                Rectangle::fill([
                    (bar_w * health as f64).max(if health > 0.0 { 2.0 } else { 0.0 }),
                    10.0,
                ])
                    .rgba(hc[0], hc[1], hc[2], 1.0)
                    .top_left_with_margins_on(state.ids.member_bar_bg[i], 0.0, 0.0)
                    .depth(0.6)
                    .set(state.ids.member_bar_fill[i], ui);
            }
            let ma_y = 28.0 + MAX_MEMBER_ROWS as f64 * 22.0 + 4.0;
            let ma_w = (lw - 8.0) / 3.0;
            let selected_member = state.selected_member.and_then(|u| p.member(u)).map(|m| m.uuid);
            let is_leader = p.leader == self_uuid;
            for (i, label) in ["Make leader", "Kick", "Leave"].iter().enumerate() {
                let can_target = selected_member.is_some_and(|u| u != self_uuid && is_leader);
                let enabled = match i {
                    0 | 1 => can_target,
                    2 => true,
                    _ => false,
                };
                if menu_button(
                    ui,
                    state.ids.member_action_btns[i],
                    state.ids.right_panel,
                    self.imgs,
                    self.fonts,
                    8.0 + i as f64 * (ma_w + 4.0),
                    ma_y,
                    ma_w,
                    24.0,
                    label,
                    enabled,
                    false,
                    TEXT_COLOR,
                ) {
                    match i {
                        0 => {
                            if let Some(uuid) = selected_member.filter(|u| *u != self_uuid && is_leader) {
                                events.push(Event::Request(SocialClientMsg::PromotePartyLeader {
                                    uuid,
                                }));
                            }
                        },
                        1 => {
                            if let Some(uuid) = selected_member.filter(|u| *u != self_uuid && is_leader) {
                                events.push(Event::Request(SocialClientMsg::KickPartyMember {
                                    uuid,
                                }));
                            }
                        },
                        2 => {
                            events.push(Event::Request(SocialClientMsg::LeaveParty));
                            state.update(|s| s.selected_member = None);
                        },
                        _ => {},
                    }
                }
            }
            if let Some(q) = &quest_text {
                draw_text(
                    ui,
                    state.ids.quest_text,
                    state.ids.right_panel,
                    self.fonts,
                    8.0,
                    ma_y + 30.0,
                    q,
                    12,
                    Color::Rgba(AMBER[0], AMBER[1], AMBER[2], 1.0),
                );
            }
            join_y = ma_y + 52.0;
        } else {
            draw_text(
                ui,
                state.ids.no_party_text,
                state.ids.right_panel,
                self.fonts,
                8.0,
                30.0,
                "Not in a party.",
                13,
                Color::Rgba(BONE[0], BONE[1], BONE[2], 1.0),
            );
            draw_text(
                ui,
                state.ids.no_party_text2,
                state.ids.right_panel,
                self.fonts,
                8.0,
                48.0,
                "Invite a friend, pick an online player, or join with a code.",
                12,
                Color::Rgba(BONE_DIM[0], BONE_DIM[1], BONE_DIM[2], 1.0),
            );
            if let Some(q) = &quest_text {
                draw_text(
                    ui,
                    state.ids.quest_text,
                    state.ids.right_panel,
                    self.fonts,
                    8.0,
                    68.0,
                    q,
                    12,
                    Color::Rgba(AMBER[0], AMBER[1], AMBER[2], 1.0),
                );
            }
            join_y = 92.0;
        }

        // Pending party invite.
        if let Some(inv) = &snapshot.party_invite {
            let inv_y = if party.is_some() {
                join_y
            } else {
                join_y + 24.0
            };
            let inv_text = format!(
                "Party invite from {} ({})",
                truncate_chars(&inv.from.name, 18),
                truncate_chars(&inv.world, 18),
            );
            draw_text(
                ui,
                state.ids.invite_text,
                state.ids.right_panel,
                self.fonts,
                8.0,
                inv_y,
                &inv_text,
                12,
                Color::Rgba(AMBER[0], AMBER[1], AMBER[2], 1.0),
            );
            let iw = (lw - 4.0) / 2.0;
            if menu_button(
                ui,
                state.ids.invite_action_btns[0],
                state.ids.right_panel,
                self.imgs,
                self.fonts,
                8.0,
                inv_y + 18.0,
                iw,
                24.0,
                "Accept invite",
                true,
                false,
                TEXT_COLOR,
            ) {
                events.push(Event::Request(SocialClientMsg::AcceptPartyInvite));
            }
            if menu_button(
                ui,
                state.ids.invite_action_btns[1],
                state.ids.right_panel,
                self.imgs,
                self.fonts,
                12.0 + iw,
                inv_y + 18.0,
                iw,
                24.0,
                "Decline invite",
                true,
                false,
                TEXT_COLOR,
            ) {
                events.push(Event::Request(SocialClientMsg::DeclinePartyInvite));
            }
            if party.is_none() {
                join_y = inv_y + 48.0;
            }
        }
        if party.is_some() && snapshot.party_invite.is_some() {
            join_y += 48.0;
        }

        // Join by invite code.
        draw_text(
            ui,
            state.ids.join_label,
            state.ids.right_panel,
            self.fonts,
            8.0,
            join_y + 5.0,
            "Join code",
            12,
            Color::Rgba(BONE[0], BONE[1], BONE[2], 1.0),
        );
        if menu_button(
            ui,
            state.ids.join_type_btn,
            state.ids.right_panel,
            self.imgs,
            self.fonts,
            70.0,
            join_y,
            44.0,
            24.0,
            "Type",
            true,
            false,
            TEXT_COLOR,
        ) {
            events.push(Event::Focus(state.ids.join_input));
        }
        let code_val = state.invite_code.clone();
        let join_field_w = (lw - 118.0 - 72.0).max(50.0);
        if let Some(new) = text_field(
            ui,
            state.ids.join_input_bg,
            state.ids.join_input,
            state.ids.right_panel,
            self.fonts,
            116.0,
            join_y,
            join_field_w,
            24.0,
            &code_val,
        ) {
            state.update(|s| s.invite_code = filter_code_input(&new));
        }
        let code = state.invite_code.clone();
        if menu_button(
            ui,
            state.ids.join_btn,
            state.ids.right_panel,
            self.imgs,
            self.fonts,
            lw - 66.0,
            join_y,
            62.0,
            24.0,
            "Join",
            !code.is_empty(),
            false,
            TEXT_COLOR,
        ) {
            events.push(Event::Request(SocialClientMsg::JoinPartyCode {
                code: code.clone(),
            }));
            state.update(|s| s.invite_code.clear());
        }

        // Online players.
        let players_y = join_y + 34.0;
        let players_header = format!("ONLINE PLAYERS ({})", snapshot.online_players.len());
        draw_text(
            ui,
            state.ids.players_header,
            state.ids.right_panel,
            self.fonts,
            8.0,
            players_y,
            &players_header,
            14,
            Color::Rgba(AMBER[0], AMBER[1], AMBER[2], 1.0),
        );
        let shown_players = snapshot.online_players.len().min(MAX_PLAYER_ROWS);
        if shown_players == 0 {
            draw_text(
                ui,
                state.ids.players_empty,
                state.ids.right_panel,
                self.fonts,
                8.0,
                players_y + 22.0,
                "No other players online.",
                12,
                Color::Rgba(BONE_DIM[0], BONE_DIM[1], BONE_DIM[2], 1.0),
            );
        }
        for (i, p) in snapshot.online_players.iter().take(MAX_PLAYER_ROWS).enumerate() {
            let muted = voice.is_player_muted(&p.name);
            let label = format!(
                "- {}{}",
                truncate_chars(&p.name, 20),
                if muted { "  [muted]" } else { "" },
            );
            let selected = is_selected(Section::Players, i, state.nav)
                || state.selected_player == Some(p.uuid);
            if menu_button(
                ui,
                state.ids.player_rows[i],
                state.ids.right_panel,
                self.imgs,
                self.fonts,
                8.0,
                players_y + 22.0 + i as f64 * 22.0,
                lw,
                22.0,
                &label,
                true,
                selected,
                TEXT_COLOR,
            ) {
                state.update(|s| {
                    s.selected_player = Some(p.uuid);
                    s.nav.section = Section::Players;
                    s.nav.selected = i;
                });
            }
        }
        let pa_y = players_y + 22.0 + MAX_PLAYER_ROWS as f64 * 22.0 + 4.0;
        let pa_w = (lw - 3.0 * 4.0) / 4.0;
        let selected_player = state
            .selected_player
            .and_then(|u| snapshot.online_players.iter().find(|p| p.uuid == u))
            .cloned();
        let pa_labels = ["Invite", "Block", "Ignore", "Mute voice"];
        for (i, label) in pa_labels.iter().enumerate() {
            let enabled = selected_player.is_some();
            if menu_button(
                ui,
                state.ids.player_action_btns[i],
                state.ids.right_panel,
                self.imgs,
                self.fonts,
                8.0 + i as f64 * (pa_w + 4.0),
                pa_y,
                pa_w,
                24.0,
                label,
                enabled,
                false,
                TEXT_COLOR,
            ) && let Some(p) = &selected_player
            {
                match i {
                    0 => events.push(Event::Request(SocialClientMsg::PartyInvite {
                        uuid: p.uuid,
                    })),
                    1 => {
                        events.push(Event::Request(SocialClientMsg::Block { uuid: p.uuid }));
                        state.update(|s| s.selected_player = None);
                    },
                    2 => {
                        events.push(Event::Request(SocialClientMsg::Ignore { uuid: p.uuid }));
                        state.update(|s| s.selected_player = None);
                    },
                    3 => events.push(Event::Voice(VoiceAction::ToggleMuted(p.name.clone()))),
                    _ => {},
                }
            }
        }

        // Voice options.
        let voice_y = pa_y + 30.0;
        let voice_target_name: Option<String> = selected_player
            .as_ref()
            .map(|p| p.name.clone())
            .or_else(|| {
                selected_friend
                    .and_then(|u| snapshot.friend(u))
                    .map(|f| f.name.clone())
            })
            .or_else(|| {
                state
                    .selected_member
                    .and_then(|u| snapshot.party_member(u))
                    .map(|m| m.name.clone())
            });
        let mut voice_header = format!(
            "VOICE: {}   Target: {}   Mute all: {}",
            if voice.voice_enabled { "ON" } else { "OFF" },
            voice.target.label(),
            if voice.mute_all { "ON" } else { "OFF" },
        );
        if let Some(name) = &voice_target_name {
            voice_header.push_str(&format!(
                "   {}: {}%",
                truncate_chars(name, 14),
                (voice.player_volume(name) * 100.0).round() as i32,
            ));
        }
        draw_text(
            ui,
            state.ids.voice_header,
            state.ids.right_panel,
            self.fonts,
            8.0,
            voice_y,
            &voice_header,
            12,
            Color::Rgba(BONE[0], BONE[1], BONE[2], 1.0),
        );
        let vb_y = voice_y + 18.0;
        let vb_w = (lw - 4.0 * 4.0) / 5.0;
        let vb_labels = [
            format!("Voice: {}", if voice.voice_enabled { "On" } else { "Off" }),
            format!("Target: {}", voice.target.label()),
            format!("Mute all: {}", if voice.mute_all { "On" } else { "Off" }),
            "Vol -".to_string(),
            "Vol +".to_string(),
        ];
        for (i, label) in vb_labels.iter().enumerate() {
            let enabled = i < 3 || voice_target_name.is_some();
            if menu_button(
                ui,
                state.ids.voice_btns[i],
                state.ids.right_panel,
                self.imgs,
                self.fonts,
                8.0 + i as f64 * (vb_w + 4.0),
                vb_y,
                vb_w,
                24.0,
                label,
                enabled,
                (i == 1),
                TEXT_COLOR,
            ) {
                match i {
                    0 => events.push(Event::Voice(VoiceAction::ToggleVoiceEnabled)),
                    1 => events.push(Event::Voice(VoiceAction::ToggleTarget)),
                    2 => events.push(Event::Voice(VoiceAction::ToggleMuteAll)),
                    3 => {
                        if let Some(name) = &voice_target_name {
                            events.push(Event::Voice(VoiceAction::VolumeDown(name.clone())));
                        }
                    },
                    4 => {
                        if let Some(name) = &voice_target_name {
                            events.push(Event::Voice(VoiceAction::VolumeUp(name.clone())));
                        }
                    },
                    _ => {},
                }
            }
        }

        // ================= KEYBOARD / CONTROLLER =================
        let friends_count = snapshot.friends.len().min(MAX_FRIEND_ROWS);
        let requests_count = total_requests.min(MAX_REQUEST_ROWS);
        let blocked_count = shown_blocked;
        let players_count = shown_players;
        let party_count = if let Some(p) = party {
            p.members.len().min(MAX_MEMBER_ROWS)
        } else if snapshot.party_invite.is_some() {
            1
        } else {
            0
        };
        let counts = [
            friends_count,
            party_count,
            requests_count,
            blocked_count,
            players_count,
        ];
        let mut nav = state.nav;
        for input in self.menu_events.iter().copied() {
            match nav.apply(input, counts) {
                MenuOutcome::None => {},
                MenuOutcome::Close => {
                    events.push(Event::Close);
                    break;
                },
                MenuOutcome::Activate(section, idx) => match section {
                    Section::Friends => {
                        if let Some(friend) = snapshot.friends.get(idx) {
                            events.push(Event::Request(SocialClientMsg::PartyInvite {
                                uuid: friend.uuid,
                            }));
                        }
                    },
                    Section::Party => {
                        if let Some(p) = party {
                            if let Some(member) = p.members.get(idx) {
                                if member.uuid == self_uuid {
                                    events.push(Event::Request(SocialClientMsg::LeaveParty));
                                } else if p.leader == self_uuid {
                                    events.push(Event::Request(
                                        SocialClientMsg::PromotePartyLeader {
                                            uuid: member.uuid,
                                        },
                                    ));
                                }
                            }
                        } else if snapshot.party_invite.is_some() {
                            events.push(Event::Request(SocialClientMsg::AcceptPartyInvite));
                        }
                    },
                    Section::Requests => {
                        if let Some(req) = snapshot.incoming_requests.get(idx) {
                            events.push(Event::Request(SocialClientMsg::AcceptFriend {
                                uuid: req.uuid,
                            }));
                        } else {
                            let out_idx = idx.saturating_sub(snapshot.incoming_requests.len());
                            if let Some(req) = snapshot.outgoing_requests.get(out_idx) {
                                events.push(Event::Request(SocialClientMsg::DeclineFriend {
                                    uuid: req.uuid,
                                }));
                            }
                        }
                    },
                    Section::Blocked => {
                        if let Some(entry) = blocked_entries.get(idx) {
                            match entry.2 {
                                BlockKind::Blocked => events.push(Event::Request(
                                    SocialClientMsg::Unblock { uuid: entry.1 },
                                )),
                                BlockKind::Ignored => events.push(Event::Request(
                                    SocialClientMsg::Unignore { uuid: entry.1 },
                                )),
                            }
                        }
                    },
                    Section::Players => {
                        if let Some(p) = snapshot.online_players.get(idx) {
                            events.push(Event::Request(SocialClientMsg::PartyInvite {
                                uuid: p.uuid,
                            }));
                        }
                    },
                },
            }
        }
        if nav != state.nav {
            state.update(|s| s.nav = nav);
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_fits_desktop_but_not_phone_yet() {
        assert!(page_fits(1280.0, 720.0));
        assert!(page_fits(1920.0, 1080.0));
        assert!(page_fits(MIN_PAGE_WIDTH, MIN_PAGE_HEIGHT));
        assert!(!page_fits(800.0, 600.0));
        // Phone pass: the layout must be reflowed to one column for this size.
        assert!(!page_fits(PHONE_WIDTH, PHONE_HEIGHT));
        assert!(!page_fits(f64::NAN, 720.0));
    }

    #[test]
    fn controller_navigation_cycles_sections_and_clamps() {
        let counts = [3, 2, 1, 0, 2];
        let mut model = PageModel::new();
        assert_eq!(model.section, Section::Friends);
        assert_eq!(model.apply(MenuInput::Down, counts), MenuOutcome::None);
        assert_eq!(model.selected, 1);
        model.apply(MenuInput::Down, counts);
        model.apply(MenuInput::Down, counts);
        assert_eq!(model.selected, 2, "selection clamps to item count");
        model.apply(MenuInput::Up, counts);
        assert_eq!(model.selected, 1);

        assert_eq!(model.apply(MenuInput::Left, counts), MenuOutcome::None);
        assert_eq!(model.section, Section::Players, "wraps backwards");
        assert_eq!(model.selected, 0);
        model.apply(MenuInput::Right, counts);
        assert_eq!(model.section, Section::Friends);
        model.apply(MenuInput::Right, counts);
        assert_eq!(model.section, Section::Party);

        // Empty section has no activatable entry.
        model.apply(MenuInput::Right, counts);
        model.apply(MenuInput::Right, counts);
        assert_eq!(model.section, Section::Blocked);
        assert_eq!(model.apply(MenuInput::Apply, counts), MenuOutcome::None);

        model.apply(MenuInput::Right, counts);
        assert_eq!(model.section, Section::Players);
        assert_eq!(
            model.apply(MenuInput::Apply, counts),
            MenuOutcome::Activate(Section::Players, 0)
        );
        assert_eq!(model.apply(MenuInput::Back, counts), MenuOutcome::Close);
        assert!(Section::ALL.iter().all(|s| !s.title().is_empty()));
    }

    #[test]
    fn input_filters_and_text_helpers() {
        assert_eq!(filter_code_input("ab-12 cd!xyz999"), "AB12CDXY");
        assert_eq!(filter_code_input(""), "");
        assert_eq!(filter_name_input("  Bad/Name\\x\u{0007}"), "BadNamex");
        assert!(filter_name_input(&"a".repeat(60)).chars().count() <= MAX_NAME_CHARS);
        assert_eq!(truncate_chars("short", 10), "short");
        assert_eq!(truncate_chars("abcdefghij", 5), "abcd~");
        assert_eq!(truncate_chars("abc", 0), "");
        assert_eq!(health_color(0.9), TEAL);
        assert_eq!(health_color(0.45), AMBER);
        assert_eq!(health_color(0.1), DANGER);
        assert_eq!(health_color(f32::NAN), DANGER);
        assert_eq!(health_color(7.0), TEAL);
    }
}
