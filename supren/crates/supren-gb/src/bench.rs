/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Built-in cartridges for measuring emulation speed on a target.
//!
//! Each cartridge is a small generated image: a valid header, then a loop that
//! never halts and keeps the LCD on, so every frame costs full CPU and PPU work
//! (the worst case; real games spend part of each frame in HALT). The ROM bytes
//! come from a function of the address, so no ROM file is needed.
//!
//! The same cases run on the host (`cargo test -p supren-gb bench -- --nocapture`
//! prints their digests) and on the device; equal digests show the target
//! executed the same instructions and drew the same pixels.

use crate::core::{CgbState, Gb, Host, ProfileZone};

const IMAGE_LEN: usize = 0x200;
const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;

/// Main loop, position independent: copy 256 bytes from WRAM to the BG tile
/// map, forever.
///
/// ```text
/// loop:  ld hl, $c000      ; 21 00 c0
///        ld de, $9800      ; 11 00 98
///        ld b, 0           ; 06 00
/// inner: ld a, (hl+)       ; 2a
///        inc a             ; 3c
///        ld (de), a        ; 12
///        inc de            ; 13
///        dec b             ; 05
///        jr nz, inner      ; 20 f9
///        jr loop           ; 18 ef
/// ```
const LOOP: [u8; 17] = [
    0x21, 0x00, 0xc0, 0x11, 0x00, 0x98, 0x06, 0x00, 0x2a, 0x3c, 0x12, 0x13, 0x05, 0x20, 0xf9, 0x18,
    0xef,
];

/// DMG start: `di; ld a, $91; ldh ($40), a; ld sp, $fffe` (LCD and BG on).
const DMG_START: [u8; 8] = [0xf3, 0x3e, 0x91, 0xe0, 0x40, 0x31, 0xfe, 0xff];

/// CGB start: switch to double speed (`ld a, 1; ldh ($4d), a; stop`), then the
/// DMG start sequence.
const CGB_START: [u8; 14] = [
    0xf3, 0x3e, 0x01, 0xe0, 0x4d, 0x10, 0x00, 0x3e, 0x91, 0xe0, 0x40, 0x31, 0xfe, 0xff,
];

const fn image(cgb: bool) -> [u8; IMAGE_LEN] {
    let mut rom = [0u8; IMAGE_LEN];
    // Entry point: nop; jp $0150.
    rom[0x100] = 0x00;
    rom[0x101] = 0xc3;
    rom[0x102] = 0x50;
    rom[0x103] = 0x01;
    let title = *b"SUPRENBENCH";
    let mut i = 0;
    while i < title.len() {
        rom[0x134 + i] = title[i];
        i += 1;
    }
    rom[0x143] = if cgb { 0x80 } else { 0x00 };
    // 0x147..=0x149 stay zero: ROM only, 32 KiB, no RAM.
    let mut at = 0x150;
    let mut i = 0;
    if cgb {
        while i < CGB_START.len() {
            rom[at] = CGB_START[i];
            at += 1;
            i += 1;
        }
    } else {
        while i < DMG_START.len() {
            rom[at] = DMG_START[i];
            at += 1;
            i += 1;
        }
    }
    let mut i = 0;
    while i < LOOP.len() {
        rom[at] = LOOP[i];
        at += 1;
        i += 1;
    }
    let mut checksum: u8 = 0;
    let mut i = 0x134;
    while i <= 0x14c {
        checksum = checksum.wrapping_sub(rom[i]).wrapping_sub(1);
        i += 1;
    }
    rom[0x14d] = checksum;
    rom
}

static DMG_IMAGE: [u8; IMAGE_LEN] = image(false);
static CGB_IMAGE: [u8; IMAGE_LEN] = image(true);

/// One benchmark cartridge.
pub struct BenchCase {
    pub name: &'static str,
    image: &'static [u8; IMAGE_LEN],
}

/// DMG at normal speed, then CGB in double speed (about twice the CPU work
/// per frame).
pub const CASES: [BenchCase; 2] = [
    BenchCase {
        name: "dmg-busy",
        image: &DMG_IMAGE,
    },
    BenchCase {
        name: "cgb-busy-ds",
        image: &CGB_IMAGE,
    },
];

impl BenchCase {
    /// The cartridge image.
    pub fn image(&self) -> &'static [u8] {
        self.image
    }

    /// A fresh host for this cartridge.
    pub fn host(&self) -> BenchRom {
        BenchRom {
            image: self.image,
            pixel_hash: FNV_OFFSET,
            lines: 0,
            profiler: None,
        }
    }
}

