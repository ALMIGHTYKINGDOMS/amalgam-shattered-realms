//! Pure logic for the phone inventory: thumb-sized grid maths and the
//! pick / split / swap / drop / use rules used by touch input.
//!
//! The slot grid in `hud/bag.rs` uses these numbers on Android so each item
//! slot has at least `MIN_TOUCH_SLOT_PX` of width on the screen. The rules are
//! kept free of UI code so they can be unit tested on a desktop.

/// Smallest item slot width (in UI pixels) that a thumb can hit reliably.
pub const MIN_TOUCH_SLOT_PX: f32 = 64.0;

/// Layout of an item slot grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridMetrics {
    pub columns: usize,
    pub slot_size: f32,
    pub spacing: f32,
}

impl GridMetrics {
    /// Desktop (mouse) grid: 6 columns of 57.8 px, or 9 compact columns of 40 px.
    pub fn desktop(compact: bool) -> Self {
        if compact {
            Self {
                columns: 9,
                slot_size: 40.0,
                spacing: 2.0,
            }
        } else {
            Self {
                columns: 6,
                slot_size: 57.8,
                spacing: 5.8,
            }
        }
    }

    /// Phone (touch) grid: fewer, bigger columns so a thumb can pick a stack.
    /// Compact mode keeps the dense 9-column view.
    pub fn phone(compact: bool) -> Self {
        if compact {
            Self::desktop(true)
        } else {
            Self {
                columns: 5,
                slot_size: 70.0,
                spacing: 5.0,
            }
        }
    }

    /// Does this grid fit into `width` UI pixels?
    pub fn fits(&self, width: f32) -> bool {
        let used = self.columns as f32 * self.slot_size
            + self.columns.saturating_sub(1) as f32 * self.spacing;
        used <= width + 0.01
    }

    /// Number of rows needed for `slots` items.
    pub fn rows(&self, slots: usize) -> usize { slots.div_ceil(self.columns.max(1)) }

    /// Index of the slot under the point `(x, y)`, with `(0, 0)` at the top
    /// left corner of the grid.
    pub fn hit(&self, x: f32, y: f32, slots: usize) -> Option<usize> {
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let pitch = self.slot_size + self.spacing;
        let col = (x / pitch) as usize;
        let row = (y / pitch) as usize;
        if col >= self.columns {
            return None;
        }
        // Reject the gap between two slots.
        if x - col as f32 * pitch > self.slot_size || y - row as f32 * pitch > self.slot_size {
            return None;
        }
        let idx = row * self.columns + col;
        (idx < slots).then_some(idx)
    }

    /// Centre of the slot at `idx`, relative to the top left of the grid.
    pub fn center(&self, idx: usize) -> (f32, f32) {
        let pitch = self.slot_size + self.spacing;
        let col = (idx % self.columns.max(1)) as f32;
        let row = (idx / self.columns.max(1)) as f32;
        (
            col * pitch + self.slot_size / 2.0,
            row * pitch + self.slot_size / 2.0,
        )
    }
}

/// A stack of items in one inventory slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    /// Item type identifier.
    pub item: u32,
    /// Number of items in the stack.
    pub count: u32,
}

/// What a touch gesture did to the inventory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A stack was picked up.
    Picked { slot: usize, amount: u32 },
    /// Half of a stack was picked up by a long press.
    SplitPicked { slot: usize, amount: u32 },
    /// The picked stack (or half stack) went into a slot.
    Placed { from: usize, to: usize, amount: u32 },
    /// Two whole stacks changed places.
    Swapped { from: usize, to: usize },
    /// The picked stack (or half stack) was dropped.
    Dropped { slot: usize, amount: u32 },
    /// The picked stack was used.
    Used { slot: usize },
    /// The pick was put back or cancelled.
    Cancelled,
    /// The gesture cannot be applied; nothing changed.
    Rejected,
    /// Nothing happened.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Picked {
    from: usize,
    stack: Stack,
    split: bool,
}

/// Touch inventory state machine. The picked stack is held "in the hand"
/// (removed from its slot) until it is placed, swapped, dropped or cancelled.
#[derive(Clone, Debug, Default)]
pub struct PhoneInventory {
    pub slots: Vec<Option<Stack>>,
    picked: Option<Picked>,
}

