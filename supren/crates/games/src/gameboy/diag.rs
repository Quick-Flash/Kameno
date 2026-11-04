/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Device-tool diagnostics (`gb-diagnostics` feature, which the firmware's
//! probe build for `cargo xtask gb-play-device` enables): the `gb-play`
//! debug-console lines (start marker, speed every 5 s), `<rom>#profile` PC
//! sampling and `<rom>#input` scripted buttons. Without the feature,
//! `diag_off.rs` provides the same hooks as empty functions.

use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering::SeqCst};
use embassy_time::Instant;
use supren_no_panic::{no_panic, panic_unproven};

use super::store::RomName;

/// Profiles start this many frames into the game, and sample this many.
const PROFILE_AFTER_FRAMES: u32 = 600;
const PROFILE_FRAMES: u32 = 300;
/// Speed line interval.
const LOG_US: u64 = 5_000_000;

/// What a ROM name's suffixes asked for.
#[derive(Clone, Copy, Default)]
pub(super) struct Request {
    input: bool,
    profile: bool,
}

/// Strips `#input` (scripted buttons) and `#profile` (PC samples from 10 s
/// in) from `name`, in that order.
#[no_panic]
pub(super) fn parse_request(name: &mut RomName) -> Request {
    let mut request = Request::default();
    if let Some(plain) = name
        .as_bytes()
        .strip_suffix(b"#input")
        .and_then(RomName::new)
    {
        *name = plain;
        request.input = true;
    }
    if let Some(plain) = name
        .as_bytes()
        .strip_suffix(b"#profile")
        .and_then(RomName::new)
    {
        *name = plain;
        request.profile = true;
    }
    request
}

/// Counters since the last speed line.
static FRAMES: AtomicU32 = AtomicU32::new(0);
static EMU_US: AtomicU32 = AtomicU32::new(0);
static MAX_US: AtomicU32 = AtomicU32::new(0);
static DROPPED: AtomicU32 = AtomicU32::new(0);
static DRAWN: AtomicU32 = AtomicU32::new(0);
static BEAM_GAVE_UP: AtomicU32 = AtomicU32::new(0);
static SOUND_DRY: AtomicU32 = AtomicU32::new(0);
static SOUND_OVERFLOW: AtomicU32 = AtomicU32::new(0);
/// Since the ROM started.
static CARD_READS: AtomicU32 = AtomicU32::new(0);
static CARD_ERRORS: AtomicU32 = AtomicU32::new(0);
/// Latest sound ring fill.
static SOUND_QUEUED: AtomicU32 = AtomicU32::new(0);
/// When the last speed line was logged (µs, wrapping).
static LOG_SINCE_US: AtomicU32 = AtomicU32::new(0);
/// Play `scripted_joypad` instead of the radio's buttons.
static SCRIPTED: AtomicBool = AtomicBool::new(false);
/// Runner frame at which to start a requested profile (`u32::MAX`: none).
static PROFILE_AT: AtomicU32 = AtomicU32::new(u32::MAX);

#[no_panic]
pub(super) fn frame_done(us: u32) {
    FRAMES.fetch_add(1, SeqCst);
    EMU_US.fetch_add(us, SeqCst);
    MAX_US.fetch_max(us, SeqCst);
}
#[no_panic]
pub(super) fn dropped(frames: u32) {
    DROPPED.fetch_add(frames, SeqCst);
}
#[no_panic]
pub(super) fn drawn() {
    DRAWN.fetch_add(1, SeqCst);
}
#[no_panic]
pub(super) fn beam_gave_up() {
    BEAM_GAVE_UP.fetch_add(1, SeqCst);
}
#[no_panic]
pub(super) fn sound_dry() {
    SOUND_DRY.fetch_add(1, SeqCst);
}
#[no_panic]
pub(super) fn sound_overflow(frames: u32) {
    SOUND_OVERFLOW.fetch_add(frames, SeqCst);
}
#[no_panic]
pub(super) fn sound_queued(frames: u32) {
    SOUND_QUEUED.store(frames, SeqCst);
}
#[no_panic]
pub(super) fn card_read(ok: bool) {
    CARD_READS.fetch_add(1, SeqCst);
    if !ok {
        CARD_ERRORS.fetch_add(1, SeqCst);
    }
}

/// The buttons for runner frame `frame`, when scripted.
#[no_panic]
pub(super) fn joypad(frame: u32) -> Option<u8> {
    SCRIPTED
        .load(SeqCst)
        .then(|| super::runner::scripted_joypad(frame))
}

/// A ROM is about to start: nothing scripted or profiled carries over.
#[no_panic]
pub(super) fn starting() {
    SCRIPTED.store(false, SeqCst);
    PROFILE_AT.store(u32::MAX, SeqCst);
}

