/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! What the main processor is connected to, and time.
//!
//! **Time is in master clocks, and the main processor leads.** Each of its cycles first does what is
//! due ([`Bus::begin`], one comparison), then takes its 6, 8 or 12 clocks, and then reads or writes
//! at its end. When in a cycle that happens is not documented, so its end is a guess. What is
//! due is of two kinds:
//!
//! - **Events** only change what can be seen: a new line, the NMI's and the IRQ's flag, and the
//!   automatic reading of the pads. They can be brought up to date at any time ([`Bus::sync`]), and are
//!   before every register is used and before interrupts are sampled.
//! - **Pauses** stop the processor between two cycles: refresh, HDMA and DMA.
//!
//! The picture and the sound side catch up only when their registers are used, and at the end of a
//! frame.
//!
//! The documents are the Super Famicom Development Wiki's "Timing", "Memory Mapping", "Registers" and
//! "Open Bus" (anomie's documents, <https://wiki.superfamicom.org/timing>), the SNESdev Wiki's
//! "Timing", "MMIO registers" and "Open bus" (<https://snes.nesdev.org/wiki/MMIO_registers>),
//! and fullsnes (<https://problemkaputt.de/fullsnes.htm>), "SNES Timing H/V Events", "SNES PPU
//! Interrupts" and "SNES Unpredictable Things". These are guesses, as they do not say or differ:
//!
//! - It is the second version of the processor's chip, with the first one's times for refresh and
//!   HDMA. There are no others in the documents.
//! - The first cycle begins at clock 0.
//! - A read of TIMEUP in the first 4 clocks of its flag does not clear it. They say 4 to 8.
//! - A read of RDNMI when its flag is just set is as any other.
//! - $4218 to $421F all change at the end of the automatic reading, and turning it on or off while
//!   it runs does nothing.
//! - Main memory has one value everywhere when the console is turned on.

#[allow(unused_imports)]
use alloc::{borrow::ToOwned, boxed::Box, format, string::{String, ToString}, vec, vec::Vec};

pub(crate) mod wait;

use crate::cpu::Interrupts;
use crate::ppu::{Beam, Ppu, Region};

use crate::cartridge::{Cartridge, PAGE_BITS, PAGES, Page, Video};
use crate::chip::{Chip, Left};
use crate::sa1::{POLL_AHEAD, Watched};
use crate::painter::Log;
use crate::dma::Dma;
use crate::input::Pads;
use crate::math::Math;
use crate::sound_side::Link;

/// A time that does not come.
/// A time in master clocks, from [`Bus::epoch`]. Each cycle uses some, so they have one word.
pub(crate) type Time = i32;
const NEVER: Time = Time::MAX;

/// The version of the processor's chip, as RDNMI has it.
const CPU_VERSION: u8 = 2;

pub(crate) const OFFSET: u32 = (1 << PAGE_BITS) - 1;
pub(crate) const MAIN_MEMORY: usize = 0x2_0000;

/// When things happen in a line, in clocks.
mod at {
    use super::Time;

    /// The picture chips' H-blank begins at dot 274, and ends at dot 1.
    pub const H_BLANK: Time = 274 * 4;
    pub const H_BLANK_END: Time = 4;
    /// RDNMI's flag, in the first line of V-blank.
    pub const NMI: Time = 2;
    /// HDMA begins its tables, in line 0, and sends, in the lines of the picture.
    pub const HDMA_SETUP: Time = 6 * 4;
    pub const HDMA: Time = 278 * 4;
    /// The first refresh, and what each later one is the nearest to.
    pub const FIRST_REFRESH: Time = 538;
    pub const REFRESH: Time = 536;
    /// The earliest start of the automatic reading, in the first line of V-blank, and the first one's.
    pub const PADS: Time = 130;
    pub const FIRST_PADS: Time = 298;
}

const REFRESH_CLOCKS: Time = 40;
/// How long the automatic reading takes, and what its starts are multiples of.
const PADS_CLOCKS: Time = 4224;
const PADS_GRID: Time = 256;
/// How long TIMEUP's flag cannot be cleared.
const TIMEUP_HELD: Time = 4;

/// Packed page table entry (`start | kind | speed`), combining address mapping and bus speed in
/// one 4-byte lookup (8 KB total for all 2,048 pages).
///
/// - Bits `0..4`: access clocks (`6`, `8`, or `0` for `$4000-$5FFF` variable-speed register page).
/// - Bits `4..8`: `KIND_*` tag.
/// - Bits `13..32`: page-aligned start offset in main memory, ROM, or RAM (`start & OFFSET == 0`).
pub(super) const SPEED_MASK: u32 = 0x0F;
pub(super) const KIND_MASK: u32 = 0xF0;
pub(super) const START_MASK: u32 = !OFFSET;

pub(super) const KIND_MAIN: u32 = 0x00;
pub(super) const KIND_ROM: u32 = 0x10;
pub(super) const KIND_CHIP_ROM: u32 = 0x20;
pub(super) const KIND_RAM: u32 = 0x30;
pub(super) const KIND_REGISTERS: u32 = 0x50;
pub(super) const KIND_CHIP: u32 = 0x60;
pub(super) const KIND_CHIP_NEW: u32 = 0x70;
pub(super) const KIND_OPEN: u32 = 0x80;
/// ROM page whose size is not a full 8 KB (only possible for non-page-multiple ROM sizes).
pub(super) const KIND_ROM_PARTIAL: u32 = 0x90;

/// How long the chip can be behind when only its interrupt matters. Super Mario RPG shows wrong objects when it
/// comes about 100 clocks late.
const CHIP_TURN: Time = 64;

/// See [`Bus::code_page`].
const NO_PAGE: u32 = u32::MAX;

#[inline(always)]
pub(super) fn clocks_from(entry: u32, address: u32) -> u32 {
    match entry & SPEED_MASK {
        0 if address & 0xFE00 == 0x4000 => 12,
        0 => 6,
        clocks => clocks,
    }
}

