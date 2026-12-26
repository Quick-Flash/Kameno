/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Everything but the SA-1's processor, what that processor is connected to ([`Side`]), and the
//! order of what happens.
//!
//! # Instructions are whole, and time is not
//!
//! A step of the processor can go past the time up to which the chip has to run. **Nothing that it
//! does after that time can be seen before it happens:**
//!
//! - **Its writes after that time are held ([`Held`]),** and done when the chip runs up to them,
//!   each at its own time. While DMA writes to memory by itself, all of them are held, so that they
//!   come in the right order with it. Writes to registers always are.
//! - **Its reads of memory see what there is when it starts, and what it wrote itself.** The flags
//!   and counters that only depend on time are as at the time of the read.
//!
//! So what a step does depends only on what there was when it started, and not on how far the chip
//! has to run. Running in other pieces cannot change anything.

use crate::cpu::{Bus, Cpu, Interrupts, Memory, NOWHERE, Page};

use crate::sa1::{NEVER, Watched};
use crate::sa1::bits::Bits;
use crate::sa1::dma::Dma;
use crate::sa1::map::{self, Area, Low, Map};
use crate::sa1::math::Math;
use crate::sa1::waiting::Reads;
use crate::sa1::signals::{Signals, own};
use crate::sa1::timer::Timer;
use crate::sa1::timing::{CYCLE, Costs, FIRST_WRITE, Uses};

/// The most writes of one step: BRK, COP and interrupts push four bytes.
const MOST_WRITES: usize = 4;

/// Where a write goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    IRam,
    BwRam,
    Register,
}

/// A write that is allowed, and has its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Write {
    time: u64,
    pub place: Place,
    pub at: u32,
    /// Which bits it changes.
    mask: u8,
    value: u8,
}

/// The writes that still have to happen, in their order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    /// Those after the first `count` are [`Held::NONE`], so that they compare as equal.
    writes: [Write; MOST_WRITES],
    count: usize,
}

impl Held {

    const NONE: Write = Write { time: 0, place: Place::IRam, at: 0, mask: 0, value: 0 };
    pub(crate) const EMPTY: Self = Self { writes: [Self::NONE; MOST_WRITES], count: 0 };

    #[inline(always)]
    fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn iter(&self) -> core::slice::Iter<'_, Write> {
        self.writes[..self.count].iter()
    }

    /// Takes the first one, if its time has come.
    fn take(&mut self, clock: u64) -> Option<Write> {
        let first = self.iter().next().copied().filter(|first| first.time <= clock)?;
        self.count -= 1;
        for at in 0..self.count.min(MOST_WRITES - 1) {
            self.writes[at] = self.writes[at + 1];
        }
        self.writes[self.count] = Self::NONE;
        Some(first)
    }

    /// What a byte in memory is once they are done.
    #[cold]
    #[inline(never)]
    fn change(&self, place: Place, at: u32, value: u8) -> u8 {
        let there = self.iter().filter(|write| write.place == place && write.at == at);
        there.fold(value, |value, write| value & !write.mask | write.value & write.mask)
    }
}

/// All state but the processor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Chip {
    /// The time up to which everything was done that others can see.
    pub now: u64,
    /// When the processor's next step begins. It stays behind while the processor is stopped.
    pub clock: u64,
    pub held: Held,
    pub main_uses: Uses,
    /// Follows from `main_uses` and `dma`.
    pub costs: Costs,
    pub i_ram: [u8; 0x800],
    pub map: Map,
    pub signals: Signals,
    pub timer: Timer,
    pub dma: Dma,
    pub math: Math,
    pub bits: Bits,
}
// `costs` follows from the others: `Chip::loaded`.

impl Chip {

    /// CFR's flags at a time that is not before `now`. Flags that a write still has to clear are
    /// set.
    #[inline(always)]
    fn flags_at(&self, clock: u64) -> u8 {
        let mut flags = self.signals.flags;
        if self.timer.at <= clock {
            flags |= own::TIMER;
        }
        if self.dma.end() <= clock {
            flags |= own::DMA;
        }
        flags
    }

    /// CFR's flags and CIE at the processor's time, also after held writes.
    #[inline(always)]
    fn flags_now(&self) -> (u8, u8) {
        let both = (self.flags_at(self.clock), self.signals.enabled);
        if self.held.is_empty() { both } else { self.flags_after_held(both) }
    }