/// ROM `rom` started at runner frame `frame` as `request` asked; logs the
/// start marker `cargo xtask gb-play-device` waits for.
#[panic_unproven(reason = "defmt logging, which is outside the panic policy")]
pub(super) fn started(rom: &str, ram_len: usize, frame: u32, request: Request) {
    SCRIPTED.store(request.input, SeqCst);
    if request.profile {
        PROFILE_AT.store(frame.wrapping_add(PROFILE_AFTER_FRAMES), SeqCst);
    }
    for counter in [
        &FRAMES,
        &EMU_US,
        &MAX_US,
        &DROPPED,
        &DRAWN,
        &BEAM_GAVE_UP,
        &SOUND_DRY,
        &SOUND_OVERFLOW,
        &CARD_READS,
        &CARD_ERRORS,
    ] {
        counter.store(0, SeqCst);
    }
    LOG_SINCE_US.store(Instant::now().as_micros() as u32, SeqCst);
    #[cfg(target_os = "none")]
    defmt::info!("gb-play start {=str} ram {=usize}", rom, ram_len);
    #[cfg(not(target_os = "none"))]
    let _ = (rom, ram_len);
}

#[panic_unproven(reason = "defmt logging, which is outside the panic policy")]
pub(super) fn listed(count: Option<usize>) {
    #[cfg(target_os = "none")]
    defmt::info!("gb-play list {=?}", count);
    #[cfg(not(target_os = "none"))]
    let _ = count;
}

#[panic_unproven(reason = "defmt logging, which is outside the panic policy")]
pub(super) fn opened(rom: &str, ok: bool, extents: usize) {
    #[cfg(target_os = "none")]
    defmt::info!(
        "gb-play open {=str}: {=?} extents {=usize}",
        rom,
        ok,
        extents
    );
    #[cfg(not(target_os = "none"))]
    let _ = (rom, ok, extents);
}

#[panic_unproven(reason = "defmt logging, which is outside the panic policy")]
pub(super) fn autostart(rom: &str, found: Option<usize>) {
    #[cfg(target_os = "none")]
    defmt::info!("gb-play autostart {=str} at {=?}", rom, found);
    #[cfg(not(target_os = "none"))]
    let _ = (rom, found);
}

/// Session tick while playing ROM `rom` at runner frame `frame`: starts a
/// due profile, logs a finished one, and logs the speed line every 5 s.
#[panic_unproven(reason = "defmt logging, which is outside the panic policy")]
pub(super) fn tick(rom: &str, frame: u32) {
    let at = PROFILE_AT.load(SeqCst);
    if at != u32::MAX && frame.wrapping_sub(at) < u32::MAX / 2 {
        PROFILE_AT.store(u32::MAX, SeqCst);
        start_profile(PROFILE_FRAMES);
    }
    log_profile();
    let now = Instant::now().as_micros() as u32;
    let elapsed = u64::from(now.wrapping_sub(LOG_SINCE_US.load(SeqCst)));
    if elapsed < LOG_US {
        return;
    }
    LOG_SINCE_US.store(now, SeqCst);
    let frames = FRAMES.swap(0, SeqCst);
    let per_s = |count: u32| u64::from(count) * 1_000_000 / elapsed.max(1);
    let line = (
        per_s(frames),
        EMU_US.swap(0, SeqCst) / frames.max(1),
        MAX_US.swap(0, SeqCst),
        per_s(DRAWN.swap(0, SeqCst)),
        DROPPED.swap(0, SeqCst),
        BEAM_GAVE_UP.swap(0, SeqCst),
        CARD_READS.load(SeqCst),
        CARD_ERRORS.load(SeqCst),
        SOUND_QUEUED.load(SeqCst),
        SOUND_DRY.swap(0, SeqCst),
        SOUND_OVERFLOW.swap(0, SeqCst),
    );
    #[cfg(target_os = "none")]
    defmt::info!(
        "gb-play {=str}: emu {=u64} fps, avg {=u32} us max {=u32} us, drawn {=u64} fps, dropped {=u32}, beam waits gave up {=u32}, sd misses {=u32} errors {=u32}, audio queued {=u32} dry {=u32} overflow {=u32}",
        rom,
        line.0,
        line.1,
        line.2,
        line.3,
        line.4,
        line.5,
        line.6,
        line.7,
        line.8,
        line.9,
        line.10
    );
    #[cfg(not(target_os = "none"))]
    let _ = (rom, line);
}

// ── PC sampling (`#profile`) ──────────────────────────────────────────

