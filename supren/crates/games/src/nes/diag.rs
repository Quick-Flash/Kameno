/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Device diagnostics for `cargo xtask nes-play-device`.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use embassy_time::Instant;
use supren_no_panic::{no_panic, panic_unproven};

use crate::gameboy::store::RomName;

pub(crate) use crate::gameboy::diag::Samples;

const LOG_US: u64 = 5_000_000;
const PROFILE_AFTER_FRAMES: u32 = 600;
const PROFILE_FRAMES: u32 = 300;

static FRAMES: AtomicU32 = AtomicU32::new(0);
static PROFILE_FRAME: AtomicU32 = AtomicU32::new(0);
static PROFILE_REQUESTED: AtomicBool = AtomicBool::new(false);
static PROFILE_STARTED: AtomicBool = AtomicBool::new(false);
static SCRIPTED: AtomicBool = AtomicBool::new(false);
static FRAME_US: AtomicU32 = AtomicU32::new(0);
static MAX_FRAME_US: AtomicU32 = AtomicU32::new(0);
static CACHE_READS: AtomicU32 = AtomicU32::new(0);
static CACHE_ERRORS: AtomicU32 = AtomicU32::new(0);
static AUDIO_QUEUED: AtomicU32 = AtomicU32::new(0);
static AUDIO_DRY: AtomicU32 = AtomicU32::new(0);
static AUDIO_OVERFLOW: AtomicU32 = AtomicU32::new(0);
static LOG_SINCE_US: AtomicU32 = AtomicU32::new(0);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static CORE_US: AtomicU32 = AtomicU32::new(0);
static PIXEL_US: AtomicU32 = AtomicU32::new(0);
static PACK_END_US: AtomicU32 = AtomicU32::new(0);
static AUDIO_US: AtomicU32 = AtomicU32::new(0);
static CARD_US: AtomicU32 = AtomicU32::new(0);
static MAX_CARD_US: AtomicU32 = AtomicU32::new(0);
static DISPLAY_FRAMES: AtomicU32 = AtomicU32::new(0);
static DISPLAY_US: AtomicU32 = AtomicU32::new(0);
static RENDER_US: AtomicU32 = AtomicU32::new(0);
static DEADLINE_MISSES: AtomicU32 = AtomicU32::new(0);
static MAX_LATE_US: AtomicU32 = AtomicU32::new(0);
// Display rows drawn and left stale; emulated frames shown, skipped and
// repeated (by the step between consecutively shown frames).
static ROWS_DRAWN: AtomicU32 = AtomicU32::new(0);
static ROWS_STALE: AtomicU32 = AtomicU32::new(0);
static LAST_SHOWN: AtomicU32 = AtomicU32::new(0);
static SHOWN: AtomicU32 = AtomicU32::new(0);
static SKIPPED: AtomicU32 = AtomicU32::new(0);
static REPEATED: AtomicU32 = AtomicU32::new(0);
// Line queue waits, [emulator, display]: spun µs and timeouts.
static QUEUE_WAIT_US: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static QUEUE_TIMEOUTS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
// Render wall-time bins: <=16.64, <=20, <=25, <=33.34, <=50, <=100, >100 ms.
static FRAME_BINS: [AtomicU32; 7] = [const { AtomicU32::new(0) }; 7];

#[no_panic]
pub fn active() -> bool {
    ACTIVE.load(SeqCst)
}

#[no_panic]
pub(super) fn core_time(us: u32) {
    CORE_US.fetch_add(us, SeqCst);
}

/// Display time spent packing queued lines into strips, including waits.
#[no_panic]
pub(super) fn pack_end_time(us: u32) {
    PACK_END_US.fetch_add(us, SeqCst);
}

/// The display starts showing emulated `frame`.
#[no_panic]
pub(super) fn shown_frame(frame: u32) {
    let step = frame.wrapping_sub(LAST_SHOWN.swap(frame, SeqCst));
    SHOWN.fetch_add(1, SeqCst);
    if step == 0 {
        REPEATED.fetch_add(1, SeqCst);
    } else if step > 1 && step < 1000 {
        SKIPPED.fetch_add(step - 1, SeqCst);
    }
}

