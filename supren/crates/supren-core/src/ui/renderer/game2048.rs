/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to a 2048 slide: each d-pad press is one move.
    pub(super) fn game2048_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Game2048(g)) = self.session.as_mut() else {
            return false;
        };
        let pressed = |b: ButtonAction| matches!(b, ButtonAction::Pressed);
        let mv = if pressed(c.up) {
            Move2048::Up
        } else if pressed(c.down) {
            Move2048::Down
        } else if pressed(c.left) {
            Move2048::Left
        } else if pressed(c.right) {
            Move2048::Right
        } else {
            return false;
        };
        g.make_move(mv)
    }
}