/// Memory from an address on, all in one page, if it is main memory or ROM that the A-bus reaches.
pub(crate) fn block_of<'a>(
    pages: &[u32; PAGES],
    main: &'a [u8; MAIN_MEMORY],
    cartridge: &'a Cartridge,
    left: Left,
    address: u32,
    count: usize,
) -> Option<&'a [u8]> {
    let entry = pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
    let start = ((entry & START_MASK) | (address & OFFSET)) as usize;
    match entry & KIND_MASK {
        KIND_MAIN => main.get(start..start + count),
        KIND_ROM => cartridge.rom_block(start, count),
        KIND_CHIP_ROM if left.rom => cartridge.rom_block(start, count),
        _ => None,
    }
}

/// What a page of addresses has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// Main memory from here on.
    Main(u32),
    Rom(u32),
    Ram(u32),
    /// Registers, and what is open between them.
    Registers,
    /// The cartridge's chip.
    Chip,
    /// The ROM from here on while the chip leaves it to the main processor ([`Bus::chip_left`]), and
    /// otherwise the chip.
    ChipRom(u32),
    /// [`Place::ChipRom`] somewhere else, as the chip's banks have changed. The next read finds where.
    #[cfg(test)]
    ChipNew,
    Open,
}

impl Place {
    /// What a page has that the chip answers for.
    fn of_chip(chip: &Chip, cartridge: &Cartridge, address: u32) -> Self {
        chip.direct(address, cartridge.rom_size()).map_or(Self::Chip, Self::ChipRom)
    }

    fn encode(self, rom_size: usize) -> u32 {
        match self {
            Self::Main(start) => {
                debug_assert_eq!(start & OFFSET, 0);
                start | KIND_MAIN
            }
            Self::Rom(start) => {
                debug_assert_eq!(start & OFFSET, 0);
                if start as usize + (1 << PAGE_BITS) <= rom_size {
                    start | KIND_ROM
                } else {
                    start | KIND_ROM_PARTIAL
                }
            }
            Self::Ram(start) => {
                debug_assert_eq!(start & OFFSET, 0);
                start | KIND_RAM
            }
            Self::Registers => KIND_REGISTERS,
            Self::Chip => KIND_CHIP,
            Self::ChipRom(start) => {
                debug_assert_eq!(start & OFFSET, 0);
                debug_assert!(start as usize + (1 << PAGE_BITS) <= rom_size);
                start | KIND_CHIP_ROM
            }
            #[cfg(test)]
            Self::ChipNew => KIND_CHIP_NEW,
            Self::Open => KIND_OPEN,
        }
    }

    #[cfg(test)]
    fn decode(entry: u32) -> Self {
        let start = entry & START_MASK;
        match entry & KIND_MASK {
            KIND_MAIN => Self::Main(start),
            KIND_ROM | KIND_ROM_PARTIAL => Self::Rom(start),
            KIND_RAM => Self::Ram(start),
            KIND_REGISTERS => Self::Registers,
            KIND_CHIP => Self::Chip,
            KIND_CHIP_ROM => Self::ChipRom(start),
            KIND_CHIP_NEW => Self::ChipNew,
            _ => Self::Open,
        }
    }
}

/// A line, for finding IRQs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Line {
    number: u16,
    start: Time,
    /// One of the two kinds of lines in which dot 153 has no IRQ.
    skips_153: bool,
}

/// Everything but the main processor itself.
#[derive(Clone, Debug)]
pub struct Bus {
    /// How many master clocks it is until `next`, or how many it was ago. **Only this counts time.** It is
    /// one word, and each cycle uses it.
    left: i32,
    /// When something is next due before a cycle. It can
    /// be too early, and never too late.
    next: Time,
    /// What the times count from, in clocks since the console was turned on. It is a multiple of 8.
    epoch: u64,
    /// The same without a DMA that waits to start.
    pause: Time,
    /// When the next event is.
    pub(crate) event: Time,
    /// The main processor's cycles, which the multiplier counts. They start again after 2^32.
    cycles: u32,
    /// The last byte on the main processor's bus.
    pub(crate) open_bus: u8,
    pub(crate) main: Box<[u8; MAIN_MEMORY]>,
    /// WMADD.
    pub(crate) main_address: u32,
    /// Packed place + access speed per 8 KB page (`start | KIND_* | speed`).
    pub(crate) pages: Box<[u32; PAGES]>,
    /// The page of the ROM that the program was last read from, or [`NO_PAGE`], what to add to an address
    /// in it for its place in the ROM, and its clocks. Follows from `pages` and `chip_left`.
    code_page: u32,
    /// Whether a sound port was read, the message of the SA-1, or where the beam is, since the last look for a wait.
    has_read_port: bool,
    /// What was written to the sound ports last.
    sent: [u8; 4],
    code_start: u32,
    code_clocks: i32,
    stretch: wait::Stretch,

    pub(crate) cartridge: Cartridge,
    pub(crate) chip: Option<Chip>,
    /// For tests: the SA-1 is never early or late for DMA or a wait.
    pub(crate) exact: bool,
    /// When its interrupt can next change, and what it was then.
    chip_at: Time,
    chip_irq: bool,
    /// The memory that it leaves to the main processor. [`Bus::places`] fits its banks.
    pub(crate) chip_left: Left,
    /// The picture chips, which never draw: see [`painter`](crate::painter).
    pub(crate) ppu: Ppu,
    pub(crate) log: Log,
    pub(crate) sound: Link,
    pub(crate) pads: Pads,
    pub(crate) dma: Dma,
    math: Math,

    line: Line,
    previous: Line,
    line_end: Time,
    vblank: bool,
    /// How many pictures were finished.
    pub(crate) frames: u32,
    /// NMITIMEN, WRIO, HTIME and VTIME.
    enabled: u8,
    io: u8,
    h_time: u16,
    v_time: u16,
    nmi_at: Time,
    /// RDNMI's flag, and the processor's own latch, which an edge sets.
    nmi_flag: bool,
    nmi_line: bool,
    nmi_latch: bool,
    irq_at: Time,
    /// TIMEUP's flag, and when it was set.
    irq_flag: bool,
    irq_since: Time,
    refresh_at: Time,
    last_refresh: Time,
    hdma_at: Time,
    pads_at: Time,
    /// When the last automatic reading began, if there was one since power-on or reset.
    last_pads: Option<Time>,
    /// HVBJOY's lowest bit.
    pads_busy: bool,
    joypads: [u16; 2],
}