/// A display row got its line (`drawn`) or kept old contents.
#[no_panic]
pub(super) fn row_drawn(drawn: bool) {
    if drawn {
        ROWS_DRAWN.fetch_add(1, SeqCst);
    } else {
        ROWS_STALE.fetch_add(1, SeqCst);
    }
}

/// A line queue wait that spun for `us`, by the emulator (`writer`) or the
/// display, and whether it timed out.
#[no_panic]
pub(super) fn queue_wait(writer: bool, us: u32, timed_out: bool) {
    let side = usize::from(!writer);
    if let (Some(wait), Some(timeouts)) = (QUEUE_WAIT_US.get(side), QUEUE_TIMEOUTS.get(side)) {
        wait.fetch_add(us, SeqCst);
        if timed_out {
            timeouts.fetch_add(1, SeqCst);
        }
    }
}

#[no_panic]
pub(super) fn pixel_time(us: u32) {
    PIXEL_US.fetch_add(us, SeqCst);
}

#[no_panic]
pub(super) fn audio_time(us: u32) {
    AUDIO_US.fetch_add(us, SeqCst);
}

#[no_panic]
pub(crate) fn card_time(us: u32) {
    if active() {
        CARD_US.fetch_add(us, SeqCst);
        MAX_CARD_US.fetch_max(us, SeqCst);
    }
}

#[no_panic]
fn frame_bin(us: u32) -> usize {
    match us {
        0..=16_640 => 0,
        16_641..=20_000 => 1,
        20_001..=25_000 => 2,
        25_001..=33_340 => 3,
        33_341..=50_000 => 4,
        50_001..=100_000 => 5,
        _ => 6,
    }
}

