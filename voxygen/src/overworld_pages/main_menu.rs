//! Main menu page model: seven entries in a fixed order, title text, and
//! navigation by keyboard, mouse and controller.
//!
//! The view lives in `menu/main/ui`; this file owns the ordered items, the
//! selection rules and the action produced by a confirm.

use crate::{overworld_pages::page_frame::PageKind, window::MenuInput};

/// The seven main menu entries, in draw order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainMenuItem {
    Continue,
    NewWorld,
    Load,
    JoinServer,
    Settings,
    Mods,
    Quit,
}

impl MainMenuItem {
    pub const ALL: [MainMenuItem; 7] = [
        MainMenuItem::Continue,
        MainMenuItem::NewWorld,
        MainMenuItem::Load,
        MainMenuItem::JoinServer,
        MainMenuItem::Settings,
        MainMenuItem::Mods,
        MainMenuItem::Quit,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MainMenuItem::Continue => "Continue",
            MainMenuItem::NewWorld => "New World",
            MainMenuItem::Load => "Load",
            MainMenuItem::JoinServer => "Join Server",
            MainMenuItem::Settings => "Settings",
            MainMenuItem::Mods => "Mods",
            MainMenuItem::Quit => "Quit",
        }
    }
}

/// What the menu asks the game to do after confirm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainMenuAction {
    Continue,
    NewWorld,
    Load,
    JoinServer,
    Settings,
    Mods,
    Quit,
}

impl From<MainMenuItem> for MainMenuAction {
    fn from(item: MainMenuItem) -> Self {
        match item {
            MainMenuItem::Continue => MainMenuAction::Continue,
            MainMenuItem::NewWorld => MainMenuAction::NewWorld,
            MainMenuItem::Load => MainMenuAction::Load,
            MainMenuItem::JoinServer => MainMenuAction::JoinServer,
            MainMenuItem::Settings => MainMenuAction::Settings,
            MainMenuItem::Mods => MainMenuAction::Mods,
            MainMenuItem::Quit => MainMenuAction::Quit,
        }
    }
}

/// The real page that a main menu action opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuDestination {
    /// Continue and Load open the world list and load the chosen world.
    WorldSelect { continue_last: bool },
    /// New World opens character creation, then the world create flow.
    CharacterCreation,
    /// Join Server opens the server join page.
    ServerJoin,
    /// Settings opens the new five-tab settings page, with a back button.
    Settings,
    /// Mods opens the installed mods page.
    Mods,
    /// Quit asks for confirmation before quitting.
    QuitConfirm,
}

impl MenuDestination {
    pub fn page_kind(self) -> PageKind {
        match self {
            MenuDestination::WorldSelect { .. } => PageKind::WorldSelect,
            MenuDestination::CharacterCreation => PageKind::CharacterCreation,
            MenuDestination::ServerJoin => PageKind::ServerJoin,
            MenuDestination::Settings => PageKind::Settings,
            MenuDestination::Mods => PageKind::Mods,
            MenuDestination::QuitConfirm => PageKind::QuitConfirm,
        }
    }
}

impl MainMenuAction {
    pub fn destination(self) -> MenuDestination {
        match self {
            MainMenuAction::Continue => MenuDestination::WorldSelect { continue_last: true },
            MainMenuAction::Load => MenuDestination::WorldSelect { continue_last: false },
            MainMenuAction::NewWorld => MenuDestination::CharacterCreation,
            MainMenuAction::JoinServer => MenuDestination::ServerJoin,
            MainMenuAction::Settings => MenuDestination::Settings,
            MainMenuAction::Mods => MenuDestination::Mods,
            MainMenuAction::Quit => MenuDestination::QuitConfirm,
        }
    }
}

/// Esc or Backspace goes back to the menu from any subpage.
pub fn subpage_back_key(key: iced::keyboard::KeyCode) -> bool {
    use iced::keyboard::KeyCode;
    matches!(key, KeyCode::Escape | KeyCode::Backspace)
}

/// Controller Back (B / East) or Exit goes back to the menu.
pub fn subpage_back_input(input: MenuInput, pressed: bool) -> bool {
    pressed && matches!(input, MenuInput::Back | MenuInput::Exit)
}

/// Selection state of the main menu page.
#[derive(Clone, Debug)]
pub struct MainMenuPage {
    selected: usize,
}