/// Host for a benchmark cartridge. Rendering is on, and each line is folded
/// into a hash instead of being stored, so no frame buffer is needed.
pub struct BenchRom {
    image: &'static [u8; IMAGE_LEN],
    /// FNV-1a over every drawn pixel and its line number.
    pub pixel_hash: u32,
    /// Lines drawn so far.
    pub lines: u32,
    profiler: Option<Profiler>,
}

/// Exclusive per-zone cycle totals: each cycle is charged to the innermost
/// zone that was active, so zones sum to the profiled time.
struct Profiler {
    clock: fn() -> u32,
    zone: ProfileZone,
    since: u32,
    stack: [ProfileZone; 8],
    depth: usize,
    cycles: [u64; ProfileZone::COUNT],
}

impl Profiler {
    #[inline(always)]
    fn charge(&mut self) -> u32 {
        let now = (self.clock)();
        if let Some(total) = self.cycles.get_mut(self.zone as usize) {
            *total += u64::from(now.wrapping_sub(self.since));
        }
        self.since = now;
        now
    }
}

impl BenchRom {
    /// Starts per-zone profiling with `clock`, a free-running cycle counter.
    /// Profiling stays on until [`BenchRom::stop_profiling`].
    pub fn start_profiling(&mut self, clock: fn() -> u32) {
        self.profiler = Some(Profiler {
            clock,
            zone: ProfileZone::Cpu,
            since: clock(),
            stack: [ProfileZone::Cpu; 8],
            depth: 0,
            cycles: [0; ProfileZone::COUNT],
        });
    }

    pub fn stop_profiling(&mut self) {
        self.profiler = None;
    }

    /// Marks the start of a profiled frame: time since the previous frame
    /// ended is not charged anywhere.
    pub fn profile_frame_begin(&mut self) {
        if let Some(p) = &mut self.profiler {
            p.zone = ProfileZone::Cpu;
            p.depth = 0;
            p.since = (p.clock)();
        }
    }

    /// Charges the rest of the frame to the zone that was active.
    pub fn profile_frame_end(&mut self) {
        if let Some(p) = &mut self.profiler {
            p.charge();
        }
    }

    /// Cycles per [`ProfileZone`] since profiling started, if it is on.
    pub fn profile_cycles(&self) -> Option<[u64; ProfileZone::COUNT]> {
        self.profiler.as_ref().map(|p| p.cycles)
    }
}

impl Host for BenchRom {
    fn rom_read(&mut self, addr: u32) -> u8 {
        self.image.get(addr as usize).copied().unwrap_or(0)
    }

    fn rom_len(&self) -> u32 {
        0x8000
    }

    fn draws_lines(&self) -> bool {
        true
    }

    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[inline(always)]
    fn profile_enter(&mut self, zone: ProfileZone) {
        if let Some(p) = &mut self.profiler {
            p.charge();
            if let Some(slot) = p.stack.get_mut(p.depth) {
                *slot = p.zone;
                p.depth += 1;
                p.zone = zone;
            }
        }
    }

    #[inline(always)]
    fn profile_exit(&mut self) {
        if let Some(p) = &mut self.profiler {
            p.charge();
            if p.depth > 0 {
                p.depth -= 1;
                if let Some(&outer) = p.stack.get(p.depth) {
                    p.zone = outer;
                }
            }
        }
    }

    fn draw_line(&mut self, _cgb: &CgbState, pixels: &[u8; 160], line: u8) {
        let mut hash = (self.pixel_hash ^ u32::from(line)).wrapping_mul(FNV_PRIME);
        for &pixel in pixels {
            hash = (hash ^ u32::from(pixel)).wrapping_mul(FNV_PRIME);
        }
        self.pixel_hash = hash;
        self.lines = self.lines.wrapping_add(1);
    }
}