    #[cold]
    #[inline(never)]
    fn flags_after_held(&self, both: (u8, u8)) -> (u8, u8) {
        self.held.iter().filter(|write| write.place == Place::Register).fold(
            both,
            |(flags, enabled), write| match write.at {
                0x220A => (flags, write.value),
                0x220B => (flags & !write.value, enabled),
                _ => (flags, enabled),
            },
        )
    }

    /// Whether the processor has an IRQ now.
    #[inline(always)]
    fn irq(&self) -> bool {
        let (flags, enabled) = self.flags_now();
        flags & enabled & own::IRQS != 0
    }

    /// The first time at which WAI can end by itself. It may have passed.
    pub(crate) fn wakes(&self) -> u64 {
        if self.signals.nmi_latch || self.irq() {
            return self.clock;
        }
        let when = |bit, time| if self.signals.enabled & bit != 0 { time } else { NEVER };
        when(own::TIMER, self.timer.at).min(when(own::DMA, self.dma.end()))
    }

    /// A time before which the SA-1's program makes no new write by itself. Held ones do not count.
    /// `waits` is until when it is known to wait.
    pub(crate) fn next_write(&self, cpu: &Cpu, waits: u64) -> u64 {
        let wakes = match cpu.next {
            _ if !self.signals.runs() => NEVER,
            crate::cpu::Next::Stopped => NEVER,
            crate::cpu::Next::Wait => self.wakes(),
            _ => waits,
        };
        wakes.max(self.clock).saturating_add(FIRST_WRITE)
    }

    /// The times of the held writes to a register, or to any register.
    pub(crate) fn held_register(&self, register: Option<u32>) -> u64 {
        let mut writes = self.held.iter().filter(|write| write.place == Place::Register);
        writes.find(|write| register.is_none_or(|it| it == write.at)).map_or(NEVER, |it| it.time)
    }

    /// The time of the first held write that the main processor could see while it waits.
    pub(crate) fn held_until(&self, watched: &Watched) -> u64 {
        self.held.iter().find(|write| watched.stops(write)).map_or(NEVER, |write| write.time)
    }

    /// Does what the hardware does by itself up to a time.
    fn advance(&mut self, clock: u64, rom: &[u8], ram: &mut [u8]) {
        self.move_bytes(clock, rom, ram);
        self.make_first_tile(clock, ram);
        if self.timer.at <= clock {
            self.signals.flags |= own::TIMER;
            self.timer.find(clock);
        }
    }

    /// Does everything up to a time, and held writes in their order with it.
    pub(crate) fn settle(&mut self, clock: u64, rom: &[u8], ram: &mut [u8]) {
        while let Some(write) = self.held.take(clock) {
            self.advance(write.time, rom, ram);
            self.perform(write, ram);
        }
        self.advance(clock, rom, ram);
    }

    /// Whether [`Chip::settle`] has to be called before a step.
    #[inline(always)]
    pub(crate) fn is_unsettled(&self) -> bool {
        !self.held.is_empty() || self.dma.writes_by_itself()
    }

    #[inline(always)]
    fn perform(&mut self, write: Write, ram: &mut [u8]) {
        let Write { time, place, at, mask, value } = write;
        let byte = match place {
            Place::IRam => &mut self.i_ram[at as usize % 0x800],
            Place::BwRam => match ram.get_mut(at as usize) {
                Some(byte) => byte,
                None => return,
            },
            Place::Register => return self.write_own(at as u16, value, time),
        };
        *byte = *byte & !mask | value & mask;
    }

    /// Writes a register that the SA-1 can write. All that came before was done.
    fn write_own(&mut self, register: u16, value: u8, clock: u64) {
        match register {
            0x2209 => self.signals.write_main_control(value),
            0x220A => self.signals.write_enabled(value),
            0x220B => self.signals.clear(value),
            0x220C..=0x220F => self.signals.write_main_vector(register, value),
            0x2210 => self.timer.write_control(value, clock),
            0x2211 => self.timer.restart(clock),
            0x2212..=0x2215 => self.timer.write_count(register, value, clock),
            0x2225 => self.map.window = value,
            0x2227 => self.map.writes_bw_ram = value,
            0x222A => self.map.writes_i_ram = value,
            0x2230..=0x2239 => self.write_dma(register, value, clock),
            0x223F => self.map.format = value,
            0x2240..=0x224F => self.write_dot(register, value),
            0x2250..=0x2254 => self.math.write(register, value, clock),
            0x2258..=0x225B => self.bits.write(register, value),
            _ => {}
        }
    }

