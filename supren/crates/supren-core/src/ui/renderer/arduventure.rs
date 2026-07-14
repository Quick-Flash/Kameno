/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Arduventure via the GamePlugin trait.
    pub(super) fn arduventure_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Arduventure { game, .. }) = self.session.as_mut() else {
            return false;
        };
        let gc = to_game_controls(&c);
        let (changed, _request) = GamePlugin::handle_input(game, &gc);
        changed
    }
}
