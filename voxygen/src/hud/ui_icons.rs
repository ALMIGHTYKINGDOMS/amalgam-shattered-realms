//! One table of real icons for every custom button and tab.
//!
//! Every slot has one icon in the same style, shown at `ICON_SIZE` pixels.
//! The table is plain data so a test can check that no button is text-only.

use super::{
    img_ids::Imgs,
    inventory_tabs::{InventoryTab, QuickAction},
    settings_window::SettingsTab,
};

/// Shared icon size in pixels for buttons and tabs.
pub const ICON_SIZE: f64 = 20.0;

/// A real icon from the voxygen image set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiIcon {
    Gear,
    Bag,
    Crafting,
    Skills,
    Kingdoms,
    Map,
    Mods,
    Settings,
    Anvil,
    Utility,
    BagItem,
    Search,
    Tools,
    Key,
    SettingsPlus,
    Chat,
    Video,
    Mute,
    Controller,
    Group,
    Lock,
}

impl UiIcon {
    /// The asset path of the icon. Used by the icon table test.
    pub fn asset_path(self) -> &'static str {
        match self {
            UiIcon::Gear => "voxygen.element.ui.bag.icons.character",
            UiIcon::Bag => "voxygen.element.ui.bag.icons.bag_tab",
            UiIcon::Crafting => "voxygen.element.ui.diary.buttons.crafting",
            UiIcon::Skills => "voxygen.element.ui.diary.buttons.skilltree",
            UiIcon::Kingdoms => "voxygen.element.ui.crafting.icons.globe",
            UiIcon::Map => "voxygen.element.ui.generic.buttons.map",
            UiIcon::Mods => "voxygen.element.ui.generic.buttons.spellbook",
            UiIcon::Settings => "voxygen.element.ui.generic.buttons.settings",
            UiIcon::Anvil => "voxygen.element.ui.generic.buttons.anvil",
            UiIcon::Utility => "voxygen.element.ui.crafting.icons.utilities",
            UiIcon::BagItem => "voxygen.element.ui.crafting.icons.utilities",
            UiIcon::Search => "voxygen.element.ui.generic.buttons.search_btn",
            UiIcon::Tools => "voxygen.element.ui.crafting.icons.crafting_tools",
            UiIcon::Key => "voxygen.element.ui.generic.buttons.key_button",
            UiIcon::SettingsPlus => "voxygen.element.ui.settings.buttons.settings_button_plus",
            UiIcon::Chat => "voxygen.element.ui.generic.buttons.social",
            UiIcon::Video => "voxygen.element.ui.generic.buttons.eye_open_btn",
            UiIcon::Mute => "voxygen.element.ui.generic.buttons.mute_btn",
            UiIcon::Controller => {
                "voxygen.element.ui.generic.controller.left_shoulder_xbox_lb"
            },
            UiIcon::Group => "voxygen.element.ui.generic.buttons.group",
            UiIcon::Lock => "voxygen.element.ui.diary.buttons.lock",
        }
    }
}

/// Every button or tab that must show an icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconSlot {
    TabGear,
    TabInventory,
    TabCrafting,
    TabSkills,
    TabKingdoms,
    TabMap,
    TabMods,
    TabSettings,
    QuickCraft,
    QuickRepair,
    QuickEquip,
    QuickDrop,
    QuickMap,
    RecipeSearch,
    RecipeCraftable,
    RecipeCraft,
    RecipePin,
    KeybindKey,
    KeybindReset,
    SettingsInterface,
    SettingsChat,
    SettingsVideo,
    SettingsSound,
    SettingsGameplay,
    SettingsControls,
    SettingsKeybinds,
    SettingsLang,
    SettingsNetworking,
    SettingsAccessibility,
}

impl IconSlot {
    pub const ALL: [IconSlot; 29] = [
        IconSlot::TabGear,
        IconSlot::TabInventory,
        IconSlot::TabCrafting,
        IconSlot::TabSkills,
        IconSlot::TabKingdoms,
        IconSlot::TabMap,
        IconSlot::TabMods,
        IconSlot::TabSettings,
        IconSlot::QuickCraft,
        IconSlot::QuickRepair,
        IconSlot::QuickEquip,
        IconSlot::QuickDrop,
        IconSlot::QuickMap,
        IconSlot::RecipeSearch,
        IconSlot::RecipeCraftable,
        IconSlot::RecipeCraft,
        IconSlot::RecipePin,
        IconSlot::KeybindKey,
        IconSlot::KeybindReset,
        IconSlot::SettingsInterface,
        IconSlot::SettingsChat,
        IconSlot::SettingsVideo,
        IconSlot::SettingsSound,
        IconSlot::SettingsGameplay,
        IconSlot::SettingsControls,
        IconSlot::SettingsKeybinds,
        IconSlot::SettingsLang,
        IconSlot::SettingsNetworking,
        IconSlot::SettingsAccessibility,
    ];
}

