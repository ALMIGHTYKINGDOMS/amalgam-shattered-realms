//! Keybinds page model for PC: every action grouped by category, rebind on
//! click + key press, conflict lines, reset all, reset one category, and save
//! to disk.

use crate::{
    game_input::GameInput,
    settings::{Button, ControllerSettings, control::ControlSettings},
    window::KeyMouse,
};
use hashbrown::{HashMap, HashSet};
use strum::IntoEnumIterator;

/// Action groups shown on the keybinds page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCategory {
    Movement,
    Combat,
    InventoryAndCrafting,
    Social,
    Interface,
    System,
}

impl KeyCategory {
    pub const ALL: [KeyCategory; 6] = [
        KeyCategory::Movement,
        KeyCategory::Combat,
        KeyCategory::InventoryAndCrafting,
        KeyCategory::Social,
        KeyCategory::Interface,
        KeyCategory::System,
    ];

    pub fn label(self) -> &'static str {
        match self {
            KeyCategory::Movement => "Movement",
            KeyCategory::Combat => "Combat",
            KeyCategory::InventoryAndCrafting => "Inventory and crafting",
            KeyCategory::Social => "Social",
            KeyCategory::Interface => "Interface",
            KeyCategory::System => "System",
        }
    }
}

/// Category of a game action.
pub fn category_of(input: GameInput) -> KeyCategory {
    use GameInput::*;
    match input {
        MoveForward | MoveBack | MoveLeft | MoveRight | SwimUp | SwimDown | Jump | WallJump
        | CancelClimb | Glide | Sneak | Crawl | Fly | AutoWalk | Mount | StayFollow | ToggleWalk
        | ToggleLookMode | FreeLook | Sit | Dance | Greet => KeyCategory::Movement,
        Primary | Secondary | Block | Roll | ClassSkill | ClassSkill2 | ClassSkill3 | ToggleWield
        | SwapLoadout | Respawn | GiveUp => KeyCategory::Combat,
        Inventory | Crafting | QuickStack | QuickSort | PreviousSlot | NextSlot | CurrentSlot
        | Slot1 | Slot2 | Slot3 | Slot4 | Slot5 | Slot6 | Slot7 | Slot8 | Slot9 | Slot10 | Map
        | MapZoomIn | MapZoomOut | MapSetMarker | ZoomIn | ZoomOut | ZoomLock | Diary
        | QuestLog | Kingdom | Trade | Command => KeyCategory::InventoryAndCrafting,
        Chat | Social | EmoteWheel | PushToTalk | SwitchChannel | ToggleChat => KeyCategory::Social,
        ToggleInterface | ToggleIngameUi | ToggleCursor | ToggleDebug | ClassTree
        | ClassTreeUp | ClassTreeDown | ClassTreeUnlock | ClassTreeLeft | ClassTreeRight
        | CameraClamp | CycleCamera | SpectateSpeedBoost | SpectateViewpoint => {
            KeyCategory::Interface
        }
        _ => KeyCategory::System,
    }
}

/// All actions of a category, sorted by enum order.
pub fn actions_in(category: KeyCategory) -> Vec<GameInput> {
    let mut v: Vec<GameInput> = GameInput::iter()
        .filter(|input| category_of(*input) == category)
        .collect();
    v.sort();
    v
}

/// All actions grouped in category order, each action exactly once.
pub fn grouped_actions() -> Vec<(KeyCategory, Vec<GameInput>)> {
    KeyCategory::ALL
        .iter()
        .map(|cat| (*cat, actions_in(*cat)))
        .collect()
}

/// Two actions that share a key and cannot share it safely.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyConflict {
    pub key: KeyMouse,
    pub actions: Vec<GameInput>,
}

impl KeyConflict {
    /// One line for the conflict warning area.
    pub fn line(&self, name: impl Fn(GameInput) -> String) -> String {
        let names: Vec<String> = self.actions.iter().map(|a| name(*a)).collect();
        format!(
            "Conflict: {} is bound to {}. Pick another key for one of them.",
            self.key.display_string(),
            names.join(" and ")
        )
    }
}

/// Result of click + press a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RebindOutcome {
    /// Bound with no conflict.
    Bound,
    /// Bound, but the key is also used by these other actions.
    Conflict(Vec<GameInput>),
}

