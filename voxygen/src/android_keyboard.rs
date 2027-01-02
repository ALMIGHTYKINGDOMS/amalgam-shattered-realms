//! Phone system keyboard bridge state (s13).
//!
//! The Android Activity shows the real system keyboard for the character name
//! field, the chat box and the phone bag search box. An invisible `EditText`
//! in the Activity receives the typing and sends the full text back over JNI.
//! This module turns each full-text change into small key edits (backspace and
//! typed characters) the window feeds into the focused conrod/iced field, and
//! remembers which field asked for the keyboard so Done can send chat or keep
//! the name.
//!
//! The state machine is pure and tested on the desktop. The JNI entry points
//! are in the Android glue crate; `Window` drains the queue once a frame.

use std::sync::{Mutex, OnceLock};

/// Which text field asked for the phone keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardTarget {
    /// Character creation / edit name field (iced).
    Name,
    /// Chat input (conrod).
    Chat,
    /// Phone bag search box on Craft and Recipes.
    Search,
}

impl KeyboardTarget {
    /// Tag passed to the Activity so it can pick the IME action (Done/Send).
    pub fn tag(self) -> i32 {
        match self {
            KeyboardTarget::Name => 0,
            KeyboardTarget::Chat => 1,
            KeyboardTarget::Search => 2,
        }
    }
}

/// How the Activity window treats the keyboard. `AdjustNothing` keeps the game
/// view at the same size and position while the keyboard is open or closed,
/// so the screen never shifts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImeWindowMode {
    AdjustNothing,
}

pub const IME_WINDOW_MODE: ImeWindowMode = ImeWindowMode::AdjustNothing;

/// One edit derived from a full-text change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyOp {
    Char(char),
    Backspace,
    /// Send chat (phone keyboard Done on the chat box).
    Enter,
    /// Keyboard closed on Done.
    Done,
}

/// Pending edits for the window to apply to the focused field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyboardEvents {
    /// Field the keyboard is (or was) open for. `None` when closed.
    pub target: Option<KeyboardTarget>,
    pub keys: Vec<KeyOp>,
    /// Full text in the hidden field after `keys` were applied.
    pub text: String,
    /// The keyboard closed on Done, Send or Back.
    pub done: bool,
    /// True when Done on the chat box must send the line.
    pub send_chat: bool,
}

/// What changed between the old text and the new full text. The hidden field
/// keeps its cursor at the end, so the change is a backspace run at the end
/// of the old text followed by the new characters.
pub fn diff_text(old: &str, new: &str) -> (usize, Vec<char>) {
    let old_chars: Vec<char> = old.chars().collect();
    let new_chars: Vec<char> = new.chars().collect();
    let mut prefix = 0;
    while prefix < old_chars.len() && prefix < new_chars.len() && old_chars[prefix] == new_chars[prefix] {
        prefix += 1;
    }
    let deleted = old_chars.len() - prefix;
    let added = new_chars[prefix..].to_vec();
    (deleted, added)
}

/// State of the phone keyboard bridge.
#[derive(Clone, Debug, Default)]
pub struct KeyboardState {
    open: bool,
    target: Option<KeyboardTarget>,
    /// Text last known to be in the hidden Android `EditText`.
    text: String,
    pending_ops: Vec<KeyOp>,
    /// Done, Send or Back closed the keyboard; reported once by `drain`.
    finished: bool,
}

impl KeyboardState {
    /// Open the phone keyboard for `target`, starting with `initial` text.
    pub fn show(&mut self, target: KeyboardTarget, initial: &str) {
        self.open = true;
        self.target = Some(target);
        self.text = initial.to_owned();
        self.pending_ops.clear();
        self.finished = false;
    }

    /// Close without sending anything (Back key, tab change, screen change).
    /// Pending edits are kept so the field ends at the text on screen.
    pub fn cancel(&mut self) {
        if self.open {
            self.open = false;
            self.finished = true;
        }
    }

    /// Close the keyboard (activity side hides it too).
    pub fn hide(&mut self) { self.cancel(); }

    pub fn is_open(&self) -> bool { self.open }
    pub fn target(&self) -> Option<KeyboardTarget> { self.target }
    pub fn text(&self) -> &str { &self.text }

    /// The hidden field text changed to `full` (Java TextWatcher).
    pub fn on_text(&mut self, full: &str) {
        if !self.open || self.target.is_none() {
            return;
        }
        let full = full.replace(['\n', '\r'], " ");
        let (deleted, added) = diff_text(&self.text, &full);
        for _ in 0..deleted {
            self.pending_ops.push(KeyOp::Backspace);
        }
        for c in added {
            self.pending_ops.push(KeyOp::Char(c));
        }
        self.text = full;
    }