impl Bus {
    /// A console that was just turned on.
    pub(crate) fn new(cartridge: Cartridge, video: Video, fill: u8, chip: Option<Chip>) -> Self {
        Self::new_with_ram(cartridge, video, Box::new([fill; MAIN_MEMORY]), chip)
    }

    /// A console that was just turned on with explicit initial 128 KiB main memory.
    pub(crate) fn new_with_ram(
        cartridge: Cartridge,
        video: Video,
        main: Box<[u8; MAIN_MEMORY]>,
        chip: Option<Chip>,
    ) -> Self {
        let region = match video {
            Video::Ntsc => Region::Ntsc,
            Video::Pal => Region::Pal,
        };
        let line = Line { number: 0, start: 0, skips_153: false };
        let mut bus = Self {
            left: 0,
            next: 0,
            epoch: 0,
            pause: 0,
            event: 0,
            cycles: 0,
            open_bus: 0,
            main,
            main_address: 0,
            pages: Box::new([KIND_OPEN | 8; PAGES]),
            code_page: NO_PAGE,
            has_read_port: false,
            sent: [0; 4],
            code_start: 0,
            code_clocks: 0,
            stretch: wait::Stretch::default(),
            chip,
            exact: false,
            chip_at: NEVER,
            chip_irq: false,
            chip_left: Left::default(),
            cartridge,
            ppu: Ppu::new(region),
            log: Log::new(),
            sound: Link::new(video),
            pads: Pads::default(),
            dma: Dma::new(),
            math: Math::new(),
            line,
            previous: line,
            line_end: 0,
            vblank: false,
            frames: 0,
            enabled: 0,
            io: 0xFF,
            h_time: 0x1FF,
            v_time: 0x1FF,
            nmi_at: NEVER,
            nmi_flag: false,
            nmi_line: false,
            nmi_latch: false,
            irq_at: NEVER,
            irq_flag: false,
            irq_since: 0,
            refresh_at: at::FIRST_REFRESH,
            last_refresh: 0,
            hdma_at: at::HDMA_SETUP,
            pads_at: NEVER,
            last_pads: None,
            pads_busy: false,
            joypads: [0; 2],
        };
        bus.ppu.set_picture(false);
        bus.ppu.skip_picture();
        bus.line_end = Time::from(bus.ppu.line_clocks(0));
        bus.chip_left = bus.chip.as_ref().map(Chip::left).unwrap_or_default();
        bus.map();
        bus.set_fast_rom(false);
        bus.look_at_chip();
        bus
    }

    fn map(&mut self) {
        let rom_size = self.cartridge.rom_size();
        self.code_page = NO_PAGE;
        for (page, slot) in self.pages.iter_mut().enumerate() {
            let address = (page << PAGE_BITS) as u32;
            let (bank, low) = (address >> 16, address & 0xFFFF);
            let chip = self.chip.as_ref().filter(|chip| chip.answers(address));
            let chip = chip.map(|chip| Place::of_chip(chip, &self.cartridge, address));
            let place = match (bank, low) {
                (0x7E..=0x7F, _) => Place::Main(address & 0x1_FFFF),
                (0x00..=0x3F | 0x80..=0xBF, 0x0000) => Place::Main(0),
                (0x00..=0x3F | 0x80..=0xBF, 0x2000 | 0x4000) => Place::Registers,
                _ if chip.is_some() => chip.unwrap_or(Place::Chip),
                // Where a chip that has the cartridge answers nothing, there is nothing. It can
                // be behind, or keep the ROM or the RAM for itself.
                _ if self.chip.as_ref().is_some_and(Chip::has_cartridge) => Place::Open,
                _ => match self.cartridge.page(address) {
                    Page::Rom(start) => Place::Rom(start),
                    Page::Ram(start) => Place::Ram(start),
                    Page::Nothing => Place::Open,
                },
            };
            *slot = place.encode(rom_size) | (*slot & SPEED_MASK);
        }
    }

    /// Writes MEMSEL ("Memory Mapping").
    fn set_fast_rom(&mut self, fast: bool) {
        self.code_page = NO_PAGE;
        for (page, slot) in self.pages.iter_mut().enumerate() {
            let address = (page << PAGE_BITS) as u32;
            let (bank, low) = (address >> 16, address & 0xFFFF);
            let speed: u32 = match (bank, low) {
                (0x00..=0x3F | 0x80..=0xBF, 0x2000) => 6,
                (0x00..=0x3F | 0x80..=0xBF, 0x4000) => 0,
                (0x80..=0xBF, 0x8000..) | (0xC0..=0xFF, _) if fast => 6,
                _ => 8,
            };
            *slot = (*slot & !SPEED_MASK) | speed;
        }
    }

    // Time.

    /// Works out when something is next due, after any of the times has changed.
    pub(crate) fn arm(&mut self) {
        self.event =
            self.line_end.min(self.nmi_at).min(self.irq_at).min(self.pads_at).min(self.chip_at);
        let hdma = if self.dma.hdma == 0 && self.hdma_at != self.line.start + at::HDMA_SETUP {
            NEVER
        } else {
            self.hdma_at
        };
        let clock = self.clock();
        self.pause = self.event.min(self.refresh_at).min(hdma);
        self.next = if self.dma.started != 0 { clock } else { self.pause };
        // The end of the line is never far away.
        self.left = self.next - clock;
    }

    /// The first time at which a DMA has to look up.
    pub(crate) fn next_pause(&self) -> Time {
        self.pause
    }

    /// The time.
    #[inline]
    pub(crate) fn clock(&self) -> Time {
        self.next - self.left
    }

    /// The master clock, from when the console was turned on.
    fn master_clock(&self) -> u64 {
        self.clock_of(self.clock())
    }

    /// The time of a master clock, which can be far away.
    pub(crate) fn time_of(&self, clock: u64) -> Time {
        clock.saturating_sub(self.epoch).min(NEVER as u64) as Time
    }

    /// The master clock of a time.
    pub(crate) fn clock_of(&self, time: Time) -> u64 {
        self.epoch + time as u64
    }