/// Display wall time includes DMA and scheduling. Synchronous render time
/// includes core, pixel conversion and cache I/O; their timings are nested.
/// `late_us` measures completion past scheduled start plus native frame period.
#[no_panic]
pub fn display_frame(wall_us: u32, render_us: u32, late_us: u32) {
    if !active() {
        return;
    }
    DISPLAY_FRAMES.fetch_add(1, SeqCst);
    DISPLAY_US.fetch_add(wall_us, SeqCst);
    RENDER_US.fetch_add(render_us, SeqCst);
    if late_us != 0 {
        DEADLINE_MISSES.fetch_add(1, SeqCst);
        MAX_LATE_US.fetch_max(late_us, SeqCst);
    }
    // frame_bin always returns 0..7.
    if let Some(bin) = FRAME_BINS.get(frame_bin(wall_us)) {
        bin.fetch_add(1, SeqCst);
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Request {
    input: bool,
    profile: bool,
}

/// Remove diagnostic suffixes, accepting both orders when both are present.
#[no_panic]
pub(super) fn parse_request(name: &mut RomName) -> Request {
    let mut request = Request::default();
    loop {
        if let Some(plain) = name
            .as_bytes()
            .strip_suffix(b"#input")
            .and_then(RomName::new)
        {
            *name = plain;
            request.input = true;
        } else if let Some(plain) = name
            .as_bytes()
            .strip_suffix(b"#profile")
            .and_then(RomName::new)
        {
            *name = plain;
            request.profile = true;
        } else {
            break;
        }
    }
    request
}

/// Reset per-ROM counters before opening a cartridge.
#[panic_unproven(reason = "reads Embassy monotonic clock")]
pub(super) fn starting() {
    ACTIVE.store(false, SeqCst);
    crate::gameboy::diag::stop_sampling();
    SCRIPTED.store(false, SeqCst);
    PROFILE_REQUESTED.store(false, SeqCst);
    PROFILE_STARTED.store(false, SeqCst);
    PROFILE_FRAME.store(0, SeqCst);
    for counter in [
        &FRAMES,
        &FRAME_US,
        &MAX_FRAME_US,
        &CACHE_READS,
        &CACHE_ERRORS,
        &AUDIO_DRY,
        &AUDIO_OVERFLOW,
        &CORE_US,
        &PIXEL_US,
        &PACK_END_US,
        &AUDIO_US,
        &CARD_US,
        &MAX_CARD_US,
        &DISPLAY_FRAMES,
        &DISPLAY_US,
        &RENDER_US,
        &DEADLINE_MISSES,
        &MAX_LATE_US,
    ] {
        counter.store(0, SeqCst);
    }
    for bin in &FRAME_BINS {
        bin.store(0, SeqCst);
    }
    AUDIO_QUEUED.store(0, SeqCst);
    LOG_SINCE_US.store(Instant::now().as_micros() as u32, SeqCst);
}

/// Log ROM start marker consumed by `nes-play-device`.
#[panic_unproven(reason = "defmt logging is outside panic policy")]
pub(super) fn started(rom: &str, mapper: u16, region: &str, request: Request) {
    ACTIVE.store(true, SeqCst);
    SCRIPTED.store(request.input, SeqCst);
    PROFILE_REQUESTED.store(request.profile, SeqCst);
    PROFILE_STARTED.store(false, SeqCst);
    PROFILE_FRAME.store(0, SeqCst);
    #[cfg(target_os = "none")]
    defmt::info!(
        "nes-play start {=str} mapper {=u16} region {=str}",
        rom,
        mapper,
        region
    );
    #[cfg(not(target_os = "none"))]
    let _ = (rom, mapper, region, request);
}

#[panic_unproven(reason = "defmt logging is outside panic policy")]
pub(super) fn listed(count: Option<usize>) {
    #[cfg(target_os = "none")]
    defmt::info!("nes-play list {=?}", count);
    #[cfg(not(target_os = "none"))]
    let _ = count;
}

#[panic_unproven(reason = "defmt logging is outside panic policy")]
pub(super) fn opened(rom: &str, ok: bool, extents: usize) {
    #[cfg(target_os = "none")]
    defmt::info!(
        "nes-play open {=str}: {=?} extents {=usize}",
        rom,
        ok,
        extents
    );
    #[cfg(not(target_os = "none"))]
    let _ = (rom, ok, extents);
}

/// Mark startup stages while diagnosing target-only cartridge failures.
#[panic_unproven(reason = "defmt logging is outside panic policy")]
pub(super) fn phase(rom: &str, stage: &str) {
    #[cfg(target_os = "none")]
    defmt::info!("nes-play phase {=str} {=str}", rom, stage);
    #[cfg(not(target_os = "none"))]
    let _ = (rom, stage);
}

#[panic_unproven(reason = "defmt logging is outside panic policy")]
pub(super) fn autostart(rom: &str, found: Option<usize>) {
    #[cfg(target_os = "none")]
    defmt::info!("nes-play autostart {=str} at {=?}", rom, found);
    #[cfg(not(target_os = "none"))]
    let _ = (rom, found);
}

/// Record duration of one completed emulated frame.
#[panic_unproven(reason = "logs completed profiler samples")]
pub(super) fn frame_done(us: u32, samples: &Samples) {
    FRAMES.fetch_add(1, SeqCst);
    FRAME_US.fetch_add(us, SeqCst);
    MAX_FRAME_US.fetch_max(us, SeqCst);
    let frame = PROFILE_FRAME.fetch_add(1, SeqCst) + 1;
    if frame == PROFILE_AFTER_FRAMES + PROFILE_FRAMES && PROFILE_REQUESTED.swap(false, SeqCst) {
        PROFILE_STARTED.store(false, SeqCst);
        samples.log_tag("nes-play");
    }
}

/// 1-based input frame, matching `nes_reference --input` masks.
#[no_panic]
pub(super) fn joypad() -> Option<u16> {
    SCRIPTED
        .load(SeqCst)
        .then(|| scripted_buttons(PROFILE_FRAME.load(SeqCst) + 1))
}

#[no_panic]
fn scripted_buttons(frame: u32) -> u16 {
    if frame < 120 {
        return 0;
    }
    let mut buttons = 0;
    if frame < 126 {
        buttons |= 1 << 12; // Start
    }
    if (frame - 120) % 120 < 6 {
        buttons |= 1 << 15; // A
    }
    if ((frame - 120) / 600).is_multiple_of(2) {
        buttons |= 1 << 8; // Right
    }
    buttons
}

/// Sample only while this synchronous draw call advances emulated CPU lines.
#[no_panic]
pub(super) fn draw_begin(samples: &mut Samples) -> bool {
    let frame = PROFILE_FRAME.load(SeqCst);
    if !PROFILE_REQUESTED.load(SeqCst)
        || !(PROFILE_AFTER_FRAMES..PROFILE_AFTER_FRAMES + PROFILE_FRAMES).contains(&frame)
    {
        return false;
    }
    if !PROFILE_STARTED.swap(true, SeqCst) {
        *samples = Samples::EMPTY;
    }
    crate::gameboy::diag::start_sampling(samples);
    true
}

#[no_panic]
pub(super) fn draw_end(sampled: bool) {
    if sampled {
        crate::gameboy::diag::stop_sampling();
    }
}

/// Disable SysTick and detach its pointer before session scratch is released.
#[no_panic]
pub(super) fn stopping() {
    ACTIVE.store(false, SeqCst);
    crate::gameboy::diag::stop_sampling();
    SCRIPTED.store(false, SeqCst);
    PROFILE_REQUESTED.store(false, SeqCst);
    PROFILE_STARTED.store(false, SeqCst);
}

/// Count sector-cache backing reads and failures.
#[no_panic]
pub(super) fn card_read(ok: bool) {
    CACHE_READS.fetch_add(1, SeqCst);
    if !ok {
        CACHE_ERRORS.fetch_add(1, SeqCst);
    }
}

#[no_panic]
pub(crate) fn sound_queued(samples: u32) {
    AUDIO_QUEUED.store(samples, SeqCst);
}

#[no_panic]
pub(crate) fn sound_dry() {
    AUDIO_DRY.fetch_add(1, SeqCst);
}

#[no_panic]
pub(crate) fn sound_overflow(samples: u32) {
    AUDIO_OVERFLOW.fetch_add(samples, SeqCst);
}

/// Report a cartridge or persistence failure in the device log.
#[panic_unproven(reason = "defmt logging is outside panic policy")]
pub(super) fn error(rom: &str, detail: &str) {
    #[cfg(target_os = "none")]
    defmt::info!("nes-play error {=str}: {=str}", rom, detail);
    #[cfg(not(target_os = "none"))]
    let _ = (rom, detail);
}

/// Emit five-second emulation, cache, and audio health summary.
#[panic_unproven(reason = "defmt logging is outside panic policy")]
pub(super) fn tick(rom: &str) {
    let now = Instant::now().as_micros() as u32;
    let elapsed = u64::from(now.wrapping_sub(LOG_SINCE_US.load(SeqCst)));
    if elapsed < LOG_US {
        return;
    }
    LOG_SINCE_US.store(now, SeqCst);
    let frames = FRAMES.swap(0, SeqCst);
    let fps = u64::from(frames) * 1_000_000 / elapsed.max(1);
    let average = FRAME_US.swap(0, SeqCst) / frames.max(1);
    let max = MAX_FRAME_US.swap(0, SeqCst);
    let reads = CACHE_READS.load(SeqCst);
    let errors = CACHE_ERRORS.load(SeqCst);
    let queued = AUDIO_QUEUED.load(SeqCst);
    let dry = AUDIO_DRY.swap(0, SeqCst);
    let overflow = AUDIO_OVERFLOW.swap(0, SeqCst);
    let timings = [
        CORE_US.swap(0, SeqCst) / frames.max(1),
        PIXEL_US.swap(0, SeqCst) / frames.max(1),
        AUDIO_US.swap(0, SeqCst) / frames.max(1),
        CARD_US.swap(0, SeqCst) / frames.max(1),
        MAX_CARD_US.swap(0, SeqCst),
    ];
    let pack_end = PACK_END_US.swap(0, SeqCst) / frames.max(1);
    let display_frames = DISPLAY_FRAMES.swap(0, SeqCst).max(1);
    let display = [
        DISPLAY_US.swap(0, SeqCst) / display_frames,
        RENDER_US.swap(0, SeqCst) / display_frames,
        DEADLINE_MISSES.swap(0, SeqCst),
        MAX_LATE_US.swap(0, SeqCst),
    ];
    let bins = FRAME_BINS.each_ref().map(|bin| bin.swap(0, SeqCst));
    let queue_wait = QUEUE_WAIT_US
        .each_ref()
        .map(|us| us.swap(0, SeqCst) / frames.max(1));
    let queue_timeouts = QUEUE_TIMEOUTS.each_ref().map(|n| n.swap(0, SeqCst));
    #[cfg(target_os = "none")]
    defmt::info!(
        "nes-play {=str}: emu {=u64} fps avg {=u32} us max {=u32} us cache reads {=u32} errors {=u32} audio queued {=u32} dry {=u32} overflow {=u32}",
        rom,
        fps,
        average,
        max,
        reads,
        errors,
        queued,
        dry,
        overflow
    );
    #[cfg(target_os = "none")]
    defmt::info!(
        "nes-play costs us/frame core {} pixels {} audio {} sd {} sd-max {} display {} render {} deadline-misses {} late-max {} bins {:?}",
        timings[0],
        timings[1],
        timings[2],
        timings[3],
        timings[4],
        display[0],
        display[1],
        display[2],
        display[3],
        bins
    );
    #[cfg(target_os = "none")]
    defmt::info!("nes-play pack end us/frame {}", pack_end);
    #[cfg(target_os = "none")]
    defmt::info!(
        "nes-play shown frames {} skipped {} repeated {} rows drawn {} stale {}",
        SHOWN.swap(0, SeqCst),
        SKIPPED.swap(0, SeqCst),
        REPEATED.swap(0, SeqCst),
        ROWS_DRAWN.swap(0, SeqCst),
        ROWS_STALE.swap(0, SeqCst)
    );
    #[cfg(target_os = "none")]
    defmt::info!(
        "nes-play queue wait us/frame emu {} display {} timeouts emu {} display {}",
        queue_wait[0],
        queue_wait[1],
        queue_timeouts[0],
        queue_timeouts[1]
    );
    #[cfg(not(target_os = "none"))]
    let _ = (
        rom,
        fps,
        average,
        max,
        reads,
        errors,
        queued,
        dry,
        overflow,
        timings,
        display,
        bins,
        pack_end,
        queue_wait,
        queue_timeouts,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_latency_bins_cover_boundaries() {
        for (us, expected) in [
            (0, 0),
            (16_640, 0),
            (16_641, 1),
            (20_000, 1),
            (20_001, 2),
            (25_000, 2),
            (25_001, 3),
            (33_340, 3),
            (33_341, 4),
            (50_000, 4),
            (50_001, 5),
            (100_000, 5),
            (100_001, 6),
            (u32::MAX, 6),
        ] {
            assert_eq!(frame_bin(us), expected);
        }
    }

    #[test]
    fn request_suffixes_strip_in_either_order() {
        for (requested, input, profile) in [
            ("Punch-Out.nes#input", true, false),
            ("Punch-Out.nes#profile", false, true),
            ("Punch-Out.nes#input#profile", true, true),
            ("Punch-Out.nes#profile#input", true, true),
        ] {
            let mut name = RomName::new(requested.as_bytes()).unwrap();
            let request = parse_request(&mut name);
            assert_eq!(name.as_str(), "Punch-Out.nes");
            assert_eq!(request.input, input);
            assert_eq!(request.profile, profile);
        }
    }

    #[test]
    fn input_masks_match_reference_script_schedule() {
        assert_eq!(scripted_buttons(119), 0);
        assert_eq!(scripted_buttons(120), 0x9100);
        assert_eq!(scripted_buttons(125), 0x9100);
        assert_eq!(scripted_buttons(126), 0x0100);
        assert_eq!(scripted_buttons(240), 0x8100);
        assert_eq!(scripted_buttons(720), 0x8000);
        assert_eq!(scripted_buttons(1320), 0x8100);
    }
}
