/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared menu state transitions. Games retain rendering, values and save formats.
use crate::host::Persisted;
use crate::input::{ButtonAction, EncoderAction, GameControls};
use supren_no_panic::no_panic;

/// Edit three A–Z initials; returns true only when confirmation wins input priority.
/// Score submission remains owned by the game. Back is intentionally ignored.
#[no_panic]
pub fn edit_initials(c: &GameControls, initials: &mut [u8; 3], cursor: &mut usize) -> bool {
    let letter = &mut initials[(*cursor).min(2)];
    if matches!(c.up, ButtonAction::Pressed | ButtonAction::HeldRepeating)
        || c.encoder == EncoderAction::ClockwiseDetent
    {
        *letter = if *letter == b'Z' { b'A' } else { *letter + 1 };
    } else if matches!(c.down, ButtonAction::Pressed | ButtonAction::HeldRepeating)
        || c.encoder == EncoderAction::CounterClockwiseDetent
    {
        *letter = if *letter == b'A' { b'Z' } else { *letter - 1 };
    } else if c.right == ButtonAction::Pressed {
        *cursor = (*cursor + 1).min(2);
    } else if c.left == ButtonAction::Pressed {
        *cursor = cursor.saturating_sub(1);
    } else {
        return c.confirm_pressed();
    }
    false
}

/// Options list with Back as its final row. Returns true when leaving list.
/// Snapshot on entering edit; confirm persists, cancel restores that snapshot.
#[no_panic]
pub fn edit_options<T: Copy + Default>(
    c: &GameControls,
    selection: &mut usize,
    editing: &mut bool,
    count: usize,
    options: &mut Persisted<T>,
    adjust: impl FnOnce(&mut T, usize, bool),
) -> bool {
    if count == 0 {
        return c.cancel_pressed();
    }
    if c.menu_previous() {
        if *editing {
            adjust(&mut options.val, *selection, true);
        } else {
            *selection = if *selection == 0 {
                count - 1
            } else {
                *selection - 1
            };
        }
    } else if c.menu_next() {
        if *editing {
            adjust(&mut options.val, *selection, false);
        } else {
            *selection = (*selection + 1) % count;
        }
    } else if c.confirm_pressed() {
        if *editing {
            *editing = false;
            options.persist();
        } else if *selection == count - 1 {
            return true;
        } else {
            options.snapshot();
            *editing = true;
        }
    } else if c.cancel_pressed() {
        if *editing {
            options.restore();
            *editing = false;
        } else {
            return true;
        }
    }
    false
}

#[derive(Debug, PartialEq, Eq)]
pub enum SlotAction {
    None,
    Cancel,
    Confirm,
}

/// Shared save picker navigation. Empty slots and save/load stay game-owned.
#[no_panic]
pub fn select_slot(c: &GameControls, selection: &mut usize, count: usize) -> SlotAction {
    if c.cancel_pressed() {
        return SlotAction::Cancel;
    }
    if count == 0 {
        return SlotAction::None;
    }
    if c.menu_previous() {
        *selection = (*selection + count - 1) % count;
    } else if c.menu_next() {
        *selection = (*selection + 1) % count;
    } else if c.confirm_pressed() {
        return SlotAction::Confirm;
    }
    SlotAction::None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn initials_wrap_clamp_and_preserve_input_priority() {
        let mut letters = *b"ZAA";
        let mut cursor = 0;
        let mut c = GameControls {
            up: ButtonAction::Pressed,
            b: ButtonAction::Pressed,
            ..GameControls::default()
        };
        assert!(!edit_initials(&c, &mut letters, &mut cursor));
        assert_eq!(letters, *b"AAA");
        c = GameControls {
            down: ButtonAction::HeldRepeating,
            ..GameControls::default()
        };
        edit_initials(&c, &mut letters, &mut cursor);
        assert_eq!(letters, *b"ZAA");
        c = GameControls {
            left: ButtonAction::Pressed,
            ..GameControls::default()
        };
        edit_initials(&c, &mut letters, &mut cursor);
        assert_eq!(cursor, 0);
        c = GameControls {
            right: ButtonAction::Pressed,
            ..GameControls::default()
        };
        for _ in 0..4 {
            edit_initials(&c, &mut letters, &mut cursor);
        }
        assert_eq!(cursor, 2);
        c = GameControls {
            b: ButtonAction::Pressed,
            ..GameControls::default()
        };
        assert!(edit_initials(&c, &mut letters, &mut cursor));
    }
    #[test]
    fn option_cancel_restores_and_confirm_commits_only_after_edit() {
        let mut options = Persisted::<u8>::new();
        let mut selection = 0;
        let mut editing = false;
        let confirm = GameControls {
            b: ButtonAction::Pressed,
            ..GameControls::default()
        };
        let cancel = GameControls {
            back: ButtonAction::Pressed,
            ..GameControls::default()
        };
        let up = GameControls {
            up: ButtonAction::Pressed,
            ..GameControls::default()
        };
        let adjust = |v: &mut u8, _: usize, _: bool| *v += 1;
        assert!(!edit_options(
            &confirm,
            &mut selection,
            &mut editing,
            3,
            &mut options,
            adjust
        ));
        edit_options(&up, &mut selection, &mut editing, 3, &mut options, adjust);
        assert_eq!(options.val, 1);
        edit_options(
            &cancel,
            &mut selection,
            &mut editing,
            3,
            &mut options,
            adjust,
        );
        assert_eq!(options.val, 0);
        assert!(options.take_pending().is_none());
        edit_options(
            &confirm,
            &mut selection,
            &mut editing,
            3,
            &mut options,
            adjust,
        );
        edit_options(&up, &mut selection, &mut editing, 3, &mut options, adjust);
        edit_options(
            &confirm,
            &mut selection,
            &mut editing,
            3,
            &mut options,
            adjust,
        );
        assert_eq!(options.take_pending(), Some(1));
        edit_options(&up, &mut selection, &mut editing, 3, &mut options, adjust);
        assert_eq!(selection, 2);
        assert!(edit_options(
            &confirm,
            &mut selection,
            &mut editing,
            3,
            &mut options,
            adjust
        ));
    }
    #[test]
    fn slot_cancel_wins_and_navigation_wraps_without_confirming() {
        let mut selection = 0;
        let mut c = GameControls {
            up: ButtonAction::Pressed,
            b: ButtonAction::Pressed,
            ..GameControls::default()
        };
        assert_eq!(select_slot(&c, &mut selection, 3), SlotAction::None);
        assert_eq!(selection, 2);
        c.back = ButtonAction::Pressed;
        assert_eq!(select_slot(&c, &mut selection, 3), SlotAction::Cancel);
        assert_eq!(selection, 2);
        assert_eq!(
            select_slot(&GameControls::default(), &mut selection, 0),
            SlotAction::None
        );
    }
}
