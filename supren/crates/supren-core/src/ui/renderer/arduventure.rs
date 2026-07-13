/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Arduventure: D-pad for movement, real A/B face
    /// buttons for confirm/cancel (Arduboy convention — B is primary
    /// confirm, A secondary/cancel, per the game's own existing semantics;
    /// this only changed *where* those booleans come from, now that
    /// dedicated hardware buttons exist instead of proxying through center/
    /// encoder), Y to run, Start also opens the inventory menu (same as A —
    /// Arduventure has no separate pause menu to reserve Start for, see
    /// `handle_input`'s Arduventure carve-out), Back also closes it (same
    /// as A). Uses `c.raw` like Celeste so held combos work correctly.
    pub(super) fn arduventure_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Arduventure { game, .. }) = self.session.as_mut() else {
            return false;
        };
        let buttons = supren_games::arduventure::ButtonState {
            up: c.raw.up,
            down: c.raw.down,
            left: c.raw.left,
            right: c.raw.right,
            a: c.raw.a,
            b: c.raw.b,
            y: c.raw.y,
            start: c.raw.start,
            back: c.raw.back,
        };
        game.set_buttons(buttons);
        true
    }
}
