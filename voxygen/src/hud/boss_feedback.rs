//! Top-of-screen boss health bars, enrage flash, kill banner, and realm notices.

use super::Ids;
use client::Client;
use common::{
    bosses::{
        BossKind, boss_for_content, boss_for_name, boss_name_content, realm_hazard_at,
        realm_hazard_warning_content, second_phase_for,
    },
    comp::{Content, Health, Pos, Stats},
    delves::{
        delve, delve_clear_content, delve_entry_content, delve_inside, delve_locked_content,
        delve_name_content, dungeon_floor_map, dungeon_for_delve,
    },
    outcome::BossEventKind,
};
use conrod_core::{
    Color, Colorable, Positionable, UiCell, Widget,
    widget::{Rectangle, Text},
};
use i18n::Localization;
use specs::{Join, WorldExt};
use std::time::Duration;

use crate::ui::fonts::Fonts;

const BOSS_BAR_WIDTH: f64 = 440.0;
const BOSS_BAR_HEIGHT: f64 = 24.0;
const BOSS_BAR_STEP: f64 = 50.0;
/// Show the two nearest bosses at once.
const MAX_BOSS_BARS: usize = 2;
const BOSS_ENGAGE_RANGE: f32 = 45.0;

#[derive(Clone)]
pub struct BossBarSnapshot {
    id: &'static str,
    pub name: String,
    pub level: u16,
    pub fraction: f32,
    pub phase: u32,
    pub enraged: bool,
    pub kind: BossKind,
    pub scale: f32,
    /// True when the local player holds this boss's realm shard.
    pub has_shard: bool,
}

#[derive(Clone)]
pub struct DungeonFloorNotice {
    delve_id: String,
    name: Content,
    floor: u32,
    total: u32,
    tier: u32,
    mini_boss: String,
    boss_floor: bool,
    lift_unlocked: bool,
    way_down: bool,
}

