/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The GSU, known as Super FX: a processor that draws polygons and turned pictures into the cartridge's RAM.
//! Star Fox, Yoshi's Island and Doom have one.
//!
//! All is from fullsnes (<https://problemkaputt.de/fullsnes.htm>), "SNES Cart GSU-n". These are guesses, as it does
//! not say them, or not exactly:
//!
//! - **How long memory takes:** a byte takes 3 of its cycles with the slow clock and 5 with the fast one, whatever
//!   it is for. The write of a word or of 8 pixels goes on while the program does, unless that needs memory too.
//! - **A line of the code's cache is loaded at once,** when the first byte of it is needed.
//! - The byte at R14 is also read again when the main processor starts a program.
//! - RPIX makes S 0.
//!
//! # When it runs
//!
//! While the chip uses the ROM or the RAM, the main processor sees neither, and it only can ask whether the program
//! still runs. So the chip runs ahead of it, a [`SLICE`] at a time, and shows the end of its program when the main
//! processor is there. If the main processor takes the memory away for a while, all that is still to come is later by
//! that time.

#[cfg(feature = "jit")]
mod jit;
#[cfg(feature = "jit")]
mod program;
mod run;

/// How far the chip runs ahead, in master clocks.
const SLICE: u64 = 20_000;

/// How much later the chip is for each block of its program that is translated, in master clocks. That takes about as
/// long, so a scene with much new code is spread over some frames, and does not hold up one of them.
#[cfg(feature = "jit")]
const BLOCK_DELAY: u64 = 10_000;

/// $303A: who has the memory.
const HAS_RAM: u8 = 0x08;
const HAS_ROM: u8 = 0x10;

/// Bits of the status register.
mod status {
    pub(super) const ZERO: u16 = 0x0002;
    pub(super) const CARRY: u16 = 0x0004;
    pub(super) const SIGN: u16 = 0x0008;
    pub(super) const OVERFLOW: u16 = 0x0010;
    pub(super) const GOES: u16 = 0x0020;
    pub(super) const ALT_1: u16 = 0x0100;
    pub(super) const ALT_2: u16 = 0x0200;
    pub(super) const WITH: u16 = 0x1000;
    pub(super) const IRQ: u16 = 0x8000;
}

/// The chip, without the cartridge's memory.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gsu {
    core: run::Core,
    translated: run::Translated,
    /// The low byte of a register, until the high one is written.
    latch: u8,
    /// $3037.
    config: u8,
    /// $303B: 1 is the first chip, and 4 the last one.
    version: u8,
    /// Its program runs, as the main processor sees it.
    runs: bool,
    /// It has stopped, and the main processor was not told by an interrupt or by asking.
    irq: bool,
    /// Up to where the chip was run (master clock). If it has stopped, it was then.
    until: u64,
    stopped: bool,
    /// The memory that the program needs, as bits of $303A.
    needs: u8,
    /// Since when it waits for it.
    paused: Option<u64>,
}

impl Gsu {
    pub(crate) fn new(rom_size: usize) -> Self {
        Self {
            core: run::Core::new(),
            translated: run::Translated::default(),
            latch: 0,
            config: 0,
            // The largest games have the last chip. Only its version says so to a game.
            version: if rom_size > 0x10_0000 { 4 } else { 1 },
            runs: false,
            irq: false,
            until: 0,
            stopped: true,
            needs: 0,
            paused: None,
        }
    }

    /// Translates programs from now on, into the memory that `code` makes for a number of bytes.
    #[cfg(feature = "jit")]
    pub(crate) fn translate(&mut self, code: impl FnOnce(usize) -> Option<alloc::boxed::Box<dyn kameno_gba::jit::code::CodeMemory>>) {
        if let Some(code) = code(jit::CODE_BYTES) {
            self.translated.set(jit::Jit::new(code));
        }
    }

    /// Whether an address of the main processor is the chip's.
    pub(crate) const fn answers(address: u32) -> bool {
        match address >> 16 & 0x7F {
            0x00..=0x3F => address & 0xFFFF >= 0x6000,
            0x7E | 0x7F => address >> 23 != 0,
            _ => true,
        }
    }

    pub(crate) const fn has_register(address: u16) -> bool {
        matches!(address, 0x3000..0x3500)
    }

