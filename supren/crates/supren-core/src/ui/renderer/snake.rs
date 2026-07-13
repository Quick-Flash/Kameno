/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Snake steering: d-pad sets an absolute heading
    /// (reversals rejected by the game at step time).
    pub(super) fn snake_input(&mut self, c: UIControls) -> bool {
        use supren_games::snake::Direction;
        let Some(GameSession::Snake { game: s, .. }) = self.session.as_mut() else {
            return false;
        };
        let pressed = |b: ButtonAction| matches!(b, ButtonAction::Pressed);
        if pressed(c.up) {
            s.set_direction(Direction::Up);
        } else if pressed(c.down) {
            s.set_direction(Direction::Down);
        } else if pressed(c.left) {
            s.set_direction(Direction::Left);
        } else if pressed(c.right) {
            s.set_direction(Direction::Right);
        } else {
            return false;
        }
        true
    }
}