    /// Done / Send pressed on the phone keyboard with `full` text.
    pub fn on_done(&mut self, full: &str) {
        if !self.open {
            return;
        }
        self.on_text(full);
        if self.target == Some(KeyboardTarget::Chat) {
            self.pending_ops.push(KeyOp::Enter);
        }
        self.pending_ops.push(KeyOp::Done);
        self.open = false;
        self.finished = true;
    }

    /// Back key pressed: close the keyboard and send nothing.
    pub fn on_cancel(&mut self) { self.cancel(); }

    /// Take the pending edits once a frame. While the keyboard stays open the
    /// target repeats so each text change is routed; after Done/Back the
    /// target is cleared and `done` is set once.
    pub fn drain(&mut self) -> KeyboardEvents {
        let target = if self.open {
            self.target
        } else if self.finished {
            self.target.take()
        } else {
            None
        };
        let keys = std::mem::take(&mut self.pending_ops);
        let done = std::mem::take(&mut self.finished);
        let text = self.text.clone();
        let send_chat = target == Some(KeyboardTarget::Chat) && keys.contains(&KeyOp::Enter);
        if done {
            self.text.clear();
            self.target = None;
        }
        KeyboardEvents { target, keys, text, done, send_chat }
    }

    /// True when the window must stay the same size (no resize/pan on IME).
    pub fn keeps_window_size() -> bool { IME_WINDOW_MODE == ImeWindowMode::AdjustNothing }
}

static GLOBAL: OnceLock<Mutex<KeyboardState>> = OnceLock::new();

fn global() -> &'static Mutex<KeyboardState> {
    GLOBAL.get_or_init(|| Mutex::new(KeyboardState::default()))
}

fn with_state<R>(f: impl FnOnce(&mut KeyboardState) -> R) -> R {
    let mut state = global().lock().unwrap_or_else(|e| e.into_inner());
    f(&mut state)
}

/// Java JNI: hidden field text changed.
pub fn on_phone_text(full: &str) { with_state(|s| s.on_text(full)); }

/// Java JNI: Done / Send pressed on the phone keyboard.
pub fn on_phone_done(full: &str) { with_state(|s| s.on_done(full)); }

/// Java JNI: Back key pressed with the keyboard open.
pub fn on_phone_cancel() { with_state(|s| s.on_cancel()); }

/// Open the phone keyboard for `target` with the current field text.
pub fn show_keyboard(target: KeyboardTarget, initial: &str) {
    with_state(|s| s.show(target, initial));
    #[cfg(target_os = "android")]
    {
        crate::android::show_keyboard(initial, target.tag());
    }
}

/// Close the phone keyboard on the Activity side.
pub fn hide_keyboard() {
    with_state(|s| s.hide());
    #[cfg(target_os = "android")]
    {
        crate::android::hide_keyboard();
    }
}

/// Drain edits from the JNI thread to the app thread once a frame.
pub fn drain() -> KeyboardEvents { with_state(|s| s.drain()) }

pub fn is_open() -> bool { with_state(|s| s.is_open()) }
pub fn target() -> Option<KeyboardTarget> { with_state(|s| s.target()) }
pub fn current_text() -> String { with_state(|s| s.text().to_owned()) }

/// Reset for tests.
pub fn reset() { with_state(|s| *s = KeyboardState::default()); }

#[cfg(test)]
mod s13_tests {
    use super::*;

    #[test]
    fn name_field_opens_takes_typing_and_closes_on_done() {
        reset();
        let mut state = KeyboardState::default();
        state.show(KeyboardTarget::Name, "Hero");
        assert!(state.is_open());
        assert_eq!(state.target(), Some(KeyboardTarget::Name));
        assert_eq!(state.text(), "Hero");
        // Typing appends characters; the field text follows the full text.
        state.on_text("Heroine");
        let ev = state.drain();
        assert_eq!(ev.keys, vec![KeyOp::Char('i'), KeyOp::Char('n'), KeyOp::Char('e')]);
        assert_eq!(ev.target, Some(KeyboardTarget::Name));
        assert_eq!(ev.text, "Heroine");
        assert!(!ev.done);
        assert!(!ev.send_chat);
        assert_eq!(state.text(), "Heroine");
        // Backspace sends Backspace edits.
        state.on_text("Her");
        let ev = state.drain();
        assert_eq!(ev.keys, vec![KeyOp::Backspace; 4]);
        assert_eq!(state.text(), "Her");
        // Done keeps the text in the name field and closes the keyboard.
        state.on_text("Kael");
        let ev = state.drain();
        assert_eq!(ev.keys.len(), 7); // 3 backspaces + 4 chars
        state.on_done("Kael");
        let ev = state.drain();
        assert_eq!(ev.target, Some(KeyboardTarget::Name));
        assert_eq!(ev.keys, vec![KeyOp::Done]);
        assert!(ev.done);
        assert_eq!(ev.text, "Kael");
        assert!(!ev.send_chat);
        assert!(!state.is_open());
        assert_eq!(state.target(), None);
        assert!(!state.drain().done);
        // The window does not resize or shift for the keyboard.
        assert!(KeyboardState::keeps_window_size());
        assert_eq!(IME_WINDOW_MODE, ImeWindowMode::AdjustNothing);
    }