    /// Where an address is in the ROM, if it is there.
    pub(crate) fn rom_address(address: u32, size: usize) -> Option<usize> {
        let (bank, low) = (address >> 16 & 0x7F, address & 0xFFFF);
        let at = match bank {
            0x00..=0x3F if low >= 0x8000 => bank << 15 | low & 0x7FFF,
            0x40..=0x5F => (bank & 0x1F) << 16 | low,
            _ => return None,
        };
        Some(at as usize % size.max(1))
    }

    /// Where an address is in the RAM, before repeats, if it is there.
    fn ram_address(address: u32) -> Option<usize> {
        let (bank, low) = (address >> 16 & 0x7F, address & 0xFFFF);
        match bank {
            0x00..=0x3F if matches!(low, 0x6000..0x8000) => Some(low as usize & 0x1FFF),
            // Not the console's own memory.
            0x60.. if Self::answers(address) => Some(((bank & 1) << 16 | low) as usize),
            _ => None,
        }
    }

    /// Whether the main processor has a memory now.
    fn leaves(&self, memory: u8) -> bool {
        !self.runs || self.core.mode & memory == 0
    }

    pub(crate) fn leaves_rom(&self) -> bool {
        self.leaves(HAS_ROM)
    }

    /// Whether what the main processor reads stays the same up to the next event.
    pub(crate) fn waits(&self, clock: u64) -> bool {
        self.runs && self.paused.is_none() && clock < self.until
    }

    pub(crate) fn waits_until(&self) -> u64 {
        if self.runs && self.paused.is_none() { self.until.saturating_sub(1) } else { 0 }
    }

    pub(crate) fn irq(&self) -> bool {
        self.irq && self.config & 0x80 == 0
    }

    pub(crate) fn next_event(&self) -> Option<u64> {
        (self.runs && self.paused.is_none()).then_some(self.until)
    }

    /// Runs it past a time, and shows what happened before it.
    #[inline(never)]
    pub(crate) fn turn(&mut self, clock: u64, rom: &[u8], ram: &mut [u8]) {
        if !self.runs || self.paused.is_some() {
            return;
        }
        while !self.stopped && self.until <= clock {
            let mut memory = run::Memory { rom, ram, byte: self.core.byte() };
            let multiplies_fast = self.config & 0x20 != 0;
            let (spent, stopped) = self.core.run(&mut self.translated, &mut memory, SLICE as u32, multiplies_fast);
            self.until += u64::from(spent);
            #[cfg(feature = "jit")]
            if let Some(jit) = self.translated.get() {
                self.until += u64::from(jit.take_made()) * BLOCK_DELAY;
            }
            self.stopped = stopped;
        }
        if self.stopped && self.until <= clock {
            self.runs = false;
            self.irq = true;
            self.core.status = self.core.status & !status::GOES | status::IRQ;
        }
    }

    fn start(&mut self, clock: u64, rom: &[u8], ram: &mut [u8]) {
        self.runs = true;
        self.stopped = false;
        self.until = clock;
        self.core.status |= status::GOES;
        self.core.begin(rom, ram);
        let code = if self.core.bank >= 0x60 { HAS_RAM } else { HAS_ROM };
        self.needs = self.core.mode & (HAS_RAM | HAS_ROM) | code;
        self.paused = None;
        self.look_at_memory(clock);
    }

    /// Stops or goes on, as the memory is taken away or given back.
    fn look_at_memory(&mut self, clock: u64) {
        let has = self.core.mode & self.needs == self.needs;
        match self.paused {
            None if self.runs && !has => self.paused = Some(clock),
            Some(since) if has => {
                self.until += clock.saturating_sub(since);
                self.paused = None;
            }
            _ => {}
        }
    }

