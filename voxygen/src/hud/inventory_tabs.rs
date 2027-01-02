//! Tabs and big buttons for the rebuilt inventory window.
//!
//! The tab logic lives in plain data so it can be tested without a renderer.

use crate::window::MenuInput;

/// One page of the inventory window, in strip order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryTab {
    Items,
    Craft,
    Gear,
    Recipes,
    Skills,
    Map,
    Mods,
    Setup,
}

impl InventoryTab {
    /// Tab order, left to right.
    pub const ALL: [InventoryTab; 8] = [
        InventoryTab::Items,
        InventoryTab::Craft,
        InventoryTab::Gear,
        InventoryTab::Recipes,
        InventoryTab::Skills,
        InventoryTab::Map,
        InventoryTab::Mods,
        InventoryTab::Setup,
    ];

    /// Exact short title used on the tab strip.
    pub fn title(self) -> &'static str {
        match self {
            InventoryTab::Items => "Items",
            InventoryTab::Craft => "Craft",
            InventoryTab::Gear => "Gear",
            InventoryTab::Recipes => "Recipes",
            InventoryTab::Skills => "Skills",
            InventoryTab::Map => "Map",
            InventoryTab::Mods => "Mods",
            InventoryTab::Setup => "Setup",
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

    /// Switch tabs with the menu page keys. Returns the new tab.
    pub fn handle_menu_input(self, input: MenuInput) -> Self {
        match input {
            MenuInput::PageDown => self.previous(),
            MenuInput::PageUp => self.next(),
            _ => self,
        }
    }
}

/// An action from one of the big hub buttons in the inventory tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HubAction {
    OpenCrafting,
    OpenRepair,
    OpenDismantle,
    OpenSeamcraft,
    OpenSkills,
    OpenDiary,
    OpenKingdoms,
    OpenMap,
    OpenMods,
    OpenSettings,
    OpenKeybinds,
}

/// An action from the inventory quick bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAction {
    Craft,
    Repair,
    EquipGear,
    Drop,
    OpenMap,
}

/// One big action button: label and action.
pub struct HubButton {
    pub label: &'static str,
    pub action: HubAction,
}

/// Buttons shown on a hub tab. Tabs with their own content return none.
pub fn hub_buttons(tab: InventoryTab) -> &'static [HubButton] {
    match tab {
        // Items, Craft, Gear and Recipes hold their own content.
        InventoryTab::Items | InventoryTab::Craft | InventoryTab::Gear | InventoryTab::Recipes => {
            &[]
        },
        InventoryTab::Skills => &[
            HubButton {
                label: "Skills and traits",
                action: HubAction::OpenSkills,
            },
            HubButton {
                label: "Diary",
                action: HubAction::OpenDiary,
            },
        ],
        InventoryTab::Map => &[HubButton {
            label: "Open the map",
            action: HubAction::OpenMap,
        }],
        InventoryTab::Mods => &[HubButton {
            label: "Open mods",
            action: HubAction::OpenMods,
        }],
        InventoryTab::Setup => &[
            HubButton {
                label: "Open settings",
                action: HubAction::OpenSettings,
            },
            HubButton {
                label: "Keybinds",
                action: HubAction::OpenKeybinds,
            },
            HubButton {
                label: "Villages and kingdoms",
                action: HubAction::OpenKingdoms,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_tabs_are_present_with_required_names() {
        assert_eq!(InventoryTab::ALL.len(), 8);
        let titles: Vec<&str> = InventoryTab::ALL.iter().map(|t| t.title()).collect();
        assert_eq!(
            titles,
            vec!["Items", "Craft", "Gear", "Recipes", "Skills", "Map", "Mods", "Setup"]
        );
    }

    #[test]
    fn next_and_previous_cycle_through_all_tabs() {
        let mut tab = InventoryTab::Gear;
        for _ in 0..InventoryTab::ALL.len() {
            tab = tab.next();
        }
        assert_eq!(tab, InventoryTab::Gear);
        assert_eq!(InventoryTab::Gear.previous(), InventoryTab::Craft);
        assert_eq!(InventoryTab::Setup.next(), InventoryTab::Items);
    }

    #[test]
    fn page_keys_switch_tabs() {
        let tab = InventoryTab::Gear;
        assert_eq!(tab.handle_menu_input(MenuInput::PageUp), InventoryTab::Recipes);
        assert_eq!(tab.handle_menu_input(MenuInput::PageDown), InventoryTab::Craft);
        assert_eq!(
            InventoryTab::Map.handle_menu_input(MenuInput::PageDown),
            InventoryTab::Skills
        );
    }

    #[test]
    fn every_hub_tab_has_at_least_one_big_button() {
        for tab in InventoryTab::ALL {
            let buttons = hub_buttons(tab);
            let expected = matches!(
                tab,
                InventoryTab::Items
                    | InventoryTab::Craft
                    | InventoryTab::Gear
                    | InventoryTab::Recipes
            );
            assert_eq!(buttons.is_empty(), expected, "tab {:?}", tab);
            assert!(buttons.iter().all(|b| !b.label.is_empty()));
        }
    }
}
