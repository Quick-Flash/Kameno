/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fixed-step deadline accounting shared by game engines.
//! Simulation and input consumption remain inside each game's frame loop.

use supren_no_panic::no_panic;

/// Return frames due (at most four) and deadline to store after simulation.
/// First call waits one full frame. A long stall drops remaining backlog.
/// Caller stores deadline after updates so in-frame resets keep original semantics.
#[no_panic]
pub fn due_frames(next: Option<u64>, now_ms: u64, frame_ms: u64) -> (u8, u64) {
    assert!(frame_ms > 0);
    let mut deadline = next.unwrap_or(now_ms + frame_ms);
    let mut frames = 0;
    while now_ms >= deadline && frames < 4 {
        deadline += frame_ms;
        frames += 1;
    }
    if now_ms >= deadline {
        deadline = now_ms + frame_ms;
    }
    (frames, deadline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_waits_and_exact_deadlines_preserve_phase() {
        for period in [16, 17, 33] {
            assert_eq!(due_frames(None, 100, period), (0, 100 + period));
            assert_eq!(
                due_frames(Some(100 + period), 100 + period - 1, period),
                (0, 100 + period)
            );
            assert_eq!(
                due_frames(Some(100 + period), 100 + period, period),
                (1, 100 + period * 2)
            );
            assert_eq!(
                due_frames(Some(100), 100 + period * 2 + 1, period),
                (3, 100 + period * 3)
            );
        }
    }
    #[test]
    fn stalled_game_runs_four_frames_then_resynchronizes() {
        assert_eq!(due_frames(Some(33), 10_000, 33), (4, 10_033));
        assert_eq!(due_frames(Some(10_033), 10_000, 33), (0, 10_033));
        // Reset starts fresh instead of inheriting old backlog.
        assert_eq!(due_frames(None, 10_000, 33), (0, 10_033));
    }
    #[test]
    fn four_due_frames_without_backlog_keep_original_phase() {
        assert_eq!(due_frames(Some(10), 44, 10), (4, 50));
        assert_eq!(due_frames(Some(10), 50, 10), (4, 60));
    }
}