    /// Writes a register that the main processor can write, but not $2200. All that came before
    /// was done.
    pub(crate) fn write_main(&mut self, register: u16, value: u8, clock: u64) {
        match register {
            0x2201 => self.signals.main_enabled = value,
            0x2202 => self.signals.main_flags &= !value,
            0x2203..=0x2208 => self.signals.write_vector(register, value),
            0x2220..=0x2223 => {
                self.map.blocks[usize::from(register & 3)] = value;
                self.map.page = map::PageCache::NONE;
            }
            0x2224 => self.map.main_window = value,
            0x2226 => self.map.main_writes_bw_ram = value,
            0x2228 => self.map.protected = value,
            0x2229 => self.map.main_writes_i_ram = value,
            0x2231..=0x2237 => self.write_dma(register, value, clock),
            _ => {}
        }
    }
}

/// With less time than this (clocks), [`Cpu::stretch`] is not worth its start.
const SHORTEST_STRETCH: u32 = 8;

/// What the SA-1's processor is connected to, while it runs.
pub(crate) struct Side<'a> {
    pub chip: &'a mut Chip,
    pub rom: &'a [u8],
    pub ram: &'a mut [u8],
    /// The processor's time is `time` clocks after `base`. The chip's own is only right after
    /// [`Side::sync`]. All other times here are also counted from `base`.
    base: u64,
    pub time: u32,
    /// Where the run ends.
    pub end: u32,
    /// Writes to memory before this time are done at once. It is 0 when all have to be held.
    direct: u32,
    /// Before this time, nothing is held and the processor has no interrupt.
    quiet: u32,
    /// Whether [`Side::settle`] has to be called before the next step.
    pub is_unsettled: bool,
    /// Whether the program wrote something, or used what can be different the next time
    /// ([`crate::sa1::waiting`]).
    pub changed: bool,
    /// What the main processor waits for, if the chip runs ahead of it, and when that could change.
    pub watched: Option<&'a Watched>,
    pub stop: u64,
    /// What single steps read, for loops that wait.
    pub reads: Reads,
}

impl<'a> Side<'a> {
    pub(crate) fn new(
        chip: &'a mut Chip,
        rom: &'a [u8],
        ram: &'a mut [u8],
        clock: u64,
        watched: Option<&'a Watched>,
    ) -> Self {
        let base = chip.clock;
        let mut side = Self {
            chip,
            rom,
            ram,
            base,
            time: 0,
            end: 0,
            direct: 0,
            quiet: 0,
            is_unsettled: true,
            changed: false,
            watched,
            stop: NEVER,
            reads: Reads::NONE,
        };
        side.end = side.after_base(clock);
        side
    }

    fn after_base(&self, clock: u64) -> u32 {
        clock.saturating_sub(self.base).min(u32::MAX.into()) as u32
    }

    #[inline(always)]
    pub(crate) fn clock(&self) -> u64 {
        self.base + u64::from(self.time)
    }

    /// Gives the chip the processor's time.
    pub(crate) fn sync(&mut self) {
        self.chip.clock = self.clock();
    }

    /// Takes the processor's time from the chip.
    pub(crate) fn take_clock(&mut self) {
        self.time = self.after_base(self.chip.clock);
    }

    /// Does all that is due up to the processor's time, and finds out what the next steps can do without
    /// it. `clock` is where the run ends.
    #[inline(never)]
    pub(crate) fn settle(&mut self, clock: u64) {
        self.sync();
        if self.chip.is_unsettled() {
            self.changed = true;
            self.chip.settle(self.chip.clock, self.rom, self.ram);
        }
        let by_itself = self.chip.dma.writes_by_itself();
        self.direct = if by_itself { 0 } else { self.after_base(clock.saturating_add(1)) };
        self.quiet = match self.chip.wakes() {
            now if now <= self.chip.clock => 0,
            later => self.after_base(later),
        };
        self.is_unsettled = self.chip.is_unsettled();
        // All that is due up to the processor's time was done, so the end is later.
        if let Some(end) = self.chip.dma.stops_until() {
            debug_assert!(end > self.chip.clock);
            self.time = self.after_base(end.min(clock));
        }
    }