    /// Moves the epoch up to about now, so that no time gets too large. Only between two steps.
    pub(crate) fn move_epoch(&mut self) {
        let by = self.clock() & !7;
        self.epoch += by as u64;
        for time in [
            &mut self.next,
            &mut self.pause,
            &mut self.event,
            &mut self.chip_at,
            &mut self.line.start,
            &mut self.previous.start,
            &mut self.line_end,
            &mut self.nmi_at,
            &mut self.irq_at,
            &mut self.irq_since,
            &mut self.refresh_at,
            &mut self.last_refresh,
            &mut self.hdma_at,
            &mut self.pads_at,
        ] {
            if *time != NEVER {
                *time = time.saturating_sub(by);
            }
        }
        self.last_pads = self.last_pads.map(|last| last.saturating_sub(by));
    }

    /// Lets time pass.
    #[inline]
    pub(crate) fn pass(&mut self, clocks: Time) {
        self.left -= clocks;
    }

    /// Begins a cycle of the main processor, and takes its clocks.
    #[inline(always)]
    fn begin(&mut self, clocks: u32) {
        if self.left <= 0 {
            self.due(clocks);
        }
        self.left -= clocks as i32;
        self.cycles = self.cycles.wrapping_add(1);
    }

    /// Does all that is due before a cycle of so many clocks.
    #[cold]
    #[inline(never)]
    fn due(&mut self, clocks: u32) {
        self.pause_dma();
        if self.left <= 0 {
            self.dma_due(clocks);
        }
    }

    /// Apart from the rest, as it comes seldom, and what it needs on the stack would take time in each event.
    #[inline(never)]
    fn dma_due(&mut self, clocks: u32) {
        if self.dma.started != 0 {
            if self.dma.delay != 0 {
                self.dma.delay -= 1;
            } else {
                self.run_dma(clocks as Time);
                // What came up at its end.
                self.pause_dma();
            }
        }
        self.arm();
    }

    /// Does what is due, but for DMA. It also comes in the middle of one.
    pub(crate) fn pause_dma(&mut self) {
        while self.clock() >= self.pause {
            self.sync();
            if self.clock() >= self.refresh_at {
                self.last_refresh = self.refresh_at;
                self.refresh_at = NEVER;
                self.pass(REFRESH_CLOCKS);
                self.arm();
            } else if self.clock() >= self.hdma_at {
                self.hdma_due();
            }
        }
    }

    #[inline(never)]
    fn hdma_due(&mut self) {
        let is_setup = self.hdma_at == self.line.start + at::HDMA_SETUP;
        self.hdma_at = if is_setup { self.line.start + at::HDMA } else { NEVER };
        if is_setup {
            self.set_up_hdma();
        } else {
            self.run_hdma();
        }
        self.arm();
    }

    /// Brings all events up to now, in their order.
    #[inline]
    pub(crate) fn sync(&mut self) {
        // The next event is not before `next`.
        while self.left <= 0 && self.clock() >= self.event {
            self.run_event();
        }
    }

    #[cold]
    fn run_event(&mut self) {
        let now = self.event;
        if now == self.line_end {
            self.start_line();
        } else if now == self.nmi_at {
            self.nmi_at = NEVER;
            self.nmi_flag = true;
            self.update_nmi();
        } else if now == self.irq_at {
            self.irq_flag = true;
            self.irq_since = now;
            self.find_irq(now + 1);
        } else if now == self.chip_at {
            // This looks at all times again too.
            return self.turn_chip();
        } else if self.pads_busy {
            self.pads_busy = false;
            self.pads_at = NEVER;
            self.joypads = self.pads.finish_automatic();
        } else {
            self.last_pads = Some(now);
            self.pads_at = NEVER;
            if self.enabled & 0x01 != 0 {
                self.pads_busy = true;
                self.pads_at = now + PADS_CLOCKS;
                self.pads.start_automatic();
            }
        }
        self.arm();
    }

    fn start_line(&mut self) {
        let start = self.line_end;
        let was_vblank = self.vblank;
        let number = match self.line.number + 1 {
            number if number < self.ppu.frame_lines() => number,
            _ => 0,
        };
        if number == 0 {
            self.ppu.start_frame();
            self.log.start_frame();
        }
        self.vblank = number != 0 && (was_vblank || number >= self.ppu.vblank_line());
        let clocks = Time::from(self.ppu.line_clocks(number));
        self.line_end = start + clocks;
        self.sound.publish(self.master_clock());
        self.previous = self.line;
        let skips_153 = number + 1 == self.ppu.frame_lines() || clocks < 1364;
        self.line = Line { number, start, skips_153 };

        if self.vblank && !was_vblank {
            self.frames += 1;
            self.log.end_picture();
            self.nmi_at = start + at::NMI;
            self.pads_at = match self.last_pads {
                None => start + at::FIRST_PADS,
                // The first multiple of 256 clocks after the last one that is late enough.
                Some(last) => {
                    let since = (start + at::PADS - last).max(0) as u32;
                    last + since.next_multiple_of(PADS_GRID as u32) as Time
                }
            };
        }
        if number == 0 {
            self.nmi_flag = false;
            self.update_nmi();
        }
        self.hdma_at = match number {
            0 => start + at::HDMA_SETUP,
            _ if self.vblank => NEVER,
            _ => start + at::HDMA,
        };
        // The nearest multiple of 8 clocks after the last one.
        let steps = (start + at::REFRESH - self.last_refresh + 4) / 8;
        self.refresh_at = self.last_refresh + steps * 8;
        if !self.exact {
            // At the start of the line instead, so that the processor stops once less in each line.
            self.last_refresh = self.refresh_at;
            self.refresh_at = NEVER;
            self.pass(REFRESH_CLOCKS);
        }
        self.find_irq(start);
    }

    /// Brings all parts up to now. Nothing that follows depends on it. At the end of a frame, it
    /// finishes what a front end uses: the picture, the sound and the memory that is kept, which a
    /// chip can change.
    pub(crate) fn catch_up(&mut self) {
        self.sync();
        self.ppu.catch_up(self.beam());
        self.log.catch_up(self.beam());
        self.sound.publish(self.master_clock());
        self.run_chip();
    }

