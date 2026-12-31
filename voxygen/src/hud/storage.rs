use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs, util};
use crate::ui::fonts::Fonts;
use common::player_storage::{StorageAction, StorageInfo, StorageView};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text, TextEdit},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct Ids {
        bg,
        border,
        title,
        owner,
        slots,
        search_bg,
        search_input,
        item_btns[],
        deposit_all_btn,
        take_all_btn,
        quick_stack_btn,
        sort_storage_btn,
        sort_bag_btn,
        share_btn,
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct StoragePanel<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    item_i18n: &'a common::comp::inventory::item::ItemI18n,
    view: &'a StorageView,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> StoragePanel<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        i18n: &'a Localization,
        item_i18n: &'a common::comp::inventory::item::ItemI18n,
        view: &'a StorageView,
    ) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            item_i18n,
            view,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
    search: String,
}

pub enum Event {
    Close,
    Action(StorageAction),
}

impl Widget for StoragePanel<'_> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
            search: String::new(),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();
        let info = &self.view.info;

        Rectangle::fill_with([640.0, 540.0], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([640.0, 540.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);

        let tier_name = self.i18n.get_msg(info.tier.name_key()).to_string();
        let title = format!("{} - {}", self.i18n.get_msg("hud-storage-title"), tier_name);
        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(24))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 18.0, 16.0)
            .set(state.ids.title, ui);

        let owner = self
            .i18n
            .get_msg_ctx(
                "hud-storage-owner",
                &i18n::fluent_args! {
                    "owner" => info.owner_name.clone(),
                },
            )
            .to_string();
        Text::new(&owner)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(15))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 20.0, 50.0)
            .set(state.ids.owner, ui);

        let used = self.view.slots.iter().flatten().count();
        let total = self.view.slots.len();
        let slots_line = self
            .i18n
            .get_msg_ctx(
                "hud-storage-slots",
                &i18n::fluent_args! {
                    "used" => used.to_string(),
                    "total" => total.to_string(),
                },
            )
            .to_string();
        let share = if info.shared {
            self.i18n.get_msg("hud-storage-shared").to_string()
        } else {
            self.i18n.get_msg("hud-storage-private").to_string()
        };
        Text::new(&format!("{slots_line}  -  {share}"))
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(TEXT_COLOR)
            .top_right_with_margins_on(state.ids.bg, 20.0, 18.0)
            .set(state.ids.slots, ui);

        Rectangle::fill([300.0, 24.0])
            .top_left_with_margins_on(state.ids.bg, 74.0, 18.0)
            .hsla(0.0, 0.0, 0.0, 0.7)
            .set(state.ids.search_bg, ui);
        if let Some(new_search) = TextEdit::new(&state.search)
            .top_left_with_margins_on(state.ids.search_bg, 2.0, 6.0)
            .w_h(288.0, 20.0)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(TEXT_COLOR)
            .set(state.ids.search_input, ui)
        {
            state.update(|s| s.search = new_search);
        }

        let query = state.search.to_lowercase();
        let filtered: Vec<(usize, String, u32)> = self
            .view
            .slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let item = slot.as_ref()?;
                let (name, _) = util::item_text(item, self.i18n, self.item_i18n);
                if query.is_empty() || name.to_lowercase().contains(&query) {
                    Some((index, name, item.amount()))
                } else {
                    None
                }
            })
            .collect();

        if filtered.is_empty() {
            let empty = self.i18n.get_msg("hud-storage-empty").to_string();
            Text::new(&empty)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(15))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, 24.0, 116.0)
                .set(state.ids.item_btns[0], ui);
        } else {
            for (i, (slot_index, name, amount)) in filtered.iter().take(16).enumerate() {
                let label = format!("{name} x{amount}");
                if Button::image(self.imgs.pixel)
                    .w_h(560.0, 20.0)
                    .top_left_with_margins_on(state.ids.bg, 114.0 + i as f64 * 21.0, 20.0)
                    .label(&label)
                    .image_color(UI_MAIN)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(13))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.item_btns[i], ui)
                    .was_clicked()
                {
                    events.push(Event::Action(StorageAction::TakeSlot(*slot_index)));
                }
            }
        }

        let button = |ui: &mut conrod_core::UiCell<'_>, id: widget::Id, label: &str, x: f64, y: f64, w: f64| {
            Button::image(self.imgs.pixel)
                .w_h(w, 28.0)
                .bottom_left_with_margins_on(state.ids.bg, y, x)
                .label(label)
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(13))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(id, ui)
                .was_clicked()
        };

        if button(
            ui,
            state.ids.deposit_all_btn,
            self.i18n.get_msg("hud-storage-deposit_all").as_ref(),
            18.0,
            58.0,
            130.0,
        ) {
            events.push(Event::Action(StorageAction::DepositAll));
        }
        if button(
            ui,
            state.ids.quick_stack_btn,
            self.i18n.get_msg("hud-storage-quick_stack").as_ref(),
            156.0,
            58.0,
            140.0,
        ) {
            events.push(Event::Action(StorageAction::QuickStack));
        }
        if button(
            ui,
            state.ids.take_all_btn,
            self.i18n.get_msg("hud-storage-take_all").as_ref(),
            304.0,
            58.0,
            110.0,
        ) {
            events.push(Event::Action(StorageAction::TakeAll));
        }
        if info.is_owner {
            let share_label = if info.shared {
                self.i18n.get_msg("hud-storage-set_private")
            } else {
                self.i18n.get_msg("hud-storage-set_shared")
            };
            if button(
                ui,
                state.ids.share_btn,
                share_label.as_ref(),
                422.0,
                58.0,
                140.0,
            ) {
                events.push(Event::Action(StorageAction::SetShared(!info.shared)));
            }
        }
        if button(
            ui,
            state.ids.sort_storage_btn,
            self.i18n.get_msg("hud-storage-sort_storage").as_ref(),
            18.0,
            18.0,
            140.0,
        ) {
            events.push(Event::Action(StorageAction::QuickSortStorage));
        }
        if button(
            ui,
            state.ids.sort_bag_btn,
            self.i18n.get_msg("hud-storage-sort_bag").as_ref(),
            166.0,
            18.0,
            120.0,
        ) {
            events.push(Event::Action(StorageAction::QuickSortBag));
        }
        if button(
            ui,
            state.ids.close_btn,
            self.i18n.get_msg("hud-storage-close").as_ref(),
            532.0,
            18.0,
            90.0,
        ) {
            events.push(Event::Close);
        }

        events
    }
}