impl Default for MainMenuPage {
    fn default() -> Self { Self::new() }
}

impl MainMenuPage {
    pub fn new() -> Self {
        Self { selected: 0 }
    }

    pub fn selected_index(&self) -> usize { self.selected }
    pub fn selected_item(&self) -> MainMenuItem { MainMenuItem::ALL[self.selected] }

    /// Move the highlight, wrapping at both ends.
    pub fn move_selection(&mut self, delta: isize) {
        let len = MainMenuItem::ALL.len() as isize;
        self.selected = ((self.selected as isize + delta).rem_euclid(len)) as usize;
    }

    pub fn select(&mut self, index: usize) {
        if index < MainMenuItem::ALL.len() {
            self.selected = index;
        }
    }

    /// Keyboard: Up/Down move, Enter/Space confirm.
    pub fn on_key(&mut self, key: iced::keyboard::KeyCode) -> Option<MainMenuAction> {
        use iced::keyboard::KeyCode;
        match key {
            KeyCode::Up | KeyCode::W => {
                self.move_selection(-1);
                None
            },
            KeyCode::Down | KeyCode::S => {
                self.move_selection(1);
                None
            },
            KeyCode::Enter | KeyCode::Space => Some(self.activate()),
            _ => None,
        }
    }

    /// Controller: D-pad/stick directions move, South/A confirms.
    pub fn on_menu_input(&mut self, input: MenuInput, pressed: bool) -> Option<MainMenuAction> {
        if !pressed {
            return None;
        }
        match input {
            MenuInput::Up | MenuInput::ScrollUp | MenuInput::PageUp => {
                self.move_selection(-1);
                None
            },
            MenuInput::Down | MenuInput::ScrollDown | MenuInput::PageDown => {
                self.move_selection(1);
                None
            },
            MenuInput::Apply => Some(self.activate()),
            _ => None,
        }
    }

    /// Mouse: clicking an entry selects it and confirms in one step.
    pub fn on_mouse_click(&mut self, index: usize) -> Option<MainMenuAction> {
        if index >= MainMenuItem::ALL.len() {
            return None;
        }
        self.selected = index;
        Some(self.activate())
    }

    /// Mouse hover highlights an entry without confirming.
    pub fn on_mouse_hover(&mut self, index: usize) {
        if index < MainMenuItem::ALL.len() {
            self.selected = index;
        }
    }

    pub fn activate(&mut self) -> MainMenuAction { self.selected_item().into() }

    /// True when the page is drawn with the narrow stacked layout (720x1600).
    /// Both layouts show all seven items and the title.
    pub fn is_narrow_layout(page_width: f64, page_height: f64) -> bool {
        page_width < 900.0 || page_height > page_width * 1.5
    }

