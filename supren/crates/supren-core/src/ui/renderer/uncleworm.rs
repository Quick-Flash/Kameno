/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Uncle Worm steering by latching a turn direction
    /// from the current button snapshot: left/right curve the worm while held,
    /// released = straight. The core applies the latched turn once per forward
    /// step, so turning rate follows the speed setting.
    ///
    /// Uses `c.raw` since steering must reflect "is it down right now", not
    /// the edge/hold-repeat pulses — see `celeste_input` for why the pulse
    /// fields misfire when another control's edge triggers this recompute.
    pub(super) fn worm_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::UncleWorm { game: g, .. }) = self.session.as_mut() else {
            return false;
        };
        let steer = if c.raw.left {
            -1
        } else if c.raw.right {
            1
        } else {
            0
        };
        g.set_steer(steer);
        // Steering changes future motion, not the current frame's pixels — the
        // stamp-gated render redraws on the next step.
        false
    }
}