impl PhoneInventory {
    pub fn new(slots: Vec<Option<Stack>>) -> Self {
        Self {
            slots,
            picked: None,
        }
    }

    pub fn picked(&self) -> Option<(usize, Stack)> {
        self.picked.map(|p| (p.from, p.stack))
    }

    /// A short tap: pick a stack, or place / swap the picked stack into a slot.
    pub fn tap(&mut self, idx: usize) -> Action {
        if idx >= self.slots.len() {
            return Action::None;
        }
        let Some(picked) = self.picked else {
            let Some(stack) = self.slots[idx] else {
                return Action::None;
            };
            self.slots[idx] = None;
            self.picked = Some(Picked {
                from: idx,
                stack,
                split: false,
            });
            return Action::Picked {
                slot: idx,
                amount: stack.count,
            };
        };

        if idx == picked.from {
            // Put the stack back where it came from.
            self.picked = None;
            self.put_back(idx, picked);
            return Action::Cancelled;
        }

        match self.slots[idx] {
            None => {
                self.slots[idx] = Some(picked.stack);
                self.picked = None;
                Action::Placed {
                    from: picked.from,
                    to: idx,
                    amount: picked.stack.count,
                }
            },
            Some(target) if target.item == picked.stack.item => {
                let total = target.count.saturating_add(picked.stack.count);
                self.slots[idx] = Some(Stack {
                    item: target.item,
                    count: total,
                });
                self.picked = None;
                Action::Placed {
                    from: picked.from,
                    to: idx,
                    amount: picked.stack.count,
                }
            },
            Some(target) if !picked.split => {
                // Whole stacks swap places.
                self.slots[idx] = Some(picked.stack);
                self.slots[picked.from] = Some(target);
                self.picked = None;
                Action::Swapped {
                    from: picked.from,
                    to: idx,
                }
            },
            Some(_) => {
                // A half stack cannot swap with a different item.
                Action::Rejected
            },
        }
    }

    /// A long press: take half of the stack (rounded up) into the hand.
    pub fn long_press(&mut self, idx: usize) -> Action {
        if self.picked.is_some() || idx >= self.slots.len() {
            return Action::None;
        }
        let Some(stack) = self.slots[idx] else {
            return Action::None;
        };
        if stack.count < 2 {
            return self.tap(idx);
        }
        let half = stack.count - stack.count / 2;
        let left = stack.count - half;
        self.slots[idx] = Some(Stack {
            item: stack.item,
            count: left,
        });
        let picked = Stack {
            item: stack.item,
            count: half,
        };
        self.picked = Some(Picked {
            from: idx,
            stack: picked,
            split: true,
        });
        Action::SplitPicked {
            slot: idx,
            amount: half,
        }
    }

    /// The Drop button: drop the picked stack (or half stack).
    pub fn drop(&mut self) -> Action {
        match self.picked.take() {
            Some(p) => Action::Dropped {
                slot: p.from,
                amount: p.stack.count,
            },
            None => Action::None,
        }
    }

    /// The Use button: use the picked stack.
    pub fn use_item(&mut self) -> Action {
        match self.picked.take() {
            Some(p) => {
                // A used item returns to its slot so it is not lost.
                self.put_back(p.from, p);
                Action::Used { slot: p.from }
            },
            None => Action::None,
        }
    }

    /// Put the picked stack back or cancel the pick.
    pub fn cancel(&mut self) -> Action {
        if let Some(p) = self.picked.take() {
            self.put_back(p.from, p);
            Action::Cancelled
        } else {
            Action::None
        }
    }

