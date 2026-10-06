/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::{Duration, Instant};
use supren_no_panic::no_panic;

/// Wrapping elapsed-time arithmetic for Embassy instants.
pub trait InstantExt {
    /// Elapsed ticks without an ordering check. Callers must ensure `self >= earlier`
    /// for normal elapsed time; reversed timestamps wrap into a large duration.
    fn wrapping_duration_since(&self, earlier: Instant) -> Duration;
}

impl InstantExt for Instant {
    #[inline]
    #[no_panic]
    fn wrapping_duration_since(&self, earlier: Instant) -> Duration {
        Duration::from_ticks(self.as_ticks().wrapping_sub(earlier.as_ticks()))
    }
}