widget_ids! {
    struct LookIds {
        bg,
        text,
        hint,
    }
}

#[derive(WidgetCommon)]
pub struct StorageLook<'a> {
    fonts: &'a Fonts,
    i18n: &'a Localization,
    info: Option<&'a StorageInfo>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> StorageLook<'a> {
    pub fn new(fonts: &'a Fonts, i18n: &'a Localization, info: Option<&'a StorageInfo>) -> Self {
        Self {
            fonts,
            i18n,
            info,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct LookState {
    ids: LookIds,
}

impl Widget for StorageLook<'_> {
    type Event = ();
    type State = LookState;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        LookState {
            ids: LookIds::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let Some(info) = self.info else {
            return;
        };
        let name = self.i18n.get_msg(info.tier.name_key()).to_string();
        let line = self
            .i18n
            .get_msg_ctx(
                "hud-storage-nearby",
                &i18n::fluent_args! {
                    "name" => name,
                    "owner" => info.owner_name.clone(),
                },
            )
            .to_string();
        let hint = if info.can_open {
            self.i18n
                .get_msg_ctx(
                    "hud-storage-look-hint",
                    &i18n::fluent_args! {
                        "key" => "E",
                    },
                )
                .to_string()
        } else {
            self.i18n.get_msg("hud-storage-locked-private").to_string()
        };
        Rectangle::fill_with([400.0, 58.0], Color::Rgba(0.07, 0.06, 0.09, 0.9))
            .mid_top_with_margin_on(ui.window, 120.0)
            .set(state.ids.bg, ui);
        Text::new(&line)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(15))
            .color(UI_HIGHLIGHT_0)
            .mid_top_with_margin_on(state.ids.bg, 8.0)
            .set(state.ids.text, ui);
        Text::new(&hint)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(13))
            .color(TEXT_COLOR)
            .mid_top_with_margin_on(state.ids.bg, 30.0)
            .set(state.ids.hint, ui);
    }
}