    /// Brings the chip up to now.
    fn run_chip(&mut self) {
        let clock = self.master_clock();
        if let Some(chip) = &mut self.chip {
            let (rom, ram) = self.cartridge.memories();
            chip.run_to(clock, rom, ram);
            self.look_at_chip();
        }
    }

    /// Runs the chip when something of it could be due.
    fn turn_chip(&mut self) {
        if self.exact {
            return self.run_chip();
        }
        let clock = self.master_clock();
        if let Some(chip) = &mut self.chip {
            let (rom, ram) = self.cartridge.memories();
            chip.turn(clock, rom, ram);
            self.look_at_chip();
        }
    }

    /// When something is next due, but for the memory's refresh and the chip.
    fn next_without_chip(&self) -> Time {
        let hdma = if self.dma.hdma == 0 { NEVER } else { self.hdma_at };
        self.line_end.min(self.nmi_at).min(self.irq_at).min(self.pads_at).min(hdma)
    }

    /// The first time at which a block that DMA moves has to end. The chip's interrupt can wait for that.
    pub(crate) fn block_end(&self) -> Time {
        if self.chip.is_none() || self.exact {
            return self.next_pause();
        }
        self.next_without_chip().min(self.refresh_at)
    }

    /// Reads a block of the memory that the SA-1 shares, as it is at its start. False if it is not there.
    pub(crate) fn read_shared(&mut self, address: u32, bytes: &mut [u8]) -> bool {
        let clock = self.master_clock();
        let Some(chip) = self.chip.as_mut().filter(|_| !self.exact) else { return false };
        let (rom, ram) = self.cartridge.memories();
        let is_read = chip.read_block(address, clock, rom, ram, bytes);
        if is_read {
            self.look_at_chip();
        }
        is_read
    }

    /// Main memory from an address on, or the RAM that a GSU shares and leaves alone now, for a block that DMA writes.
    pub(crate) fn block_mut(&mut self, address: u32, count: usize) -> Option<&mut [u8]> {
        let entry = self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        if entry & KIND_MASK == KIND_MAIN {
            let start = ((entry & START_MASK) | (address & OFFSET)) as usize;
            return self.main.get_mut(start..start + count);
        }
        let clock = self.master_clock();
        let (rom, ram) = self.cartridge.memories();
        self.chip.as_mut()?.turn(clock, rom, ram);
        self.look_at_chip();
        let (_, ram) = self.cartridge.memories();
        self.chip.as_ref()?.block_mut(address, ram, count)
    }

    /// Writes bytes through main memory's port, up to its end.
    pub(crate) fn write_main(&mut self, bytes: &[u8]) {
        let start = self.main_address as usize;
        if let Some(to) = self.main.get_mut(start..start + bytes.len()) {
            to.copy_from_slice(bytes);
        }
        self.main_address = (self.main_address + bytes.len() as u32) % MAIN_MEMORY as u32;
    }

    pub(crate) fn is_exact(&self) -> bool {
        self.exact
    }

    /// Runs the chip ahead while the main processor waits for these bytes, up to where something else is
    /// due, or a little later. Gives the time up to which they stay the same.
    fn run_chip_ahead(&mut self, watched: &Watched) -> Time {
        let mut clock = self.clock_of(self.next_without_chip());
        if !self.exact {
            clock = clock.max(self.master_clock() + POLL_AHEAD);
        }
        let Some(chip) = &mut self.chip else { return 0 };
        let (rom, ram) = self.cartridge.memories();
        let until = chip.run_ahead(watched, clock, rom, ram);
        self.look_at_chip();
        self.time_of(until)
    }

    /// Something outside of the console changes the cartridge's RAM.
    pub(crate) fn forget_ram(&mut self) {
        self.run_chip();
        if let Some(chip) = &mut self.chip {
            chip.forget();
        }
        self.look_at_chip();
    }

    /// Takes the chip's interrupt, when it can next change, and what the chip leaves to the main
    /// processor. The time is never now, so that time goes on.
    fn look_at_chip(&mut self) {
        if let Some(chip) = &self.chip {
            self.chip_irq = chip.irq();
            // While its program runs, its interrupt could always be next. A little late is soon enough.
            let soonest = self.clock() + if self.exact { 1 } else { CHIP_TURN };
            self.chip_at =
                chip.next_event().map_or(NEVER, |clock| self.time_of(clock).max(soonest));
            let left = chip.left();
            let before = core::mem::replace(&mut self.chip_left, left);
            if !left.rom {
                self.code_page = NO_PAGE;
            }
            if left.banks != before.banks {
                self.change_banks();
            }
        }
        self.arm();
    }

    /// The ROM is somewhere else. Some games do this often, and then use only a few of these pages.
    #[cold]
    fn change_banks(&mut self) {
        self.code_page = NO_PAGE;
        for slot in self.pages.iter_mut() {
            if *slot & KIND_MASK == KIND_CHIP_ROM {
                *slot = KIND_CHIP_NEW | (*slot & SPEED_MASK);
            }
        }
    }

    /// Reads a page for the first time since then.
    #[cold]
    #[inline(never)]
    fn read_new_page(&mut self, address: u32) -> u8 {
        if let Some(chip) = &self.chip {
            let page = (address >> PAGE_BITS) as usize & (PAGES - 1);
            let encoded = Place::of_chip(chip, &self.cartridge, address & !OFFSET)
                .encode(self.cartridge.rom_size());
            self.code_page = NO_PAGE;
            self.pages[page] = encoded | (self.pages[page] & SPEED_MASK);
        }
        self.read_chip(address)
    }

    #[inline(never)]
    fn read_chip(&mut self, address: u32) -> u8 {
        // The other processor's message, or the CX4's state, which programs wait for.
        self.has_read_port |= matches!(address & 0xFFFF, 0x2300 | 0x7F5E);
        let clock = self.master_clock();
        let Some(chip) = &mut self.chip else { return self.open_bus };
        let (rom, ram) = self.cartridge.memories();
        if !self.exact && let Some(sa1) = chip.ready(clock) {
            return sa1.peek(address, rom, ram).unwrap_or(self.open_bus);
        }
        let plain = chip.waits(clock) || chip.is_plain(address);
        let value = chip.read(address, clock, rom, ram, self.exact).unwrap_or(self.open_bus);
        if !plain {
            self.look_at_chip();
        }
        value
    }

