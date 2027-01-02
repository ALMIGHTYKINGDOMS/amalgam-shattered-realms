use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::quest::{QuestView, database};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Image, Rectangle, Text},
    widget_ids,
};
use vek::Vec3;

widget_ids! {
    struct Ids {
        page_art,
        bg,
        border,
        title,
        texts[],
        action_btns[],
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct QuestLogPanel<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    view: Option<&'a QuestView>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> QuestLogPanel<'a> {
    pub fn new(imgs: &'a Imgs, fonts: &'a Fonts, view: Option<&'a QuestView>) -> Self {
        Self {
            imgs,
            fonts,
            view,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

pub enum Event {
    Close,
    Accept { quest_id: String, giver: String },
    TurnIn { quest_id: String, giver: String },
    Track(Option<String>),
    AcknowledgeReward,
}

impl Widget for QuestLogPanel<'_> {
    type Event = Vec<Event>;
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
        let db = database();
        let mut events = Vec::new();
        let mut lines: Vec<(String, Color)> = Vec::new();
        let mut actions: Vec<(String, Event)> = Vec::new();

        match crate::overworld_pages::art::choose_background(
            crate::overworld_pages::art::PageArt::Quests,
            crate::overworld_pages::art::art_file_exists(crate::overworld_pages::art::PageArt::Quests),
        ) {
            crate::overworld_pages::art::BackgroundChoice::Art { dim, .. } => {
                let c = crate::overworld_pages::art::dim_color([1.0, 1.0, 1.0, 1.0], dim);
                Image::new(self.imgs.page_bg_quests)
                    .wh_of(ui.window)
                    .middle_of(ui.window)
                    .color(Some(Color::Rgba(c[0], c[1], c[2], 1.0)))
                    .set(state.ids.page_art, ui);
            },
            crate::overworld_pages::art::BackgroundChoice::Fallback { color: c } => {
                Rectangle::fill_with([1280.0, 720.0], Color::Rgba(c[0], c[1], c[2], 1.0))
                    .wh_of(ui.window)
                    .middle_of(ui.window)
                    .set(state.ids.page_art, ui);
            },
        }
        Rectangle::fill_with([900.0, 620.0], Color::Rgba(0.07, 0.06, 0.09, 0.86))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([900.0, 620.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);
        Text::new("Quest Log")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(22))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 14.0, 14.0)
            .set(state.ids.title, ui);

        let gold = Color::Rgba(1.0, 0.82, 0.4, 1.0);
        let green = Color::Rgba(0.55, 0.95, 0.6, 1.0);

        if let Some(view) = self.view {
            let mut rep = String::from("Reputation:");
            for (realm, amount) in &view.realm_reputation {
                rep.push_str(&format!(" {realm} {amount}"));
            }
            for (kingdom, amount) in &view.kingdom_reputation {
                rep.push_str(&format!(" | {kingdom} {amount}"));
            }
            rep.push_str(&format!(" | shop discount {}%", view.price_discount_percent));
            lines.push((rep, TEXT_COLOR));

            if let Some(reward) = &view.reward_popup {
                lines.push((format!("QUEST COMPLETE: {}", reward.quest_name), gold));
                lines.push((format!("Rewards: {} coins, {} XP{}", reward.coins, reward.experience,
                    if reward.items.is_empty() { String::new() } else {
                        format!(", items: {}", reward.items.iter().map(|i| format!("{} x{}", i.item, i.count)).collect::<Vec<_>>().join(", "))
                    }), green));
                if !reward.gear.is_empty() {
                    lines.push((format!("Gear: {}", reward.gear.iter().map(|i| format!("{} x{}", i.item, i.count)).collect::<Vec<_>>().join(", ")), green));
                }
                if !reward.reward_note.is_empty() {
                    lines.push((reward.reward_note.clone(), gold));
                }
                if !reward.unlocked.is_empty() {
                    lines.push((format!("New quests: {}", reward.unlocked.join(", ")), green));
                }
                actions.push(("Dismiss reward".to_string(), Event::AcknowledgeReward));
            }

            if let Some(tracker) = &view.tracked {
                lines.push((format!("Tracked: {} [{}]", tracker.quest_name, tracker.chapter_name), gold));
                lines.push((format!("  {} ({}/{}){}", tracker.objective_text, tracker.progress, tracker.required,
                    if tracker.ready_to_turn_in { " — return to the giver" } else { "" }), TEXT_COLOR));
            } else {
                lines.push(("Tracked: none (press J on a tracked quest to change)".to_string(), TEXT_COLOR));
            }

            lines.push(("ACTIVE QUESTS".to_string(), UI_HIGHLIGHT_0));
            if view.active.is_empty() {
                lines.push(("  No active quests. Talk to a marked quest giver.".to_string(), TEXT_COLOR));
            }
            for quest in &view.active {
                lines.push((format!("  {} — {} ({}){}", quest.name, quest.giver_name, quest.chapter_name,
                    if quest.tracked { " [tracked]" } else { "" }), gold));
                lines.push((format!("    {}", quest.story), TEXT_COLOR));
                for objective in &quest.objectives {
                    let mark = if objective.done { "[x]" } else { "[ ]" };
                    lines.push((format!("    {mark} {} ({}/{})", objective.text, objective.progress, objective.required),
                        if objective.done { green } else { TEXT_COLOR }));
                }
                lines.push((format!("    Reward: {}", quest.reward_text), TEXT_COLOR));
                actions.push((format!("Track {}", quest.name), Event::Track(Some(quest.id.clone()))));
                if quest.ready_to_turn_in {
                    let giver = db.quest(&quest.id).map(|q| q.giver.clone()).unwrap_or_default();
                    actions.push((format!("Turn in {}", quest.name), Event::TurnIn {
                        quest_id: quest.id.clone(),
                        giver,
                    }));
                }
            }

            lines.push(("AVAILABLE".to_string(), UI_HIGHLIGHT_0));
            for quest_id in view.available.iter().take(12) {
                if let Some(quest) = db.quest(quest_id) {
                    lines.push((format!("  {} — {} ({})", quest.name, quest.giver, quest.chapter_name), gold));
                    if let Some(giver) = db.giver(&quest.giver) {
                        lines.push((format!("    {}", quest.story), TEXT_COLOR));
                        actions.push((format!("Accept {}", quest.name), Event::Accept {
                            quest_id: quest.id.clone(),
                            giver: giver.id.clone(),
                        }));
                    }
                }
            }

            lines.push(("CHAPTERS".to_string(), UI_HIGHLIGHT_0));
            for chapter in view.chapters.iter().take(16) {
                lines.push((format!("  {} [{}/{}]{}", chapter.name, chapter.completed, chapter.quests.len(),
                    if chapter.side { " (side)" } else { "" }),
                    if chapter.completed == chapter.quests.len() as u32 && !chapter.quests.is_empty() { green } else { TEXT_COLOR }));
            }

            lines.push((format!("COMPLETED QUESTS ({})", view.completed.len()), UI_HIGHLIGHT_0));
            for quest in view.completed.iter().rev().take(8) {
                lines.push((format!("  [x] {} — {}", quest.name, quest.chapter_name), green));
            }
        } else {
            lines.push(("The quest log is loading. Press J again shortly.".to_string(), TEXT_COLOR));
        }

        let mut y = 46.0;
        for (i, (line, color)) in lines.iter().enumerate() {
            if y > 560.0 {
                break;
            }
            let height = (line.chars().count() as f64 / 110.0).ceil().max(1.0) * 14.0;
            Text::new(line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(10))
                .color(*color)
                .top_left_with_margins_on(state.ids.bg, 20.0, y)
                .w(700.0)
                .set(state.ids.texts[i], ui);
            y += height + 2.0;
        }

        let mut row = 0usize;
        for (label, action) in actions.iter().take(10) {
            let col = row % 2;
            let line = row / 2;
            if Button::image(self.imgs.pixel)
                .w_h(335.0, 24.0)
                .bottom_left_with_margins_on(
                    state.ids.bg,
                    14.0 + col as f64 * 345.0,
                    12.0 + line as f64 * 28.0,
                )
                .label(label)
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(11))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.action_btns[row], ui)
                .was_clicked()
            {
                match action {
                    Event::Accept { quest_id, giver } => events.push(Event::Accept {
                        quest_id: quest_id.clone(),
                        giver: giver.clone(),
                    }),
                    Event::TurnIn { quest_id, giver } => events.push(Event::TurnIn {
                        quest_id: quest_id.clone(),
                        giver: giver.clone(),
                    }),
                    Event::Track(id) => events.push(Event::Track(id.clone())),
                    Event::AcknowledgeReward => events.push(Event::AcknowledgeReward),
                    Event::Close => events.push(Event::Close),
                }
            }
            row += 1;
        }

        if Button::image(self.imgs.pixel)
            .w_h(110.0, 26.0)
            .top_right_with_margins_on(state.ids.bg, 12.0, 12.0)
            .label("Close [J]")
            .image_color(UI_HIGHLIGHT_0)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(12))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.ids.close_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }

        events
    }
}