    /// Runs common instructions in which nothing can come from outside. `true` is that the last one went
    /// back.
    #[inline]
    pub(crate) fn stretch(&mut self, cpu: &mut Cpu) -> bool {
        let budget = self.end.min(self.quiet).min(self.direct).saturating_sub(self.time);
        if budget < SHORTEST_STRETCH {
            return false;
        }
        let budget = budget.min(i32::MAX as u32) as i32;
        let (from, to) = self.watched.map_or((u32::MAX, 0), |watched| (watched.from, watched.to));
        let protected = self.chip.map.protected_bw_ram();
        let free = free_blocks(self.chip.map.writes_i_ram, from, to);
        let mut memory =
            Shared { costs: self.chip.costs, chip: self.chip, rom: self.rom, ram: self.ram, in_i_ram: false, changed: false, from, to, protected, free };
        let done = cpu.stretch(&mut memory, self.rom, budget);
        self.changed |= memory.changed;
        self.time += (budget - done.left) as u32;
        done.went_back
    }

    /// Passes the cycles of WAI in which nothing can wake the processor, up to a time.
    pub(crate) fn pass_wait(&mut self, clock: u64) {
        self.sync();
        let wait = self.chip.wakes().min(clock).saturating_sub(self.chip.clock);
        self.chip.clock += wait.next_multiple_of(CYCLE);
        self.take_clock();
    }

    #[inline(always)]
    fn read_i_ram(&mut self, address: u16) -> u8 {
        self.time += self.chip.costs.i_ram;
        let at = address & 0x7FF;
        self.reads.add(at);
        let value = self.chip.i_ram[usize::from(at)];
        if self.chip.held.is_empty() {
            return value;
        }
        self.chip.held.change(Place::IRam, at.into(), value)
    }

    #[inline(always)]
    fn read_bw_ram(&mut self, at: u32) -> u8 {
        self.time += self.chip.costs.bw_ram;
        let Some(at) = map::in_ram(at, self.ram.len()) else { return 0 };
        let value = self.ram[at];
        if self.chip.held.is_empty() {
            return value;
        }
        self.chip.held.change(Place::BwRam, at as u32, value)
    }

    /// The dot is in the lowest bits. That the others are 0 is a guess: fullsnes asks whether they
    /// can be read at all.
    fn read_bitmap(&mut self, address: u32) -> u8 {
        let dot = self.chip.map.dot(address);
        self.read_bw_ram(dot.byte) >> dot.shift & dot.mask
    }

    /// The rest of the lower halves, with the main processor's registers. That what has nothing is
    /// 0 is a guess.
    #[inline(never)]
    fn read_rest(&mut self, address: u32) -> u8 {
        self.reads.add_others();
        match map::area(address) {
            Area::BwRam => self.read_bw_ram(address),
            Area::Bitmap => self.read_bitmap(address),
            Area::Low(address) => match map::low(address) {
                Low::Window => match self.chip.map.window(address) {
                    (at, false) => self.read_bw_ram(at),
                    (at, true) => self.read_bitmap(at),
                },
                Low::Register => self.read_register(address),
                _ => {
                    self.time += CYCLE as u32;
                    0
                }
            },
            Area::Rom | Area::Nothing => {
                self.time += CYCLE as u32;
                0
            }
        }
    }

    fn read_register(&mut self, register: u16) -> u8 {
        self.time += CYCLE as u32;
        let clock = self.clock();
        self.changed |= matches!(register, 0x2302..=0x230D);
        match register {
            0x2301 => self.chip.signals.read_flags(self.chip.flags_now().0),
            0x2302..=0x2305 => self.chip.timer.read(register, clock),
            0x2306..=0x230B => self.chip.math.read(register, clock),
            0x230C | 0x230D => self.chip.bits.read(register, self.rom),
            _ => 0,
        }
    }

    #[inline(always)]
    fn write_i_ram(&mut self, address: u16, value: u8) {
        self.time += self.chip.costs.i_ram;
        let at = u32::from(address & 0x7FF);
        if map::can_write_i_ram(self.chip.map.writes_i_ram, at) {
            self.put(Place::IRam, at, 0xFF, value);
        }
    }

    #[inline]
    fn write_bw_ram(&mut self, at: u32, mask: u8, value: u8) {
        self.time += self.chip.costs.bw_ram;
        if self.chip.map.can_write_bw_ram(at)
            && let Some(at) = map::in_ram(at, self.ram.len())
        {
            self.put(Place::BwRam, at as u32, mask, value);
        }
    }

    fn write_bitmap(&mut self, address: u32, value: u8) {
        let dot = self.chip.map.dot(address);
        self.write_bw_ram(dot.byte, dot.mask << dot.shift, value << dot.shift);
    }