    fn write_chip(&mut self, address: u32, value: u8) {
        let clock = self.master_clock();
        if let Some(chip) = &mut self.chip {
            let (rom, ram) = self.cartridge.memories();
            if !self.exact && chip.write_unseen(address, value.into(), false, clock, rom, ram) {
                return;
            }
            let plain = chip.is_plain(address);
            chip.write(address, value, clock, rom, ram, self.exact);
            if !plain {
                self.look_at_chip();
            }
        }
    }

    pub(crate) fn beam(&self) -> Beam {
        Beam::new(self.line.number, (self.clock() - self.line.start) as u16)
    }

    // Interrupts.

    /// An NMI comes when both the flag and its switch are on, and they were not before.
    fn update_nmi(&mut self) {
        let line = self.nmi_flag && self.enabled & 0x80 != 0;
        self.nmi_latch |= line && !self.nmi_line;
        self.nmi_line = line;
    }

    /// When a line has its IRQ, if it has one.
    fn irq_in(&self, line: Line, before: Line) -> Option<Time> {
        let (by_h, by_v) = (self.enabled & 0x10 != 0, self.enabled & 0x20 != 0);
        let h = if by_h { self.h_time } else { 0 };
        if !(by_h || by_v) || h > 339 || by_v && self.v_time != line.number {
            return None;
        }
        if h == 153 && line.skips_153 {
            return None;
        }
        Some(match h {
            0 if line.start == before.start => line.start + 10,
            0 => before.start + 1374,
            _ => line.start + 14 + 4 * Time::from(h),
        })
    }

    /// Finds the next IRQ at or after a time. The end of a line's IRQs can be in the next line, so the line
    /// before counts too. It is found again for each new line.
    fn find_irq(&mut self, from: Time) {
        // Which line was before the last one does not matter: its first dot is over.
        let last = match self.h_time {
            0 => None,
            _ if self.enabled & 0x10 == 0 => None,
            _ => self.irq_in(self.previous, self.previous),
        };
        let this = self.irq_in(self.line, self.previous);
        let next = [last, this].into_iter().flatten().filter(|&time| time >= from).min();
        self.irq_at = next.unwrap_or(NEVER);
    }

    fn write_enabled(&mut self, value: u8) {
        self.enabled = value;
        if value & 0x30 == 0 {
            self.irq_flag = false;
        }
        self.update_nmi();
        self.change_irq();
    }

    /// After a change of the IRQ's settings. One at this very clock still comes.
    fn change_irq(&mut self) {
        self.find_irq(self.clock());
        self.arm();
    }

    // Memory.

    /// Reads a byte of the program that is not in the page of the last one, or before which something is due.
    #[inline(never)]
    fn fetch_elsewhere(&mut self, address: u32) -> u8 {
        let value = crate::cpu::Bus::read(self, address);
        // After what was due, which can change the pages.
        let page = address >> PAGE_BITS;
        let entry = self.pages[page as usize & (PAGES - 1)];
        let kind = entry & KIND_MASK;
        if kind == KIND_ROM || kind == KIND_CHIP_ROM && self.chip_left.rom {
            self.code_page = page;
            self.code_start = (entry & START_MASK).wrapping_sub(page << PAGE_BITS);
            self.code_clocks = clocks_from(entry, address) as i32;
        }
        value
    }

    /// Reads a byte, without its time.
    #[inline(always)]
    pub(crate) fn load(&mut self, address: u32) -> u8 {
        let entry = self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        self.load_entry(entry, address)
    }

    #[inline(always)]
    fn load_entry(&mut self, entry: u32, address: u32) -> u8 {
        let offset = address & OFFSET;
        match entry & KIND_MASK {
            KIND_MAIN => self.main[((entry & START_MASK) | offset) as usize & (MAIN_MEMORY - 1)],
            KIND_ROM => self.cartridge.rom_byte((entry & START_MASK) | offset),
            KIND_CHIP_ROM if self.chip_left.rom => {
                self.cartridge.rom_byte((entry & START_MASK) | offset)
            }
            _ => self.load_other(entry, address),
        }
    }

    /// Reads a byte that is not in main memory or the ROM.
    #[inline(never)]
    pub(super) fn load_other(&mut self, entry: u32, address: u32) -> u8 {
        match entry & KIND_MASK {
            KIND_RAM => self.cartridge.ram((entry & START_MASK) | (address & OFFSET)),
            KIND_REGISTERS => self.read_register(address as u16),
            KIND_CHIP | KIND_CHIP_ROM => self.read_chip(address),
            KIND_CHIP_NEW => self.read_new_page(address),
            KIND_ROM_PARTIAL => self
                .cartridge
                .rom((entry & START_MASK) | (address & OFFSET))
                .unwrap_or(self.open_bus),
            _ => self.open_bus,
        }
    }

    /// Writes a byte, without its time.
    #[inline(always)]
    pub(crate) fn store(&mut self, address: u32, value: u8) {
        let entry = self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        self.store_entry(entry, address, value);
    }

    #[inline(always)]
    fn store_entry(&mut self, entry: u32, address: u32, value: u8) {
        let offset = address & OFFSET;
        if entry & KIND_MASK == KIND_MAIN {
            self.main[((entry & START_MASK) | offset) as usize & (MAIN_MEMORY - 1)] = value;
        } else {
            self.store_other(entry, address, value);
        }
    }

    /// Writes a byte that is not in main memory.
    #[inline(never)]
    pub(super) fn store_other(&mut self, entry: u32, address: u32, value: u8) {
        match entry & KIND_MASK {
            KIND_RAM => self.cartridge.set_ram((entry & START_MASK) | (address & OFFSET), value),
            KIND_REGISTERS => self.write_register(address as u16, value),
            KIND_CHIP | KIND_CHIP_ROM | KIND_CHIP_NEW => {
                self.write_chip(address, value);
            }
            _ => {}
        }
    }

