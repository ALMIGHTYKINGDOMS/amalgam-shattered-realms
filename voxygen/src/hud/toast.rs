//! Small toast messages for craft results and saved keybinds.

use std::collections::VecDeque;

/// Seconds a toast stays on screen.
pub const TOAST_SECONDS: f32 = 2.6;
/// Seconds of fade in and fade out.
pub const TOAST_FADE_SECONDS: f32 = 0.2;
/// Maximum number of toasts kept in the queue.
pub const MAX_TOASTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    CraftSuccess,
    CraftFail,
    KeybindSaved,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub kind: ToastKind,
    pub text: String,
    pub age: f32,
}

#[derive(Clone, Debug, Default)]
pub struct ToastQueue {
    toasts: VecDeque<Toast>,
}

impl ToastQueue {
    pub fn new() -> Self { Self::default() }

    /// Add a toast. Old toasts fall off when the queue is full.
    pub fn push(&mut self, kind: ToastKind, text: impl Into<String>) {
        if self.toasts.len() >= MAX_TOASTS {
            self.toasts.pop_front();
        }
        self.toasts.push_back(Toast {
            kind,
            text: text.into(),
            age: 0.0,
        });
    }

    /// Age the toasts and remove the expired ones.
    pub fn update(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        for toast in &mut self.toasts {
            toast.age += dt;
        }
        self.toasts.retain(|toast| toast.age < TOAST_SECONDS);
    }

    /// The toast to show now and its opacity (0..1).
    pub fn current(&self) -> Option<(&Toast, f32)> {
        let toast = self.toasts.front()?;
        let remaining = TOAST_SECONDS - toast.age;
        let alpha = (toast.age / TOAST_FADE_SECONDS)
            .min(remaining / TOAST_FADE_SECONDS)
            .clamp(0.0, 1.0);
        Some((toast, alpha))
    }

    pub fn len(&self) -> usize { self.toasts.len() }

    pub fn is_empty(&self) -> bool { self.toasts.is_empty() }

    pub fn toasts(&self) -> impl Iterator<Item = &Toast> { self.toasts.iter() }

    pub fn clear(&mut self) { self.toasts.clear(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_queue_keeps_order_and_limit() {
        let mut queue = ToastQueue::new();
        assert!(queue.is_empty());
        queue.push(ToastKind::CraftSuccess, "Crafted an iron sword");
        queue.push(ToastKind::CraftFail, "Missing ingredients");
        assert_eq!(queue.len(), 2);
        let (first, _) = queue.current().expect("a toast is visible");
        assert_eq!(first.kind, ToastKind::CraftSuccess);
        assert_eq!(first.text, "Crafted an iron sword");

        queue.push(ToastKind::KeybindSaved, "Keybind saved");
        queue.push(ToastKind::CraftFail, "No station");
        assert_eq!(queue.len(), MAX_TOASTS);
        // Oldest toast fell off.
        let kinds: Vec<ToastKind> = queue.toasts().map(|t| t.kind).collect();
        assert_eq!(
            kinds,
            vec![
                ToastKind::CraftFail,
                ToastKind::KeybindSaved,
                ToastKind::CraftFail
            ]
        );
    }

    #[test]
    fn toasts_fade_in_and_out_and_expire() {
        let mut queue = ToastQueue::new();
        queue.push(ToastKind::CraftSuccess, "Crafted");
        let (_, alpha) = queue.current().expect("toast");
        assert_eq!(alpha, 0.0);
        queue.update(TOAST_FADE_SECONDS);
        let (_, alpha) = queue.current().expect("toast");
        assert_eq!(alpha, 1.0);
        queue.update(TOAST_SECONDS);
        assert!(queue.is_empty());
        assert!(queue.current().is_none());
    }
}
