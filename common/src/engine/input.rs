//! Key rebinding and controller support helpers.
//!
//! Key rebinding builds on the client's `ControlSettings`; this module holds
//! the conflict and rebind rules plus controller mapping with a stick deadzone
//! and adjustable sensitivity.

use hashbrown::HashMap;
use std::hash::Hash;

/// One key-to-action table with rebinding and conflict checks.
#[derive(Clone, Debug)]
pub struct BindingSet<A: Eq + Hash + Copy> {
    defaults: HashMap<A, Option<String>>,
    bindings: HashMap<A, Option<String>>,
}

impl<A: Eq + Hash + Copy> BindingSet<A> {
    pub fn new(defaults: impl IntoIterator<Item = (A, Option<String>)>) -> Self {
        let defaults: HashMap<A, Option<String>> = defaults.into_iter().collect();
        let bindings = defaults.clone();
        Self { defaults, bindings }
    }

    pub fn get(&self, action: A) -> Option<&str> {
        self.bindings.get(&action).and_then(|b| b.as_deref())
    }

    /// Rebind an action. Returns the actions that now share the same key
    /// (including this one) if there is a conflict. The binding still changes:
    /// the UI can warn the player and let them fix it.
    pub fn rebind(&mut self, action: A, key: Option<String>) -> Vec<A> {
        self.bindings.insert(action, key.clone());
        let Some(key) = key else {
            return Vec::new();
        };
        let mut conflicts = Vec::new();
        for (other, bound) in &self.bindings {
            if bound.as_deref() == Some(key.as_str()) {
                conflicts.push(*other);
            }
        }
        conflicts
    }

    /// Put one action back to its default key.
    pub fn reset(&mut self, action: A) {
        if let Some(default) = self.defaults.get(&action) {
            self.bindings.insert(action, default.clone());
        } else {
            self.bindings.remove(&action);
        }
    }

    /// Put every action back to its default key.
    pub fn reset_all(&mut self) { self.bindings = self.defaults.clone(); }

    pub fn is_customized(&self, action: A) -> bool {
        self.bindings.get(&action) != self.defaults.get(&action)
    }

    pub fn custom_count(&self) -> usize {
        self.bindings
            .iter()
            .filter(|(action, bound)| self.defaults.get(*action) != Some(*bound))
            .count()
    }
}

/// Controller look and move response.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControllerConfig {
    /// Stick values inside this radius count as center.
    pub deadzone: f32,
    /// Max movement speed in blocks per second.
    pub move_speed: f32,
    /// Max camera turn in radians per second.
    pub look_speed: f32,
    /// Invert the vertical look axis.
    pub invert_y: bool,
}

impl Default for ControllerConfig {
    fn default() -> Self {
        Self {
            deadzone: 0.15,
            move_speed: 6.0,
            look_speed: 3.0,
            invert_y: false,
        }
    }
}

