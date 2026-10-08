/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Named cycle-count zones for finding where time goes inside a task.
//!
//! `perf_zone!("name")` times the rest of the enclosing scope with the core's
//! DWT cycle counter and adds it to that zone's per-core totals. Zones only
//! exist in `diagnostics` builds (the macro expands to nothing otherwise) and
//! appear as `DIAG zone` rows in the five-second report.
//!
//! Times are inclusive: nested zones and any interrupt that preempts the
//! scope are counted too. The guard is `!Send`, so holding one across an
//! `.await` in a `Send` task is a compile error (suspended time and core
//! migration would corrupt the measurement).
//!
//! `perf_poll!("name", future)` charges a zone with the CPU a future uses
//! inside its own polls, across `.await`s: `count` is polls, `pm` its share.
//!
//! For waits (I/O latency, queue round trips) use `perf_span!("name")`
//! instead: wall-clock microseconds, `.await`-safe, with a latency
//! histogram. `perf_value!("name", n)` records any number (e.g. a buffer
//! level) for its count/min/avg/max. Both appear as `DIAG stat` rows.
#![cfg_attr(
    any(not(feature = "diagnostics"), not(target_os = "none")),
    allow(dead_code)
)]

use core::marker::PhantomData;
use core::sync::atomic::{AtomicU32, Ordering};

use crate::trace::MAX_CORES;

/// Cycles per core since boot; wraps every ~21 s at 200 MHz, which is fine
/// because the reporter only takes deltas five seconds apart.
struct ZoneCore {
    count: AtomicU32,
    cycles: AtomicU32,
    max: AtomicU32,
    reported_count: AtomicU32,
    reported_cycles: AtomicU32,
}

impl ZoneCore {
    #[supren_no_panic::no_panic]
    const fn new() -> Self {
        Self {
            count: AtomicU32::new(0),
            cycles: AtomicU32::new(0),
            max: AtomicU32::new(0),
            reported_count: AtomicU32::new(0),
            reported_cycles: AtomicU32::new(0),
        }
    }
}

pub struct Zone {
    pub name: &'static str,
    cores: [ZoneCore; MAX_CORES],
}

impl Zone {
    #[supren_no_panic::no_panic]
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            cores: [const { ZoneCore::new() }; MAX_CORES],
        }
    }

    #[supren_no_panic::no_panic]
    fn record(&self, core: usize, cycles: u32) {
        let Some(core) = self.cores.get(core) else {
            return;
        };
        // RMW atomics stay correct if a zone in an interrupt preempts this.
        core.count.fetch_add(1, Ordering::Relaxed);
        core.cycles.fetch_add(cycles, Ordering::Relaxed);
        core.max.fetch_max(cycles, Ordering::Relaxed);
    }

    /// Count, cycles, and max cycles since the previous call. Reporter only.
    #[supren_no_panic::no_panic]
    pub(crate) fn take_window(&self, core: usize) -> (u32, u32, u32) {
        let Some(core) = self.cores.get(core) else {
            return (0, 0, 0);
        };
        let count = core.count.load(Ordering::Relaxed);
        let cycles = core.cycles.load(Ordering::Relaxed);
        let max = core.max.swap(0, Ordering::Relaxed);
        let prev_count = core.reported_count.swap(count, Ordering::Relaxed);
        let prev_cycles = core.reported_cycles.swap(cycles, Ordering::Relaxed);
        (
            count.wrapping_sub(prev_count),
            cycles.wrapping_sub(prev_cycles),
            max,
        )
    }
}

pub struct Guard {
    zone: &'static Zone,
    core: u8,
    start: u32,
    _not_send: PhantomData<*const ()>,
}

impl Guard {
    #[inline(always)]
    #[supren_no_panic::no_panic]
    pub fn enter(zone: &'static Zone) -> Self {
        Self {
            zone,
            core: current_core(),
            start: cycle_count(),
            _not_send: PhantomData,
        }
    }
}

impl Drop for Guard {
    #[inline(always)]
    #[supren_no_panic::no_panic]
    fn drop(&mut self) {
        let cycles = cycle_count().wrapping_sub(self.start);
        self.zone.record(usize::from(self.core), cycles);
    }
}

#[cfg(target_os = "none")]
#[inline(always)]
#[supren_no_panic::no_panic]
fn cycle_count() -> u32 {
    cortex_m::peripheral::DWT::cycle_count()
}

#[cfg(target_os = "none")]
#[inline(always)]
#[supren_no_panic::no_panic]
fn current_core() -> u8 {
    unsafe extern "Rust" {
        fn __supren_trace_current_core() -> u8;
    }
    unsafe { __supren_trace_current_core() }
}

#[cfg(not(target_os = "none"))]
#[supren_no_panic::no_panic]
fn cycle_count() -> u32 {
    0
}

#[cfg(not(target_os = "none"))]
#[supren_no_panic::no_panic]
fn current_core() -> u8 {
    0
}