    #[inline(always)]
    fn clocks(&self, address: u32) -> u32 {
        clocks_from(self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)], address)
    }

    #[inline(never)]
    fn read_register(&mut self, address: u16) -> u8 {
        self.sync();
        let open = self.open_bus;
        match address {
            0x2100..=0x21FF => self.read_b(address as u8),
            0x4016 => open & 0xFC | self.pads.read(0),
            // Three bits are always set.
            0x4017 => open & 0xE0 | 0x1C | self.pads.read(1),
            0x4210 => {
                let flag = u8::from(self.nmi_flag) << 7;
                self.nmi_flag = false;
                self.update_nmi();
                flag | open & 0x70 | CPU_VERSION
            }
            0x4211 => {
                // **It only shows the console's own timer.** "Timing" says that it also shows the
                // cartridge's line, but games show that it does not. The Super FX in Stunt Race FX
                // still asks for its interrupt then. If that is shown, the game stops early, and so
                // does Wild Trax. Otherwise, all three releases go on. Of 80 files with a Super FX
                // or an SA-1, no other one gave another number of pictures.
                let flag = u8::from(self.irq_flag) << 7;
                if self.clock() >= self.irq_since + TIMEUP_HELD {
                    self.irq_flag = false;
                }
                flag | open & 0x7F
            }
            0x4212 => {
                let clock = self.clock() - self.line.start;
                let h_blank = !(at::H_BLANK_END..at::H_BLANK).contains(&clock);
                u8::from(self.vblank) << 7
                    | u8::from(h_blank) << 6
                    | open & 0x3E
                    | u8::from(self.pads_busy)
            }
            // No device pulls the two lines low.
            0x4213 => self.io,
            0x4214..=0x4217 => self.math.read(address, self.cycles),
            0x4218..=0x421B => {
                let pad = self.joypads[usize::from(address >> 1 & 1)].to_le_bytes();
                pad[usize::from(address & 1)]
            }
            0x421C..=0x421F => 0,
            0x4300..=0x437F => self.dma.read(address).unwrap_or(open),
            _ if self.has_chip_register(address) => self.read_chip(address.into()),
            _ => open,
        }
    }

    #[inline(never)]
    fn write_register(&mut self, address: u16, value: u8) {
        self.sync();
        match address {
            0x2100..=0x21FF => self.write_b(address as u8, value),
            0x4016 => self.pads.write_strobe(value & 1 != 0),
            0x4200 => self.write_enabled(value),
            0x4201 => {
                self.io = value;
                // It latches the counters one dot later than a read of $2137 would.
                let last = (self.line_end - self.line.start - 1) as u16;
                let beam = self.beam();
                let at = Beam::new(beam.line, (beam.clock + 4).min(last));
                self.ppu.set_latch_pin(value & 0x80 != 0, at);
            }
            0x4202..=0x4206 => self.math.write(address, value, self.cycles),
            0x4207..=0x420A => {
                let time = if address < 0x4209 { &mut self.h_time } else { &mut self.v_time };
                *time = match address & 1 {
                    1 => *time & 0x100 | u16::from(value),
                    _ => *time & 0x0FF | u16::from(value & 1) << 8,
                };
                self.change_irq();
            }
            0x420B => {
                self.dma.start(value);
                self.arm();
            }
            0x420C => {
                // `$420C` is always a 6-clock CPU cycle, so `hdma_at` would have fired before this
                // write iff this cycle started at or after `hdma_at`.
                if self.dma.hdma == 0
                    && self.hdma_at != self.line.start + at::HDMA_SETUP
                    && self.clock() >= self.hdma_at.saturating_add(6)
                {
                    self.hdma_at = NEVER;
                }
                self.dma.hdma = value;
                self.arm();
            }
            0x420D => self.set_fast_rom(value & 1 != 0),
            0x4300..=0x437F => self.dma.write(address, value),
            _ if self.has_chip_register(address) => self.write_chip(address.into(), value),
            _ => {}
        }
    }

    fn has_chip_register(&self, address: u16) -> bool {
        self.chip.as_ref().is_some_and(|chip| chip.has_register(address))
    }

    /// The HVBJOY (`$4212`) status bits at `clock`, assuming events up to `clock` are in sync.
    #[inline]
    pub(super) fn hvbjoy_bits_at(&self, clock: Time) -> u8 {
        let line_clock = clock - self.line.start;
        let h_blank = !(at::H_BLANK_END..at::H_BLANK).contains(&line_clock);
        u8::from(self.vblank) << 7 | u8::from(h_blank) << 6 | u8::from(self.pads_busy)
    }

    /// The next clock at which H-blank (bit 6 of HVBJOY) changes within the current line.
    #[inline]
    pub(super) fn hvbjoy_edge(&self) -> Time {
        let line_clock = self.clock() - self.line.start;
        if line_clock < at::H_BLANK_END {
            self.line.start + at::H_BLANK_END
        } else if line_clock < at::H_BLANK {
            self.line.start + at::H_BLANK
        } else {
            self.line_end
        }
    }

    /// Reads from the B-bus, $2100 to $21FF.
    pub(crate) fn read_b(&mut self, address: u8) -> u8 {
        self.sync();
        match address {
            0x00..=0x3F => {
                self.log.read(address, self.beam());
                // Programs latch the beam's place to wait for a line.
                self.has_read_port |= address == 0x37;
                self.ppu.read(address, self.beam(), self.open_bus)
            }
            0x40..=0x7F => {
                self.has_read_port = true;
                self.sound.read_port(address.into(), self.master_clock())
            }
            0x80 => {
                let value = self.main[self.main_address as usize % MAIN_MEMORY];
                self.move_main_address();
                value
            }
            _ => self.open_bus,
        }
    }

    /// Writes to the B-bus.
    pub(crate) fn write_b(&mut self, address: u8, value: u8) {
        self.sync();
        let byte = u32::from(value);
        match address {
            0x00..=0x3F => {
                self.log.write(address, value, self.beam());
                self.ppu.write(address, value, self.beam());
            }
            0x40..=0x7F => {
                self.sent[usize::from(address) & 3] = value;
                self.sound.write_port(address.into(), value, self.master_clock());
            }
            0x80 => {
                self.main[self.main_address as usize % MAIN_MEMORY] = value;
                self.move_main_address();
            }
            0x81 => self.main_address = self.main_address & 0x1_FF00 | byte,
            0x82 => self.main_address = self.main_address & 0x1_00FF | byte << 8,
            0x83 => self.main_address = self.main_address & 0x0_FFFF | (byte & 1) << 16,
            _ => {}
        }
    }

    fn move_main_address(&mut self) {
        self.main_address = (self.main_address + 1) % MAIN_MEMORY as u32;
    }

    /// The main memory, for tests and tools.
    pub(crate) fn main_memory(&self) -> &[u8] {
        &*self.main
    }

    #[cfg(test)]
    fn places_vec(&self) -> Vec<Place> {
        self.pages.iter().map(|&entry| Place::decode(entry)).collect()
    }

    #[cfg(test)]
    fn place_at(&self, page: usize) -> Place {
        Place::decode(self.pages[page])
    }
}