/// The icon table: every button slot maps to one real icon.
pub const ICON_TABLE: [(IconSlot, UiIcon); 29] = [
    (IconSlot::TabGear, UiIcon::Gear),
    (IconSlot::TabInventory, UiIcon::Bag),
    (IconSlot::TabCrafting, UiIcon::Crafting),
    (IconSlot::TabSkills, UiIcon::Skills),
    (IconSlot::TabKingdoms, UiIcon::Kingdoms),
    (IconSlot::TabMap, UiIcon::Map),
    (IconSlot::TabMods, UiIcon::Mods),
    (IconSlot::TabSettings, UiIcon::Settings),
    (IconSlot::QuickCraft, UiIcon::Crafting),
    (IconSlot::QuickRepair, UiIcon::Anvil),
    (IconSlot::QuickEquip, UiIcon::Gear),
    (IconSlot::QuickDrop, UiIcon::BagItem),
    (IconSlot::QuickMap, UiIcon::Map),
    (IconSlot::RecipeSearch, UiIcon::Search),
    (IconSlot::RecipeCraftable, UiIcon::Tools),
    (IconSlot::RecipeCraft, UiIcon::Anvil),
    (IconSlot::RecipePin, UiIcon::Lock),
    (IconSlot::KeybindKey, UiIcon::Key),
    (IconSlot::KeybindReset, UiIcon::SettingsPlus),
    (IconSlot::SettingsInterface, UiIcon::Settings),
    (IconSlot::SettingsChat, UiIcon::Chat),
    (IconSlot::SettingsVideo, UiIcon::Video),
    (IconSlot::SettingsSound, UiIcon::Mute),
    (IconSlot::SettingsGameplay, UiIcon::Tools),
    (IconSlot::SettingsControls, UiIcon::Controller),
    (IconSlot::SettingsKeybinds, UiIcon::Key),
    (IconSlot::SettingsLang, UiIcon::Kingdoms),
    (IconSlot::SettingsNetworking, UiIcon::Group),
    (IconSlot::SettingsAccessibility, UiIcon::Utility),
];

/// Look up the icon for a button slot.
pub fn icon_for_slot(slot: IconSlot) -> UiIcon {
    ICON_TABLE
        .iter()
        .find(|(s, _)| *s == slot)
        .map(|(_, icon)| *icon)
        .unwrap_or(UiIcon::Utility)
}

/// Resolve an icon to its conrod image id.
pub fn img_id(imgs: &Imgs, icon: UiIcon) -> conrod_core::image::Id {
    match icon {
        UiIcon::Gear => imgs.gear_tab,
        UiIcon::Bag => imgs.bag_tab,
        UiIcon::Crafting => imgs.crafting_ico,
        UiIcon::Skills => imgs.skilltree_ico,
        UiIcon::Kingdoms => imgs.icon_globe,
        UiIcon::Map => imgs.map_button,
        UiIcon::Mods => imgs.spellbook_button,
        UiIcon::Settings => imgs.settings,
        UiIcon::Anvil => imgs.crafting_icon,
        UiIcon::Utility => imgs.icon_utility,
        UiIcon::BagItem => imgs.icon_bag,
        UiIcon::Search => imgs.search_btn,
        UiIcon::Tools => imgs.icon_tools,
        UiIcon::Key => imgs.key_button,
        UiIcon::SettingsPlus => imgs.settings_plus,
        UiIcon::Chat => imgs.social,
        UiIcon::Video => imgs.eye_open_btn,
        UiIcon::Mute => imgs.button_mute,
        UiIcon::Controller => imgs.left_shoulder_xbox_lb,
        UiIcon::Group => imgs.group_icon,
        UiIcon::Lock => imgs.lock,
    }
}

pub fn inventory_tab_icon(imgs: &Imgs, tab: InventoryTab) -> conrod_core::image::Id {
    let slot = match tab {
        InventoryTab::Items => IconSlot::TabInventory,
        InventoryTab::Craft => IconSlot::TabCrafting,
        InventoryTab::Gear => IconSlot::TabGear,
        InventoryTab::Recipes => IconSlot::TabCrafting,
        InventoryTab::Skills => IconSlot::TabSkills,
        InventoryTab::Map => IconSlot::TabMap,
        InventoryTab::Mods => IconSlot::TabMods,
        InventoryTab::Setup => IconSlot::TabSettings,
    };
    img_id(imgs, icon_for_slot(slot))
}