/// Starts this core's DWT cycle counter. Each core has its own; call once on
/// every core before its zones run.
#[cfg(target_os = "none")]
#[supren_no_panic::no_panic]
pub fn enable_cycle_counter() {
    // SAFETY: only the trace-enable and cycle-counter-enable bits are set,
    // which nothing else in the firmware touches.
    let mut peripherals = unsafe { cortex_m::Peripherals::steal() };
    peripherals.DCB.enable_trace();
    peripherals.DWT.enable_cycle_counter();
}

/// Future adapter that times each `poll` of `inner` as a zone run, so the
/// zone reports the CPU the future itself uses, never time spent pending.
pub struct PollTimed<F> {
    zone: &'static Zone,
    inner: F,
}

impl<F> PollTimed<F> {
    #[supren_no_panic::no_panic]
    pub fn new(zone: &'static Zone, inner: F) -> Self {
        Self { zone, inner }
    }
}

impl<F: core::future::Future> core::future::Future for PollTimed<F> {
    type Output = F::Output;

    #[supren_no_panic::panic_unproven(
        reason = "Delegates to arbitrary wrapped future; its poll may panic"
    )]
    fn poll(
        self: core::pin::Pin<&mut Self>,
        cx: &mut core::task::Context<'_>,
    ) -> core::task::Poll<F::Output> {
        // SAFETY: `inner` is structurally pinned and never moved out.
        let this = unsafe { self.get_unchecked_mut() };
        let _zone = Guard::enter(this.zone);
        unsafe { core::pin::Pin::new_unchecked(&mut this.inner) }.poll(cx)
    }
}

/// Every zone that has been compiled in, gathered by the linker.
#[cfg(target_os = "none")]
#[supren_no_panic::no_panic]
pub(crate) fn all_zones() -> &'static [&'static Zone] {
    unsafe extern "Rust" {
        #[link_name = "__start___perf_zones"]
        static START: ();
        #[link_name = "__stop___perf_zones"]
        static END: ();
    }

    unsafe {
        let start = &START as *const _ as *const &'static Zone;
        let end = &END as *const _ as *const &'static Zone;
        let len = end.offset_from(start) as usize;
        core::slice::from_raw_parts(start, len)
    }
}

/// Histogram bucket upper bounds for spans, in microseconds; the last
/// bucket catches everything above.
pub const SPAN_BUCKETS_US: [u32; 6] = [1_000, 2_000, 4_000, 8_000, 16_000, 32_000];
const BUCKETS: usize = SPAN_BUCKETS_US.len() + 1;

/// Count/sum/min/max (and, for spans, a latency histogram) of recorded
/// values. Any task on any core may record; only the reporter takes windows.
pub struct Stat {
    pub name: &'static str,
    /// Span in microseconds with histogram, rather than a plain value.
    pub is_span: bool,
    count: AtomicU32,
    sum: AtomicU32,
    min: AtomicU32,
    max: AtomicU32,
    buckets: [AtomicU32; BUCKETS],
}

/// One reporting window of a [`Stat`].
pub(crate) struct StatWindow {
    pub count: u32,
    pub sum: u32,
    pub min: u32,
    pub max: u32,
    pub buckets: [u32; BUCKETS],
}

impl Stat {
    #[supren_no_panic::no_panic]
    pub const fn new(name: &'static str, is_span: bool) -> Self {
        Self {
            name,
            is_span,
            count: AtomicU32::new(0),
            sum: AtomicU32::new(0),
            min: AtomicU32::new(u32::MAX),
            max: AtomicU32::new(0),
            buckets: [const { AtomicU32::new(0) }; BUCKETS],
        }
    }