    #[test]
    fn chat_box_opens_takes_typing_and_done_sends() {
        reset();
        let mut state = KeyboardState::default();
        state.show(KeyboardTarget::Chat, "");
        assert!(state.is_open());
        state.on_text("hello");
        state.on_text("hello world");
        let ev = state.drain();
        assert_eq!(ev.keys.len(), 11);
        assert_eq!(ev.keys[5], KeyOp::Char(' '));
        assert_eq!(ev.keys[10], KeyOp::Char('d'));
        // Editing at the end becomes backspaces plus the new tail.
        state.on_text("hello word");
        let ev = state.drain();
        assert_eq!(ev.keys, vec![KeyOp::Backspace, KeyOp::Backspace, KeyOp::Char('d')]);
        // Done sends the chat line (Enter) and closes the keyboard.
        state.on_done("hello world");
        let ev = state.drain();
        assert_eq!(ev.target, Some(KeyboardTarget::Chat));
        assert_eq!(ev.keys, vec![KeyOp::Backspace, KeyOp::Char('l'), KeyOp::Char('d'), KeyOp::Enter, KeyOp::Done]);
        assert!(ev.done);
        assert_eq!(ev.text, "hello world");
        assert!(ev.send_chat);
        assert!(!state.is_open());
    }

    #[test]
    fn search_box_opens_takes_typing_and_closes_without_sending() {
        reset();
        let mut state = KeyboardState::default();
        state.show(KeyboardTarget::Search, "ir");
        state.on_text("iro");
        let ev = state.drain();
        assert_eq!(ev.keys, vec![KeyOp::Char('o')]);
        state.on_done("iron");
        let ev = state.drain();
        assert_eq!(ev.target, Some(KeyboardTarget::Search));
        assert_eq!(ev.keys, vec![KeyOp::Char('n'), KeyOp::Done]);
        assert!(ev.done);
        assert_eq!(ev.text, "iron");
        assert!(!ev.send_chat);
        assert!(!state.is_open());
        assert!(KeyboardState::keeps_window_size());
    }

    #[test]
    fn cancel_closes_without_edits_or_shift() {
        reset();
        let mut state = KeyboardState::default();
        state.show(KeyboardTarget::Chat, "");
        state.on_text("abc");
        state.on_cancel();
        assert!(!state.is_open());
        let ev = state.drain();
        assert_eq!(ev.keys.len(), 3);
        assert_eq!(ev.text, "abc");
        assert!(ev.done);
        assert!(!ev.send_chat);
        assert_eq!(ev.target, Some(KeyboardTarget::Chat));
        assert!(!state.drain().done);
        assert_eq!(state.drain().target, None);
        // Text typed after close is ignored.
        state.on_text("abc def");
        assert!(state.drain().keys.is_empty());
        // Reopening starts from the new field text.
        state.show(KeyboardTarget::Name, "Ayla");
        state.on_text("Ayla2");
        let ev = state.drain();
        assert_eq!(ev.keys, vec![KeyOp::Char('2')]);
    }

    #[test]
    fn global_jni_queue_drains_once() {
        reset();
        show_keyboard(KeyboardTarget::Name, "Bo");
        on_phone_text("Bob");
        let ev = drain();
        assert_eq!(ev.keys, vec![KeyOp::Char('b')]);
        assert_eq!(ev.target, Some(KeyboardTarget::Name));
        assert!(drain().keys.is_empty());
        assert_eq!(ev.text, "Bob");
        on_phone_done("Bobby");
        let ev = drain();
        assert_eq!(ev.target, Some(KeyboardTarget::Name));
        assert_eq!(ev.keys, vec![KeyOp::Char('b'), KeyOp::Char('y'), KeyOp::Done]);
        assert!(ev.done);
        assert_eq!(ev.text, "Bobby");
        assert!(!is_open());
        // JNI calls with no open keyboard do nothing.
        on_phone_text("late");
        on_phone_done("late");
        assert!(drain().keys.is_empty());
        reset();
    }
}