widget_ids! {
    struct TrackerIds {
        title,
        line1,
        line2,
    }
}

/// Small HUD block for the tracked quest objective and distance.
#[derive(WidgetCommon)]
pub struct QuestTracker<'a> {
    fonts: &'a Fonts,
    view: Option<&'a QuestView>,
    player_pos: Vec3<f32>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> QuestTracker<'a> {
    pub fn new(fonts: &'a Fonts, view: Option<&'a QuestView>, player_pos: Vec3<f32>) -> Self {
        Self {
            fonts,
            view,
            player_pos,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct TrackerState {
    ids: TrackerIds,
}

impl Widget for QuestTracker<'_> {
    type Event = ();
    type State = TrackerState;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        TrackerState {
            ids: TrackerIds::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) {
        let widget::UpdateArgs { state, ui, .. } = args;
        let Some(view) = self.view else {
            return;
        };
        let Some(tracker) = &view.tracked else {
            return;
        };
        Text::new(&tracker.quest_name)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(UI_HIGHLIGHT_0)
            .top_right_with_margins_on(ui.window, 120.0, 18.0)
            .set(state.ids.title, ui);
        Text::new(&format!(
            "{} ({}/{})",
            tracker.objective_text, tracker.progress, tracker.required
        ))
        .font_id(self.fonts.cyri.conrod_id)
        .font_size(self.fonts.cyri.scale(11))
        .color(TEXT_COLOR)
        .down_from(state.ids.title, 2.0)
        .set(state.ids.line1, ui);
        let distance = view.tracker_target.map(|[x, y]| {
            ((x as f32 - self.player_pos.x).powi(2)
                + (y as f32 - self.player_pos.y).powi(2))
                .sqrt()
        });
        let line2 = match (tracker.ready_to_turn_in, distance) {
            (true, _) => "Return to the quest giver".to_string(),
            (false, Some(d)) => format!("{d:.0} m — follow the map marker"),
            (false, None) => tracker.target.clone(),
        };
        Text::new(&line2)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(10))
            .color(Color::Rgba(0.7, 0.9, 0.75, 1.0))
            .down_from(state.ids.line1, 2.0)
            .set(state.ids.line2, ui);
    }
}
