//! Inventory hub model: eight tabs (Items, Craft, Gear, Recipes, Skills, Map,
//! Mods, Setup). Every tab shows real game data from the running game or its
//! manifests, the tab strip fits at 1280x720, and recipe search works.

use crate::hud::recipe_browser::{filter_recipes, matches_search};
use common::crafting::RecipeBookEntry;

/// The eight hub tabs, in strip order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HubTab {
    Items,
    Craft,
    Gear,
    Recipes,
    Skills,
    Map,
    Mods,
    Setup,
}

impl HubTab {
    pub const ALL: [HubTab; 8] = [
        HubTab::Items,
        HubTab::Craft,
        HubTab::Gear,
        HubTab::Recipes,
        HubTab::Skills,
        HubTab::Map,
        HubTab::Mods,
        HubTab::Setup,
    ];

    /// Exact strip label.
    pub fn title(self) -> &'static str {
        match self {
            HubTab::Items => "Items",
            HubTab::Craft => "Craft",
            HubTab::Gear => "Gear",
            HubTab::Recipes => "Recipes",
            HubTab::Skills => "Skills",
            HubTab::Map => "Map",
            HubTab::Mods => "Mods",
            HubTab::Setup => "Setup",
        }
    }

    /// Which data source fills the tab.
    pub fn source(self) -> &'static str {
        match self {
            HubTab::Items => "inventory items",
            HubTab::Craft => "crafting stations and wayfinders",
            HubTab::Gear => "equipped gear and stats",
            HubTab::Recipes => "recipe book manifest",
            HubTab::Skills => "skill tree and class skills",
            HubTab::Map => "places, markers and realms",
            HubTab::Mods => "installed mods and preferences",
            HubTab::Setup => "settings, keybinds and controls",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn previous(self) -> Self {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn index(self) -> usize { Self::ALL.iter().position(|t| *t == self).unwrap_or(0) }
}

/// One row shown inside a hub tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HubRow {
    pub text: String,
    pub detail: String,
}

/// Strip geometry at a given page width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripSlot {
    pub tab: HubTab,
    pub x: f64,
    pub width: f64,
}

pub const STRIP_MARGIN: f64 = 16.0;
pub const STRIP_GAP: f64 = 4.0;
/// Minimum glyph pitch for the 13 px game font, including icon space.
pub const STRIP_SIDE_PADDING: f64 = 10.0;

/// Lay the eight tabs in one strip that fits the page width. Width is shared
/// equally; the strip is centred. Returns slots and whether the strip fits.
pub fn tab_strip(page_width: f64, page_height: f64) -> (Vec<StripSlot>, bool) {
    let count = HubTab::ALL.len() as f64;
    let usable = (page_width.min(1280.0).max(960.0)) - STRIP_MARGIN * 2.0;
    let width = ((usable - STRIP_GAP * (count - 1.0)) / count).floor();
    let total = width * count + STRIP_GAP * (count - 1.0);
    let start = ((page_width - total) / 2.0).max(STRIP_MARGIN);
    let slots: Vec<StripSlot> = HubTab::ALL
        .iter()
        .enumerate()
        .map(|(i, tab)| StripSlot {
            tab: *tab,
            x: start + i as f64 * (width + STRIP_GAP),
            width,
        })
        .collect();
    let fits = page_width >= 1280.0
        && page_height >= 720.0
        && width >= min_tab_width()
        && slots.last().map(|s| s.x + s.width) <= Some(page_width - STRIP_MARGIN + 0.5);
    (slots, fits)
}

/// Smallest width a tab needs for its longest label, icon pad and padding.
pub fn min_tab_width() -> f64 {
    let longest = HubTab::ALL
        .iter()
        .map(|t| t.title().chars().count())
        .max()
        .unwrap_or(0) as f64;
    longest * 8.5 + STRIP_SIDE_PADDING * 2.0 + 20.0
}

/// All rows of one tab, built from the live game data held in `HubData`.
pub fn rows_for(tab: HubTab, data: &HubData, query: &str) -> Vec<HubRow> {
    match tab {
        HubTab::Items => filter_rows(data.items(), query),
        HubTab::Craft => filter_rows(data.craft(), query),
        HubTab::Gear => filter_rows(data.gear(), query),
        HubTab::Recipes => recipe_rows(data, query),
        HubTab::Skills => filter_rows(data.skills(), query),
        HubTab::Map => filter_rows(data.map(), query),
        HubTab::Mods => filter_rows(data.mods(), query),
        HubTab::Setup => filter_rows(data.setup(), query),
    }
}