/// Assign a key to an action without swapping other actions. This is the
/// click-row-then-press-key path. Returns any conflict that now exists.
pub fn assign_key(controls: &mut ControlSettings, action: GameInput, key: KeyMouse) -> RebindOutcome {
    // Remove the action from its previous key.
    if let Some(old) = controls.keybindings.get(&action).cloned().flatten() {
        if let Some(set) = controls.inverse_keybindings.get_mut(&old) {
            set.remove(&action);
        }
    }
    controls.keybindings.insert(action, Some(key.clone()));
    controls
        .inverse_keybindings
        .entry(key.clone())
        .or_default()
        .insert(action);
    controls.last_swap = None;
    let others: Vec<GameInput> = controls
        .inverse_keybindings
        .get(&key)
        .map(|set| {
            let mut v: Vec<GameInput> = set
                .iter()
                .copied()
                .filter(|other| {
                    *other != action && !GameInput::can_share_bindings(action, *other)
                })
                .collect();
            v.sort();
            v
        })
        .unwrap_or_default();
    if others.is_empty() {
        RebindOutcome::Bound
    } else {
        RebindOutcome::Conflict(others)
    }
}

/// Remove an action's binding.
pub fn clear_key(controls: &mut ControlSettings, action: GameInput) {
    controls.remove_binding(action);
}

/// Every key that is shared by actions that cannot safely share it.
pub fn conflicts(controls: &ControlSettings) -> Vec<KeyConflict> {
    let mut out = Vec::new();
    for (key, set) in &controls.inverse_keybindings {
        if set.len() < 2 {
            continue;
        }
        if !controls.has_conflicting_bindings(key.clone()) {
            continue;
        }
        let mut actions: Vec<GameInput> = set.iter().copied().collect();
        actions.sort();
        // Keep only actions that clash with at least one other on this key.
        let clashing: Vec<GameInput> = actions
            .iter()
            .copied()
            .filter(|a| {
                actions
                    .iter()
                    .any(|b| a != b && !GameInput::can_share_bindings(*a, *b))
            })
            .collect();
        if clashing.len() >= 2 {
            out.push(KeyConflict {
                key: key.clone(),
                actions: clashing,
            });
        }
    }
    out.sort_by(|a, b| a.key.display_string().cmp(&b.key.display_string()));
    out
}

/// All conflict lines for the page.
pub fn conflict_lines(controls: &ControlSettings, name: impl Fn(GameInput) -> String) -> Vec<String> {
    conflicts(controls).iter().map(|c| c.line(&name)).collect()
}

/// Reset every keybinding to defaults.
pub fn reset_all(controls: &mut ControlSettings) {
    let fresh = ControlSettings::default();
    controls.keybindings = fresh.keybindings;
    controls.inverse_keybindings = fresh.inverse_keybindings;
    controls.menubindings = fresh.menubindings;
    controls.inverse_menubindings = fresh.inverse_menubindings;
    controls.last_swap = None;
}

/// Reset every action in one category to its default key.
pub fn reset_category(controls: &mut ControlSettings, category: KeyCategory) {
    for action in actions_in(category) {
        if let Some(old) = controls.keybindings.get(&action).cloned().flatten() {
            if let Some(set) = controls.inverse_keybindings.get_mut(&old) {
                set.remove(&action);
            }
        }
        match ControlSettings::default_binding(action) {
            Some(key) => {
                controls.keybindings.insert(action, Some(key.clone()));
                controls
                    .inverse_keybindings
                    .entry(key)
                    .or_default()
                    .insert(action);
            }
            None => {
                controls.keybindings.insert(action, None);
            }
        }
    }
    controls.last_swap = None;
}

/// Save keybindings to a RON file on disk.
pub fn save_to_disk(controls: &ControlSettings, path: &std::path::Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = ron::ser::to_string_pretty(controls, ron::ser::PrettyConfig::default())
        .map_err(std::io::Error::other)?;
    std::fs::write(path, text)
}

/// Load keybindings from a RON file. Missing or broken files give defaults.
pub fn load_from_disk(path: &std::path::Path) -> ControlSettings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| ron::from_str::<ControlSettings>(&text).ok())
        .unwrap_or_default()
}

/// Actions that have a default controller button binding.
pub fn controller_actions() -> Vec<GameInput> {
    let defaults = ControllerSettings::default();
    let mut v: Vec<GameInput> = GameInput::iter()
        .filter(|action| {
            defaults
                .get_game_button_binding(*action)
                .is_some_and(|button| button != Button::default())
        })
        .collect();
    v.sort();
    v
}