/// Start of the RAM code the histogram covers: the shared session RAM code
/// region (`crate::ram_code`), where the running emulator's hot code is,
/// followed by `.data`.
#[no_panic]
fn ram_code_base() -> u32 {
    #[cfg(target_os = "none")]
    {
        unsafe extern "C" {
            static __gb_code_start: u8;
        }
        (&raw const __gb_code_start) as u32
    }
    #[cfg(not(target_os = "none"))]
    0x2000_0000
}
/// The histogram's buckets: 64 bytes each, 128 KiB from `ram_code_base`.
const BUCKET_SHIFT: u32 = 6;
const BUCKETS: usize = 2048;
/// Hottest buckets logged.
const TOP: usize = 14;

/// PC histogram filled by the SysTick handler.
pub struct Samples {
    /// Counts per 64-byte bucket of RAM code from `ram_code_base`.
    ram_code: [u16; BUCKETS],
    /// PCs in XIP flash (code not in RAM, including interrupt handlers).
    flash: u32,
    /// PCs anywhere else.
    other: u32,
    total: u32,
}

impl Samples {
    pub const EMPTY: Self = Samples {
        ram_code: [0; BUCKETS],
        flash: 0,
        other: 0,
        total: 0,
    };

    /// Logs the flash/other shares and hottest buckets under `tag`.
    #[panic_unproven(reason = "defmt logging, which is outside the panic policy")]
    pub(crate) fn log_tag(&self, tag: &str) {
        let total = u64::from(self.total.max(1));
        let flash = u64::from(self.flash) * 1000 / total;
        let other = u64::from(self.other) * 1000 / total;
        #[cfg(target_os = "none")]
        defmt::info!(
            "{=str} samples {=u32}: flash {=u64} other {=u64} (tenths %)",
            tag,
            self.total,
            flash,
            other
        );
        #[cfg(not(target_os = "none"))]
        let _ = (flash, other);
        for (address, count) in self.top() {
            #[cfg(target_os = "none")]
            defmt::info!(
                "{=str} sample {=u32:08x} {=u64}",
                tag,
                address,
                u64::from(count) * 1000 / total
            );
            #[cfg(not(target_os = "none"))]
            let _ = (address, count, total, tag);
        }
    }

    /// The `TOP` hottest RAM code buckets as (address, count), hottest
    /// first.
    #[no_panic]
    fn top(&self) -> impl Iterator<Item = (u32, u16)> + '_ {
        let mut shown = [usize::MAX; TOP];
        (0..TOP).map_while(move |row| {
            let mut best: Option<(usize, u16)> = None;
            for (index, &count) in self.ram_code.iter().enumerate() {
                if count == 0 || shown.contains(&index) {
                    continue;
                }
                if best.is_none_or(|(_, top)| count > top) {
                    best = Some((index, count));
                }
            }
            let (index, count) = best?;
            if let Some(slot) = shown.get_mut(row) {
                *slot = index;
            }
            Some((ram_code_base() + ((index as u32) << BUCKET_SHIFT), count))
        })
    }
}

/// Frames left to run under the sampler; when it reaches 0 the session
/// logs `PROFILE`'s buckets once `PROFILED` is set. `PROFILE` is null
/// unless the firmware gave buckets ([`set_profile_buffer`]).
static PROFILE_LEFT: AtomicU32 = AtomicU32::new(0);
static PROFILED: AtomicBool = AtomicBool::new(false);
static PROFILE: AtomicPtr<Samples> = AtomicPtr::new(core::ptr::null_mut());

/// Firmware: buckets for `#profile` runs.
#[no_panic]
pub fn set_profile_buffer(samples: &'static mut Samples) {
    PROFILE.store(samples, SeqCst);
}

/// Samples the next `frames` frames' PCs (none already running).
#[no_panic]
fn start_profile(frames: u32) {
    let samples = PROFILE.load(SeqCst);
    if PROFILE_LEFT.load(SeqCst) == 0 && !samples.is_null() {
        // SAFETY: `PROFILE_LEFT` is 0, so the runner does not use it.
        unsafe { *samples = Samples::EMPTY };
        PROFILED.store(false, SeqCst);
        PROFILE_LEFT.store(frames, SeqCst);
    }
}

#[panic_unproven(reason = "defmt logging, which is outside the panic policy")]
fn log_profile() {
    if PROFILE_LEFT.load(SeqCst) == 0 && PROFILED.swap(false, SeqCst) {
        // SAFETY: `PROFILE_LEFT` is 0, so the runner does not use it; only
        // `set_profile_buffer` stores non-null values, from a `&'static mut`.
        if let Some(samples) = unsafe { PROFILE.load(SeqCst).as_ref() } {
            samples.log_tag("gb-play");
        }
    }
}

