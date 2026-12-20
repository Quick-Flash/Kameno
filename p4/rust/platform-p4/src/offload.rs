/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Blocking work now runs inline on the calling executor: there are no
//! helper threads on bare esp-hal. The API is the `platform-idf` (ESP-IDF build, branch crowpanel-idf) one so
//! call sites stay unchanged; PLAN.md step 3 drops them later.

use core::sync::atomic::AtomicUsize;

/// A lane. Kept for API compatibility; it only counts jobs.
pub struct Lane {
    /// Jobs started / finished (diagnostics).
    pub started_jobs: AtomicUsize,
    pub finished_jobs: AtomicUsize,
}

impl Lane {
    const fn new() -> Self {
        Self { started_jobs: AtomicUsize::new(0), finished_jobs: AtomicUsize::new(0) }
    }
}

/// SD transfers, JPEG decode, PPA scaling.
pub static IO: Lane = Lane::new();
/// Wi-Fi and Bluetooth calls.
pub static NET: Lane = Lane::new();
/// Interpreters that recurse deeply (the PICO-8 player).
pub static DEEP: Lane = Lane::new();

/// Run `f` on the fast I/O lane.
pub async fn run<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    run_on(&IO, f).await
}

/// Run `f` inline and return its result.
pub async fn run_on<F, R>(lane: &'static Lane, f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    use core::sync::atomic::Ordering::Relaxed;
    lane.started_jobs.fetch_add(1, Relaxed);
    let r = f();
    lane.finished_jobs.fetch_add(1, Relaxed);
    r
}