#[derive(Default)]
pub struct BossFeedbackState {
    bars: Vec<BossBarSnapshot>,
    prev_enraged: Vec<(&'static str, bool)>,
    enrage_flash: Vec<(&'static str, f32)>,
    scales: Vec<(&'static str, f32)>,
    kill_banner: Option<(String, f32)>,
    phase_banner: Option<(String, u32, f32)>,
    delve_notice: Option<(Content, f32)>,
    dungeon_floor: Option<DungeonFloorNotice>,
    notice: Option<(String, f32)>,
}

impl BossFeedbackState {
    pub fn on_boss_event(&mut self, kind: &BossEventKind) {
        match kind {
            BossEventKind::Enraged { name } => {
                if let Some(def) = boss_for_name(name) {
                    let id = def.id;
                    if let Some(entry) = self.enrage_flash.iter_mut().find(|entry| entry.0 == id) {
                        entry.1 = entry.1.max(1.2);
                    } else {
                        self.enrage_flash.push((id, 1.2));
                    }
                }
            },
            BossEventKind::Defeated { name } => {
                self.kill_banner = Some((name.clone(), 5.0));
            },
            BossEventKind::PhaseChange { name, phase } => {
                self.phase_banner = Some((name.clone(), *phase, 5.0));
            },
            BossEventKind::Scale { name, factor } => {
                if let Some(def) = boss_for_name(name) {
                    let id = def.id;
                    if let Some(entry) = self.scales.iter_mut().find(|entry| entry.0 == id) {
                        entry.1 = *factor;
                    } else {
                        self.scales.push((id, *factor));
                    }
                }
            },
            BossEventKind::PortalOpened { realm, .. } => {
                self.notice = Some((format!("Realm opened: {realm}"), 4.0));
            },
            BossEventKind::PortalSealed { portal } => {
                self.notice = Some((format!("Realm sealed: {portal}"), 4.0));
            },
            BossEventKind::DelveEntered { delve: id } => {
                if let Some(def) = delve(id) {
                    self.delve_notice = Some((delve_entry_content(def), 4.5));
                }
            },
            BossEventKind::DelveCleared { delve: id } => {
                if let Some(def) = delve(id) {
                    self.delve_notice = Some((delve_clear_content(def), 5.5));
                }
            },
            BossEventKind::DelveLocked { delve: id } => {
                if let Some(def) = delve(id) {
                    self.delve_notice = Some((delve_locked_content(def), 4.5));
                }
            },
            BossEventKind::DelveReset { delve: id } => {
                if let Some(def) = delve(id) {
                    self.delve_notice = Some((
                        Content::Plain(format!("{} is ready to run again.", def.name)),
                        4.0,
                    ));
                }
            }
            BossEventKind::DelveFloor {
                delve: id,
                floor,
                total,
                tier,
                mini_boss,
                boss_floor,
                lift_unlocked,
                way_down,
            } => {
                if let Some(def) = delve(id) {
                    self.dungeon_floor = Some(DungeonFloorNotice {
                        delve_id: id.clone(),
                        name: delve_name_content(def),
                        floor: *floor,
                        total: *total,
                        tier: *tier,
                        mini_boss: mini_boss.clone(),
                        boss_floor: *boss_floor,
                        lift_unlocked: *lift_unlocked,
                        way_down: *way_down,
                    });
                }
            }
        }
    }

    fn tick(&mut self, dt: f32) {
        for (_, flash) in &mut self.enrage_flash {
            *flash -= dt;
        }
        self.enrage_flash.retain(|(_, flash)| *flash > 0.0);
        if let Some((_, remaining)) = &mut self.kill_banner {
            *remaining -= dt;
        }
        if self.kill_banner.as_ref().is_some_and(|(_, t)| *t <= 0.0) {
            self.kill_banner = None;
        }
        if let Some((_, _, remaining)) = &mut self.phase_banner {
            *remaining -= dt;
        }
        if self.phase_banner.as_ref().is_some_and(|(_, _, t)| *t <= 0.0) {
            self.phase_banner = None;
        }
        if let Some((_, remaining)) = &mut self.delve_notice {
            *remaining -= dt;
        }
        if self.delve_notice.as_ref().is_some_and(|(_, t)| *t <= 0.0) {
            self.delve_notice = None;
        }
        if let Some((_, remaining)) = &mut self.notice {
            *remaining -= dt;
        }
        if self.notice.as_ref().is_some_and(|(_, t)| *t <= 0.0) {
            self.notice = None;
        }
    }

    fn set_flash(&mut self, id: &'static str, time: f32) {
        if let Some(entry) = self.enrage_flash.iter_mut().find(|entry| entry.0 == id) {
            entry.1 = entry.1.max(time);
        } else {
            self.enrage_flash.push((id, time));
        }
    }

    fn set_bars(&mut self, bars: Vec<BossBarSnapshot>) {
        for bar in &bars {
            let was_enraged = self
                .prev_enraged
                .iter()
                .find(|entry| entry.0 == bar.id)
                .map(|entry| entry.1);
            if was_enraged == Some(false) && bar.enraged {
                self.set_flash(bar.id, 1.2);
            }
        }
        self.prev_enraged
            .retain(|entry| bars.iter().any(|bar| bar.id == entry.0));
        for bar in &bars {
            if let Some(entry) = self
                .prev_enraged
                .iter_mut()
                .find(|entry| entry.0 == bar.id)
            {
                entry.1 = bar.enraged;
            } else {
                self.prev_enraged.push((bar.id, bar.enraged));
            }
        }
        self.bars = bars;
    }
}

fn bar_fill_color(kind: BossKind, enraged: bool) -> Color {
    let (r, g, b) = if enraged {
        match kind {
            BossKind::MiniBoss => (1.0, 0.36, 0.08),
            BossKind::StoryBoss => (1.0, 0.28, 0.08),
            BossKind::WorldBoss => (0.95, 0.12, 0.45),
        }
    } else {
        match kind {
            BossKind::MiniBoss => (0.84, 0.62, 0.18),
            BossKind::StoryBoss => (0.72, 0.14, 0.11),
            BossKind::WorldBoss => (0.55, 0.18, 0.72),
        }
    };
    Color::Rgba(r, g, b, 0.95)
}

fn bar_text_color(kind: BossKind, enraged: bool) -> Color {
    if enraged {
        Color::Rgba(1.0, 0.78, 0.38, 1.0)
    } else {
        match kind {
            BossKind::MiniBoss => Color::Rgba(1.0, 0.94, 0.72, 1.0),
            BossKind::StoryBoss => Color::Rgba(1.0, 0.92, 0.86, 1.0),
            BossKind::WorldBoss => Color::Rgba(0.94, 0.84, 1.0, 1.0),
        }
    }
}

pub(super) fn update(
    state: &mut BossFeedbackState,
    ids: &mut Ids,
    fonts: &Fonts,
    client: &Client,
    i18n: &Localization,
    dt: Duration,
    ui: &mut UiCell<'_>,
) {
    state.tick(dt.as_secs_f32());

    let player_pos = client.position().unwrap_or_else(vek::Vec3::zero);
    let mut candidates: Vec<(f32, BossBarSnapshot)> = {
        let ecs = client.state().ecs();
        let entities = ecs.entities();
        let stats = ecs.read_storage::<Stats>();
        let healths = ecs.read_storage::<Health>();
        let positions = ecs.read_storage::<Pos>();
        let inventories = client.inventories();
        let local_inventory = inventories.get(client.entity());
        let mut found = Vec::new();
        for (_entity, stats, health, pos) in (&entities, &stats, &healths, &positions).join() {
            if health.is_dead || health.current() <= 0.0 {
                continue;
            }
            let Some(def) = boss_for_content(&stats.name) else {
                continue;
            };
            let dist2 = pos.0.distance_squared(player_pos);
            if dist2 <= BOSS_ENGAGE_RANGE * BOSS_ENGAGE_RANGE {
                let fraction = health.fraction().clamp(0.0, 1.0);
                let phase = if second_phase_for(def.id)
                    .is_some_and(|phase| fraction <= phase.health_fraction)
                {
                    2
                } else {
                    1
                };
                let has_shard = def.shard_item.is_some_and(|shard| {
                    local_inventory.is_some_and(|inventory| {
                        inventory.slots_with_id().any(|(_, slot)| {
                            slot.as_ref().is_some_and(|item| {
                                item.item_definition_id().itemdef_id() == Some(shard)
                            })
                        })
                    })
                });
                found.push((
                    dist2,
                    BossBarSnapshot {
                        id: def.id,
                        name: i18n.get_content(&stats.name),
                        level: def.level,
                        fraction,
                        phase,
                        enraged: fraction < 0.5,
                        kind: def.kind,
                        scale: state
                            .scales
                            .iter()
                            .find(|entry| entry.0 == def.id)
                            .map_or(1.0, |entry| entry.1),
                        has_shard,
                    },
                ));
            }
        }
        found
    };
    candidates.sort_by(|(a, _), (b, _)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    candidates.truncate(MAX_BOSS_BARS);
    state.set_bars(candidates.into_iter().map(|(_, bar)| bar).collect());

    for (i, bar) in state.bars.iter().enumerate() {
        let y = 32.0 + i as f64 * BOSS_BAR_STEP;
        let (bg_id, fill_id, name_id, scale_id, flash_id, shard_id) = if i == 0 {
            (
                ids.boss_bar_bg,
                ids.boss_bar_fill,
                ids.boss_bar_name,
                ids.boss_bar_scale,
                ids.boss_enrage_flash,
                ids.boss_bar_shard,
            )
        } else {
            (
                ids.boss_bar2_bg,
                ids.boss_bar2_fill,
                ids.boss_bar2_name,
                ids.boss_bar2_scale,
                ids.boss_bar2_enrage_flash,
                ids.boss_bar2_shard,
            )
        };

        Rectangle::fill_with(
            [BOSS_BAR_WIDTH, BOSS_BAR_HEIGHT],
            Color::Rgba(0.04, 0.04, 0.05, 0.84),
        )
        .mid_top_with_margin_on(ui.window, y)
        .set(bg_id, ui);

        let fill_w = (BOSS_BAR_WIDTH - 8.0) * f64::from(bar.fraction);
        if fill_w > 0.0 {
            Rectangle::fill_with(
                [fill_w, BOSS_BAR_HEIGHT - 8.0],
                bar_fill_color(bar.kind, bar.enraged),
            )
            .top_left_with_margins_on(bg_id, 4.0, 4.0)
            .set(fill_id, ui);
        }

        let title = format!("{}   Level {}   Phase {}/2", bar.name, bar.level, bar.phase);
        Text::new(&title)
            .font_id(fonts.cyri.conrod_id)
            .font_size(fonts.cyri.scale(18))
            .color(bar_text_color(bar.kind, bar.enraged))
            .mid_top_with_margin_on(ui.window, y - 22.0)
            .set(name_id, ui);

        // Gold shard icon inside the bar when the player holds the shard.
        if bar.has_shard {
            Rectangle::fill_with([12.0, 12.0], Color::Rgba(0.96, 0.82, 0.32, 0.96))
                .top_left_with_margins_on(bg_id, 6.0, 6.0)
                .set(shard_id, ui);
        }

        // Party size multiplier on the right end of the health bar.
        let scale_args = i18n::fluent_args! { "factor" => format!("{:.2}", bar.scale) };
        let scale_text = i18n.get_msg_ctx("hud-boss-party-scale", &scale_args);
        Text::new(scale_text.as_ref())
            .font_id(fonts.cyri.conrod_id)
            .font_size(fonts.cyri.scale(14))
            .color(bar_text_color(bar.kind, bar.enraged))
            .top_right_with_margins_on(bg_id, 5.0, 8.0)
            .set(scale_id, ui);

        let flash = state
            .enrage_flash
            .iter()
            .find(|entry| entry.0 == bar.id)
            .map_or(0.0, |entry| entry.1)
            .min(1.0);
        if flash > 0.0 {
            Rectangle::fill_with(
                [BOSS_BAR_WIDTH, BOSS_BAR_HEIGHT],
                Color::Rgba(1.0, 0.35, 0.08, 0.5 * flash),
            )
            .mid_top_with_margin_on(ui.window, y)
            .set(flash_id, ui);
        }
    }

    let extra_y = state.bars.len().saturating_sub(1) as f64 * BOSS_BAR_STEP;

    if let Some((raw_name, remaining)) = &state.kill_banner {
        let alpha = remaining.clamp(0.0, 1.0);
        let display_name = boss_for_name(raw_name)
            .map(|def| i18n.get_content(&boss_name_content(def)))
            .unwrap_or_else(|| raw_name.clone());
        let args = i18n::fluent_args! { "name" => display_name };
        let text = i18n.get_msg_ctx("hud-boss-kill_banner", &args);
        Rectangle::fill_with([520.0, 36.0], Color::Rgba(0.04, 0.03, 0.03, 0.8 * alpha))
            .mid_top_with_margin_on(ui.window, 68.0 + extra_y)
            .set(ids.boss_kill_banner_bg, ui);
        Text::new(text.as_ref())
            .font_id(fonts.cyri.conrod_id)
            .font_size(fonts.cyri.scale(22))
            .color(Color::Rgba(1.0, 0.78, 0.35, alpha))
            .mid_top_with_margin_on(ids.boss_kill_banner_bg, 6.0)
            .set(ids.boss_kill_banner_text, ui);
    }

    if let Some((raw_name, phase, remaining)) = &state.phase_banner {
        let alpha = remaining.clamp(0.0, 1.0);
        let display_name = boss_for_name(raw_name)
            .map(|def| i18n.get_content(&boss_name_content(def)))
            .unwrap_or_else(|| raw_name.clone());
        let args = i18n::fluent_args! { "name" => display_name, "phase" => *phase };
        let text = i18n.get_msg_ctx("hud-boss-phase-change", &args);
        Rectangle::fill_with([520.0, 36.0], Color::Rgba(0.08, 0.03, 0.12, 0.85 * alpha))
            .mid_top_with_margin_on(ui.window, 68.0 + extra_y)
            .set(ids.boss_phase_banner_bg, ui);
        Text::new(text.as_ref())
            .font_id(fonts.cyri.conrod_id)
            .font_size(fonts.cyri.scale(22))
            .color(Color::Rgba(0.86, 0.68, 1.0, alpha))
            .mid_top_with_margin_on(ids.boss_phase_banner_bg, 6.0)
            .set(ids.boss_phase_banner_text, ui);
    }

    if let Some((text, remaining)) = &state.notice {
        let alpha = remaining.clamp(0.0, 1.0);
        Rectangle::fill_with([420.0, 30.0], Color::Rgba(0.03, 0.04, 0.06, 0.78 * alpha))
            .mid_top_with_margin_on(ui.window, 112.0 + extra_y)
            .set(ids.boss_notice_bg, ui);
        Text::new(text)
            .font_id(fonts.cyri.conrod_id)
            .font_size(fonts.cyri.scale(17))
            .color(Color::Rgba(0.72, 0.95, 1.0, alpha))
            .mid_top_with_margin_on(ids.boss_notice_bg, 5.0)
            .set(ids.boss_notice_text, ui);
    }

    if let Some((content, remaining)) = &state.delve_notice {
        let alpha = remaining.clamp(0.0, 1.0);
        let text = i18n.get_content(content);
        Rectangle::fill_with([620.0, 34.0], Color::Rgba(0.04, 0.06, 0.05, 0.86 * alpha))
            .mid_top_with_margin_on(ui.window, 184.0 + extra_y)
            .set(ids.boss_delve_notice_bg, ui);
        Text::new(text.as_ref())
            .font_id(fonts.cyri.conrod_id)
            .font_size(fonts.cyri.scale(18))
            .color(Color::Rgba(0.82, 1.0, 0.76, alpha))
            .mid_top_with_margin_on(ids.boss_delve_notice_bg, 5.0)
            .set(ids.boss_delve_notice_text, ui);
    }

    // Deep dungeon floor HUD: floor/total, depth tier, mini-boss line, boss
    // floor, and a small map that always marks the way down.
    if let Some(notice) = &state.dungeon_floor
        && let Some(def) = delve(&notice.delve_id)
        && delve_inside(player_pos.xy()).is_some_and(|d| d.id == def.id)
    {
        let name = i18n.get_content(&notice.name);
        let mut line = format!(
            "{}   Floor {}/{}   Depth tier {}",
            name, notice.floor, notice.total, notice.tier
        );
        if !notice.mini_boss.is_empty() {
            line.push_str(&format!("   Mini-boss: {}", notice.mini_boss));
        }
        if notice.boss_floor {
            line.push_str("   BOSS FLOOR");
        }
        if notice.lift_unlocked {
            line.push_str("   Lift open");
        }
        if notice.way_down {
            line.push_str("   Way down marked");
        } else {
            line.push_str("   Boss floor marked");
        }
        Rectangle::fill_with([660.0, 62.0], Color::Rgba(0.04, 0.05, 0.08, 0.88))
            .mid_top_with_margin_on(ui.window, 224.0 + extra_y)
            .set(ids.boss_dungeon_panel_bg, ui);
        Text::new(&line)
            .font_id(fonts.cyri.conrod_id)
            .font_size(fonts.cyri.scale(16))
            .color(Color::Rgba(0.9, 0.92, 1.0, 1.0))
            .top_left_with_margins_on(ids.boss_dungeon_panel_bg, 7.0, 10.0)
            .set(ids.boss_dungeon_panel_text, ui);
        Rectangle::fill_with([150.0, 34.0], Color::Rgba(0.02, 0.03, 0.05, 0.92))
            .top_right_with_margins_on(ids.boss_dungeon_panel_bg, 8.0, 8.0)
            .set(ids.boss_dungeon_map_bg, ui);
        let map = dungeon_for_delve(def.id)
            .and_then(|dungeon| dungeon_floor_map(dungeon, notice.floor as usize));
        let (way_x, way_y) = map.map_or((0.86, 0.8), |map| (map.way_down[0], map.way_down[1]));
        Rectangle::fill_with([8.0, 8.0], Color::Rgba(1.0, 0.82, 0.25, 1.0))
            .top_left_with_margins_on(
                ids.boss_dungeon_map_bg,
                (way_y * 18.0).clamp(4.0, 22.0) as f64,
                (way_x * 130.0).clamp(4.0, 136.0) as f64,
            )
            .set(ids.boss_dungeon_map_way, ui);
        if notice.lift_unlocked {
            Rectangle::fill_with([8.0, 8.0], Color::Rgba(0.3, 0.75, 1.0, 1.0))
                .top_left_with_margins_on(ids.boss_dungeon_map_bg, 22.0, 8.0)
                .set(ids.boss_dungeon_map_lift, ui);
        }
        if notice.boss_floor {
            Rectangle::fill_with([8.0, 8.0], Color::Rgba(1.0, 0.25, 0.2, 1.0))
                .top_left_with_margins_on(ids.boss_dungeon_map_bg, 22.0, 90.0)
                .set(ids.boss_dungeon_map_boss, ui);
        }
    }

    if let Some((realm, hazard)) = realm_hazard_at(player_pos.xy()) {
        let warning = i18n.get_content(&realm_hazard_warning_content(realm, hazard));
        Rectangle::fill_with([640.0, 32.0], Color::Rgba(0.14, 0.02, 0.02, 0.86))
            .mid_top_with_margin_on(ui.window, 148.0 + extra_y)
            .set(ids.boss_hazard_bg, ui);
        Text::new(warning.as_ref())
            .font_id(fonts.cyri.conrod_id)
            .font_size(fonts.cyri.scale(18))
            .color(Color::Rgba(1.0, 0.68, 0.35, 1.0))
            .mid_top_with_margin_on(ids.boss_hazard_bg, 5.0)
            .set(ids.boss_hazard_text, ui);
    }
}
