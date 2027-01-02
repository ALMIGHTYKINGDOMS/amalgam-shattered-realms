use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::kingdom::{
    ArmyPhase, BuildingKind, ContractKind, KingdomOffice, KingdomRole, KingdomShortage,
    KingdomView, TownNeedKind, UnitKind,
};
use common::nobility::GuildTrade;
use vek::Vec3;
use std::cell::RefCell;
use common::uuid::Uuid;
use conrod_core::{
    Borderable, Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text, TextBox},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct Ids {
        bg,
        border,
        title,
        texts[],
        status_tip_bg,
        status_tip_border,
        status_tip_text,
        recruit_btn,
        unit_militia_btn,
        unit_archer_btn,
        unit_knight_btn,
        war_target_btns[],
        trade_target_btns[],
        accept_trade_btns[],
        heir_btns[],
        abdicate_btn,
        tax_track,
        tax_knob,
        contract_btns[],
        foreign_trade_btn,
        upgrade_btns[],
        job_cancel_btns[],
        expand_btn,
        town_upgrade_btns[],
        play_btn,
        festival_btn,
        enchant_btn,
        need_btns[],
        role_btns[],
        found_name_input,
        found_btn,
        peace_btn,
        rally_btn,
        pay_btns[],
        guild_btns[],
        sign_pact_btns[],
        break_pact_btns[],
        call_festival_btns[],
        fine_btns[],
        release_btns[],
        retinue_btns[],
        close_btn,
    }
}

/// Responsive Kingdom page layout for 1280x720 and 720x1600 windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelLayout {
    pub width: f64,
    pub height: f64,
    pub wrap_width: f64,
    pub text_bottom: f64,
    pub visible_lines: usize,
}

pub fn panel_layout(window_w: f64, window_h: f64) -> PanelLayout {
    let width = (window_w - 48.0).clamp(320.0, 880.0);
    let height = (window_h - 48.0).clamp(320.0, 1400.0);
    let text_bottom = (height - 470.0).max(110.0);
    let visible_lines = (((text_bottom - 46.0) / 16.5).floor().max(1.0)) as usize;
    PanelLayout {
        width,
        height,
        wrap_width: width - 44.0,
        text_bottom,
        visible_lines,
    }
}

#[derive(WidgetCommon)]
pub struct KingdomPanel<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    view: Option<&'a KingdomView>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> KingdomPanel<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        i18n: &'a Localization,
        view: Option<&'a KingdomView>,
    ) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            view,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
    found_name: RefCell<String>,
    selected_need: RefCell<Option<TownNeedKind>>,
}

pub enum Event {
    RecruitVillager,
    RecruitUnit(UnitKind),
    DeclareWar(Uuid),
    MakePeace,
    RallyArmy,
    OfferTradePact(Uuid),
    AcceptTradePact(Uuid),
    SetHeir(Uuid),
    Abdicate,
    SetTaxRate(u32),
    DeliverContract(Uuid),
    FoundKingdom(String),
    UpgradeBuilding(BuildingKind),
    StartExpansion,
    CancelBuildJob(Uuid),
    UpgradeTownBuilding(Vec3<i32>),
    PutOnPlay,
    HoldFestival,
    EnchantGear,
    FocusNeed(TownNeedKind),
    AssignOffice(KingdomOffice),
    UnassignOffice(KingdomOffice),
    PayNoble(u32),
    InviteGuild(GuildTrade),
    SignTradePact(Uuid),
    BreakTradePact(Uuid),
    CallFestival(u32),
    FinePrisoner(Uuid),
    ReleasePrisoner(Uuid),
    ViewRetinue(u32),
    Close,
}

fn role_label(i18n: &Localization, role: Option<KingdomRole>) -> String {
    i18n.get_msg(match role {
        Some(KingdomRole::Owner) => "hud-kingdom-role-owner",
        Some(KingdomRole::Officer) => "hud-kingdom-role-officer",
        Some(KingdomRole::Member) => "hud-kingdom-role-member",
        None => "hud-kingdom-role-none",
    })
    .to_string()
}

fn unit_name(i18n: &Localization, id: &str) -> String {
    let key = match UnitKind::from_id(id) {
        Some(kind) => kind.name_key(),
        None => return id.to_string(),
    };
    i18n.get_msg(key).to_string()
}

