/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Tetris moves.
    /// Left/right move the piece; Y or the encoder CCW detent rotates CCW,
    /// X or the encoder CW detent rotates CW (up deliberately does nothing
    /// here — rotation lives on the face buttons/encoder only, not the
    /// d-pad); B or center hard-drops instantly, replacing the old
    /// double-tap-down gesture; down alone is a held soft-drop.
    pub(super) fn tetris_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Tetris(s)) = self.session.as_mut() else {
            return false;
        };
        let pressed = |b: ButtonAction| {
            matches!(
                b,
                ButtonAction::Pressed | ButtonAction::Held | ButtonAction::HeldRepeating
            )
        };

        let mut changed = false;
        if pressed(c.left) {
            changed |= s.move_left();
        }
        if pressed(c.right) {
            changed |= s.move_right();
        }
        if c.b == ButtonAction::Pressed || c.center == ButtonAction::Pressed {
            s.hard_drop();
            return true;
        }
        // Soft drop is a continuous held-state, not a discrete step, so it
        // reads `c.raw` rather than the pulsed `ButtonAction` — otherwise
        // gravity would only accelerate during hold/repeat pulses instead of
        // the whole time down is held.
        s.set_soft_drop(c.raw.down);
        if c.y == ButtonAction::Pressed || c.encoder == EncoderAction::CounterClockwiseDetent {
            changed |= s.rotate(false);
        }
        if c.x == ButtonAction::Pressed || c.encoder == EncoderAction::ClockwiseDetent {
            changed |= s.rotate(true);
        }
        changed
    }
}