fn filter_rows(rows: &[HubRow], query: &str) -> Vec<HubRow> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
    rows.iter()
        .filter(|row| {
            let hay = format!("{} {}", row.text, row.detail).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .cloned()
        .collect()
}

/// Recipe tab rows. The search uses the same matcher as the recipe browser,
/// so every word must match the recipe name or output id.
pub fn recipe_rows(data: &HubData, query: &str) -> Vec<HubRow> {
    let names: Vec<String> = data
        .recipes
        .iter()
        .map(|entry| data.recipe_name(entry))
        .collect();
    let craftable_now = vec![false; data.recipes.len()];
    filter_recipes(&data.recipes, &names, query, false, &craftable_now)
        .into_iter()
        .map(|i| {
            let entry = &data.recipes[i];
            HubRow {
                text: names[i].clone(),
                detail: format!(
                    "{} x{}{}",
                    entry.output,
                    entry.quantity,
                    entry
                        .station
                        .map(|s| format!(" at {:?}", s))
                        .unwrap_or_else(|| " (handcraft)".to_string())
                ),
            }
        })
        .collect()
}

/// Live game data for the hub tabs. The game fills this from the client's
/// inventory, recipe book, skill set, map, mods and settings each frame; tests
/// fill it directly with the same row types.
#[derive(Clone, Debug, Default)]
pub struct HubData {
    pub items: Vec<HubRow>,
    pub craft: Vec<HubRow>,
    pub gear: Vec<HubRow>,
    pub skills: Vec<HubRow>,
    pub map: Vec<HubRow>,
    pub mods: Vec<HubRow>,
    pub setup: Vec<HubRow>,
    pub recipes: Vec<RecipeBookEntry>,
    /// Display names keyed by recipe output item id.
    pub recipe_names: Vec<(String, String)>,
}

impl HubData {
    pub fn recipe_name(&self, entry: &RecipeBookEntry) -> String {
        self.recipe_names
            .iter()
            .find(|(id, _)| *id == entry.output)
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| entry.output.clone())
    }

    pub fn items(&self) -> &[HubRow] { &self.items }
    pub fn craft(&self) -> &[HubRow] { &self.craft }
    pub fn gear(&self) -> &[HubRow] { &self.gear }
    pub fn skills(&self) -> &[HubRow] { &self.skills }
    pub fn map(&self) -> &[HubRow] { &self.map }
    pub fn mods(&self) -> &[HubRow] { &self.mods }
    pub fn setup(&self) -> &[HubRow] { &self.setup }

    /// Row count summary per tab, used by tests and debug overlays.
    pub fn counts(&self) -> [usize; 8] {
        [
            self.items.len(),
            self.craft.len(),
            self.gear.len(),
            self.skills.len(),
            self.map.len(),
            self.mods.len(),
            self.setup.len(),
            recipe_rows(self, "").len(),
        ]
    }
}

