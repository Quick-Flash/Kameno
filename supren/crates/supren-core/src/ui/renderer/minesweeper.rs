/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Minesweeper. D-pad moves the cursor (repeating
    /// while held). Center or A reveals; on a revealed cell it chord-reveals
    /// if flags match. B toggles a flag (a no-op on an already-revealed
    /// cell). Encoder is zoom only (CW in / CCW out) — it used to also
    /// flag on a hidden cell before B existed.
    ///
    /// Post-game: all directions pan the board (dismissing the overlay on
    /// first move). Hold left = cursor left; tap left = menu. Center = new
    /// game. Encoder always zooms in post-game.
    pub(super) fn minesweeper_input(&mut self, c: UIControls) -> bool {
        let now_ms = Instant::now().as_millis();
        let pressed =
            |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);

        let Some(GameSession::Minesweeper {
            game: m,
            needs_full,
            post_game_moved,
            ..
        }) = self.session.as_mut()
        else {
            return false;
        };

        let cw = c.encoder == EncoderAction::ClockwiseDetent;
        let ccw = c.encoder == EncoderAction::CounterClockwiseDetent;

        if m.game_over || m.won {
            // Encoder always zooms in post-game.
            if cw {
                return m.zoom_in();
            }
            if ccw {
                return m.zoom_out();
            }
            // All four d-pad directions pan the board; first move dismisses the overlay.
            // (Exit via center-hold → global nav menu, or center tap → new game.)
            let moved = if pressed(c.up) {
                m.move_cursor(0, -1)
            } else if pressed(c.down) {
                m.move_cursor(0, 1)
            } else if pressed(c.left) {
                m.move_cursor(-1, 0)
            } else if pressed(c.right) {
                m.move_cursor(1, 0)
            } else {
                false
            };
            if moved {
                if !*post_game_moved {
                    *needs_full = true; // dismiss overlay → full repaint
                }
                *post_game_moved = true;
                return true;
            }
            // Center = start a new game.
            if c.center == ButtonAction::Pressed {
                self.session = None;
                return true;
            }
            return false;
        }

        // Active gameplay.
        if pressed(c.up) {
            return m.move_cursor(0, -1);
        }
        if pressed(c.down) {
            return m.move_cursor(0, 1);
        }
        if pressed(c.left) {
            return m.move_cursor(-1, 0);
        }
        if pressed(c.right) {
            return m.move_cursor(1, 0);
        }

        let (cx, cy) = m.cursor;

        // A mirrors center: reveal a hidden cell, chord-reveal a revealed
        // one — same contextual behavior, just a second way to trigger it.
        if c.center == ButtonAction::Pressed || c.a == ButtonAction::Pressed {
            let cell = m.cell(cx, cy);
            if cell.is_revealed() {
                return m.chord_reveal(cx, cy, now_ms);
            }
            return m.reveal(cx, cy, now_ms);
        }

        // B always flags (a no-op on an already-revealed cell — see
        // `toggle_flag`), so the encoder no longer needs to do double duty:
        // it's zoom only now.
        if c.b == ButtonAction::Pressed {
            return m.toggle_flag(cx, cy);
        }

        if cw {
            return m.zoom_in();
        }
        if ccw {
            return m.zoom_out();
        }

        false
    }
}