    #[inline(never)]
    fn write_rest(&mut self, address: u32, value: u8) {
        match map::area(address) {
            Area::BwRam => self.write_bw_ram(address, 0xFF, value),
            Area::Bitmap => self.write_bitmap(address, value),
            Area::Low(address) => match map::low(address) {
                Low::Window => match self.chip.map.window(address) {
                    (at, false) => self.write_bw_ram(at, 0xFF, value),
                    (at, true) => self.write_bitmap(at, value),
                },
                Low::Register => {
                    self.time += CYCLE as u32;
                    self.direct = 0;
                    self.put(Place::Register, address.into(), 0xFF, value);
                }
                _ => self.time += CYCLE as u32,
            },
            Area::Rom => self.time += self.chip.costs.rom,
            Area::Nothing => self.time += CYCLE as u32,
        }
    }

    /// Does a write now, or holds it. After one that is held, all others of the same step are too.
    #[inline(always)]
    fn put(&mut self, place: Place, at: u32, mask: u8, value: u8) {
        self.changed = true;
        let write = Write { time: self.clock(), place, at, mask, value };
        if self.time < self.direct && !self.watched.is_some_and(|it| it.has(place, at)) {
            self.chip.perform(write, self.ram);
        } else {
            self.hold(write);
        }
    }

    #[inline(never)]
    fn interrupts_now(&mut self) -> Interrupts {
        self.sync();
        Interrupts { nmi: self.chip.signals.nmi_latch, irq: self.chip.irq() }
    }

    #[inline(never)]
    fn hold(&mut self, write: Write) {
        (self.direct, self.quiet, self.is_unsettled) = (0, 0, true);
        if self.watched.is_some_and(|it| it.stops(&write)) {
            self.stop = self.stop.min(write.time);
            self.end = self.end.min(self.after_base(write.time));
        }
        let held = &mut self.chip.held;
        debug_assert!(held.count < MOST_WRITES, "no step writes more than four bytes");
        if let Some(next) = held.writes.get_mut(held.count) {
            *next = write;
            held.count += 1;
        }
    }
}

/// What the SA-1's processor is connected to in a stretch: its memories.
struct Shared<'a> {
    chip: &'a mut Chip,
    /// The chip's, nearer.
    costs: Costs,
    rom: &'a [u8],
    ram: &'a mut [u8],
    /// Whether the program is in I-RAM, and not in the ROM.
    in_i_ram: bool,
    /// Whether the program wrote something.
    changed: bool,
    /// The places that are watched, see [`Watched`].
    from: u32,
    to: u32,
    /// BW-RAM before this place is protected. The registers that say so do not change in a stretch.
    protected: u32,
    /// See [`free_blocks`].
    free: u32,
}

/// The blocks of 64 bytes in I-RAM where every write is allowed and not watched, also one of a word that starts there.
#[inline]
pub(super) fn free_blocks(enabled: u8, from: u32, to: u32) -> u32 {
    // Four blocks for each bit.
    let mut free = u32::from(enabled);
    free = (free | free << 12) & 0x000F_000F;
    free = (free | free << 6) & 0x0303_0303;
    free = ((free | free << 3) & 0x1111_1111) * 0xF;
    if from < to.min(0x800) {
        let last = (to - 1).min(0x7FF) >> 6;
        free &= !(u32::MAX << (from >> 6) & u32::MAX >> (31 - last));
    }
    free & (free >> 1 | 1 << 31)
}

/// The clocks that are left after a use of one or two bytes.
#[inline(always)]
pub(crate) fn after(left: i32, cost: u32, wide: bool) -> i32 {
    left - (if wide { cost << 1 } else { cost }) as i32
}

/// A byte, or two, from a place in a memory, as [`Memory`] gives it.
#[inline(always)]
pub(crate) fn value(from: &[u8], at: usize, wide: bool, cost: u32, left: i32) -> (u32, i32) {
    let value = if wide {
        from.get(at..at + 2).and_then(|bytes| bytes.first_chunk().copied()).map(u16::from_le_bytes)
    } else {
        from.get(at).copied().map(u16::from)
    };
    value.map_or((NOWHERE, left), |value| (value.into(), after(left, cost, wide)))
}