/// Apply a radial deadzone and rescale the rest to 0..1. Values inside the
/// deadzone become exactly zero so stick drift does not move the player.
pub fn apply_deadzone(x: f32, y: f32, deadzone: f32) -> (f32, f32) {
    let dz = deadzone.clamp(0.0, 0.95);
    let len = (x * x + y * y).sqrt();
    if len <= dz {
        return (0.0, 0.0);
    }
    let scaled = ((len - dz) / (1.0 - dz)).min(1.0);
    let nx = x / len * scaled;
    let ny = y / len * scaled;
    (nx.clamp(-1.0, 1.0), ny.clamp(-1.0, 1.0))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StickOutput {
    pub forward: f32,
    pub right: f32,
    pub look_yaw: f32,
    pub look_pitch: f32,
}

/// Convert raw left and right stick values to movement and look deltas for a
/// frame of `dt` seconds. Raw values are -1..1.
pub fn controller_frame(
    left: (f32, f32),
    right: (f32, f32),
    trigger_move: f32,
    config: ControllerConfig,
    dt: f32,
) -> StickOutput {
    let (lx, ly) = apply_deadzone(left.0, left.1, config.deadzone);
    let (rx, ry) = apply_deadzone(right.0, right.1, config.deadzone);
    let trigger = trigger_move.clamp(-1.0, 1.0);
    let dt = dt.max(0.0);
    let pitch_sign = if config.invert_y { -1.0 } else { 1.0 };
    StickOutput {
        forward: (ly + trigger).clamp(-1.0, 1.0) * config.move_speed * dt,
        right: lx * config.move_speed * dt,
        look_yaw: -rx * config.look_speed * dt,
        look_pitch: -ry * pitch_sign * config.look_speed * dt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Action {
        Jump,
        Attack,
        Interact,
    }

    fn defaults() -> BindingSet<Action> {
        BindingSet::new([
            (Action::Jump, Some("Space".to_string())),
            (Action::Attack, Some("MouseLeft".to_string())),
            (Action::Interact, Some("E".to_string())),
        ])
    }

    #[test]
    fn rebinding_moves_the_key_and_reports_conflicts() {
        let mut set = defaults();
        let conflicts = set.rebind(Action::Jump, Some("E".to_string()));
        assert_eq!(set.get(Action::Jump), Some("E"));
        assert!(conflicts.contains(&Action::Jump));
        assert!(conflicts.contains(&Action::Interact));
        assert!(set.is_customized(Action::Jump));
        assert_eq!(set.custom_count(), 1);

        // Moving Jump to a free key has no conflict.
        let conflicts = set.rebind(Action::Jump, Some("F".to_string()));
        assert_eq!(conflicts, vec![Action::Jump]);
    }

    #[test]
    fn reset_restores_the_default_key() {
        let mut set = defaults();
        set.rebind(Action::Jump, Some("F".to_string()));
        set.rebind(Action::Attack, None);
        assert_eq!(set.get(Action::Attack), None);
        set.reset(Action::Jump);
        set.reset(Action::Attack);
        assert_eq!(set.get(Action::Jump), Some("Space"));
        assert_eq!(set.get(Action::Attack), Some("MouseLeft"));
        assert_eq!(set.custom_count(), 0);
        set.rebind(Action::Interact, None);
        set.reset_all();
        assert_eq!(set.get(Action::Interact), Some("E"));
    }

    #[test]
    fn stick_drift_inside_deadzone_is_zero() {
        assert_eq!(apply_deadzone(0.05, 0.05, 0.15), (0.0, 0.0));
        let (x, y) = apply_deadzone(0.15, 0.0, 0.15);
        assert_eq!((x, y), (0.0, 0.0));
    }

    #[test]
    fn full_stick_gives_full_speed() {
        let (x, y) = apply_deadzone(0.0, 1.0, 0.15);
        assert!((x).abs() < 1e-6);
        assert!((y - 1.0).abs() < 1e-6);
        let (x, y) = apply_deadzone(1.0, 0.0, 0.15);
        assert!((x - 1.0).abs() < 1e-6);
        assert!(y.abs() < 1e-6);
    }

    #[test]
    fn controller_frame_maps_move_and_look_with_sensitivity() {
        let cfg = ControllerConfig::default();
        let out = controller_frame((0.0, 1.0), (0.0, 0.0), 0.0, cfg, 0.5);
        assert!((out.forward - 6.0 * 0.5).abs() < 1e-4);
        assert_eq!(out.right, 0.0);
        let out = controller_frame((0.0, 0.0), (1.0, 0.0), 0.0, cfg, 0.5);
        assert!(out.look_yaw < 0.0);
        let out = controller_frame((0.0, 0.0), (0.0, 1.0), 0.0, cfg, 0.5);
        assert!(out.look_pitch < 0.0);
        let inv = ControllerConfig {
            invert_y: true,
            ..cfg
        };
        let out = controller_frame((0.0, 0.0), (0.0, 1.0), 0.0, inv, 0.5);
        assert!(out.look_pitch > 0.0);
        // Trigger adds forward movement.
        let out = controller_frame((0.0, 0.0), (0.0, 0.0), 1.0, cfg, 1.0);
        assert!((out.forward - cfg.move_speed).abs() < 1e-4);
    }
}