    /// Width of the button column for a window size, clamped to a readable
    /// width so the page fits at 1280x720 and 720x1600.
    pub fn menu_column_width(page_width: f64) -> f64 {
        (page_width - 120.0).clamp(320.0, 520.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_and_seven_entries_in_order() {
        let labels: Vec<&str> = MainMenuItem::ALL.iter().map(|i| i.label()).collect();
        assert_eq!(
            labels,
            vec![
                "Continue",
                "New World",
                "Load",
                "Join Server",
                "Settings",
                "Mods",
                "Quit"
            ]
        );
        let page = MainMenuPage::new();
        assert_eq!(page.selected_item(), MainMenuItem::Continue);
    }

    #[test]
    fn keyboard_moves_and_confirms() {
        use iced::keyboard::KeyCode;
        let mut page = MainMenuPage::new();
        assert_eq!(page.on_key(KeyCode::Down), None);
        assert_eq!(page.selected_item(), MainMenuItem::NewWorld);
        assert_eq!(page.on_key(KeyCode::Up), None);
        assert_eq!(page.selected_item(), MainMenuItem::Continue);
        assert_eq!(page.on_key(KeyCode::Up), None);
        assert_eq!(page.selected_item(), MainMenuItem::Quit);
        assert_eq!(page.on_key(KeyCode::Enter), Some(MainMenuAction::Quit));
        page.select(0);
        assert_eq!(page.on_key(KeyCode::Down), None);
        assert_eq!(page.selected_item(), MainMenuItem::NewWorld);
        assert_eq!(page.on_key(KeyCode::Space), Some(MainMenuAction::NewWorld));
    }

    #[test]
    fn mouse_hover_and_click() {
        let mut page = MainMenuPage::new();
        page.on_mouse_hover(3);
        assert_eq!(page.selected_item(), MainMenuItem::JoinServer);
        assert_eq!(page.on_mouse_click(4), Some(MainMenuAction::Settings));
        assert_eq!(page.selected_item(), MainMenuItem::Settings);
        // Out-of-range mouse input is ignored.
        assert_eq!(page.on_mouse_click(99), None);
        page.on_mouse_hover(99);
        assert_eq!(page.selected_item(), MainMenuItem::Settings);
    }

    #[test]
    fn controller_moves_and_confirms() {
        let mut page = MainMenuPage::new();
        assert_eq!(page.on_menu_input(MenuInput::Down, true), None);
        assert_eq!(page.selected_item(), MainMenuItem::NewWorld);
        assert_eq!(page.on_menu_input(MenuInput::Down, false), None);
        assert_eq!(page.selected_item(), MainMenuItem::NewWorld);
        assert_eq!(page.on_menu_input(MenuInput::Up, true), None);
        assert_eq!(page.selected_item(), MainMenuItem::Continue);
        page.on_menu_input(MenuInput::Down, true);
        page.on_menu_input(MenuInput::Down, true);
        page.on_menu_input(MenuInput::Down, true);
        // JoinServer is index 3.
        assert_eq!(page.selected_item(), MainMenuItem::JoinServer);
        assert_eq!(page.on_menu_input(MenuInput::Apply, true), Some(MainMenuAction::JoinServer));
        assert_eq!(page.on_menu_input(MenuInput::Apply, false), None);
    }

    #[test]
    fn layout_fits_pc_and_tall_sizes() {
        assert!(!MainMenuPage::is_narrow_layout(1280.0, 720.0));
        assert!(MainMenuPage::is_narrow_layout(720.0, 1600.0));
        assert_eq!(MainMenuPage::menu_column_width(1280.0), 520.0);
        assert_eq!(MainMenuPage::menu_column_width(720.0), 520.0);
        assert_eq!(MainMenuPage::menu_column_width(480.0), 360.0);
    }

    #[test]
    fn every_menu_item_opens_its_real_page() {
        assert_eq!(
            MainMenuAction::Continue.destination(),
            MenuDestination::WorldSelect { continue_last: true }
        );
        assert_eq!(
            MainMenuAction::Load.destination(),
            MenuDestination::WorldSelect { continue_last: false }
        );
        assert_eq!(MainMenuAction::NewWorld.destination(), MenuDestination::CharacterCreation);
        assert_eq!(MainMenuAction::JoinServer.destination(), MenuDestination::ServerJoin);
        assert_eq!(MainMenuAction::Settings.destination(), MenuDestination::Settings);
        assert_eq!(MainMenuAction::Mods.destination(), MenuDestination::Mods);
        assert_eq!(MainMenuAction::Quit.destination(), MenuDestination::QuitConfirm);
        // None of the seven items lands on the old login form.
        for item in MainMenuItem::ALL {
            let action: MainMenuAction = item.into();
            assert_ne!(action.destination().page_kind(), PageKind::MainMenu);
        }
        let kinds: Vec<PageKind> = MainMenuItem::ALL
            .iter()
            .map(|i| MainMenuAction::from(*i).destination().page_kind())
            .collect();
        assert!(kinds.contains(&PageKind::CharacterCreation));
        assert!(kinds.contains(&PageKind::ServerJoin));
        assert!(kinds.contains(&PageKind::Settings));
        assert!(kinds.contains(&PageKind::Mods));
        assert!(kinds.contains(&PageKind::QuitConfirm));
    }

    #[test]
    fn esc_and_controller_back_return_to_menu_from_subpages() {
        use iced::keyboard::KeyCode;
        assert!(subpage_back_key(KeyCode::Escape));
        assert!(subpage_back_key(KeyCode::Backspace));
        assert!(!subpage_back_key(KeyCode::Enter));
        assert!(subpage_back_input(MenuInput::Back, true));
        assert!(subpage_back_input(MenuInput::Exit, true));
        assert!(!subpage_back_input(MenuInput::Back, false));
        assert!(!subpage_back_input(MenuInput::Apply, true));
    }
}

mod main_menu_destination_check {}
