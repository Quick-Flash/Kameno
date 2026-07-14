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

    /// Maps controls to Block Dude via the GamePlugin trait for in-play input.
    /// Won-state handling and progress recording stay here (framework concerns).
    pub(super) fn blockdude_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::BlockDude(g)) = self.session.as_mut() else {
            return false;
        };

        if g.won {
            let pressed =
                |b: ButtonAction| matches!(b, ButtonAction::Pressed);
            let dialed = c.encoder == EncoderAction::ClockwiseDetent
                || c.encoder == EncoderAction::CounterClockwiseDetent;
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

        let gc = to_game_controls(&c);
        let (changed, _request) = GamePlugin::handle_input(g, &gc);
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

}