/// Click-then-press a controller button for one action (no swap). Returns
/// any other action that still uses the same button.
pub fn assign_controller_button(
    controller: &mut ControllerSettings,
    action: GameInput,
    button: Button,
) -> RebindOutcome {
    if let Some(old) = controller.get_game_button_binding(action) {
        if let Some(set) = controller.inverse_game_button_map.get_mut(&old) {
            set.remove(&action);
        }
    }
    controller.game_button_map.insert(action, Some(button));
    controller
        .inverse_game_button_map
        .entry(button)
        .or_default()
        .insert(action);
    let others: Vec<GameInput> = controller
        .get_associated_game_button_inputs(&button)
        .map(|set| {
            let mut v: Vec<GameInput> = set
                .iter()
                .copied()
                .filter(|other| {
                    *other != action && !GameInput::can_share_bindings(action, *other)
                })
                .collect();
            v.sort();
            v
        })
        .unwrap_or_default();
    if others.is_empty() {
        RebindOutcome::Bound
    } else {
        RebindOutcome::Conflict(others)
    }
}

/// Remove one controller button binding.
pub fn clear_controller_button(controller: &mut ControllerSettings, action: GameInput) {
    controller.remove_button_binding(action);
}

/// Reset every controller binding to defaults.
pub fn reset_controller(controller: &mut ControllerSettings) {
    *controller = ControllerSettings::default();
}

/// Reset both keyboard/mouse bindings and controller bindings (Reset all).
pub fn reset_all_with_controller(
    controls: &mut ControlSettings,
    controller: &mut ControllerSettings,
) {
    reset_all(controls);
    reset_controller(controller);
}

/// One warning line per shared controller button.
pub fn controller_conflict_lines(
    controller: &ControllerSettings,
    name: impl Fn(GameInput) -> String,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut seen: Vec<(Button, Vec<GameInput>)> = Vec::new();
    for (button, set) in &controller.inverse_game_button_map {
        let mut actions: Vec<GameInput> = set.iter().copied().collect();
        actions.sort();
        let mut group: Vec<GameInput> = Vec::new();
        for action in actions {
            if group
                .iter()
                .any(|other| !GameInput::can_share_bindings(action, *other))
            {
                if !group.contains(&action) {
                    group.push(action);
                }
            } else if group.is_empty() {
                group.push(action);
            }
        }
        if group.len() > 1 {
            seen.push((*button, group));
        }
    }
    for (_, group) in seen {
        let names: Vec<String> = group.iter().map(|a| name(*a)).collect();
        lines.push(format!(
            "Controller conflict: {} is bound to {}.",
            "one button",
            names.join(" and ")
        ));
    }
    lines
}