impl Shared<'_> {
    /// Where an address is in BW-RAM, if it is there and a word there is all in it.
    #[inline(always)]
    fn in_bw_ram(&self, address: u32) -> Option<usize> {
        let at = match address & 0x40_E000 {
            0x6000 => match self.chip.map.window(address as u16) {
                (at, false) => at,
                (_, true) => return None,
            },
            _ if address >> 20 == 4 => address,
            _ => return None,
        };
        map::in_ram(at, self.ram.len())
    }

    #[inline(always)]
    fn read_i_ram(&self, address: u32, wide: bool, left: i32) -> (u32, i32) {
        value(&self.chip.i_ram, (address & 0x7FF) as usize, wide, self.costs.i_ram, left)
    }

    #[inline(always)]
    fn write_i_ram(&mut self, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32) {
        let at = address & 0x7FF;
        if self.free >> (at >> 6) & 1 != 0 {
            return self.put(true, at as usize, value, wide, left);
        }
        self.write_i_ram_slowly(address, value, wide, left)
    }

    #[inline(never)]
    fn write_i_ram_slowly(&mut self, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32) {
        let at = address & 0x7FF;
        // Protection is for pages of 256 bytes.
        if wide && at & 0xFF == 0xFF
            || !map::can_write_i_ram(self.chip.map.writes_i_ram, at)
            || self.is_watched(at, wide)
        {
            return (NOWHERE, left);
        }
        self.put(true, at as usize, value, wide, left)
    }

    /// The arithmetic, which only the program sees. Its result is there at once.
    #[inline(never)]
    fn read_math(&mut self, address: u32, wide: bool, left: i32) -> (u32, i32) {
        if !matches!(address & 0x40_FFFF, 0x2306..=0x230A) {
            return (NOWHERE, left);
        }
        self.changed = true;
        let read = |at: u32| self.chip.math.read(at as u16, u64::MAX);
        let high = if wide { read(address + 1) } else { 0 };
        (u16::from_le_bytes([read(address), high]).into(), after(left, CYCLE as u32, wide))
    }

    #[inline(never)]
    fn write_math(&mut self, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32) {
        let last = (address & 0x40_FFFF) + u32::from(wide);
        if !matches!(last, 0x2251..=0x2254) {
            return (NOWHERE, left);
        }
        self.changed = true;
        let [low, high, ..] = value.to_le_bytes();
        self.chip.math.write(address as u16, low, 0);
        if wide {
            self.chip.math.write(address as u16 + 1, high, 0);
        }
        (0, after(left, CYCLE as u32, wide))
    }

    #[inline(always)]
    fn is_watched(&self, at: u32, wide: bool) -> bool {
        at + u32::from(wide) >= self.from && at < self.to
    }

    #[inline(always)]
    fn put(&mut self, is_i_ram: bool, at: usize, value: u32, wide: bool, left: i32) -> (u32, i32) {
        let (to, cost) = match is_i_ram {
            true => (&mut self.chip.i_ram[..], self.costs.i_ram),
            false => (&mut *self.ram, self.costs.bw_ram),
        };
        if wide {
            let Some(bytes) = to.get_mut(at..at + 2) else { return (NOWHERE, left) };
            bytes.copy_from_slice(&(value as u16).to_le_bytes());
        } else {
            let Some(byte) = to.get_mut(at) else { return (NOWHERE, left) };
            *byte = value as u8;
        }
        self.changed = true;
        (0, after(left, cost, wide))
    }
}

/// Whether an address of the lowest banks is in I-RAM.
#[inline(always)]
fn is_i_ram(address: u32) -> bool {
    matches!(address & 0x40_F800, 0 | 0x3000)
}

