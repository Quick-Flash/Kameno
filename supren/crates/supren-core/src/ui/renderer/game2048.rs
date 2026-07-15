/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to a 2048 slide via the GamePlugin trait.
    pub(super) fn game2048_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Game2048(g)) = self.session.as_mut() else {
            return false;
        };
        let gc = to_game_controls(&c, Instant::now().as_millis());
        let (changed, _request) = GamePlugin::handle_input(g, &gc);
        changed
    }

    /// Builds a fresh 2048 session for `ensure_session`.
    pub(super) fn build_game2048_session(&mut self, now_ms: u64) -> GameSession {
        let ctx = SessionContext { now_ms };
        GameSession::Game2048(Game2048::new_session(ctx, &()))
    }
}