    #[inline(never)]
    pub(crate) fn read(&mut self, address: u32, clock: u64, rom: &[u8], ram: &mut [u8]) -> Option<u8> {
        self.turn(clock, rom, ram);
        if let Some(at) = Self::rom_address(address, rom.len()) {
            if self.leaves_rom() {
                return rom.get(at).copied();
            }
            // What the chip shows instead, for the vectors.
            return Some(match address & 0xF {
                0x4 => 0x04,
                0xA => 0x08,
                0xE => 0x0C,
                at => (at & 1) as u8,
            });
        }
        if let Some(at) = Self::ram_address(address) {
            return if self.leaves(HAS_RAM) && !ram.is_empty() { ram.get(at % ram.len()).copied() } else { None };
        }
        let low = address as u16;
        if matches!(low, 0x3100..0x3300) {
            return Some(self.core.cache[usize::from(low - 0x3100 + self.core.cache_base) & 0x1FF]);
        }
        match low & 0x3F {
            at @ 0x00..=0x1F => Some(self.core.r[usize::from(at >> 1)].to_le_bytes()[usize::from(at & 1)]),
            0x30 => Some(self.core.shown_status() as u8),
            0x31 => {
                let high = (self.core.shown_status() >> 8) as u8;
                self.irq = false;
                self.core.status &= !status::IRQ;
                Some(high)
            }
            0x34 => Some(self.core.bank),
            0x36 => Some(self.core.rom_bank),
            0x3B => Some(self.version),
            0x3C => Some(self.core.ram_bank),
            0x3E => Some(self.core.cache_base as u8),
            0x3F => Some((self.core.cache_base >> 8) as u8),
            _ => Some(0),
        }
    }

    /// Reads a block of the RAM, as DMA does. False if it is not there.
    pub(crate) fn read_block(&mut self, address: u32, clock: u64, rom: &[u8], ram: &mut [u8], bytes: &mut [u8]) -> bool {
        self.turn(clock, rom, ram);
        let Some(at) = Self::ram_address(address).filter(|_| self.leaves(HAS_RAM) && !ram.is_empty()) else { return false };
        let at = at % ram.len();
        match ram.get(at..at + bytes.len()) {
            Some(from) => {
                bytes.copy_from_slice(from);
                true
            }
            None => false,
        }
    }

    /// The RAM from an address on, if it is there and the main processor has it.
    pub(crate) fn block_mut<'a>(&self, address: u32, ram: &'a mut [u8], count: usize) -> Option<&'a mut [u8]> {
        let at = Self::ram_address(address).filter(|_| self.leaves(HAS_RAM) && !ram.is_empty())? % ram.len();
        ram.get_mut(at..at + count)
    }

    #[inline(never)]
    pub(crate) fn write(&mut self, address: u32, value: u8, clock: u64, rom: &[u8], ram: &mut [u8]) {
        self.turn(clock, rom, ram);
        if Self::answers(address) {
            if let Some(at) = Self::ram_address(address)
                && self.leaves(HAS_RAM)
                && !ram.is_empty()
            {
                let size = ram.len();
                ram[at % size] = value;
            }
            return;
        }
        let low = address as u16;
        if matches!(low, 0x3100..0x3300) {
            self.core.write_cache(low - 0x3100, value);
            return;
        }
        match low & 0x3F {
            at @ 0x00..=0x1F if at & 1 == 0 => self.latch = value,
            at @ 0x00..=0x1F => {
                self.core.r[usize::from(at >> 1)] = u16::from_le_bytes([self.latch, value]);
                if at == 0x1F {
                    self.start(clock, rom, ram);
                }
            }
            0x30 => {
                const FLAGS: u16 = status::ZERO | status::CARRY | status::SIGN | status::OVERFLOW;
                self.core.set_flags(u16::from(value) & FLAGS);
                if u16::from(value) & status::GOES == 0 {
                    self.runs = false;
                    self.stopped = true;
                    self.paused = None;
                    self.core.status &= !status::GOES;
                    self.core.forget_cache(0);
                } else if !self.runs {
                    self.start(clock, rom, ram);
                }
            }
            0x34 => {
                self.core.bank = value & 0x7F;
                self.core.forget_cache(self.core.cache_base);
            }
            0x37 => self.config = value,
            0x38 => self.core.screen = value,
            0x39 => self.core.fast = value & 1 != 0,
            0x3A => {
                self.core.mode = value;
                self.look_at_memory(clock);
            }
            _ => {}
        }
        // A program that was started runs its first slice.
        self.turn(clock, rom, ram);
    }

    /// Whether reading a time later gives what is there now, for a loop that asks for the end of the program.
    pub(crate) fn is_still(&self, address: u32, clock: u64) -> bool {
        self.waits(clock) && Self::has_register(address as u16) && address & 0x3E == 0x30
    }
}

#[cfg(test)]
mod tests;