    #[supren_no_panic::no_panic]
    pub fn record(&self, value: u32) {
        self.count.fetch_add(1, Ordering::Relaxed);
        self.sum.fetch_add(value, Ordering::Relaxed);
        self.min.fetch_min(value, Ordering::Relaxed);
        self.max.fetch_max(value, Ordering::Relaxed);
        if self.is_span {
            let bucket = SPAN_BUCKETS_US
                .iter()
                .position(|&bound| value < bound)
                .unwrap_or(BUCKETS - 1);
            self.buckets[bucket].fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Everything recorded since the previous call. Reporter only.
    #[supren_no_panic::no_panic]
    pub(crate) fn take_window(&self) -> StatWindow {
        StatWindow {
            count: self.count.swap(0, Ordering::Relaxed),
            sum: self.sum.swap(0, Ordering::Relaxed),
            min: self.min.swap(u32::MAX, Ordering::Relaxed),
            max: self.max.swap(0, Ordering::Relaxed),
            buckets: core::array::from_fn(|i| self.buckets[i].swap(0, Ordering::Relaxed)),
        }
    }
}

/// Records wall-clock microseconds from creation to drop into a span stat.
pub struct SpanGuard {
    stat: &'static Stat,
    start: embassy_time::Instant,
}

impl SpanGuard {
    #[supren_no_panic::no_panic]
    pub fn start(stat: &'static Stat) -> Self {
        Self {
            stat,
            start: embassy_time::Instant::now(),
        }
    }
}

impl Drop for SpanGuard {
    #[supren_no_panic::no_panic]
    fn drop(&mut self) {
        let us = embassy_time::Duration::from_ticks(
            embassy_time::Instant::now()
                .as_ticks()
                .wrapping_sub(self.start.as_ticks()),
        )
        .as_micros()
        .min(u64::from(u32::MAX));
        self.stat.record(us as u32);
    }
}

/// Every stat that has been compiled in, gathered by the linker.
#[cfg(target_os = "none")]
#[supren_no_panic::no_panic]
pub(crate) fn all_stats() -> &'static [&'static Stat] {
    unsafe extern "Rust" {
        #[link_name = "__start___perf_stats"]
        static START: ();
        #[link_name = "__stop___perf_stats"]
        static END: ();
    }

    unsafe {
        let start = &START as *const _ as *const &'static Stat;
        let end = &END as *const _ as *const &'static Stat;
        let len = end.offset_from(start) as usize;
        core::slice::from_raw_parts(start, len)
    }
}

/// Times the rest of the enclosing scope in wall-clock microseconds, across
/// `.await`s. Expands to nothing unless the `diagnostics` feature is on.
#[cfg(feature = "diagnostics")]
#[macro_export]
macro_rules! perf_span {
    ($name:literal) => {
        let _perf_span_guard = {
            static STAT: $crate::perf::Stat = $crate::perf::Stat::new($name, true);
            #[used]
            #[unsafe(link_section = ".perf_stats")]
            static STAT_REF: &'static $crate::perf::Stat = &STAT;
            $crate::perf::SpanGuard::start(&STAT)
        };
    };
}

#[cfg(not(feature = "diagnostics"))]
#[macro_export]
macro_rules! perf_span {
    ($name:literal) => {};
}

/// Records `value` (converted to `u32`) into the named stat. The value
/// expression is not evaluated unless the `diagnostics` feature is on.
#[cfg(feature = "diagnostics")]
#[macro_export]
macro_rules! perf_value {
    ($name:literal, $value:expr) => {{
        static STAT: $crate::perf::Stat = $crate::perf::Stat::new($name, false);
        #[used]
        #[unsafe(link_section = ".perf_stats")]
        static STAT_REF: &'static $crate::perf::Stat = &STAT;
        STAT.record(($value) as u32);
    }};
}

#[cfg(not(feature = "diagnostics"))]
#[macro_export]
macro_rules! perf_value {
    ($name:literal, $value:expr) => {};
}

/// Times the rest of the enclosing scope as the named zone. Expands to
/// nothing unless the `diagnostics` feature is on.
#[cfg(feature = "diagnostics")]
#[macro_export]
macro_rules! perf_zone {
    ($name:literal) => {
        let _perf_zone_guard = {
            static ZONE: $crate::perf::Zone = $crate::perf::Zone::new($name);
            #[used]
            #[unsafe(link_section = ".perf_zones")]
            static ZONE_REF: &'static $crate::perf::Zone = &ZONE;
            $crate::perf::Guard::enter(&ZONE)
        };
    };
}

#[cfg(not(feature = "diagnostics"))]
#[macro_export]
macro_rules! perf_zone {
    ($name:literal) => {};
}

/// Wraps a future so the named zone records the CPU it uses in each poll.
/// Expands to the bare future unless the `diagnostics` feature is on.
#[cfg(feature = "diagnostics")]
#[macro_export]
macro_rules! perf_poll {
    ($name:literal, $future:expr) => {{
        static ZONE: $crate::perf::Zone = $crate::perf::Zone::new($name);
        #[used]
        #[unsafe(link_section = ".perf_zones")]
        static ZONE_REF: &'static $crate::perf::Zone = &ZONE;
        $crate::perf::PollTimed::new(&ZONE, $future)
    }};
}

#[cfg(not(feature = "diagnostics"))]
#[macro_export]
macro_rules! perf_poll {
    ($name:literal, $future:expr) => {
        $future
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_zone_core_does_not_change_valid_counters() {
        let zone = Zone::new("test");
        zone.record(0, 30);
        for core in [MAX_CORES, usize::MAX] {
            zone.record(core, 100);
            assert_eq!(zone.take_window(core), (0, 0, 0));
        }
        assert_eq!(zone.take_window(0), (1, 30, 30));
    }

    #[test]
    fn stat_window_buckets_spans_and_resets() {
        let stat = Stat::new("test", true);
        for us in [500, 1_500, 40_000] {
            stat.record(us);
        }
        let window = stat.take_window();
        assert_eq!((window.count, window.min, window.max), (3, 500, 40_000));
        assert_eq!(window.buckets, [1, 1, 0, 0, 0, 0, 1]);
        let empty = stat.take_window();
        assert_eq!((empty.count, empty.min, empty.max), (0, u32::MAX, 0));
    }

    #[test]
    fn window_reports_deltas_across_wrap_and_resets_max() {
        let zone = Zone::new("test");
        zone.cores[0].count.store(u32::MAX, Ordering::Relaxed);
        zone.cores[0].cycles.store(u32::MAX - 10, Ordering::Relaxed);
        zone.take_window(0);

        zone.record(0, 30);
        zone.record(0, 50);
        assert_eq!(zone.take_window(0), (2, 80, 50));
        assert_eq!(zone.take_window(0), (0, 0, 0));
    }
}
