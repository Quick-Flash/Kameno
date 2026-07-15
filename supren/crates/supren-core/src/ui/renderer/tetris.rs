/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// Tetris's persistent extras: player-chosen options.
pub(super) struct TetrisPersist {
    pub(super) options: Persisted<TetrisOptions>,
}

impl TetrisPersist {
    pub(super) fn new() -> Self {
        Self {
            options: Persisted::new(),
        }
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Tetris moves via the GamePlugin trait.
    pub(super) fn tetris_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Tetris(s)) = self.session.as_mut() else {
            return false;
        };
        let gc = to_game_controls(&c, Instant::now().as_millis());
        let (changed, _request) = GamePlugin::handle_input(s, &gc);
        changed
    }

    /// Builds a fresh Tetris session for `ensure_session`.
    pub(super) fn build_tetris_session(&mut self, now_ms: u64) -> GameSession {
        use supren_games::tetris::plugin::TetrisSessionOptions;
        let ctx = SessionContext { now_ms };
        let opts = TetrisSessionOptions {
            opts: self.tetris.options.val,
            mode: self.game_mode,
        };
        GameSession::Tetris(TetrisSession::new_session(ctx, &opts))
    }
}