/// Runner: a frame starts; samples it if a profile is running.
#[inline(always)]
#[no_panic]
pub(super) fn frame_begin() -> bool {
    let profiling = PROFILE_LEFT.load(SeqCst) > 0;
    // SAFETY: `PROFILE_LEFT` > 0 only with buckets set; the session leaves
    // them alone meanwhile.
    if profiling && let Some(samples) = unsafe { PROFILE.load(SeqCst).as_mut() } {
        start_sampling(samples);
    }
    profiling
}

/// Runner: the frame `frame_begin` returned `profiling` for ended.
#[inline(always)]
#[no_panic]
pub(super) fn frame_end(profiling: bool) {
    if profiling {
        stop_sampling();
        if PROFILE_LEFT.fetch_sub(1, SeqCst) == 1 {
            PROFILED.store(true, SeqCst);
        }
    }
}

/// Histogram the SysTick handler fills, and the core whose PCs it records
/// (`u32::MAX` when sampling is off).
static SAMPLES: AtomicPtr<Samples> = AtomicPtr::new(core::ptr::null_mut());
static SAMPLE_CORE: AtomicU32 = AtomicU32::new(u32::MAX);

/// SysTick registers of the executing core.
#[cfg(target_os = "none")]
const SYST_CSR: *mut u32 = 0xE000_E010 as *mut u32;
#[cfg(target_os = "none")]
const SYST_RVR: *mut u32 = 0xE000_E014 as *mut u32;
#[cfg(target_os = "none")]
const SYST_CVR: *mut u32 = 0xE000_E018 as *mut u32;
/// SIO CPUID: 0 on core 0, 1 on core 1.
#[cfg(target_os = "none")]
const SIO_CPUID: *const u32 = 0xD000_0000 as *const u32;

/// Starts sampling this core's PCs into `samples` at 10 kHz (at 275 MHz).
#[no_panic]
pub(crate) fn start_sampling(samples: &mut Samples) {
    SAMPLES.store(samples, SeqCst);
    #[cfg(target_os = "none")]
    // SAFETY: SIO_CPUID is read-only; the SysTick registers belong to this
    // core and nothing else in the firmware uses SysTick.
    unsafe {
        SAMPLE_CORE.store(SIO_CPUID.read_volatile(), SeqCst);
        SYST_RVR.write_volatile(27_499);
        SYST_CVR.write_volatile(0);
        // Processor clock, interrupt on wrap, enabled.
        SYST_CSR.write_volatile(0b111);
    }
}

#[no_panic]
pub(crate) fn stop_sampling() {
    SAMPLE_CORE.store(u32::MAX, SeqCst);
    #[cfg(target_os = "none")]
    // SAFETY: stops this core's SysTick, which only `start_sampling` starts.
    unsafe {
        SYST_CSR.write_volatile(0);
    }
    SAMPLES.store(core::ptr::null_mut(), SeqCst);
}

/// SysTick exception: passes the interrupted PC (offset 24 of the stacked
/// frame, on whichever stack was active) to `record_pc`.
#[cfg(target_os = "none")]
#[unsafe(naked)]
#[unsafe(no_mangle)]
#[no_panic]
extern "C" fn SysTick() {
    core::arch::naked_asm!(
        "tst lr, #4",
        "ite eq",
        "mrseq r0, msp",
        "mrsne r0, psp",
        "ldr r0, [r0, #24]",
        "b {record}",
        record = sym record_pc,
    );
}

#[cfg(target_os = "none")]
#[no_panic]
extern "C" fn record_pc(pc: u32) {
    // SAFETY: SIO_CPUID is read-only.
    let core = unsafe { SIO_CPUID.read_volatile() };
    let samples = SAMPLES.load(SeqCst);
    if core != SAMPLE_CORE.load(SeqCst) || samples.is_null() {
        return;
    }
    // SAFETY: while SAMPLE_CORE names this core, `samples` points at the
    // live session's histogram, which the session does not touch until
    // `stop_sampling`; this handler cannot preempt itself.
    let samples = unsafe { &mut *samples };
    samples.total += 1;
    let offset = pc.wrapping_sub(ram_code_base());
    if let Some(bucket) = samples.ram_code.get_mut((offset >> BUCKET_SHIFT) as usize) {
        *bucket = bucket.saturating_add(1);
    } else if (0x1000_0000..0x1100_0000).contains(&pc) {
        samples.flash += 1;
    } else {
        samples.other += 1;
    }
}

#[panic_unproven(reason = "defmt logging, which is outside the panic policy")]
pub(super) fn available(rom: &str) {
    #[cfg(target_os = "none")]
    defmt::info!("gb-play available {=str}", rom);
    #[cfg(not(target_os = "none"))]
    let _ = rom;
}