impl crate::cpu::Bus for Bus {
    #[inline(never)]
    fn read(&mut self, address: u32) -> u8 {
        let entry = self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        self.begin(clocks_from(entry, address));
        self.open_bus = self.load_entry(entry, address);
        self.open_bus
    }

    #[inline(always)]
    fn fetch(&mut self, address: u32) -> u8 {
        if address >> PAGE_BITS == self.code_page && self.left > 0 {
            self.left -= self.code_clocks;
            self.cycles = self.cycles.wrapping_add(1);
            self.open_bus = self.cartridge.rom_byte(address.wrapping_add(self.code_start));
            return self.open_bus;
        }
        self.fetch_elsewhere(address)
    }

    /// When nothing is due before the second cycle, nothing can change its byte or be seen in between.
    #[inline(never)]
    fn read_program(&mut self, low: u32, high: u32) -> u16 {
        let offset = low & OFFSET;
        if low >> PAGE_BITS == self.code_page && offset != OFFSET && self.left > self.code_clocks {
            let word = self.cartridge.rom_word_fast(low.wrapping_add(self.code_start));
            self.left -= self.code_clocks * 2;
            self.cycles = self.cycles.wrapping_add(2);
            self.open_bus = word[1];
            return u16::from_le_bytes(word);
        }
        self.read_two(low, high)
    }

    #[inline(never)]
    fn read_two(&mut self, low: u32, high: u32) -> u16 {
        let offset = low & OFFSET;
        let entry = self.pages[(low >> PAGE_BITS) as usize & (PAGES - 1)];
        let clocks = clocks_from(entry, low);
        // Both are in the same page, as a bank ends where a page does.
        if offset != OFFSET && self.left > clocks as i32 {
            let word = match entry & KIND_MASK {
                KIND_MAIN => {
                    let at = ((entry & START_MASK) | offset) as usize;
                    Some([self.main[at], self.main[at + 1]])
                }
                KIND_ROM => Some(self.cartridge.rom_word_fast((entry & START_MASK) | offset)),
                // Only a write or an event could change this, and there is none.
                KIND_CHIP_ROM if self.chip_left.rom => {
                    Some(self.cartridge.rom_word_fast((entry & START_MASK) | offset))
                }
                KIND_ROM_PARTIAL => self.cartridge.rom_word((entry & START_MASK) | offset),
                _ => None,
            };
            if let Some(word) = word {
                self.left -= (clocks * 2) as i32;
                self.cycles = self.cycles.wrapping_add(2);
                self.open_bus = word[1];
                return u16::from_le_bytes(word);
            }
        }
        u16::from_le_bytes([self.read(low), self.read(high)])
    }

    #[inline(never)]
    fn read_two_undisturbed(&mut self, low: u32, _high: u32) -> Option<u16> {
        let offset = low & OFFSET;
        let entry = self.pages[(low >> PAGE_BITS) as usize & (PAGES - 1)];
        let clocks = clocks_from(entry, low) as i32 * 2;
        if offset == OFFSET || self.left <= clocks {
            return None;
        }
        let at = (entry & START_MASK) | offset;
        let word = match entry & KIND_MASK {
            KIND_MAIN => [self.main[at as usize], self.main[at as usize + 1]],
            KIND_ROM => self.cartridge.rom_word_fast(at),
            KIND_CHIP_ROM if self.chip_left.rom => self.cartridge.rom_word_fast(at),
            _ => return None,
        };
        self.left -= clocks;
        self.cycles = self.cycles.wrapping_add(2);
        self.open_bus = word[1];
        Some(u16::from_le_bytes(word))
    }

    #[inline(never)]
    fn write_two_undisturbed(&mut self, low: u32, _high: u32, value: u16, last: u8) -> bool {
        let offset = low & OFFSET;
        let entry = self.pages[(low >> PAGE_BITS) as usize & (PAGES - 1)];
        let clocks = clocks_from(entry, low) as i32 * 2;
        if entry & KIND_MASK != KIND_MAIN || offset == OFFSET || self.left <= clocks {
            return false;
        }
        let at = ((entry & START_MASK) | offset) as usize;
        [self.main[at], self.main[at + 1]] = value.to_le_bytes();
        self.left -= clocks;
        self.cycles = self.cycles.wrapping_add(2);
        self.open_bus = last;
        true
    }

    fn read_vector(&mut self, address: u32) -> u8 {
        let entry = self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        self.begin(clocks_from(entry, address));
        let clock = self.master_clock();
        let replaced = self.chip.as_mut().and_then(|chip| {
            let (rom, ram) = self.cartridge.memories();
            chip.vector(address, clock, rom, ram)
        });
        self.look_at_chip();
        self.open_bus = replaced.unwrap_or_else(|| self.load(address));
        self.open_bus
    }

    #[inline(never)]
    fn write(&mut self, address: u32, value: u8) {
        let entry = self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        self.begin(clocks_from(entry, address));
        self.open_bus = value;
        self.store_entry(entry, address, value);
    }

    #[inline(always)]
    fn idle(&mut self) {
        self.begin(6);
    }

    #[inline(always)]
    fn interrupts(&mut self) -> Interrupts {
        self.sync();
        Interrupts { nmi: self.nmi_latch, irq: self.irq_flag || self.chip_irq }
    }

    fn acknowledge_nmi(&mut self) {
        self.nmi_latch = false;
    }
}

#[cfg(test)]
mod tests;
