//! Tabs and big buttons for the rebuilt inventory window.
//!
//! The tab logic lives in plain data so it can be tested without a renderer.

use crate::window::MenuInput;

/// One page of the inventory window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryTab {
    Gear,
    Inventory,
    Crafting,
    Recipes,
    Skills,
    Kingdoms,
    Map,
    Mods,
    Settings,
}

impl InventoryTab {
    /// Tab order, left to right, top to bottom.
    pub const ALL: [InventoryTab; 9] = [
        InventoryTab::Gear,
        InventoryTab::Inventory,
        InventoryTab::Crafting,
        InventoryTab::Recipes,
        InventoryTab::Skills,
        InventoryTab::Kingdoms,
        InventoryTab::Map,
        InventoryTab::Mods,
        InventoryTab::Settings,
    ];

    pub fn title(self) -> &'static str {
        match self {
            InventoryTab::Gear => "Gear and armour",
            InventoryTab::Inventory => "Items",
            InventoryTab::Crafting => "Crafting",
            InventoryTab::Recipes => "Recipes",
            InventoryTab::Skills => "Skills and traits",
            InventoryTab::Kingdoms => "Village and kingdoms",
            InventoryTab::Map => "Map",
            InventoryTab::Mods => "Mods",
            InventoryTab::Settings => "Settings",
        }
    }

    /// Short label for the eight-tab strip at the top of the bag window.
    pub fn short_title(self) -> &'static str {
        match self {
            InventoryTab::Gear => "Gear",
            InventoryTab::Inventory => "Items",
            InventoryTab::Crafting => "Craft",
            InventoryTab::Recipes => "Recipes",
            InventoryTab::Skills => "Skills",
            InventoryTab::Kingdoms => "Realm",
            InventoryTab::Map => "Map",
            InventoryTab::Mods => "Mods",
            InventoryTab::Settings => "Setup",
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

/// The quick bar shown under the inventory tabs: action and label.
pub const QUICK_ACTIONS: [(QuickAction, &str); 5] = [
    (QuickAction::Craft, "Craft"),
    (QuickAction::Repair, "Repair"),
    (QuickAction::EquipGear, "Wear gear"),
    (QuickAction::Drop, "Drop"),
    (QuickAction::OpenMap, "Map"),
];

/// One big action button: label and action.
pub struct HubButton {
    pub label: &'static str,
    pub action: HubAction,
}

/// Buttons shown on a hub tab. Gear and Bag have their own content, so they
/// return an empty list.
pub fn hub_buttons(tab: InventoryTab) -> &'static [HubButton] {
    match tab {
        // Gear and Bag hold their own content. The Crafting tab holds the
        // searchable recipe browser panel.
        InventoryTab::Gear | InventoryTab::Inventory | InventoryTab::Crafting | InventoryTab::Recipes => &[],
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
        InventoryTab::Kingdoms => &[HubButton {
            label: "Villages and kingdoms",
            action: HubAction::OpenKingdoms,
        }],
        InventoryTab::Map => &[HubButton {
            label: "Open the map",
            action: HubAction::OpenMap,
        }],
        InventoryTab::Mods => &[HubButton {
            label: "Open mods",
            action: HubAction::OpenMods,
        }],
        InventoryTab::Settings => &[
            HubButton {
                label: "Open settings",
                action: HubAction::OpenSettings,
            },
            HubButton {
                label: "Keybinds",
                action: HubAction::OpenKeybinds,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_tabs_are_present() {
        assert_eq!(InventoryTab::ALL.len(), 9);
        for needed in [
            InventoryTab::Gear,
            InventoryTab::Inventory,
            InventoryTab::Crafting,
            InventoryTab::Recipes,
            InventoryTab::Skills,
            InventoryTab::Kingdoms,
            InventoryTab::Map,
            InventoryTab::Mods,
            InventoryTab::Settings,
        ] {
            assert!(InventoryTab::ALL.contains(&needed));
        }
    }

    #[test]
    fn next_and_previous_cycle_through_all_tabs() {
        let mut tab = InventoryTab::Gear;
        for _ in 0..InventoryTab::ALL.len() {
            tab = tab.next();
        }
        assert_eq!(tab, InventoryTab::Gear);
        assert_eq!(InventoryTab::Gear.previous(), InventoryTab::Settings);
        assert_eq!(InventoryTab::Settings.next(), InventoryTab::Gear);
    }

    #[test]
    fn page_keys_switch_tabs() {
        let tab = InventoryTab::Gear;
        assert_eq!(tab.handle_menu_input(MenuInput::PageUp), InventoryTab::Inventory);
        assert_eq!(tab.handle_menu_input(MenuInput::PageDown), InventoryTab::Settings);
        assert_eq!(
            InventoryTab::Map.handle_menu_input(MenuInput::PageDown),
            InventoryTab::Kingdoms
        );
    }

    #[test]
    fn every_hub_tab_has_at_least_one_big_button() {
        for tab in InventoryTab::ALL {
            let buttons = hub_buttons(tab);
            let expected = matches!(
                tab,
                InventoryTab::Gear | InventoryTab::Inventory | InventoryTab::Crafting | InventoryTab::Recipes
            );
            assert_eq!(buttons.is_empty(), expected, "tab {:?}", tab);
            assert!(buttons.iter().all(|b| !b.label.is_empty()));
        }
    }
}