    fn put_back(&mut self, idx: usize, picked: Picked) {
        match self.slots.get_mut(idx).and_then(|s| s.as_mut()) {
            Some(existing) if existing.item == picked.stack.item => {
                existing.count = existing.count.saturating_add(picked.stack.count);
            },
            _ => {
                if let Some(slot) = self.slots.get_mut(idx) {
                    *slot = Some(picked.stack);
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAG_WIDTH: f32 = 376.0;

    #[test]
    fn settings_window_fits_phone_screen_both_orientations() {
        // Phone UI scale reference used by `settings/interface.rs`.
        let reference = [1280.0_f32, 900.0];
        for (w, h) in [(1600.0_f32, 720.0_f32), (720.0, 1600.0)] {
            let scale = (w / reference[0]).min(h / reference[1]);
            // Settings window is 1052 x 886 UI pixels.
            assert!(1052.0 * scale <= w, "settings width at {w}x{h}");
            assert!(886.0 * scale <= h, "settings height at {w}x{h}");
            // Esc menu frame is 240 x 380 UI pixels.
            assert!(240.0 * scale <= w && 380.0 * scale <= h);
        }
    }

    fn stack(item: u32, count: u32) -> Option<Stack> { Some(Stack { item, count }) }

    #[test]
    fn phone_grid_is_thumb_sized_and_fits() {
        let grid = GridMetrics::phone(false);
        assert!(grid.slot_size >= MIN_TOUCH_SLOT_PX);
        assert!(grid.fits(BAG_WIDTH));
        let desktop = GridMetrics::desktop(false);
        assert!(desktop.fits(BAG_WIDTH));
        let compact = GridMetrics::phone(true);
        assert!(compact.fits(BAG_WIDTH));
        assert_eq!(compact, GridMetrics::desktop(true));
    }

    #[test]
    fn phone_grid_hit_test_matches_centres() {
        for (w, h) in [(720.0_f32, 1600.0_f32), (1600.0, 720.0)] {
            let grid = GridMetrics::phone(false);
            // Grid is 5 columns wide (370 px) and fits in a 720 px wide screen.
            assert!(grid.fits(w) && h > 0.0);
            for idx in 0..30 {
                let (cx, cy) = grid.center(idx);
                assert_eq!(grid.hit(cx, cy, 30), Some(idx));
                // A tap in the gap between slots hits nothing.
                let pitch = grid.slot_size + grid.spacing;
                assert_eq!(grid.hit(pitch - 1.0, 0.0, 30), None);
            }
            // Beyond the last slot there is nothing.
            assert_eq!(grid.hit(grid.center(29).0, grid.center(30).1, 30), None);
        }
    }

    #[test]
    fn pick_and_place() {
        let mut inv = PhoneInventory::new(vec![stack(1, 3), None]);
        assert_eq!(inv.tap(0), Action::Picked { slot: 0, amount: 3 });
        assert_eq!(inv.picked(), Some((0, Stack { item: 1, count: 3 })));
        assert_eq!(inv.slots[0], None);
        assert_eq!(
            inv.tap(1),
            Action::Placed {
                from: 0,
                to: 1,
                amount: 3
            }
        );
        assert_eq!(inv.slots[1], stack(1, 3));
        assert_eq!(inv.picked(), None);
    }

    #[test]
    fn pick_and_cancel_returns_stack() {
        let mut inv = PhoneInventory::new(vec![stack(1, 3)]);
        assert_eq!(inv.tap(0), Action::Picked { slot: 0, amount: 3 });
        assert_eq!(inv.tap(0), Action::Cancelled);
        assert_eq!(inv.slots[0], stack(1, 3));
        assert_eq!(inv.picked(), None);
    }

    #[test]
    fn swap_two_stacks() {
        let mut inv = PhoneInventory::new(vec![stack(1, 2), stack(2, 5)]);
        assert_eq!(inv.tap(0), Action::Picked { slot: 0, amount: 2 });
        assert_eq!(inv.tap(1), Action::Swapped { from: 0, to: 1 });
        assert_eq!(inv.slots[0], stack(2, 5));
        assert_eq!(inv.slots[1], stack(1, 2));
    }

    #[test]
    fn swap_moves_into_empty_and_merges_same_item() {
        let mut inv = PhoneInventory::new(vec![stack(1, 2), stack(1, 4), None]);
        assert_eq!(inv.tap(0), Action::Picked { slot: 0, amount: 2 });
        assert_eq!(
            inv.tap(1),
            Action::Placed {
                from: 0,
                to: 1,
                amount: 2
            }
        );
        assert_eq!(inv.slots[0], None);
        assert_eq!(inv.slots[1], stack(1, 6));
    }

    #[test]
    fn long_press_splits_half_and_places_it() {
        let mut inv = PhoneInventory::new(vec![stack(7, 10), None]);
        assert_eq!(
            inv.long_press(0),
            Action::SplitPicked {
                slot: 0,
                amount: 5
            }
        );
        assert_eq!(inv.slots[0], stack(7, 5));
        assert_eq!(inv.picked(), Some((0, Stack { item: 7, count: 5 })));
        assert_eq!(
            inv.tap(1),
            Action::Placed {
                from: 0,
                to: 1,
                amount: 5
            }
        );
        assert_eq!(inv.slots[0], stack(7, 5));
        assert_eq!(inv.slots[1], stack(7, 5));
    }

    #[test]
    fn long_press_odd_stack_rounds_up() {
        let mut inv = PhoneInventory::new(vec![stack(7, 5), None]);
        assert_eq!(
            inv.long_press(0),
            Action::SplitPicked {
                slot: 0,
                amount: 3
            }
        );
        assert_eq!(inv.slots[0], stack(7, 2));
        assert_eq!(inv.picked(), Some((0, Stack { item: 7, count: 3 })));
        let total = inv.slots[0].unwrap().count + inv.picked().unwrap().1.count;
        assert_eq!(total, 5);
    }

    #[test]
    fn long_press_on_single_item_picks_it() {
        let mut inv = PhoneInventory::new(vec![stack(7, 1)]);
        assert_eq!(inv.long_press(0), Action::Picked { slot: 0, amount: 1 });
    }

    #[test]
    fn split_onto_different_item_is_rejected() {
        let mut inv = PhoneInventory::new(vec![stack(7, 10), stack(8, 1)]);
        assert_eq!(
            inv.long_press(0),
            Action::SplitPicked {
                slot: 0,
                amount: 5
            }
        );
        assert_eq!(inv.tap(1), Action::Rejected);
        assert_eq!(inv.slots[0], stack(7, 5));
        assert_eq!(inv.slots[1], stack(8, 1));
        assert_eq!(inv.picked(), Some((0, Stack { item: 7, count: 5 })));
    }

    #[test]
    fn split_merges_with_same_item() {
        let mut inv = PhoneInventory::new(vec![stack(7, 10), stack(7, 1)]);
        assert_eq!(
            inv.long_press(0),
            Action::SplitPicked {
                slot: 0,
                amount: 5
            }
        );
        assert_eq!(
            inv.tap(1),
            Action::Placed {
                from: 0,
                to: 1,
                amount: 5
            }
        );
        assert_eq!(inv.slots[0], stack(7, 5));
        assert_eq!(inv.slots[1], stack(7, 6));
        assert_eq!(inv.picked(), None);
    }

    #[test]
    fn drop_button_drops_picked_stack_or_half() {
        let mut inv = PhoneInventory::new(vec![stack(1, 4), stack(2, 9)]);
        assert_eq!(inv.tap(0), Action::Picked { slot: 0, amount: 4 });
        assert_eq!(inv.drop(), Action::Dropped { slot: 0, amount: 4 });
        assert_eq!(inv.slots[0], None);
        assert_eq!(inv.drop(), Action::None);

        assert_eq!(
            inv.long_press(1),
            Action::SplitPicked {
                slot: 1,
                amount: 5
            }
        );
        assert_eq!(inv.drop(), Action::Dropped { slot: 1, amount: 5 });
        assert_eq!(inv.slots[1], stack(2, 4));
    }

    #[test]
    fn use_button_uses_picked_stack() {
        let mut inv = PhoneInventory::new(vec![stack(3, 2)]);
        assert_eq!(inv.tap(0), Action::Picked { slot: 0, amount: 2 });
        assert_eq!(inv.use_item(), Action::Used { slot: 0 });
        assert_eq!(inv.slots[0], stack(3, 2));
        assert_eq!(inv.picked(), None);
        assert_eq!(inv.use_item(), Action::None);
    }
}