impl Memory for Shared<'_> {
    const IDLE: u32 = CYCLE as u32;

    #[inline(never)]
    fn page<'a>(&mut self, address: u32, rom: &'a [u8]) -> Option<Page<'a>> {
        let bank = self.chip.map.bank(address, rom);
        self.in_i_ram = bank.is_none();
        match bank {
            Some((code, start)) => Some(Page { start, code, fetch: self.costs.rom }),
            // Programs write short ones there, such as a block move between any two banks.
            None if is_i_ram(address) => {
                Some(Page { start: address as u16 & !0x7FF, code: &[], fetch: self.costs.i_ram })
            }
            None => None,
        }
    }

    /// I-RAM, or the end of a bank of the ROM.
    #[inline(always)]
    fn code(&self, at: u32) -> Option<u32> {
        if !self.in_i_ram {
            return None;
        }
        self.chip.i_ram.get(at as usize..)?.first_chunk().copied().map(u32::from_le_bytes)
    }

    #[inline(never)]
    fn read(&mut self, address: u32, wide: bool, left: i32) -> (u32, i32) {
        if is_i_ram(address) {
            return self.read_i_ram(address, wide, left);
        }
        if wide && address & 0xFFF == 0xFFF {
            return (NOWHERE, left);
        }
        if address >= 0xC0_0000 || address & 0x40_8000 == 0x8000 {
            value(self.rom, self.chip.map.rom(address) as usize, wide, self.costs.rom, left)
        } else {
            let Some(at) = self.in_bw_ram(address) else { return self.read_math(address, wide, left) };
            value(self.ram, at, wide, self.costs.bw_ram, left)
        }
    }

    #[inline(always)]
    fn low(&self, address: u32) -> Option<i32> {
        let at = address & 0x7FF;
        let is_free = is_i_ram(address) && at < 0x7FF && self.free >> (at >> 6) & 1 != 0;
        is_free.then_some(2 * self.costs.i_ram as i32)
    }

    /// In one block of BW-RAM.
    #[inline(always)]
    fn table(&self, address: u32, len: usize) -> Option<(&[u8], i32)> {
        if address as usize % 0x2000 + len > 0x2000 {
            return None;
        }
        let at = self.in_bw_ram(address)?;
        Some((self.ram.get(at..at + len)?, 2 * self.costs.bw_ram as i32))
    }

    #[inline(never)]
    fn write(&mut self, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32) {
        if is_i_ram(address) {
            return self.write_i_ram(address, value, wide, left);
        }
        // Protection is for pages of 256 bytes or larger ones.
        if wide && address & 0xFF == 0xFF {
            return (NOWHERE, left);
        }
        match self.in_bw_ram(address) {
            Some(at)
                if at as u32 >= self.protected
                    && !self.is_watched(at as u32 + Watched::BW_RAM, wide) =>
            {
                self.put(false, at, value, wide, left)
            }
            None => self.write_math(address, value, wide, left),
            _ => (NOWHERE, left),
        }
    }

    #[inline(never)]
    fn copy(&mut self, from: u32, to: u32, count: u32, each: u32, room: u32) -> (u32, u32) {
        // Within a page of the source, and within 256 bytes of the other memory, which protection is for.
        let count = count.min(0x1000 - (from & 0xFFF)).min(0x100 - (to & 0xFF));
        let costs = self.costs;
        let (is_i_ram_to, at, cost) = if is_i_ram(to) {
            let at = to & 0x7FF;
            if !map::can_write_i_ram(self.chip.map.writes_i_ram, at) || at + count > self.from && at < self.to {
                return (0, 0);
            }
            (true, at as usize, costs.i_ram)
        } else {
            let Some(at) = self.in_bw_ram(to) else { return (0, 0) };
            let watched = at as u32 + Watched::BW_RAM;
            if !self.chip.map.can_write_bw_ram(at as u32) || watched + count > self.from && watched < self.to {
                return (0, 0);
            }
            (false, at, costs.bw_ram)
        };
        let is_rom = from >= 0xC0_0000 || from & 0x40_8000 == 0x8000;
        let source_cost = if is_rom { costs.rom } else if is_i_ram(from) { costs.i_ram } else { costs.bw_ram };
        let each = each + cost + source_cost;
        let count = count.min(room.div_ceil(each)) as usize;
        let is_i_ram_from = !is_rom && is_i_ram(from);
        let start = if is_rom {
            self.chip.map.rom(from) as usize
        } else if is_i_ram_from {
            (from & 0x7FF) as usize
        } else {
            let Some(at) = self.in_bw_ram(from) else { return (0, 0) };
            at
        };
        let (i_ram, ram) = (&mut self.chip.i_ram[..], &mut *self.ram);
        let (source, to) = match (is_rom, is_i_ram_from, is_i_ram_to) {
            (true, _, true) => (Some(self.rom), i_ram),
            (true, _, false) => (Some(self.rom), ram),
            (false, true, false) => (Some(&*i_ram), ram),
            (false, false, true) => (Some(&*ram), i_ram),
            (false, true, true) => (None, i_ram),
            (false, false, false) => (None, ram),
        };
        if let Some(source) = source {
            let (Some(source), Some(to)) = (source.get(start..start + count), to.get_mut(at..at + count)) else {
                return (0, 0);
            };
            to.copy_from_slice(source);
        } else {
            if start.max(at) + count > to.len() {
                return (0, 0);
            }
            // A byte that was just written can be read again.
            for next in 0..count {
                to[at + next] = to[start + next];
            }
        }
        self.changed = true;
        (count as u32, count as u32 * each)
    }

    #[inline(always)]
    fn read_low(&mut self, address: u32, wide: bool, left: i32) -> (u32, i32) {
        if is_i_ram(address) { self.read_i_ram(address, wide, left) } else { Memory::read(self, address, wide, left) }
    }

    #[inline(always)]
    fn write_low(&mut self, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32) {
        if is_i_ram(address) { self.write_i_ram(address, value, wide, left) } else { Memory::write(self, address, value, wide, left) }
    }
}