impl Widget for KingdomPanel<'_> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
            found_name: RefCell::new(String::new()),
            selected_need: RefCell::new(None),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();

        let (window_w, window_h) = ui
            .rect_of(ui.window)
            .map(|rect| (rect.right() - rect.left(), rect.bottom() - rect.top()))
            .unwrap_or((1280.0, 720.0));
        let layout = panel_layout(window_w, window_h);
        Rectangle::fill_with(
            [layout.width, layout.height],
            Color::Rgba(0.07, 0.06, 0.09, 0.96),
        )
        .middle_of(ui.window)
        .set(state.ids.bg, ui);
        Rectangle::outline([layout.width, layout.height])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);

        let mut lines: Vec<String> = Vec::new();
        let mut need_lines: Vec<(usize, TownNeedKind)> = Vec::new();
        let mut status_hover: Option<String> = None;
        let mut status_index: Option<usize> = None;
        let title = if let Some(view) = self.view {
            self.i18n
                .get_msg_ctx(
                    "hud-kingdom-title",
                    &i18n::fluent_args! {
                        "name" => view.name.clone(),
                    },
                )
                .to_string()
        } else {
            self.i18n.get_msg("hud-kingdom-title-none").to_string()
        };
        if let Some(view) = self.view {
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-owner",
                        &i18n::fluent_args! {
                            "owner" => view.owner_alias.clone(),
                        },
                    )
                    .to_string(),
            );
            lines.push(format!(
                "{}: {}",
                self.i18n.get_msg("hud-kingdom-role-label"),
                role_label(self.i18n, view.viewer_role)
            ));
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-stats",
                        &i18n::fluent_args! {
                            "level" => view.level.to_string(),
                            "treasury" => view.treasury.to_string(),
                        },
                    )
                    .to_string(),
            );
            // Round 6 Kingdom page data: districts, retinue, guild masters,
            // festival state and prisoners from the live kingdom view.
            for district in view.districts.iter().take(4) {
                let festival = district
                    .active_festival
                    .as_ref()
                    .map(|festival| format!("festival day {}", festival.day))
                    .unwrap_or_else(|| "no festival".to_string());
                let corrupt = if district.noble_corrupt { " | CORRUPT" } else { "" };
                let feud = if district.in_feud { " | FEUD" } else { "" };
                lines.push(format!(
                    "District {} {}: lord {} | retinue {} | guild {} | {} | crime {} | castle {:?}{corrupt}{feud}",
                    district.district_id,
                    district.name,
                    if district.owner_name.is_empty() { "none" } else { &district.owner_name },
                    district.retinue_size,
                    if district.guild_master.is_empty() { "none" } else { &district.guild_master },
                    festival,
                    district.crime,
                    district.castle_pos,
                ));
            }
            if !view.feuds.is_empty() {
                let feuds = view
                    .feuds
                    .iter()
                    .map(|feud| {
                        format!(
                            "districts {} vs {} until day {}",
                            feud.district_a, feud.district_b, feud.ends_day
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                lines.push(format!("Feuds: {feuds}"));
            }
            if !view.guilds.is_empty() {
                let masters = view
                    .guilds
                    .iter()
                    .map(|guild| format!("{} ({})", guild.master_name, guild.trade.label()))
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(format!("Guild masters: {masters}"));
            }
            if let Some(festival) = &view.active_festival {
                lines.push(format!(
                    "Festival: day {} in {} | decorations {} | +{}% market | +{}% stalls | music at {:?} | cost {} coins",
                    festival.day,
                    festival.district_name,
                    festival.decorations,
                    festival.market_bonus_percent,
                    festival.stall_bonus_percent,
                    festival.music_pos,
                    festival.cost_coins,
                ));
            } else {
                lines.push("Festival: none today".to_string());
            }
            if !view.jails.is_empty() {
                for jail in view.jails.iter().take(3) {
                    lines.push(format!(
                        "Prisoner {}: {} | {} days | fine {} coins (jail {})",
                        jail.offender_name,
                        jail.crime.key(),
                        jail.days_remaining,
                        jail.fine_coins,
                        jail.id,
                    ));
                }
            }
            if view.is_foreign {
                lines.push(self.i18n.get_msg("hud-kingdom-foreign").to_string());
            }
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-ruler",
                        &i18n::fluent_args! {
                            "ruler" => view.ruler_alias.clone(),
                            "dynasty" => view.dynasty_name.clone(),
                        },
                    )
                    .to_string(),
            );
            let heir_name = view
                .heir
                .as_ref()
                .map(|heir| heir.alias.clone())
                .unwrap_or_else(|| self.i18n.get_msg("hud-kingdom-heir-none").to_string());
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-heir",
                        &i18n::fluent_args! {
                            "heir" => heir_name,
                            "days" => view.heir_absent_days.to_string(),
                        },
                    )
                    .to_string(),
            );
            let growth_text = if view.growth_allowed {
                self.i18n.get_msg("hud-kingdom-growth-allowed").to_string()
            } else {
                self.i18n.get_msg("hud-kingdom-growth-blocked").to_string()
            };
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-tax",
                        &i18n::fluent_args! {
                            "rate" => view.tax_rate.to_string(),
                            "max" => view.max_tax_rate.to_string(),
                            "happiness" => view.happiness.to_string(),
                            "threshold" => view.growth_happiness_threshold.to_string(),
                            "growth" => growth_text,
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-happiness-sources",
                        &i18n::fluent_args! {
                            "base" => view.base_happiness.to_string(),
                            "tax" => view.tax_happiness.to_string(),
                            "tavern" => view.tavern_happiness.to_string(),
                            "full" => view.full_storehouse_happiness.to_string(),
                        },
                    )
                    .to_string(),
            );
            status_index = Some(lines.len());
            if view.status_shortages.is_empty() {
                lines.push(self.i18n.get_msg("hud-kingdom-status-ok").to_string());
            } else {
                let short = view
                    .status_shortages
                    .iter()
                    .map(|shortage| self.i18n.get_msg(shortage.label_key()).to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-status-short",
                            &i18n::fluent_args! { "short" => short },
                        )
                        .to_string(),
                );
                let reasons = view
                    .status_shortages
                    .iter()
                    .map(|shortage| match shortage {
                        KingdomShortage::Villagers => self
                            .i18n
                            .get_msg_ctx(
                                shortage.reason_key(),
                                &i18n::fluent_args! {
                                    "villagers" => view.villagers.to_string(),
                                    "capacity" => view.villager_capacity.to_string(),
                                    "town" => view.town_villagers.to_string(),
                                },
                            )
                            .to_string(),
                        KingdomShortage::Treasury => self
                            .i18n
                            .get_msg_ctx(
                                shortage.reason_key(),
                                &i18n::fluent_args! {
                                    "treasury" => view.treasury.to_string(),
                                    "cost" => view.min_unit_cost.to_string(),
                                },
                            )
                            .to_string(),
                        KingdomShortage::Upkeep => self
                            .i18n
                            .get_msg_ctx(
                                shortage.reason_key(),
                                &i18n::fluent_args! {
                                    "upkeep" => view.upkeep.to_string(),
                                    "treasury" => view.treasury.to_string(),
                                },
                            )
                            .to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                status_hover = Some(reasons);
            }
            let capital = view
                .capital
                .map(|pos| format!("{}, {}, {}", pos.x, pos.y, pos.z))
                .unwrap_or_else(|| "-".to_string());
            let built = self.i18n.get_msg("hud-kingdom-built").to_string();
            let not_built = self.i18n.get_msg("hud-kingdom-not-built").to_string();
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-buildings",
                        &i18n::fluent_args! {
                            "capital" => capital,
                            "barracks" => if view.barracks.is_some() { built.clone() } else { not_built.clone() },
                            "storehouse" => if view.storehouse_upgrade.is_some() { built.clone() } else { not_built.clone() },
                        },
                    )
                    .to_string(),
            );
            let level_by_kind = |kind: BuildingKind| {
                view.building_levels
                    .iter()
                    .find(|building| building.kind == kind)
                    .map(|building| building.level.to_string())
                    .unwrap_or_else(|| "1".to_string())
            };
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-building-levels",
                        &i18n::fluent_args! {
                            "farm" => level_by_kind(BuildingKind::Farm),
                            "mine" => level_by_kind(BuildingKind::Mine),
                            "storehouse" => level_by_kind(BuildingKind::Storehouse),
                            "barracks" => level_by_kind(BuildingKind::Barracks),
                            "town_hall" => level_by_kind(BuildingKind::TownHall),
                            "job_time" => view.job_time_percent.to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-new-buildings",
                        &i18n::fluent_args! {
                            "mine" => if view.mine.is_some() { built.clone() } else { not_built.clone() },
                            "sawmill" => if view.sawmill.is_some() { built.clone() } else { not_built.clone() },
                            "quarry" => if view.quarry.is_some() { built.clone() } else { not_built.clone() },
                            "tavern" => if view.tavern.is_some() { built.clone() } else { not_built.clone() },
                            "walls" => view.wall_count.to_string(),
                            "max_walls" => view.max_walls.to_string(),
                            "gates" => view.gate_count.to_string(),
                            "max_gates" => view.max_gates.to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-claim",
                        &i18n::fluent_args! {
                            "size" => view.claim.side_length().to_string(),
                            "x" => view.claim.center.x.to_string(),
                            "y" => view.claim.center.y.to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-farms",
                        &i18n::fluent_args! {
                            "farms" => view.farm_count.to_string(),
                            "max_farms" => view.max_farms.to_string(),
                            "villagers" => view.villagers.to_string(),
                            "capacity" => view.villager_capacity.to_string(),
                            "max_villagers" => view.max_villagers.to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-worker-jobs",
                        &i18n::fluent_args! {
                            "farm" => view.farm_workers.to_string(),
                            "mine" => view.mine_workers.to_string(),
                            "sawmill" => view.sawmill_workers.to_string(),
                            "quarry" => view.quarry_workers.to_string(),
                            "tavern" => view.tavern_workers.to_string(),
                            "water" => view.water_carriers.to_string(),
                            "haulers" => view.haulers.to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-units",
                        &i18n::fluent_args! {
                            "count" => view.units.len().to_string(),
                            "max" => view.max_units.to_string(),
                            "upkeep" => view.upkeep.to_string(),
                            "town" => view.town_villagers.to_string(),
                        },
                    )
                    .to_string(),
            );
            let members = std::iter::once(format!(
                "{} ({})",
                view.owner_alias,
                role_label(self.i18n, Some(KingdomRole::Owner))
            ))
            .chain(view.members.iter().map(|member| {
                format!(
                    "{} ({})",
                    member.alias,
                    role_label(self.i18n, Some(member.role))
                )
            }))
            .take(5)
            .collect::<Vec<_>>()
            .join(", ");
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-members",
                        &i18n::fluent_args! {
                            "count" => (1 + view.members.len()).to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(format!("- {members}"));
            let storehouse = if view.storehouse.is_empty() {
                self.i18n.get_msg("hud-kingdom-storehouse-empty").to_string()
            } else {
                let items = view
                    .storehouse
                    .iter()
                    .map(|(item, amount)| format!("{item} x{amount}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-storehouse",
                        &i18n::fluent_args! {
                            "items" => items,
                        },
                    )
                    .to_string()
            };
            lines.push(storehouse);
            if view.scholar_workers > 0
                || view.healer_workers > 0
                || view.mage_workers > 0
                || view.officer_workers > 0
            {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-roles",
                            &i18n::fluent_args! {
                                "scholars" => view.scholar_workers.to_string(),
                                "healers" => view.healer_workers.to_string(),
                                "mages" => view.mage_workers.to_string(),
                                "officers" => view.officer_workers.to_string(),
                            },
                        )
                        .to_string(),
                );
            }
            if !view.ledger.is_empty() {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-ledger",
                            &i18n::fluent_args! {
                                "entries" => view.ledger.len().to_string(),
                            },
                        )
                        .to_string(),
                );
                for entry in view.ledger.iter().rev().take(3) {
                    lines.push(
                        self.i18n
                            .get_msg_ctx(
                                "hud-kingdom-ledger-entry",
                                &i18n::fluent_args! {
                                    "day" => entry.day.to_string(),
                                    "coins_in" => entry.coins_in.to_string(),
                                    "coins_out" => entry.coins_out.to_string(),
                                    "label" => entry.label.clone(),
                                },
                            )
                            .to_string(),
                    );
                }
            }
            lines.push(self.i18n.get_msg("hud-kingdom-offices").to_string());
            for office in &view.offices {
                let holder = if office.holder_alias.is_empty() {
                    self.i18n.get_msg("hud-kingdom-office-vacant").to_string()
                } else {
                    office.holder_alias.clone()
                };
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-office",
                            &i18n::fluent_args! {
                                "name" => self.i18n.get_msg(&office.name_key).to_string(),
                                "holder" => holder,
                                "unlock" => self.i18n.get_msg(&office.unlock_key).to_string(),
                            },
                        )
                        .to_string(),
                );
            }
            if !view.diplomacy.is_empty() {
                lines.push(self.i18n.get_msg("hud-kingdom-diplomacy").to_string());
                for entry in &view.diplomacy {
                    lines.push(
                        self.i18n
                            .get_msg_ctx(
                                "hud-kingdom-diplomacy-line",
                                &i18n::fluent_args! {
                                    "name" => entry.name.clone(),
                                    "state" => self.i18n.get_msg(&entry.state_key).to_string(),
                                },
                            )
                            .to_string(),
                    );
                }
            }
            for target in &view.town_need_targets {
                let need_key = target.need.key();
                let line = self
                    .i18n
                    .get_msg_ctx(
                        "hud-kingdom-need-target",
                        &i18n::fluent_args! {
                            "need" => self.i18n.get_msg(need_key).to_string(),
                            "name" => self.i18n.get_msg(&target.name_key).to_string(),
                            "x" => target.pos.x.to_string(),
                            "y" => target.pos.y.to_string(),
                            "z" => target.pos.z.to_string(),
                        },
                    )
                    .to_string();
                need_lines.push((lines.len(), target.need));
                lines.push(line);
            }
            if let Some(selected) = *state.selected_need.borrow()
                && let Some(target) = view
                    .town_need_targets
                    .iter()
                    .find(|target| target.need == selected)
            {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-need-selected",
                            &i18n::fluent_args! {
                                "name" => self.i18n.get_msg(&target.name_key).to_string(),
                                "x" => target.pos.x.to_string(),
                                "y" => target.pos.y.to_string(),
                                "z" => target.pos.z.to_string(),
                            },
                        )
                        .to_string(),
                );
            }
            if view.school_level > 0 || view.builders > 0 || !view.build_jobs.is_empty() {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-builders",
                            &i18n::fluent_args! {
                                "builders" => view.builders.to_string(),
                                "speed" => view.build_speed_percent.to_string(),
                            },
                        )
                        .to_string(),
                );
            }
            for job in view.build_jobs.iter().take(3) {
                let name = if job.is_expansion {
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-job-expand",
                            &i18n::fluent_args! {
                                "size" => (job.target_half_extent * 2 + 1).to_string(),
                            },
                        )
                        .to_string()
                } else {
                    self.i18n.get_msg(&job.name_key).to_string()
                };
                let scaffold = if job.scaffold { " [scaffold]" } else { "" };
                lines.push(format!(
                    "{name} ({}, {}) {job_progress}%{scaffold} [{}/{}]",
                    job.pos.x,
                    job.pos.y,
                    job.work_done,
                    job.required_work,
                    job_progress = job.progress_percent,
                ));
            }
            for building in view.town_buildings.iter().take(4) {
                let stock: u64 = building.stock.iter().map(|(_, amount)| *amount).sum();
                let staff = if building.is_shop {
                    self.i18n
                        .get_msg(if building.staffed {
                            "hud-kingdom-shop-staffed"
                        } else {
                            "hud-kingdom-shop-unstaffed"
                        })
                        .to_string()
                } else {
                    String::new()
                };
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-town-building",
                            &i18n::fluent_args! {
                                "name" => self.i18n.get_msg(&building.name_key).to_string(),
                                "level" => building.level.to_string(),
                                "x" => building.pos.x.to_string(),
                                "y" => building.pos.y.to_string(),
                                "price" => building.price.to_string(),
                                "stock" => stock.to_string(),
                                "staff" => staff,
                            },
                        )
                        .to_string(),
                );
            }
            if view.school_level > 0 {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-school",
                            &i18n::fluent_args! {
                                "level" => view.school_level.to_string(),
                                "students" => view.school_students.to_string(),
                                "jobs" => view.school_job_unlocks.join(", "),
                                "spell" => view.learned_spells.join(", "),
                            },
                        )
                        .to_string(),
                );
            }
            if !view.learned_spells.is_empty() || view.drama_boost_until > 0 || view.festival_boost_until > 0 {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-drama",
                            &i18n::fluent_args! {
                                "boost" => view.drama_boost.to_string(),
                                "until" => view.drama_boost_until.to_string(),
                                "event" => view.drama_event.clone(),
                            },
                        )
                        .to_string(),
                );
            }
            if view.festival_boost_until > 0 {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-festival",
                            &i18n::fluent_args! {
                                "boost" => view.festival_boost.to_string(),
                                "until" => view.festival_boost_until.to_string(),
                            },
                        )
                        .to_string(),
                );
            }
            if let Some(target) = view.expansion_target && view.can_expand {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-job-expand",
                            &i18n::fluent_args! {
                                "size" => (target * 2 + 1).to_string(),
                            },
                        )
                        .to_string(),
                );
            }
            if !view.enchanted_abilities.is_empty() {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-enchanted",
                            &i18n::fluent_args! {
                                "abilities" => view.enchanted_abilities.join(", "),
                            },
                        )
                        .to_string(),
                );
            }
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-storage",
                        &i18n::fluent_args! {
                            "used" => view.storehouse_used.to_string(),
                            "total" => view.storehouse_capacity.to_string(),
                            "bonus" => view.storehouse_upgrade_bonus.to_string(),
                        },
                    )
                    .to_string(),
            );
            lines.push(
                self.i18n
                    .get_msg_ctx(
                        "hud-kingdom-yield",
                        &i18n::fluent_args! {
                            "coins" => view.farm_yield_treasury.to_string(),
                            "amount" => view.farm_yield_item_amount.to_string(),
                            "item" => view.farm_yield_item.clone(),
                        },
                    )
                    .to_string(),
            );
            for unit in &view.unit_options {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-unit-stats",
                            &i18n::fluent_args! {
                                "name" => self.i18n.get_msg(&unit.name_key).to_string(),
                                "cost" => unit.cost.to_string(),
                                "upkeep" => unit.upkeep.to_string(),
                                "attack" => unit.attack.to_string(),
                                "defense" => unit.defense.to_string(),
                                "health" => unit.health.to_string(),
                            },
                        )
                        .to_string(),
                );
            }
            if let Some(war) = &view.war {
                let side = self
                    .i18n
                    .get_msg(if war.is_attacker {
                        "hud-kingdom-war-side-attacker"
                    } else {
                        "hud-kingdom-war-side-defender"
                    })
                    .to_string();
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-war",
                            &i18n::fluent_args! {
                                "enemy" => war.enemy_name.clone(),
                                "side" => side,
                                "score" => war.siege_score.to_string(),
                                "capture" => war.capture_score.to_string(),
                                "deadline" => war.deadline_day.to_string(),
                            },
                        )
                        .to_string(),
                );
                let army = match view.army_phase {
                    Some(ArmyPhase::Rally) => self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-army-rallying",
                            &i18n::fluent_args! {
                                "count" => view.units.len().min(view.army_max_units as usize).to_string(),
                                "max" => view.army_max_units.to_string(),
                            },
                        )
                        .to_string(),
                    Some(ArmyPhase::March) => self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-army-marching",
                            &i18n::fluent_args! {
                                "target" => war.enemy_name.clone(),
                            },
                        )
                        .to_string(),
                    None => self.i18n.get_msg("hud-kingdom-army-idle").to_string(),
                };
                lines.push(army);
            } else {
                lines.push(self.i18n.get_msg("hud-kingdom-war-none").to_string());
            }
            if view.war_targets.is_empty() {
                lines.push(self.i18n.get_msg("hud-kingdom-war-targets-none").to_string());
            } else {
                for target in view.war_targets.iter().take(3) {
                    lines.push(
                        self.i18n
                            .get_msg_ctx(
                                "hud-kingdom-war-target",
                                &i18n::fluent_args! {
                                    "name" => target.name.clone(),
                                    "x" => target.claim.center.x.to_string(),
                                    "y" => target.claim.center.y.to_string(),
                                    "gap" => target.gap.to_string(),
                                },
                            )
                            .to_string(),
                    );
                }
            }
            if view.trade_pacts.is_empty() && view.outgoing_trade_offers.is_empty() && view.incoming_trade_offers.is_empty() {
                lines.push(self.i18n.get_msg("hud-kingdom-trade-none").to_string());
            } else {
                for pact in view.trade_pacts.iter().take(2) {
                    lines.push(
                        self.i18n
                            .get_msg_ctx(
                                "hud-kingdom-trade-pact",
                                &i18n::fluent_args! {
                                    "partner" => pact.partner_name.clone(),
                                    "next" => pact.next_caravan_day.to_string(),
                                    "goods" => pact.goods_item.clone(),
                                    "amount" => pact.goods_amount.to_string(),
                                    "coins" => pact.payout_coins.to_string(),
                                },
                            )
                            .to_string(),
                    );
                }
                for offer in view.outgoing_trade_offers.iter().take(1) {
                    lines.push(
                        self.i18n
                            .get_msg_ctx(
                                "hud-kingdom-trade-outgoing",
                                &i18n::fluent_args! {
                                    "name" => offer.name.clone(),
                                    "day" => offer.day.to_string(),
                                },
                            )
                            .to_string(),
                    );
                }
                for offer in view.incoming_trade_offers.iter().take(2) {
                    lines.push(
                        self.i18n
                            .get_msg_ctx(
                                "hud-kingdom-trade-incoming",
                                &i18n::fluent_args! {
                                    "name" => offer.name.clone(),
                                },
                            )
                            .to_string(),
                    );
                }
            }
            if view.contracts.is_empty() {
                lines.push(self.i18n.get_msg("hud-kingdom-contracts-none").to_string());
            } else {
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            "hud-kingdom-contracts",
                            &i18n::fluent_args! {
                                "count" => view.contracts.len().to_string(),
                            },
                        )
                        .to_string(),
                );
                for contract in view.contracts.iter().take(3) {
                    lines.push(
                        self.i18n
                            .get_msg_ctx(
                                "hud-kingdom-contract-row",
                                &i18n::fluent_args! {
                                    "kind" => self.i18n.get_msg(contract.kind.label_key()).to_string(),
                                    "target" => contract.target.clone(),
                                    "progress" => contract.progress.to_string(),
                                    "required" => contract.required.to_string(),
                                    "reward" => contract.reward.to_string(),
                                },
                            )
                            .to_string(),
                    );
                }
            }
            for entry in view.log.iter().rev().take(3).rev() {
                let detail = if entry.kind == common::kingdom::KingdomLogKind::UnitRecruited {
                    unit_name(self.i18n, &entry.detail)
                } else {
                    entry.detail.clone()
                };
                lines.push(
                    self.i18n
                        .get_msg_ctx(
                            entry.kind.key(),
                            &i18n::fluent_args! {
                                "day" => entry.day.to_string(),
                                "detail" => detail.clone(),
                                "unit" => detail,
                            },
                        )
                        .to_string(),
                );
            }
        } else {
            lines.push(self.i18n.get_msg("hud-kingdom-no-kingdom").to_string());
            lines.push(self.i18n.get_msg("hud-kingdom-banner-hint").to_string());
            lines.push(self.i18n.get_msg("hud-kingdom-found-hint").to_string());
        }
        lines.push(self.i18n.get_msg("hud-kingdom-hint").to_string());

        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(24))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 20.0, 14.0)
            .set(state.ids.title, ui);

        let hint_index = lines.len().saturating_sub(1);
        let mut status_y = None;
        for (i, line) in lines.iter().enumerate() {
            let y = 46.0 + i as f64 * 16.5;
            if y > layout.text_bottom || i >= layout.visible_lines {
                break;
            }
            if status_index == Some(i) {
                status_y = Some(y);
            }
            let color = if i == hint_index {
                Color::Rgba(0.75, 0.78, 0.85, 1.0)
            } else if status_index == Some(i) {
                Color::Rgba(1.0, 0.78, 0.35, 1.0)
            } else {
                TEXT_COLOR
            };
            Text::new(line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(10))
                .color(color)
                .top_left_with_margins_on(state.ids.bg, 22.0, y)
                .w(layout.wrap_width)
                .set(state.ids.texts[i], ui);
        }

        for (i, (line_index, need)) in need_lines.iter().enumerate() {
            let y = 46.0 + *line_index as f64 * 16.5;
            if y > 558.0 {
                break;
            }
            if Button::image(self.imgs.pixel)
                .w_h(842.0, 16.0)
                .top_left_with_margins_on(state.ids.bg, 20.0, y - 1.0)
                .label("")
                .image_color(Color::Rgba(0.18, 0.15, 0.28, 0.42))
                .label_color(Color::Rgba(0.0, 0.0, 0.0, 0.0))
                .set(state.ids.need_btns[i], ui)
                .was_clicked()
            {
                *state.selected_need.borrow_mut() = Some(*need);
                events.push(Event::FocusNeed(*need));
            }
        }

        if let (Some(y), Some(reason)) = (status_y, status_hover) {
            let hovered = ui
                .rect_of(state.ids.texts[status_index.unwrap_or(0)])
                .is_some_and(|rect| rect.is_over(ui.global_input().current.mouse.xy));
            if hovered {
                let reason_lines = reason.lines().count().max(1) as f64;
                let tip_height = 12.0 + reason_lines * 15.0;
                Rectangle::fill_with(
                    [676.0, tip_height],
                    Color::Rgba(0.03, 0.03, 0.05, 0.98),
                )
                .top_left_with_margins_on(state.ids.bg, 22.0, y + 19.0)
                .set(state.ids.status_tip_bg, ui);
                Rectangle::outline([676.0, tip_height])
                    .color(UI_HIGHLIGHT_0)
                    .top_left_with_margins_on(state.ids.bg, 22.0, y + 19.0)
                    .set(state.ids.status_tip_border, ui);
                Text::new(&reason)
                    .font_id(self.fonts.cyri.conrod_id)
                    .font_size(self.fonts.cyri.scale(11))
                    .color(TEXT_COLOR)
                    .top_left_with_margins_on(state.ids.bg, 30.0, y + 25.0)
                    .w(660.0)
                    .set(state.ids.status_tip_text, ui);
            }
        }

        let can_command = self.view.is_some_and(|view| {
            matches!(
                view.viewer_role,
                Some(KingdomRole::Owner | KingdomRole::Officer)
            )
        });
        if can_command
            && Button::image(self.imgs.pixel)
                .w_h(150.0, 28.0)
                .bottom_left_with_margins_on(state.ids.bg, 14.0, 14.0)
                .label(self.i18n.get_msg("hud-kingdom-recruit").as_ref())
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(13))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.recruit_btn, ui)
                .was_clicked()
        {
            events.push(Event::RecruitVillager);
        }

        let show_units = can_command && self.view.is_some_and(|view| view.barracks.is_some());
        if let Some(view) = self.view.filter(|_| show_units) {
            if let Some(unit) = view
                .unit_options
                .iter()
                .find(|unit| unit.kind == UnitKind::Militia)
            {
                let label = format!(
                    "{} ({})",
                    self.i18n.get_msg(&unit.name_key),
                    unit.cost
                );
                if Button::image(self.imgs.pixel)
                    .w_h(142.0, 28.0)
                    .bottom_left_with_margins_on(state.ids.bg, 170.0, 14.0)
                    .label(&label)
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(13))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.unit_militia_btn, ui)
                    .was_clicked()
                {
                    events.push(Event::RecruitUnit(UnitKind::Militia));
                }
            }
            if let Some(unit) = view
                .unit_options
                .iter()
                .find(|unit| unit.kind == UnitKind::Archer)
            {
                let label = format!(
                    "{} ({})",
                    self.i18n.get_msg(&unit.name_key),
                    unit.cost
                );
                if Button::image(self.imgs.pixel)
                    .w_h(142.0, 28.0)
                    .bottom_left_with_margins_on(state.ids.bg, 316.0, 14.0)
                    .label(&label)
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(13))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.unit_archer_btn, ui)
                    .was_clicked()
                {
                    events.push(Event::RecruitUnit(UnitKind::Archer));
                }
            }
            if let Some(unit) = view
                .unit_options
                .iter()
                .find(|unit| unit.kind == UnitKind::Knight)
            {
                let label = format!(
                    "{} ({})",
                    self.i18n.get_msg(&unit.name_key),
                    unit.cost
                );
                if Button::image(self.imgs.pixel)
                    .w_h(142.0, 28.0)
                    .bottom_left_with_margins_on(state.ids.bg, 462.0, 14.0)
                    .label(&label)
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(13))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.unit_knight_btn, ui)
                    .was_clicked()
                {
                    events.push(Event::RecruitUnit(UnitKind::Knight));
                }
            }
        }

        if let Some(view) = self.view.filter(|_| can_command) {
            if view.war.is_some() {
                if Button::image(self.imgs.pixel)
                    .w_h(150.0, 28.0)
                    .bottom_left_with_margins_on(state.ids.bg, 14.0, 50.0)
                    .label(self.i18n.get_msg("hud-kingdom-make-peace").as_ref())
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(13))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.peace_btn, ui)
                    .was_clicked()
                {
                    events.push(Event::MakePeace);
                }
                let label = format!(
                    "{} ({}/{})",
                    self.i18n.get_msg("hud-kingdom-rally"),
                    view.units.len().min(view.army_max_units as usize),
                    view.army_max_units
                );
                if Button::image(self.imgs.pixel)
                    .w_h(190.0, 28.0)
                    .bottom_left_with_margins_on(state.ids.bg, 176.0, 50.0)
                    .label(&label)
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(13))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.rally_btn, ui)
                    .was_clicked()
                {
                    events.push(Event::RallyArmy);
                }
            }
            if view.war.is_some() {
                for (i, target) in view
                    .trade_targets
                    .iter()
                    .filter(|trade| !trade.at_war && !trade.has_pact && !trade.offer_pending)
                    .take(4)
                    .enumerate()
                {
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-trade-offer",
                            &i18n::fluent_args! {
                                "name" => target.name.clone(),
                            },
                        )
                        .to_string();
                    let col = (i % 2) as f64;
                    let row = (i / 2) as f64;
                    if Button::image(self.imgs.pixel)
                        .w_h(420.0, 28.0)
                        .bottom_left_with_margins_on(
                            state.ids.bg,
                            14.0 + col * 432.0,
                            84.0 + row * 34.0,
                        )
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(12))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.trade_target_btns[i], ui)
                        .was_clicked()
                    {
                        events.push(Event::OfferTradePact(target.kingdom_id));
                    }
                }
            } else {
                for (i, target) in view
                    .war_targets
                    .iter()
                    .filter(|target| !target.at_war)
                    .take(6)
                    .enumerate()
                {
                    let col = (i % 2) as f64;
                    let row = (i / 2) as f64;
                    let x = 14.0 + col * 432.0;
                    let y = 50.0 + row * 34.0;
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-war-declare",
                            &i18n::fluent_args! {
                                "name" => target.name.clone(),
                                "cost" => view.war_declare_cost.to_string(),
                            },
                        )
                        .to_string();
                    if Button::image(self.imgs.pixel)
                        .w_h(210.0, 28.0)
                        .bottom_left_with_margins_on(state.ids.bg, x, y)
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(12))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.war_target_btns[i], ui)
                        .was_clicked()
                    {
                        events.push(Event::DeclareWar(target.kingdom_id));
                    }
                    let trade_target = view
                        .trade_targets
                        .iter()
                        .find(|trade| trade.kingdom_id == target.kingdom_id);
                    if let Some(trade) = trade_target.filter(|trade| !trade.has_pact && !trade.offer_pending) {
                        let label = self
                            .i18n
                            .get_msg_ctx(
                                "hud-kingdom-trade-offer",
                                &i18n::fluent_args! {
                                    "name" => trade.name.clone(),
                                },
                            )
                            .to_string();
                        if Button::image(self.imgs.pixel)
                            .w_h(195.0, 28.0)
                            .bottom_left_with_margins_on(state.ids.bg, x + 215.0, y)
                            .label(&label)
                            .image_color(UI_HIGHLIGHT_0)
                            .label_color(TEXT_COLOR)
                            .label_font_size(self.fonts.cyri.scale(12))
                            .label_font_id(self.fonts.cyri.conrod_id)
                            .set(state.ids.trade_target_btns[i], ui)
                            .was_clicked()
                        {
                            events.push(Event::OfferTradePact(trade.kingdom_id));
                        }
                    }
                }
            }

            for (i, offer) in view.incoming_trade_offers.iter().take(3).enumerate() {
                let label = self
                    .i18n
                    .get_msg_ctx(
                        "hud-kingdom-trade-accept",
                        &i18n::fluent_args! {
                            "name" => offer.name.clone(),
                        },
                    )
                    .to_string();
                if Button::image(self.imgs.pixel)
                    .w_h(270.0, 28.0)
                    .bottom_left_with_margins_on(
                        state.ids.bg,
                        14.0 + i as f64 * 286.0,
                        152.0,
                    )
                    .label(&label)
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(12))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.accept_trade_btns[i], ui)
                    .was_clicked()
                {
                    events.push(Event::AcceptTradePact(offer.offer_id));
                }
            }

            if matches!(view.viewer_role, Some(KingdomRole::Owner)) {
                for (i, member) in view.members.iter().take(4).enumerate() {
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-set-heir",
                            &i18n::fluent_args! {
                                "name" => member.alias.clone(),
                            },
                        )
                        .to_string();
                    if Button::image(self.imgs.pixel)
                        .w_h(205.0, 28.0)
                        .bottom_left_with_margins_on(
                            state.ids.bg,
                            14.0 + i as f64 * 210.0,
                            186.0,
                        )
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(12))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.heir_btns[i], ui)
                        .was_clicked()
                    {
                        events.push(Event::SetHeir(member.uuid));
                    }
                }
                if let Some(heir) = &view.heir {
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-abdicate-btn",
                            &i18n::fluent_args! {
                                "name" => heir.alias.clone(),
                            },
                        )
                        .to_string();
                    if Button::image(self.imgs.pixel)
                        .w_h(220.0, 28.0)
                        .bottom_left_with_margins_on(state.ids.bg, 14.0, 220.0)
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(12))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.abdicate_btn, ui)
                        .was_clicked()
                    {
                        events.push(Event::Abdicate);
                    }
                }
            }

            Rectangle::fill_with([400.0, 8.0], Color::Rgba(0.25, 0.27, 0.34, 1.0))
                .bottom_left_with_margins_on(state.ids.bg, 170.0, 254.0)
                .set(state.ids.tax_track, ui);
            let max_tax = view.max_tax_rate.max(1) as f64;
            let ratio = (view.tax_rate as f64 / max_tax).clamp(0.0, 1.0);
            Rectangle::fill_with([14.0, 22.0], UI_HIGHLIGHT_0)
                .bottom_left_with_margins_on(state.ids.bg, 170.0 + ratio * 386.0, 247.0)
                .set(state.ids.tax_knob, ui);
            if let Some(rect) = ui.rect_of(state.ids.tax_track) {
                let mouse = ui.global_input().current.mouse;
                if rect.is_over(mouse.xy) && mouse.buttons.left().is_down() {
                    let ratio =
                        ((mouse.xy[0] - rect.left()) / rect.w().max(1.0)).clamp(0.0, 1.0);
                    let rate = (ratio * max_tax).round() as u32;
                    if rate != view.tax_rate {
                        events.push(Event::SetTaxRate(rate));
                    }
                }
            }

            for (i, contract) in view
                .contracts
                .iter()
                .filter(|contract| contract.kind == ContractKind::DeliverGoods)
                .take(2)
                .enumerate()
            {
                let label = self
                    .i18n
                    .get_msg_ctx(
                        "hud-kingdom-contract-deliver",
                        &i18n::fluent_args! {
                            "target" => contract.target.clone(),
                            "progress" => contract.progress.to_string(),
                            "required" => contract.required.to_string(),
                            "reward" => contract.reward.to_string(),
                        },
                    )
                    .to_string();
                if Button::image(self.imgs.pixel)
                    .w_h(420.0, 28.0)
                    .bottom_left_with_margins_on(
                        state.ids.bg,
                        14.0 + i as f64 * 432.0,
                        288.0,
                    )
                    .label(&label)
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(12))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.contract_btns[i], ui)
                    .was_clicked()
                {
                    events.push(Event::DeliverContract(contract.id));
                }
            }
            if !view.is_foreign {
                for (i, building) in view
                    .building_levels
                    .iter()
                    .filter(|building| {
                        building.built
                            && building.level < building.max_level
                            && building.next_cost_coins > 0
                    })
                    .take(5)
                    .enumerate()
                {
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-upgrade-btn",
                            &i18n::fluent_args! {
                                "building" => self.i18n.get_msg(building.kind.name_key()).to_string(),
                                "level" => building.level.to_string(),
                                "next" => (building.level + 1).to_string(),
                                "coins" => building.next_cost_coins.to_string(),
                                "goods" => building.next_cost_goods.to_string(),
                            },
                        )
                        .to_string();
                    if Button::image(self.imgs.pixel)
                        .w_h(168.0, 28.0)
                        .bottom_left_with_margins_on(
                            state.ids.bg,
                            14.0 + i as f64 * 172.0,
                            322.0,
                        )
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(10))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.upgrade_btns[i], ui)
                        .was_clicked()
                    {
                        events.push(Event::UpgradeBuilding(building.kind));
                    }
                }
            }
            if !view.is_foreign {
                for (i, job) in view.build_jobs.iter().take(3).enumerate() {
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-cancel-job-btn",
                            &i18n::fluent_args! {
                                "coins" => job.refund_coins.to_string(),
                                "goods" => job.refund_goods.to_string(),
                            },
                        )
                        .to_string();
                    if Button::image(self.imgs.pixel)
                        .w_h(200.0, 28.0)
                        .bottom_left_with_margins_on(
                            state.ids.bg,
                            14.0 + i as f64 * 208.0,
                            356.0,
                        )
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(10))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.job_cancel_btns[i], ui)
                        .was_clicked()
                    {
                        events.push(Event::CancelBuildJob(job.id));
                    }
                }
                if view.can_expand
                    && let Some(target) = view.expansion_target
                {
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-expand-btn",
                            &i18n::fluent_args! {
                                "size" => (target * 2 + 1).to_string(),
                                "coins" => view.expansion_cost_coins.to_string(),
                                "goods" => view.expansion_cost_goods.to_string(),
                            },
                        )
                        .to_string();
                    if Button::image(self.imgs.pixel)
                        .w_h(260.0, 28.0)
                        .bottom_left_with_margins_on(state.ids.bg, 14.0, 390.0)
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(10))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.expand_btn, ui)
                        .was_clicked()
                    {
                        events.push(Event::StartExpansion);
                    }
                }
                for (i, building) in view
                    .town_buildings
                    .iter()
                    .filter(|building| building.level < building.max_level)
                    .take(5)
                    .enumerate()
                {
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-upgrade-town-btn",
                            &i18n::fluent_args! {
                                "name" => self.i18n.get_msg(&building.name_key).to_string(),
                                "level" => (building.level + 1).to_string(),
                                "coins" => building.next_cost_coins.to_string(),
                                "goods" => building.next_cost_goods.to_string(),
                            },
                        )
                        .to_string();
                    if Button::image(self.imgs.pixel)
                        .w_h(164.0, 28.0)
                        .bottom_left_with_margins_on(
                            state.ids.bg,
                            14.0 + i as f64 * 170.0,
                            424.0,
                        )
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(9))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.town_upgrade_btns[i], ui)
                        .was_clicked()
                    {
                        events.push(Event::UpgradeTownBuilding(building.pos));
                    }
                }
                let has_drama = view
                    .town_buildings
                    .iter()
                    .any(|building| building.kind == common::kingdom::TownBuildingKind::DramaStage);
                if has_drama
                    && Button::image(self.imgs.pixel)
                        .w_h(150.0, 28.0)
                        .bottom_left_with_margins_on(state.ids.bg, 286.0, 390.0)
                        .label(self.i18n.get_msg("hud-kingdom-play-btn").as_ref())
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(10))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.play_btn, ui)
                        .was_clicked()
                {
                    events.push(Event::PutOnPlay);
                }
                let has_festival = view.town_buildings.iter().any(|building| {
                    building.kind == common::kingdom::TownBuildingKind::FestivalGrounds
                });
                if has_festival {
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-festival-btn",
                            &i18n::fluent_args! {
                                "coins" => view.festival_cost_coins.to_string(),
                            },
                        )
                        .to_string();
                    if Button::image(self.imgs.pixel)
                        .w_h(170.0, 28.0)
                        .bottom_left_with_margins_on(state.ids.bg, 446.0, 390.0)
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(10))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.festival_btn, ui)
                        .was_clicked()
                    {
                        events.push(Event::HoldFestival);
                    }
                }
                let has_enchanter = view.town_buildings.iter().any(|building| {
                    building.kind == common::kingdom::TownBuildingKind::Enchanter
                });
                if has_enchanter {
                    let label = self
                        .i18n
                        .get_msg_ctx(
                            "hud-kingdom-enchant-btn",
                            &i18n::fluent_args! {
                                "coins" => view.enchant_cost_coins.to_string(),
                            },
                        )
                        .to_string();
                    if Button::image(self.imgs.pixel)
                        .w_h(234.0, 28.0)
                        .bottom_left_with_margins_on(state.ids.bg, 626.0, 390.0)
                        .label(&label)
                        .image_color(UI_HIGHLIGHT_0)
                        .label_color(TEXT_COLOR)
                        .label_font_size(self.fonts.cyri.scale(10))
                        .label_font_id(self.fonts.cyri.conrod_id)
                        .set(state.ids.enchant_btn, ui)
                        .was_clicked()
                    {
                        events.push(Event::EnchantGear);
                    }
                }
            }
        }

        if self.view.is_none() {
            let draft = state.found_name.borrow().clone();
            let text_events = TextBox::new(&draft)
                .w_h(360.0, 28.0)
                .bottom_left_with_margins_on(state.ids.bg, 14.0, 50.0)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(13))
                .text_color(TEXT_COLOR)
                .color(Color::Rgba(0.12, 0.12, 0.16, 1.0))
                .border_color(UI_HIGHLIGHT_0)
                .pad_text(5.0)
                .set(state.ids.found_name_input, ui);
            for text_event in text_events {
                if let widget::text_box::Event::Update(text) = text_event {
                    *state.found_name.borrow_mut() = text;
                }
            }
            let config = common::kingdom::config();
            let label = self
                .i18n
                .get_msg_ctx(
                    "hud-kingdom-found-btn",
                    &i18n::fluent_args! {
                        "coins" => config.founding_cost_coins.to_string(),
                        "goods" => config.founding_cost_goods.to_string(),
                    },
                )
                .to_string();
            if Button::image(self.imgs.pixel)
                .w_h(280.0, 28.0)
                .bottom_left_with_margins_on(state.ids.bg, 14.0, 14.0)
                .label(&label)
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(13))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.found_btn, ui)
                .was_clicked()
            {
                events.push(Event::FoundKingdom(state.found_name.borrow().clone()));
            }
        }

        if let Some(view) = self.view.filter(|view| view.is_foreign && view.can_offer_trade) {
            if Button::image(self.imgs.pixel)
                .w_h(280.0, 28.0)
                .bottom_left_with_margins_on(state.ids.bg, 14.0, 50.0)
                .label(self.i18n.get_msg("hud-kingdom-trade-offer-btn").as_ref())
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(13))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.foreign_trade_btn, ui)
                .was_clicked()
            {
                events.push(Event::OfferTradePact(view.id));
            }
        }

        if let Some(view) = self.view.filter(|view| !view.is_foreign) {
            for (i, office_view) in view.offices.iter().take(3).enumerate() {
                let name = self.i18n.get_msg(&office_view.name_key).to_string();
                let (label, assign) = if office_view.holder_alias.is_empty() {
                    (
                        self.i18n
                            .get_msg_ctx(
                                "hud-kingdom-role-btn",
                                &i18n::fluent_args! {
                                    "name" => name.clone(),
                                    "holder" => self
                                        .i18n
                                        .get_msg("hud-kingdom-office-vacant")
                                        .to_string(),
                                },
                            )
                            .to_string(),
                        true,
                    )
                } else {
                    (
                        self.i18n
                            .get_msg_ctx(
                                "hud-kingdom-role-remove-btn",
                                &i18n::fluent_args! { "name" => name.clone() },
                            )
                            .to_string(),
                        false,
                    )
                };
                if Button::image(self.imgs.pixel)
                    .w_h(270.0, 28.0)
                    .bottom_left_with_margins_on(
                        state.ids.bg,
                        14.0 + i as f64 * 284.0,
                        458.0,
                    )
                    .label(&label)
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(9))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.role_btns[i], ui)
                    .was_clicked()
                {
                    if assign {
                        events.push(Event::AssignOffice(office_view.office));
                    } else {
                        events.push(Event::UnassignOffice(office_view.office));
                    }
                }
            }
        }

        if let Some(view) = self.view.filter(|view| !view.is_foreign) {
            for (i, district) in view.districts.iter().take(2).enumerate() {
                let x = 14.0 + i as f64 * 148.0;
                if Button::image(self.imgs.pixel)
                    .w_h(142.0, 26.0)
                    .bottom_left_with_margins_on(state.ids.bg, 430.0, x)
                    .label(&format!("Pay 10 to D{}", district.district_id))
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(8))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.pay_btns[i], ui)
                    .was_clicked()
                {
                    events.push(Event::PayNoble(district.district_id));
                }
                if Button::image(self.imgs.pixel)
                    .w_h(142.0, 26.0)
                    .bottom_left_with_margins_on(state.ids.bg, 430.0, 310.0 + i as f64 * 148.0)
                    .label(&format!("Call festival D{}", district.district_id))
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(8))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.call_festival_btns[i], ui)
                    .was_clicked()
                {
                    events.push(Event::CallFestival(district.district_id));
                }
                if Button::image(self.imgs.pixel)
                    .w_h(142.0, 26.0)
                    .bottom_left_with_margins_on(state.ids.bg, 402.0, 14.0 + i as f64 * 148.0)
                    .label(&format!("View retinue D{}", district.district_id))
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(8))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.retinue_btns[i], ui)
                    .was_clicked()
                {
                    events.push(Event::ViewRetinue(district.district_id));
                }
            }
            let trades = [
                (GuildTrade::Smiths, "Invite smiths guild"),
                (GuildTrade::Farmers, "Invite farmers guild"),
                (GuildTrade::Merchants, "Invite merchants guild"),
            ];
            for (i, (trade, label)) in trades.into_iter().enumerate() {
                if Button::image(self.imgs.pixel)
                    .w_h(180.0, 26.0)
                    .bottom_left_with_margins_on(state.ids.bg, 402.0, 310.0 + i as f64 * 184.0)
                    .label(label)
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(8))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.guild_btns[i], ui)
                    .was_clicked()
                {
                    events.push(Event::InviteGuild(trade));
                }
            }
            if let Some(target) = view.trade_targets.iter().find(|target| !target.has_pact && !target.at_war) {
                if Button::image(self.imgs.pixel)
                    .w_h(180.0, 26.0)
                    .bottom_left_with_margins_on(state.ids.bg, 374.0, 14.0)
                    .label(&format!("Sign pact: {}", target.name))
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(8))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.sign_pact_btns[0], ui)
                    .was_clicked()
                {
                    events.push(Event::SignTradePact(target.kingdom_id));
                }
            }
            if let Some(pact) = view.trade_pacts.first() {
                if Button::image(self.imgs.pixel)
                    .w_h(180.0, 26.0)
                    .bottom_left_with_margins_on(state.ids.bg, 374.0, 204.0)
                    .label(&format!("Break pact: {}", pact.partner_name))
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(8))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.break_pact_btns[0], ui)
                    .was_clicked()
                {
                    events.push(Event::BreakTradePact(pact.pact_id));
                }
            }
            if let Some(jail) = view.jails.first() {
                if Button::image(self.imgs.pixel)
                    .w_h(170.0, 26.0)
                    .bottom_left_with_margins_on(state.ids.bg, 374.0, 394.0)
                    .label(&format!("Fine {}", jail.offender_name))
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(8))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.fine_btns[0], ui)
                    .was_clicked()
                {
                    events.push(Event::FinePrisoner(jail.id));
                }
                if Button::image(self.imgs.pixel)
                    .w_h(170.0, 26.0)
                    .bottom_left_with_margins_on(state.ids.bg, 374.0, 574.0)
                    .label(&format!("Release {}", jail.offender_name))
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(8))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.release_btns[0], ui)
                    .was_clicked()
                {
                    events.push(Event::ReleasePrisoner(jail.id));
                }
            }
        }

        if Button::image(self.imgs.pixel)
            .w_h(80.0, 28.0)
            .bottom_right_with_margins_on(state.ids.bg, 14.0, 14.0)
            .label(self.i18n.get_msg("hud-kingdom-close").as_ref())
            .image_color(UI_HIGHLIGHT_0)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(13))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.ids.close_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::panel_layout;

    #[test]
    fn kingdom_page_layout_fits_1280x720_and_720x1600_with_wrapped_text() {
        let desktop = panel_layout(1280.0, 720.0);
        assert!(desktop.width <= 880.0 && desktop.height <= 720.0);
        assert!(desktop.wrap_width > 200.0);
        assert!(desktop.visible_lines >= 8);
        let portrait = panel_layout(720.0, 1600.0);
        assert!(portrait.width <= 720.0 && portrait.height <= 1600.0);
        assert!(portrait.visible_lines > desktop.visible_lines);
        assert!(portrait.wrap_width < desktop.wrap_width);
    }
}
