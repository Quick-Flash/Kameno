/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// Block Dude persistent state: level select + per-level best moves.
pub(super) struct BlockDudeState {
    pub(super) level: usize,
    pub(super) sel: usize,
    pub(super) best_moves: [u16; BD_LEVELS],
    pub(super) pending_progress: Option<BlockDudeProgress>,
}

impl BlockDudeState {
    pub(super) fn new() -> Self {
        Self {
            level: 0,
            sel: 0,
            best_moves: [0; BD_LEVELS],
            pending_progress: None,
        }
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Records a solved level's move-count as the new best if it beats the
    /// stored one (or there was none), and queues it for persistence.
    pub(super) fn bd_record_best(&mut self, level: usize, moves: u16) {
        if let Some(best) = self.bd.best_moves.get_mut(level)
            && (*best == 0 || moves < *best)
        {
            *best = moves;
            self.bd.pending_progress = Some(BlockDudeProgress {
                best_moves: self.bd.best_moves,
            });
        }
    }

    /// Maps controls to Block Dude: left/right walk and auto-climb single
    /// steps (repeating while held), up climbs, down or A grabs/drops a
    /// block, and the encoder dial undoes (CCW)/redoes (CW) — one step per
    /// turn, walking back through a deep history. Center is left for
    /// pausing only, so it never costs a move. When a level is solved, any
    /// press advances (or, on the last level, back to the menu).
    pub(super) fn blockdude_input(&mut self, c: UIControls) -> bool {
        use supren_games::blockdude::Action;

        let Some(GameSession::BlockDude(g)) = self.session.as_mut() else {
            return false;
        };

        let held =
            |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);
        let pressed = |b: ButtonAction| matches!(b, ButtonAction::Pressed);
        let dialed = c.encoder == EncoderAction::ClockwiseDetent
            || c.encoder == EncoderAction::CounterClockwiseDetent;

        if g.won {
            // Wait for a fresh press, then move on.
            let any = pressed(c.left)
                || pressed(c.right)
                || pressed(c.up)
                || pressed(c.down)
                || c.a == ButtonAction::Pressed
                || c.center == ButtonAction::Pressed
                || dialed;
            if any {
                if g.advance_level() {
                    self.bd.level = g.level;
                } else {
                    self.menu_system.goto_page(MenuState::GameMenu);
                }
                return true;
            }
            return false;
        }

        let action = if held(c.left) {
            Action::Left
        } else if held(c.right) {
            Action::Right
        } else if pressed(c.up) {
            Action::Up
        } else if pressed(c.down) || c.a == ButtonAction::Pressed {
            Action::Grab
        } else if c.encoder == EncoderAction::CounterClockwiseDetent {
            Action::Undo
        } else if c.encoder == EncoderAction::ClockwiseDetent {
            Action::Redo
        } else {
            return false;
        };
        let changed = g.input(action);
        if g.won {
            let (level, moves) = (g.level, g.moves);
            self.bd.level = level;
            self.bd_record_best(level, moves);
        }
        changed
    }

    /// Fed by the display task at startup: the persisted Block Dude progress.
    pub fn set_blockdude_progress(&mut self, p: BlockDudeProgress) {
        self.bd.best_moves = p.best_moves;
        if matches!(self.menu_system.current_page, MenuState::GameScores) {
            self.buffer_page_kind = [None, None];
        }
    }

    /// A changed Block Dude progress for the display task to persist.
    pub fn take_pending_blockdude_progress(&mut self) -> Option<BlockDudeProgress> {
        self.bd.pending_progress.take()
    }
}