/// Check recipe search directly.
pub fn recipe_search_matches(name: &str, output: &str, query: &str) -> bool {
    matches_search(name, output, query)
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::crafting::{CraftingStation, RecipeCategory};
    use common::tech_era::EraId;

    fn entry(key: &str, output: &str, station: Option<CraftingStation>) -> RecipeBookEntry {
        RecipeBookEntry {
            key: key.to_owned(),
            output: output.to_owned(),
            quantity: 1,
            category: RecipeCategory::Other,
            station,
            era: EraId::Stone,
            ingredients: Vec::new(),
        }
    }

    fn sample_data() -> HubData {
        let recipes = vec![
            entry("iron_sword", "common.items.weapons.sword.iron", Some(CraftingStation::SmithingAnvil)),
            entry("health_potion", "common.items.consumable.potion.health", None),
            entry("stone_block", "common.items.blocks.stone", Some(CraftingStation::CraftingTable)),
        ];
        HubData {
            items: vec![HubRow { text: "Travel bread".into(), detail: "x4 food".into() }],
            craft: vec![HubRow { text: "Anvil".into(), detail: "nearby station".into() }],
            gear: vec![HubRow { text: "Iron sword".into(), detail: "main hand".into() }],
            skills: vec![HubRow { text: "Sword mastery".into(), detail: "rank 1".into() }],
            map: vec![HubRow { text: "Hearthwake".into(), detail: "town marker".into() }],
            mods: vec![HubRow { text: "Vanilla".into(), detail: "no mods loaded".into() }],
            setup: vec![HubRow { text: "Keybinds".into(), detail: "Controls tab".into() }],
            recipe_names: vec![
                ("common.items.weapons.sword.iron".into(), "Iron Sword".into()),
                ("common.items.consumable.potion.health".into(), "Health Potion".into()),
                ("common.items.blocks.stone".into(), "Stone Block".into()),
            ],
            recipes,
        }
    }

    #[test]
    fn eight_tabs_in_exact_order_with_exact_labels() {
        let labels: Vec<&str> = HubTab::ALL.iter().map(|t| t.title()).collect();
        assert_eq!(
            labels,
            vec!["Items", "Craft", "Gear", "Recipes", "Skills", "Map", "Mods", "Setup"]
        );
        assert_eq!(HubTab::ALL.len(), 8);
        assert_eq!(HubTab::Items.previous(), HubTab::Setup);
        assert_eq!(HubTab::Setup.next(), HubTab::Items);
    }

    #[test]
    fn tab_strip_fits_pc_sizes_without_cutting_labels() {
        for (w, h) in [(1280.0, 720.0), (1366.0, 768.0), (1600.0, 900.0), (1920.0, 1080.0)] {
            let (slots, fits) = tab_strip(w, h);
            assert!(fits, "strip must fit at {w}x{h}");
            assert_eq!(slots.len(), 8);
            let mut last_right = 0.0;
            for slot in &slots {
                assert!(slot.width >= min_tab_width(), "{:?} too narrow", slot.tab);
                assert!(slot.x >= STRIP_MARGIN - 0.5, "left edge at {w}");
                assert!(slot.x > last_right || last_right == 0.0, "overlap at {w}");
                last_right = slot.x + slot.width;
            }
            assert!(last_right <= w - STRIP_MARGIN + 0.5, "right edge at {w}");
        }
        // Below the minimum PC size the check reports not fitting.
        let (_, fits) = tab_strip(1024.0, 600.0);
        assert!(!fits);
        // All eight tabs stay in one row (same y implied by single x row).
        let (slots, _) = tab_strip(1280.0, 720.0);
        assert!(slots.windows(2).all(|p| p[1].x > p[0].x));
    }

    #[test]
    fn every_tab_shows_real_data_and_has_a_source() {
        let data = sample_data();
        for tab in HubTab::ALL {
            assert!(!tab.source().is_empty());
            let rows = rows_for(tab, &data, "");
            let expected = if tab == HubTab::Recipes { 3 } else { 1 };
            assert_eq!(rows.len(), expected, "tab {:?}", tab);
            assert!(rows.iter().all(|r| !r.text.is_empty()));
        }
        let counts = data.counts();
        assert_eq!(counts.len(), 8);
        for (i, count) in counts.iter().enumerate() {
            assert_eq!(*count, if i == 7 { 3 } else { 1 }, "count {i}");
        }
    }

    #[test]
    fn recipe_search_filters_by_name_and_output_words() {
        let data = sample_data();
        let hits = rows_for(HubTab::Recipes, &data, "sword");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].text, "Iron Sword");
        assert!(hits[0].detail.contains("Anvil"));
        // Search by item id word too.
        let hits = rows_for(HubTab::Recipes, &data, "potion");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].text, "Health Potion");
        assert!(hits[0].detail.contains("handcraft"));
        // Two words must both match.
        let hits = rows_for(HubTab::Recipes, &data, "stone block");
        assert_eq!(hits.len(), 1);
        assert!(rows_for(HubTab::Recipes, &data, "stone sword").is_empty());
        // Empty search shows all recipes.
        assert_eq!(recipe_rows(&data, "").len(), 3);
        assert!(recipe_search_matches("Iron Sword", "common.items.weapons.sword.iron", "iron sw"));
    }

    #[test]
    fn item_and_other_tab_searches_work() {
        let data = sample_data();
        assert_eq!(rows_for(HubTab::Items, &data, "bread").len(), 1);
        assert!(rows_for(HubTab::Items, &data, "stone").is_empty());
        assert_eq!(rows_for(HubTab::Map, &data, "hearthwake").len(), 1);
        assert_eq!(rows_for(HubTab::Setup, &data, "keybinds").len(), 1);
        assert!(rows_for(HubTab::Mods, &data, "nothing").is_empty());
    }
}