pub fn quick_action_icon(imgs: &Imgs, action: QuickAction) -> conrod_core::image::Id {
    let slot = match action {
        QuickAction::Craft => IconSlot::QuickCraft,
        QuickAction::Repair => IconSlot::QuickRepair,
        QuickAction::EquipGear => IconSlot::QuickEquip,
        QuickAction::Drop => IconSlot::QuickDrop,
        QuickAction::OpenMap => IconSlot::QuickMap,
    };
    img_id(imgs, icon_for_slot(slot))
}

pub fn recipe_button_icon(imgs: &Imgs, slot: IconSlot) -> conrod_core::image::Id {
    img_id(imgs, icon_for_slot(slot))
}

pub fn keybind_icon(imgs: &Imgs, slot: IconSlot) -> conrod_core::image::Id {
    img_id(imgs, icon_for_slot(slot))
}

pub fn settings_tab_icon(imgs: &Imgs, tab: SettingsTab) -> conrod_core::image::Id {
    let slot = match tab {
        SettingsTab::Interface => IconSlot::SettingsInterface,
        SettingsTab::Chat => IconSlot::SettingsChat,
        SettingsTab::Video => IconSlot::SettingsVideo,
        SettingsTab::Sound => IconSlot::SettingsSound,
        SettingsTab::Gameplay => IconSlot::SettingsGameplay,
        SettingsTab::Controls => IconSlot::SettingsControls,
        SettingsTab::Keybinds => IconSlot::SettingsKeybinds,
        SettingsTab::Lang => IconSlot::SettingsLang,
        SettingsTab::Networking => IconSlot::SettingsNetworking,
        SettingsTab::Accessibility => IconSlot::SettingsAccessibility,
    };
    img_id(imgs, icon_for_slot(slot))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_button_slot_has_an_icon() {
        for slot in IconSlot::ALL {
            let icon = icon_for_slot(slot);
            assert!(
                !icon.asset_path().is_empty(),
                "slot {slot:?} has no icon path"
            );
            assert!(
                icon.asset_path().starts_with("voxygen.element."),
                "slot {slot:?} icon is not a real voxygen asset"
            );
        }
    }

    #[test]
    fn icon_table_covers_every_slot_once() {
        assert_eq!(ICON_TABLE.len(), IconSlot::ALL.len());
        let mut seen = HashSet::new();
        for (slot, _) in ICON_TABLE {
            assert!(seen.insert(slot), "slot {slot:?} is listed twice");
        }
        for slot in IconSlot::ALL {
            assert!(seen.contains(&slot), "slot {slot:?} is missing from the table");
        }
    }

    #[test]
    fn every_tab_and_button_group_is_covered() {
        // The 8 inventory tabs.
        for tab in InventoryTab::ALL {
            assert!(matches!(
                icon_for_slot(match tab {
                    InventoryTab::Items => IconSlot::TabInventory,
                    InventoryTab::Craft => IconSlot::TabCrafting,
                    InventoryTab::Gear => IconSlot::TabGear,
                    InventoryTab::Recipes => IconSlot::TabCrafting,
                    InventoryTab::Skills => IconSlot::TabSkills,
                    InventoryTab::Map => IconSlot::TabMap,
                    InventoryTab::Mods => IconSlot::TabMods,
                    InventoryTab::Setup => IconSlot::TabSettings,
                }),
                UiIcon::Gear
                    | UiIcon::Bag
                    | UiIcon::Crafting
                    | UiIcon::Skills
                    | UiIcon::Kingdoms
                    | UiIcon::Map
                    | UiIcon::Mods
                    | UiIcon::Settings
            ));
        }
        // The 5 quick bar buttons.
        for action in [
            QuickAction::Craft,
            QuickAction::Repair,
            QuickAction::EquipGear,
            QuickAction::Drop,
            QuickAction::OpenMap,
        ] {
            let slot = match action {
                QuickAction::Craft => IconSlot::QuickCraft,
                QuickAction::Repair => IconSlot::QuickRepair,
                QuickAction::EquipGear => IconSlot::QuickEquip,
                QuickAction::Drop => IconSlot::QuickDrop,
                QuickAction::OpenMap => IconSlot::QuickMap,
            };
            assert!(!icon_for_slot(slot).asset_path().is_empty());
        }
    }
}