/// Combines drawn pixels, line count and CPU registers into one value to
/// compare between host and target.
pub fn digest(gb: &Gb<BenchRom>) -> u32 {
    let mut hash = gb.host.pixel_hash;
    let r = &gb.cpu_reg;
    for value in [
        u32::from(r.pc),
        u32::from(r.sp),
        u32::from(r.hl),
        u32::from(r.de),
        u32::from(r.bc),
        u32::from(r.a),
        gb.host.lines,
    ] {
        hash = (hash ^ value).wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::GbInitError;
    use crate::state::{SinkError, StateSink};
    use std::boxed::Box;
    use std::vec::Vec;

    const FRAMES: u32 = 120;

    struct Bytes(Vec<u8>);

    impl StateSink for Bytes {
        fn write(&mut self, bytes: &[u8]) -> Result<(), SinkError> {
            self.0.extend_from_slice(bytes);
            Ok(())
        }
    }

    fn run(case: &BenchCase) -> Box<Gb<BenchRom>> {
        let mut gb = Box::new(Gb::new(case.host()));
        assert_eq!(gb.init(), GbInitError::NoError);
        gb.init_lcd();
        for _ in 0..FRAMES {
            gb.run_frame();
        }
        gb
    }

    #[test]
    fn cases_render_every_line_and_are_deterministic() {
        for case in &CASES {
            let first = run(case);
            let second = run(case);
            // The LCD turns on during the first frame, so it draws one line short.
            assert!(
                first.host.lines >= 144 * (FRAMES - 1),
                "{} must keep the LCD on",
                case.name
            );
            assert_eq!(
                digest(&first),
                digest(&second),
                "{} is not deterministic",
                case.name
            );
            std::println!(
                "bench {} digest {:08x} after {FRAMES} frames",
                case.name,
                digest(&first)
            );
        }
        assert_eq!(run(&CASES[0]).cgb.double_speed, 0);
        assert_eq!(
            run(&CASES[1]).cgb.double_speed,
            1,
            "CGB case must reach double speed"
        );
    }

    #[test]
    fn profiling_does_not_change_execution_and_accounts_every_cycle() {
        use core::sync::atomic::{AtomicU32, Ordering};
        static TICKS: AtomicU32 = AtomicU32::new(0);
        fn clock() -> u32 {
            TICKS.fetch_add(1, Ordering::Relaxed)
        }
        let plain = run(&CASES[0]);
        let mut gb = Box::new(Gb::new(CASES[0].host()));
        assert_eq!(gb.init(), GbInitError::NoError);
        gb.init_lcd();
        gb.host.start_profiling(clock);
        for _ in 0..FRAMES {
            gb.host.profile_frame_begin();
            gb.run_frame();
            gb.host.profile_frame_end();
        }
        assert_eq!(digest(&gb), digest(&plain), "profiling changed execution");
        let cycles = gb.host.profile_cycles().expect("profiling on");
        for zone in [
            ProfileZone::Cpu,
            ProfileZone::Timer,
            ProfileZone::Peripherals,
            ProfileZone::Render,
        ] {
            assert!(cycles[zone as usize] > 0, "{zone:?} never charged");
        }
    }

    #[test]
    fn batched_frames_match_single_steps() {
        use crate::system::Step;
        for case in &CASES {
            let mut batched = Box::new(Gb::new(case.host()));
            let mut stepped = Box::new(Gb::new(case.host()));
            for gb in [&mut batched, &mut stepped] {
                assert_eq!(gb.init(), GbInitError::NoError);
                gb.init_lcd();
            }
            for frame in 0..FRAMES {
                batched.run_frame();
                stepped.flags.gb_frame = false;
                while !stepped.flags.gb_frame && stepped.step() != Step::Stopped {}
                let (mut a, mut b) = (Bytes(Vec::new()), Bytes(Vec::new()));
                batched.save_state(&mut a).expect("save");
                stepped.save_state(&mut b).expect("save");
                assert!(
                    a.0 == b.0,
                    "{} state differs after frame {frame}",
                    case.name
                );
                assert_eq!(
                    digest(&batched),
                    digest(&stepped),
                    "{} frame {frame}",
                    case.name
                );
            }
        }
    }

    #[test]
    fn in_place_init_matches_new() {
        let mut boxed = Box::new(Gb::new(CASES[0].host()));
        let mut slot = Box::<Gb<BenchRom>>::new_uninit();
        // SAFETY: the box provides an aligned, writable slot for one Gb.
        unsafe { Gb::init_in_place(slot.as_mut_ptr(), CASES[0].host()) };
        // SAFETY: init_in_place fully initialized the value.
        let mut in_place = unsafe { slot.assume_init() };
        for gb in [&mut boxed, &mut in_place] {
            assert_eq!(gb.init(), GbInitError::NoError);
        }
        let (mut a, mut b) = (Bytes(Vec::new()), Bytes(Vec::new()));
        boxed.save_state(&mut a).expect("save");
        in_place.save_state(&mut b).expect("save");
        assert_eq!(a.0, b.0);
    }
}