impl Bus for Side<'_> {
    #[inline(always)]
    fn read(&mut self, address: u32) -> u8 {
        if address >= 0xC0_0000 || address & 0x40_8000 == 0x8000 {
            self.time += self.chip.costs.rom;
            self.chip.map.read_rom(address, self.rom)
        } else {
            let low = address & 0x40_F800;
            if low == 0 || low == 0x3000 {
                self.read_i_ram(address as u16)
            } else {
                self.read_rest(address)
            }
        }
    }

    #[inline(always)]
    fn read_program(&mut self, low: u32, high: u32) -> u16 {
        if low & 0xFFF != 0xFFF
            && (low >= 0xC0_0000 || low & 0x40_8000 == 0x8000)
            && let Some(word) = self.chip.map.read_rom_word(low, self.rom)
        {
            self.time += self.chip.costs.rom * 2;
            return word;
        }
        u16::from_le_bytes([self.read(low), self.read(high)])
    }

    /// Nothing is held while it is quiet.
    #[inline(always)]
    fn read_two_undisturbed(&mut self, low: u32, high: u32) -> Option<u16> {
        if high != low + 1 {
            return None;
        }
        if low >= 0xC0_0000 || low & 0x40_8000 == 0x8000 {
            let end = self.time + self.chip.costs.rom * 2;
            if end >= self.quiet || low & 0xFFF == 0xFFF {
                return None;
            }
            let word = self.chip.map.read_rom_word(low, self.rom)?;
            self.time = end;
            return Some(word);
        }
        let area = low & 0x40_F800;
        let (cost, bytes) = if (area == 0 || area == 0x3000) && low & 0x7FF != 0x7FF {
            let at = (low & 0x7FF) as usize;
            (self.chip.costs.i_ram, self.chip.i_ram.get(at..at + 2)?)
        } else if map::area(low) == Area::BwRam && map::area(high) == Area::BwRam {
            let at = map::in_ram(low, self.ram.len())?;
            (self.chip.costs.bw_ram, self.ram.get(at..at + 2)?)
        } else {
            return None;
        };
        let end = self.time + cost * 2;
        if end >= self.quiet {
            return None;
        }
        self.time = end;
        Some(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    #[inline(always)]
    fn write_two_undisturbed(&mut self, low: u32, high: u32, value: u16, _last: u8) -> bool {
        let area = low & 0x40_F800;
        // Protection is for pages of 256 bytes.
        if high != low + 1 || low & 0xFF == 0xFF || area != 0 && area != 0x3000 {
            return false;
        }
        let (end, at) = (self.time + self.chip.costs.i_ram * 2, low & 0x7FF);
        if end >= self.quiet
            || end >= self.direct
            || self.watched.is_some()
            || !map::can_write_i_ram(self.chip.map.writes_i_ram, at)
        {
            return false;
        }
        let Some(bytes) = self.chip.i_ram.get_mut(at as usize..at as usize + 2) else {
            return false;
        };
        bytes.copy_from_slice(&value.to_le_bytes());
        (self.time, self.changed) = (end, true);
        true
    }

    /// The vectors that registers replace. That reading them takes one cycle is a guess.
    fn read_vector(&mut self, address: u32) -> u8 {
        match self.chip.signals.vector(address) {
            Some(value) => {
                self.time += CYCLE as u32;
                value
            }
            None => self.read(address),
        }
    }

    #[inline(always)]
    fn write(&mut self, address: u32, value: u8) {
        let low = address & 0x40_F800;
        if low == 0 || low == 0x3000 {
            self.write_i_ram(address as u16, value);
        } else {
            self.write_rest(address, value);
        }
    }

    #[inline(always)]
    fn idle(&mut self) {
        self.time += CYCLE as u32;
    }

    #[inline(always)]
    fn interrupts(&mut self) -> Interrupts {
        if self.time < self.quiet {
            return Interrupts::default();
        }
        self.interrupts_now()
    }

    fn acknowledge_nmi(&mut self) {
        (self.changed, self.is_unsettled) = (true, true);
        self.chip.signals.nmi_latch = false;
    }
}
