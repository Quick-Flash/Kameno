/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// Block Dude's persistent extras: level select + current highlighted level
/// (both UI navigation, not persisted) and per-level best moves (persisted).
pub(super) struct BlockDudePersist {
    pub(super) level: usize,
    pub(super) sel: usize,
    pub(super) progress: Persisted<BlockDudeProgress>,
}

impl BlockDudePersist {
    pub(super) fn new() -> Self {
        Self {
            level: 0,
            sel: 0,
            progress: Persisted::new(),
        }
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Records a solved level's move-count and queues it for persistence if
    /// it's a new best (`BlockDudeProgress::record_best` owns the rule).
    pub(super) fn bd_record_best(&mut self, level: usize, moves: u16) {
        if self.bd.progress.val.record_best(level, moves) {
            self.bd.progress.persist();
        }
    }

    /// Maps controls to Block Dude via the `GamePlugin` trait, including
    /// won-state (level advance / "no more levels" — see `BlockDude::
    /// handle_input`). Only progress recording (is this a new best?) and
    /// the `OpenMenu` request's page navigation stay here — framework
    /// concerns the game can't reach.
    pub(super) fn blockdude_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::BlockDude(g)) = self.session.as_mut() else {
            return false;
        };
        let was_won = g.won;
        let gc = to_game_controls(&c, Instant::now().as_millis());
        let (changed, req) = GamePlugin::handle_input(g, &gc);
        if was_won {
            if matches!(req, GameRequest::OpenMenu) {
                self.menu_system.goto_page(MenuState::GameMenu);
            } else {
                self.bd.level = g.level;
            }
        } else if g.won {
            let (level, moves) = (g.level, g.moves);
            self.bd.level = level;
            self.bd_record_best(level, moves);
        }
        changed
    }

    /// Fed by the display task at startup: the persisted Block Dude progress.
    pub fn set_blockdude_progress(&mut self, p: BlockDudeProgress) {
        self.bd.progress.val = p;
        if matches!(self.menu_system.current_page, MenuState::GameScores) {
            self.buffer_page_kind = [None, None];
        }
    }

    /// Builds a fresh Block Dude session for `ensure_session`.
    pub(super) fn build_blockdude_session(&mut self, now_ms: u64) -> GameSession {
        use supren_games::blockdude::plugin::BlockDudeOptions;
        let ctx = SessionContext { now_ms };
        let opts = BlockDudeOptions {
            level: self.bd.level,
        };
        GameSession::BlockDude(BlockDude::new_session(ctx, &opts))
    }
}