/// Key used in tests: a simple letter key.
#[cfg(test)]
pub(crate) fn letter(c: &str) -> KeyMouse {
    KeyMouse::Key(winit::keyboard::Key::Character(winit::keyboard::SmolStr::new(c)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A function key not used by any binding in `controls`.
    fn free_key(controls: &ControlSettings) -> KeyMouse {
        use winit::keyboard::{Key, NamedKey};
        for named in [NamedKey::F13, NamedKey::F14, NamedKey::F15, NamedKey::F16, NamedKey::F17, NamedKey::F18] {
            let key = KeyMouse::Key(Key::Named(named));
            if !controls.inverse_keybindings.contains_key(&key) {
                return key;
            }
        }
        panic!("no free function key");
    }

    #[test]
    fn stock_default_key_table_has_no_conflicts() {
        let controls = ControlSettings::default();
        assert!(conflicts(&controls).is_empty(), "stock conflicts: {:?}", conflict_lines(&controls, |g| g.get_localization_key().to_string()));
        let mut seen = HashMap::new();
        for action in GameInput::iter() {
            if let Some(binding) = ControlSettings::default_binding(action) {
                assert!(
                    seen.insert(binding.clone(), action).is_none(),
                    "{:?} shares {} with {:?}",
                    action,
                    binding.display_string(),
                    seen.get(&binding)
                );
            }
        }
        assert_eq!(controls.get_binding(GameInput::Inventory), Some(letter("I")));
        assert_eq!(controls.get_binding(GameInput::Interact), Some(letter("E")));
    }

    #[test]
    fn every_action_is_in_exactly_one_category() {
        let mut seen: HashMap<GameInput, usize> = HashMap::new();
        for (cat, actions) in grouped_actions() {
            assert!(!actions.is_empty(), "category {:?} is empty", cat);
            for action in actions {
                *seen.entry(action).or_default() += 1;
            }
        }
        for action in GameInput::iter() {
            assert_eq!(seen.get(&action), Some(&1), "action {:?}", action);
        }
    }

    #[test]
    fn categories_cover_movement_combat_inventory_social_system() {
        assert!(actions_in(KeyCategory::Movement).contains(&GameInput::MoveForward));
        assert!(actions_in(KeyCategory::Combat).contains(&GameInput::Primary));
        assert!(actions_in(KeyCategory::InventoryAndCrafting).contains(&GameInput::Inventory));
        assert!(actions_in(KeyCategory::Social).contains(&GameInput::Chat));
        assert!(actions_in(KeyCategory::System).contains(&GameInput::Settings));
        assert!(actions_in(KeyCategory::System).contains(&GameInput::Fullscreen));
        assert_eq!(KeyCategory::ALL.len(), 6);
    }

    #[test]
    fn click_then_press_key_rebinds_and_reports_conflict_line() {
        let mut controls = ControlSettings::default();
        // E is the default Interact key. Bind Map to E -> conflict line names
        // Map and Interact.
        let outcome = assign_key(&mut controls, GameInput::Map, letter("E"));
        match outcome {
            RebindOutcome::Conflict(others) => {
                assert!(others.contains(&GameInput::Interact), "others: {others:?}");
            }
            other => panic!("expected conflict, got {other:?}"),
        }
        assert_eq!(controls.get_binding(GameInput::Map), Some(letter("E")));
        let lines = conflict_lines(&controls, |g| g.get_localization_key().to_string());
        let e_line = lines
            .iter()
            .find(|line| line.starts_with("Conflict: E is bound to "))
            .unwrap_or_else(|| panic!("no E conflict line in {lines:?}"));
        assert!(e_line.contains("gameinput-interact"));
        assert!(e_line.contains("gameinput-map"));
        // Rebinding Map to a free key removes Map from every conflict line.
        let free = free_key(&controls);
        let outcome = assign_key(&mut controls, GameInput::Map, free.clone());
        assert_eq!(outcome, RebindOutcome::Bound);
        assert!(conflicts(&controls)
            .iter()
            .all(|c| !c.actions.contains(&GameInput::Map)));
        assert_eq!(controls.get_binding(GameInput::Map), Some(free));
    }

    #[test]
    fn actions_that_can_share_a_key_are_not_a_conflict() {
        let mut controls = ControlSettings::default();
        // Jump and SwimUp may share a key: binding both to a free key gives
        // no conflict from that pair.
        assert!(GameInput::can_share_bindings(GameInput::Jump, GameInput::SwimUp));
        let free = free_key(&controls);
        assert_eq!(
            assign_key(&mut controls, GameInput::Jump, free.clone()),
            RebindOutcome::Bound
        );
        assert_eq!(
            assign_key(&mut controls, GameInput::SwimUp, free.clone()),
            RebindOutcome::Bound
        );
        // Force two incompatible actions onto the same key.
        assign_key(&mut controls, GameInput::MoveForward, free.clone());
        assign_key(&mut controls, GameInput::Jump, free.clone());
        let c = conflicts(&controls);
        assert!(c.iter().any(|c| c.actions.contains(&GameInput::MoveForward)
            && c.actions.contains(&GameInput::Jump)));
    }

    #[test]
    fn reset_one_category_keeps_other_categories() {
        let mut controls = ControlSettings::default();
        assign_key(&mut controls, GameInput::MoveForward, letter("Y"));
        assign_key(&mut controls, GameInput::Inventory, letter("B"));
        assert_eq!(controls.get_binding(GameInput::MoveForward), Some(letter("Y")));
        assert_eq!(controls.get_binding(GameInput::Inventory), Some(letter("B")));
        reset_category(&mut controls, KeyCategory::Movement);
        assert_eq!(
            controls.get_binding(GameInput::MoveForward),
            ControlSettings::default_binding(GameInput::MoveForward)
        );
        assert_eq!(controls.get_binding(GameInput::Inventory), Some(letter("B")));
        let lines = conflict_lines(&controls, |g| g.get_localization_key().to_string());
        assert!(lines.iter().all(|line| !line.contains("gameinput-moveforward")));
    }

    #[test]
    fn reset_all_restores_defaults_and_clears_conflicts() {
        let mut controls = ControlSettings::default();
        assign_key(&mut controls, GameInput::Map, letter("E"));
        assign_key(&mut controls, GameInput::MoveForward, letter("Z"));
        assert!(conflicts(&controls)
            .iter()
            .any(|c| c.actions.contains(&GameInput::Map) || c.actions.contains(&GameInput::MoveForward)));
        reset_all(&mut controls);
        // Only the stock bindings remain, so any conflict matches the defaults.
        assert_eq!(
            conflicts(&controls).len(),
            conflicts(&ControlSettings::default()).len()
        );
        for action in GameInput::iter() {
            assert_eq!(
                controls.get_binding(action),
                ControlSettings::default_binding(action),
                "action {:?}",
                action
            );
        }
    }

    #[test]
    fn saved_keybinds_load_back_from_disk() {
        let dir = std::env::temp_dir().join(format!(
            "amalgam_keybinds_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("keys.ron");
        let mut controls = ControlSettings::default();
        assign_key(&mut controls, GameInput::Inventory, letter("B"));
        assign_key(&mut controls, GameInput::MoveForward, letter("Y"));
        save_to_disk(&controls, &path).unwrap();
        assert!(path.is_file());
        let loaded = load_from_disk(&path);
        assert_eq!(loaded.get_binding(GameInput::Inventory), Some(letter("B")));
        assert_eq!(loaded.get_binding(GameInput::MoveForward), Some(letter("Y")));
        // A missing file falls back to defaults instead of failing.
        let missing = load_from_disk(&dir.join("missing.ron"));
        assert_eq!(missing.get_binding(GameInput::Inventory), Some(letter("I")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleared_binding_removes_inverse_entry() {
        let mut controls = ControlSettings::default();
        clear_key(&mut controls, GameInput::Inventory);
        assert_eq!(controls.get_binding(GameInput::Inventory), None);
        let inverse = controls
            .inverse_keybindings
            .get(&letter("I"))
            .cloned()
            .unwrap_or_default();
        assert!(!inverse.contains(&GameInput::Inventory));
        let _: HashSet<GameInput> = inverse;
    }

    #[test]
    fn controller_rebind_and_reset_all_restore_defaults() {
        use crate::settings::controller::Button;
        use gilrs::Button as GilButton;
        let mut controls = ControlSettings::default();
        let mut controller = ControllerSettings::default();
        assert!(!controller_actions().is_empty());

        let default_inventory = controller.get_game_button_binding(GameInput::Inventory);
        let new_button = Button::Simple(GilButton::North);
        let outcome = assign_controller_button(&mut controller, GameInput::Inventory, new_button);
        assert!(matches!(outcome, RebindOutcome::Bound | RebindOutcome::Conflict(_)));
        assert_eq!(controller.get_game_button_binding(GameInput::Inventory), Some(new_button));
        // Only the chosen action changed; another action keeps its binding.
        let other = GameInput::Jump;
        assert_eq!(
            controller.get_game_button_binding(other),
            ControllerSettings::default().get_game_button_binding(other)
        );
        // A conflicting button reports the other action.
        let jump_button = ControllerSettings::default()
            .get_game_button_binding(GameInput::Jump)
            .unwrap();
        match assign_controller_button(&mut controller, GameInput::Inventory, jump_button) {
            RebindOutcome::Conflict(actions) => assert!(actions.contains(&GameInput::Jump)),
            RebindOutcome::Bound => panic!("expected conflict with Jump on its default button"),
        }

        // Click-then-press clears one binding.
        clear_controller_button(&mut controller, GameInput::Inventory);
        assert_eq!(controller.get_game_button_binding(GameInput::Inventory), None);

        // Customize both keyboard and controller, then Reset all resets both.
        assign_key(&mut controls, GameInput::Inventory, letter("B"));
        assign_controller_button(&mut controller, GameInput::Jump, Button::Simple(GilButton::North));
        reset_all_with_controller(&mut controls, &mut controller);
        assert_eq!(controls.get_binding(GameInput::Inventory), ControlSettings::default_binding(GameInput::Inventory));
        assert_eq!(controller.get_game_button_binding(GameInput::Inventory), default_inventory);
        assert_eq!(
            controller.get_game_button_binding(GameInput::Jump),
            ControllerSettings::default().get_game_button_binding(GameInput::Jump)
        );

        // Any conflict lines mention controller.
        let lines = controller_conflict_lines(&ControllerSettings::default(), |g| format!("{g:?}"));
        assert!(lines.iter().all(|l| l.starts_with("Controller conflict:")));
    }
}
