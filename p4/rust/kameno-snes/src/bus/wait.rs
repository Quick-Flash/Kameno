/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Passing waits of the main processor: nothing is run that would only do the same again.
//!
//! **Until the next time at which something is due** ([`Bus::begin`]), no cycle does more than take its
//! clocks. So while the processor does the same again and again, only time moves on. Two kinds of
//! waits are passed:
//!
//! - **WAI** is one internal cycle of 6 clocks again and again, as long as neither interrupt is there.
//! - **A loop.** When the processor is as it was before, the next time around is run as ever, and
//!   recorded. It is a wait if the processor and main memory are as before it at its end, and
//!   if it only used memory that nothing else can change ([`Bus::is_still`]). It can write to
//!   main memory, as calls do, or a game that goes through its tasks. Then each step of it does the same
//!   the next time, and takes the same clocks, unless something is due.
//!
//! A loop that only waits until a port of the sound side has a value is found by its instructions
//! ([`Bus::port_wait`]), as games send whole songs with one such wait for each byte. So is one until the beam is in a
//! line ([`Bus::line_wait`]), which reads another number in each.
//!
//! **A step in which something could be due is run as ever,** with the processor and main memory as
//! they are then. So refresh, HDMA, the end of a frame and interrupts come at their own cycles. The wait
//! goes on if the processor is then as it was recorded, and both interrupts are as they were.
//!
//! **Nothing of this is state.** What is remembered from before only says when to record. A
//! recording is only used right after it was made. So a reset or new buttons cannot make it wrong.

#[allow(unused_imports)]
use alloc::{borrow::ToOwned, boxed::Box, format, string::{String, ToString}, vec, vec::Vec};

use crate::cpu::{Bus as _, Cpu, flag, Interrupts, Memory, NOWHERE, Next, Page};
use crate::sa1::{after, Watched, value};
use crate::ppu::{Beam, VramWrite};
use crate::sound::PortsRead;

use super::{
    Bus, Left, Time, clocks_from, KIND_CHIP, KIND_CHIP_NEW, KIND_CHIP_ROM, KIND_MAIN, KIND_MASK, KIND_RAM,
    KIND_REGISTERS, KIND_ROM, KIND_ROM_PARTIAL, MAIN_MEMORY, NEVER, OFFSET, PAGE_BITS, PAGES, SPEED_MASK,
    START_MASK,
};

/// How long a recording can be.
const MOST_STEPS: usize = 192;
const MOST_WRITES: usize = 64;

/// The longest single 65C816 cycle, in master clocks.
const LONGEST_CYCLE: Time = 12;
/// The most times that the processor goes back in its program before another moment is remembered. It
/// is also how often it can do so within a loop that is found.
const MOST_BACK: u32 = 32;
/// The most loops that are not recorded after one that was no wait.
const MOST_SKIPPED: u32 = 64;
/// How long a recording is that only looks for a short loop, and the most that are not recorded after another one.
const SHORT_STEPS: usize = 8;
/// How many answers of the sound side a picture can have. Programs send it their sounds byte by byte, and wait for
/// each one. As many as fit in a picture's time can take us longer than that. With fewer, loading takes a few pictures
/// more, and all of them come in time. Both sides wait for as long as it takes, so they cannot tell.
const MOST_ANSWERS: u32 = 300;
const MOST_SHORT_SKIPPED: u32 = 16;

/// With less time than this (clocks), [`Cpu::stretch`] is not worth its start.
const SHORTEST_STRETCH: Time = 24;

/// A step of a recording. The sums are from the recording's start.
#[derive(Clone, Copy, Debug)]
struct Step {
    /// The processor before it.
    cpu: Cpu,
    /// The clocks at the start of its last cycle and at its end, without what came between cycles.
    last: Time,
    clocks: Time,
    /// The cycles and the writes at its end.
    cycles: u32,
    writes: usize,
    /// The last byte that it left on the bus.
    open_bus: u8,
}

/// A write to main memory.
#[derive(Clone, Copy, Debug)]
struct Write {
    at: usize,
    before: u8,
    value: u8,
}

/// Conditionally-still registers or chip memory read by a recorded loop.
#[derive(Clone, Copy, Debug)]
struct Watch {
    /// Recorded `$4212` (HVBJOY) timing bits `(vblank << 7) | (h_blank << 6) | pads_busy`.
    hvbjoy: Option<u8>,
    /// Read `$4210` (RDNMI) while `nmi_flag == false`.
    rdnmi: bool,
    /// Read SA-1 memory/register while `sa1.waits(clock)` was true.
    sa1_wait: bool,
    /// Bytes that it read from the SA-1 while that worked.
    sa1: Watched,
    /// What it read from the sound side.
    ports: PortsRead,
}

impl Watch {
    const NONE: Self = Self { hvbjoy: None, rdnmi: false, sa1_wait: false, sa1: Watched::NONE, ports: PortsRead::NONE };

    const fn any(self) -> bool {
        self.hvbjoy.is_some() || self.rdnmi || self.sa1_wait || !self.sa1.is_empty() || !self.ports.is_empty()
    }
}


/// A loop until a port of the sound side has a value.
struct PortWait {
    port: usize,
    value: u8,
    /// How long one time around takes, and up to where it has read the port.
    clocks: Time,
    read: Time,
    cycles: u32,
    /// It also ends when X has counted down to 0.
    counts: bool,
}

/// A loop until the SA-1 has sent a message and a flag in I-RAM is set, or clear:
///
/// ```text
/// wait: BIT $2300
///       BEQ wait
///       BIT $30xx
///       BPL wait     ; or BMI
/// ```
///
/// Programs that share their work with the SA-1 come here hundreds of times in a picture. The loop always sets the
/// flags that it tests before it does so.
struct MessageWait {
    mask: u8,
    flag: u16,
    /// Bit 15 of the flag while it waits.
    waits_for: bool,
    /// The clocks of a cycle that reads the program.
    fetch: Time,
}

/// What finds waits, and the last recording.
#[derive(Clone, Debug)]
pub(crate) struct Waits {
    /// For tests and tools: nothing is passed.
    pub(crate) off: bool,
    /// A moment at which the processor had gone back in its program. Since then, it did so `back`
    /// times, and the moment is remembered until it did so `limit` times.
    seen: Cpu,
    back: u32,
    limit: u32,
    /// How many loops are not recorded, and how many it was the last time.
    skip: u32,
    skipped: u32,
    /// The same for looking only for short loops.
    short_skip: u32,
    /// The answers in a picture, and which one that is.
    answers: (u32, u32),
    /// How often a loop that reads a port is not recorded, after one that was no wait.
    poll_skip: u32,
    short_skipped: u32,
    steps: Box<[Step; MOST_STEPS]>,
    writes: Box<[Write; MOST_WRITES]>,
    watch: Watch,
    /// The cycles that were passed, for tests: of WAI, and of loops.
    pub(crate) passed: [u32; 2],
}

impl Waits {
    pub(crate) fn new() -> Self {
        let cpu = Cpu::new();
        let step = Step { cpu, last: 0, clocks: 0, cycles: 0, writes: 0, open_bus: 0 };
        Self {
            off: false,
            seen: cpu,
            back: 0,
            limit: 1,
            skip: 0,
            skipped: 0,
            short_skip: 0,
            poll_skip: 0,
            answers: (0, 0),
            short_skipped: 0,
            steps: Box::new([step; MOST_STEPS]),
            writes: Box::new([Write { at: 0, before: 0, value: 0 }; MOST_WRITES]),
            watch: Watch::NONE,
            passed: [0; 2],
        }
    }

    /// Runs steps until a picture is finished, when `frame` of them were before.
    pub(crate) fn run(&mut self, cpu: &mut Cpu, bus: &mut Bus, rom: &[u8], frame: u32) {
        while bus.frames == frame {
            if !self.off && bus.stretch(cpu, rom) {
                self.went_back(cpu, bus, frame);
                continue;
            }
            let pc = cpu.pc;
            cpu.step(bus);
            // No loop goes only to higher addresses, whatever its banks are, and WAI stays where it is.
            if cpu.pc <= pc && !self.off {
                self.went_back(cpu, bus, frame);
            }
        }
    }

    #[inline(never)]
    fn went_back(&mut self, cpu: &mut Cpu, bus: &mut Bus, frame: u32) {
        if bus.frames != frame {
            // No step follows in this frame.
        } else if cpu.next != Next::Instruction {
            if cpu.next == Next::Wait {
                self.passed[0] = self.passed[0].wrapping_add(bus.pass_wai());
            }
        } else if bus.has_read_port && let Some(wait) = bus.message_wait(cpu) {
            bus.has_read_port = false;
            bus.pass_message_wait(&wait, frame);
            return;
        } else if bus.has_read_port && let Some(wait) = bus.port_wait(cpu) {
            bus.has_read_port = false;
            if self.answers.1 != frame {
                self.answers = (0, frame);
            }
            self.answers.0 += 1;
            if self.answers.0 > MOST_ANSWERS && !bus.exact {
                bus.pass_picture(frame);
            } else {
                bus.pass_port_wait(&wait, frame, cpu);
            }
            return;
        }
        if bus.has_read_port && bus.frames == frame && cpu.next == Next::Instruction && let Some(line) = bus.line_wait(cpu) {
            bus.has_read_port = false;
            let before = bus.cycles;
            bus.pass_line_wait(line, frame);
            self.passed[1] = self.passed[1].wrapping_add(bus.cycles.wrapping_sub(before));
            return;
        }
        // A loop that reads a port, or the SA-1's message, most likely waits for it.
        let mut polls = core::mem::take(&mut bus.has_read_port);
        if polls && self.poll_skip != 0 {
            self.poll_skip -= 1;
            polls = false;
        }
        if bus.frames != frame || cpu.next != Next::Instruction {
            // Nothing to find.
        } else if *cpu != self.seen && (polls || bus.chip_at != NEVER && self.short_skip == 0) {
            // The SA-1 stops the processor so often that it seldom is twice at the same place of a loop. One that
            // reads a port, or the SA-1's message, most likely waits for it.
            if let Some((count, inputs)) = self.record(cpu, bus, frame, SHORT_STEPS) {
                self.short_skipped = 0;
                self.pass(cpu, bus, frame, count, inputs);
            } else {
                self.short_skipped = (self.short_skipped * 2).clamp(1, MOST_SHORT_SKIPPED);
                self.short_skip = self.short_skipped;
                if polls {
                    self.poll_skip = self.short_skipped;
                }
            }
        } else if *cpu != self.seen {
            self.short_skip = self.short_skip.saturating_sub(1);
            self.back += 1;
            if polls || self.back >= self.limit {
                // It is found after at most about twice as many as are in the loop.
                self.limit = if self.limit < MOST_BACK { self.limit * 2 } else { 1 };
                (self.seen, self.back) = (*cpu, 0);
            }
        } else if self.skip != 0 && !polls {
            self.skip -= 1;
        } else if let Some((count, inputs)) = self.record(cpu, bus, frame, MOST_STEPS) {
            self.skipped = 0;
            self.pass(cpu, bus, frame, count, inputs);
        } else {
            self.skipped = (self.skipped * 2).clamp(1, MOST_SKIPPED);
            self.skip = self.skipped;
        }
    }

    /// Runs and records steps until the processor is as it was. If that is a wait, it gives how many
    /// steps that were, what the interrupts were in all of them, and any watched polling reads.
    fn record(
        &mut self,
        cpu: &mut Cpu,
        bus: &mut Bus,
        frame: u32,
        most_steps: usize,
    ) -> Option<(usize, Interrupts)> {
        if !bus.dma.leaves_memory() {
            return None;
        }
        let (first, inputs) = (*cpu, bus.inputs());
        self.watch = Watch::NONE;
        let mut recorder = Recorder {
            bus,
            writes: &mut self.writes,
            count: 0,
            clocks: 0,
            last: 0,
            cycles: 0,
            open_bus: 0,
            inputs,
            is_still: true,
            watch: &mut self.watch,
        };
        for (at, step) in self.steps.iter_mut().take(most_steps).enumerate() {
            let before = *cpu;
            cpu.step(&mut recorder);
            if !recorder.is_still {
                return None;
            }
            *step = Step {
                cpu: before,
                last: recorder.last,
                clocks: recorder.clocks,
                cycles: recorder.cycles,
                writes: recorder.count,
                open_bus: recorder.open_bus,
            };
            if *cpu == first {
                if !recorder.left_memory() {
                    return None;
                }
                if recorder.watch.rdnmi && recorder.bus.nmi_flag {
                    return None;
                }
                return Some((at + 1, inputs));
            }
            if cpu.next != Next::Instruction || recorder.bus.frames != frame {
                return None;
            }
        }
        None
    }

    /// Passes a wait after it was recorded.
    fn pass(
        &mut self,
        cpu: &mut Cpu,
        bus: &mut Bus,
        frame: u32,
        count: usize,
        inputs: Interrupts,
    ) {
        let watch = &self.watch;
        let steps = &self.steps[..count];
        let pass = steps[count - 1];
        // The clocks, the cycles and the writes before a step.
        let before = |at: usize| match at {
            0 => (0, 0, 0),
            _ => (steps[at - 1].clocks, steps[at - 1].cycles, steps[at - 1].writes),
        };
        let has_watch = watch.any();
        // Whether only the SA-1 or the sound side can end it, or an interrupt.
        let is_for_sa1 = !bus.exact
            && (watch.sa1_wait || !watch.sa1.is_empty() || !watch.ports.is_empty())
            && watch.hvbjoy.is_none()
            && !watch.rdnmi;
        // Until when the SA-1 and the sound side leave what is watched as it is.
        let mut ahead = if watch.sa1.is_empty() && watch.ports.is_empty() { NEVER } else { 0 };
        // The step that comes next.
        let mut at = 0;
        while bus.frames == frame && bus.inputs() == inputs && *cpu == steps[at].cpu {
            let limit = if !has_watch {
                bus.next
            } else {
                if ahead < bus.next {
                    ahead = if watch.sa1.is_empty() { NEVER } else { bus.run_chip_ahead(&watch.sa1) };
                    if !watch.ports.is_empty() {
                        let until = bus.clock_of(bus.next);
                        let until = bus.sound.run_ahead(&watch.ports, bus.master_clock(), until);
                        ahead = ahead.min(bus.time_of(until));
                    }
                    if ahead < bus.clock() {
                        break;
                    }
                }
                if is_for_sa1 && ahead >= bus.next && bus.next > bus.clock() {
                    let waits = match watch.sa1_wait {
                        true => bus.chip.as_ref().map_or(0, |chip| chip.waits_until()),
                        false => u64::MAX,
                    };
                    if bus.time_of(waits) >= bus.next {
                        // The rounds are not lined up with what is due, so the end of the wait can be seen
                        // up to a round too early or too late.
                        bus.jump();
                        continue;
                    }
                }
                if watch.rdnmi && bus.nmi_flag {
                    break;
                }
                let mut limit = bus.next.min(ahead.saturating_add(1)).saturating_sub(LONGEST_CYCLE);
                if bus.left > 0 {
                    if let Some(bits) = watch.hvbjoy {
                        if bus.hvbjoy_bits_at(bus.clock()) != bits {
                            break;
                        }
                        limit = limit.min(bus.hvbjoy_edge().saturating_sub(LONGEST_CYCLE));
                    }
                    if watch.rdnmi {
                        limit = limit.min(bus.nmi_at.saturating_sub(LONGEST_CYCLE));
                    }
                    if watch.sa1_wait {
                        let until = bus.chip.as_ref().map_or(0, |chip| chip.waits_until());
                        let until = bus.time_of(until);
                        if bus.clock() > until {
                            break;
                        }
                        limit = limit.min(until.saturating_add(1).saturating_sub(LONGEST_CYCLE));
                    }
                }
                limit
            };
            if bus.clock() < limit {
                // How long it is until something is due, from the start of this time around. A step can be
                // passed if its last cycle starts before then.
                let (clocks, cycles, writes) = before(at);
                let due = limit - bus.clock() + clocks;
                let times =
                    if due > pass.last { (due - 1 - pass.last) / pass.clocks + 1 } else { 0 };
                // It can also be due in the last cycle of the last time around.
                let due = due.saturating_sub(times * pass.clocks);
                let to = steps.partition_point(|step| step.last < due);
                if times != 0 || to != at {
                    let (to_clocks, to_cycles, to_writes) = before(to);
                    if times == 0 {
                        bus.write_again(&self.writes[writes..to_writes]);
                    } else {
                        // What is between was undone by each time around.
                        bus.write_again(&self.writes[writes..pass.writes]);
                        bus.write_again(&self.writes[..to_writes]);
                    }
                    let cycles = times as u32 * pass.cycles + to_cycles - cycles;
                    bus.pass(times * pass.clocks + to_clocks - clocks);
                    bus.cycles = bus.cycles.wrapping_add(cycles);
                    // Each step first reads its opcode, so nothing from before it is left.
                    bus.open_bus = steps[if to == 0 { count } else { to } - 1].open_bus;
                    *cpu = steps[to].cpu;
                    at = to;
                    self.passed[1] = self.passed[1].wrapping_add(cycles);
                }
            }
            cpu.step(bus);
            at = (at + 1) % count;
        }
        if let Some(bits) = watch.hvbjoy
            && !bus.exact
            && !watch.rdnmi
            && !watch.sa1_wait
            && watch.sa1.is_empty()
            && watch.ports.is_empty()
            && pass.writes == 0
        {
            self.pass_h_blank(cpu, bus, frame, count, at, inputs, bits);
        }
    }

    /// Goes on with a wait for V-blank when only H-blank began or ended, which the loop also reads. If one
    /// time around takes the same way then, it only ends with something else.
    fn pass_h_blank(
        &mut self,
        cpu: &mut Cpu,
        bus: &mut Bus,
        frame: u32,
        count: usize,
        at: usize,
        inputs: Interrupts,
        bits: u8,
    ) {
        const H_BLANK: u8 = 0x40;
        let steps = &self.steps[..count];
        let is_other = |bus: &Bus| bus.hvbjoy_bits_at(bus.clock()) == bits ^ H_BLANK;
        // First to the loop's start, and then around.
        for (step, is_first) in steps[at..].iter().map(|step| (step, false)).chain(
            steps.iter().enumerate().map(|(at, step)| (step, at == 0)),
        ) {
            if cpu.location() != step.cpu.location()
                || bus.frames != frame
                || bus.inputs() != inputs
                || is_first && !is_other(bus)
            {
                return;
            }
            cpu.step(bus);
        }
        let first = &steps[0].cpu;
        if cpu.location() != first.location()
            || (cpu.x, cpu.y, cpu.s, cpu.d) != (first.x, first.y, first.s, first.d)
            || !is_other(bus)
        {
            return;
        }
        while bus.frames == frame
            && bus.inputs() == inputs
            && (bus.hvbjoy_bits_at(bus.clock()) ^ bits) & !H_BLANK == 0
        {
            if bus.left > 0 {
                bus.jump();
            } else {
                bus.idle();
            }
            bus.interrupts();
        }
    }
}

#[inline(always)]
fn put(to: &mut [u8], at: usize, value: u32, wide: bool, speed: u32, left: i32) -> (u32, i32) {
    if wide {
        let Some(bytes) = to.get_mut(at..at + 2) else { return (NOWHERE, left) };
        bytes.copy_from_slice(&(value as u16).to_le_bytes());
    } else {
        let Some(byte) = to.get_mut(at) else { return (NOWHERE, left) };
        *byte = value as u8;
    }
    (0, after(left, speed, wide))
}

/// Bank 0 starts with this much of main memory.
const LOW_MEMORY: usize = 0x2000;
const LOW_SPEED: u32 = 8;

/// What a stretch needs to know, apart from the rest of the bus.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Stretch {
    /// Where the program's page is in main memory, if it is there.
    code: Option<u32>,
    /// The chip's memory can be read as it is now. During a stretch, the chip only moves on with an event, or when
    /// the processor writes to it.
    is_ready: bool,
    /// How many pictures were finished at its start.
    frames: u32,
    /// Clocks that were given up, as the stretch has to end.
    unused: i32,
}

impl Bus {
    /// Takes the time from a stretch.
    #[inline(always)]
    fn take(&mut self, left: i32) {
        // No cycle is shorter, so results of the multiplier are never too late.
        self.cycles = self.cycles.wrapping_add((self.left - left) as u32 / 6);
        self.left = left;
    }

    /// A cycle that uses a register. The multiplier counts it too.
    #[inline(always)]
    fn took_cycle(&mut self, clocks: u32) {
        self.left -= clocks as i32;
        self.cycles = self.cycles.wrapping_add(1);
    }

    fn is_chip_ready(&self) -> bool {
        !self.exact && self.chip.as_ref().is_some_and(|chip| chip.ready(self.master_clock()).is_some())
    }

    /// Reads what is neither main memory nor the ROM. What single steps have to read is not for here.
    #[inline(never)]
    fn read_elsewhere(&mut self, entry: u32, address: u32, wide: bool, left: i32) -> (u32, i32) {
        let kind = entry & KIND_MASK;
        let last = (address & 0xFFFF) + u32::from(wide);
        if wide && last & OFFSET == 0 {
            return (NOWHERE, left);
        }
        let clocks = clocks_from(entry, address);
        let is_chip = kind == KIND_CHIP || self.has_chip_register(address as u16);
        if is_chip && !self.stretch.is_ready {
            // It can have become ready since the stretch began.
            self.take(left);
            self.stretch.is_ready = self.is_chip_ready();
        }
        if is_chip && self.stretch.is_ready {
            let (rom, ram) = self.cartridge.memories();
            let Some(sa1) = self.chip.as_ref().and_then(|chip| chip.sa1()) else { return (NOWHERE, left) };
            if let Some((memory, at)) = sa1.memory(address, ram) {
                return value(memory, at, wide, clocks, left);
            }
            let low = sa1.peek(address, rom, ram);
            let high = if wide { sa1.peek(address + 1, rom, ram) } else { Some(0) };
            if let (Some(low), Some(high)) = (low, high) {
                return (u16::from_le_bytes([low, high]).into(), after(left, clocks, wide));
            }
        }
        // The interrupts' flags, the multiplier's results, and what the pads gave.
        let is_here = is_chip || kind == KIND_REGISTERS && address & 0xFFFF >= 0x4210 && last <= 0x421F;
        if !is_here || left <= if wide { clocks as i32 } else { 0 } {
            return (NOWHERE, left);
        }
        self.take(left);
        let before = (self.inputs(), self.chip_left);
        self.open_bus = (address >> 8) as u8;
        self.took_cycle(clocks);
        self.open_bus = self.load_other(entry, address);
        let mut value = u32::from(self.open_bus);
        if wide {
            if self.left <= 0 {
                self.due(clocks);
            }
            self.took_cycle(clocks);
            self.open_bus = self.load_other(entry, address + 1);
            value |= u32::from(self.open_bus) << 8;
        }
        (value, self.go_on_after(before, is_chip))
    }

    /// Writes to registers and to the chip's memory, as single steps do.
    #[inline(never)]
    fn write_elsewhere(&mut self, entry: u32, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32) {
        let kind = entry & KIND_MASK;
        let clocks = clocks_from(entry, address);
        if kind == KIND_REGISTERS && left > clocks as i32 * 2 {
            let [low, high, ..] = value.to_le_bytes();
            let write = match (address & 0xFFFF, wide) {
                (0x2116, true) => Some(VramWrite::Address(value as u16)),
                (0x2118, true) => Some(VramWrite::Word(value as u16)),
                (0x2118, false) => Some(VramWrite::Low(low)),
                (0x2119, _) => Some(VramWrite::High(low)),
                _ => None,
            };
            if let Some(write) = write {
                self.take(left);
                if self.write_vram(write, clocks, 1 + u32::from(wide), if wide { high } else { low }) {
                    if wide && address & 1 != 0 {
                        // Star Fox does this, and always writes the same to the next register.
                        self.write_b(0x1A, high);
                    }
                    return (0, self.left);
                }
            }
        }
        let last = (address & 0xFFFF) + u32::from(wide);
        let is_chip = kind == KIND_CHIP || kind == KIND_REGISTERS && matches!(address & 0xF800, 0x3000);
        // Neither the registers that switch interrupts nor the ones that say where the ROM is.
        let is_here = match kind {
            KIND_REGISTERS if is_chip => self.chip.is_some() && last < 0x3800,
            KIND_REGISTERS => {
                matches!(address & 0xFFFF, 0x2100..=0x2183 | 0x4202..=0x4206 | 0x4300..=0x437F)
                    && matches!(last, 0x2100..=0x2183 | 0x4202..=0x4206 | 0x4300..=0x437F)
            }
            KIND_CHIP | KIND_RAM => last & OFFSET != 0 || !wide,
            _ => false,
        };
        // Nothing can be due before the last cycle begins.
        if !is_here || left <= if wide { clocks as i32 } else { 0 } {
            return (NOWHERE, left);
        }
        self.take(left);
        if is_chip && !self.exact {
            let clock = self.master_clock();
            let (rom, ram) = self.cartridge.memories();
            if let Some(chip) = &mut self.chip
                && chip.write_unseen(address, value as u16, wide, clock, rom, ram)
            {
                return (0, after(left, clocks, wide));
            }
        }
        let before = (self.inputs(), self.chip_left);
        let [low, high, ..] = value.to_le_bytes();
        self.open_bus = low;
        self.took_cycle(clocks);
        self.store_other(entry, address, low);
        if wide {
            if self.left <= 0 {
                self.due(clocks);
            }
            self.open_bus = high;
            self.took_cycle(clocks);
            self.store_other(entry, address + 1, high);
        }
        (0, self.go_on_after(before, is_chip))
    }

    /// Writes to VRAM's ports while nothing is due, as programs do with the picture off. False if nothing was done.
    #[inline(never)]
    fn write_vram(&mut self, write: VramWrite, clocks: u32, cycles: u32, last: u8) -> bool {
        let at = Beam::new(self.line.number, (self.clock() - self.line.start) as u16 + clocks as u16);
        if !self.ppu.write_vram(write, at) {
            return false;
        }
        self.log.vram(write, at);
        self.left -= (clocks * cycles) as i32;
        self.cycles = self.cycles.wrapping_add(cycles);
        self.open_bus = last;
        true
    }

    /// The clocks that are left after something else than plain memory was used. There are none if the stretch has
    /// to end, as an interrupt or the memory is not as `before`.
    #[inline]
    fn go_on_after(&mut self, before: (Interrupts, Left), is_chip: bool) -> i32 {
        if is_chip {
            self.stretch.is_ready = self.is_chip_ready();
        }
        if before != (self.inputs(), self.chip_left) {
            self.stretch.unused = core::mem::take(&mut self.left);
        }
        self.left
    }
}

impl Memory for Bus {
    const IDLE: u32 = 6;

    #[inline(always)]
    fn polls(&self) -> bool {
        self.has_read_port
    }

    #[inline(never)]
    fn page<'a>(&mut self, address: u32, rom: &'a [u8]) -> Option<Page<'a>> {
        let entry = self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        let start = entry & START_MASK;
        let is_main = match entry & KIND_MASK {
            KIND_MAIN => true,
            KIND_ROM => false,
            KIND_CHIP_ROM if self.chip_left.rom => false,
            _ => return None,
        };
        self.stretch.code = is_main.then_some(start);
        let code = if is_main { &[] } else { rom.get(start as usize..(start + OFFSET + 1) as usize)? };
        Some(Page { start: (address & !OFFSET) as u16, code, fetch: clocks_from(entry, address) })
    }

    #[inline(never)]
    fn code(&self, at: u32) -> Option<u32> {
        if at > OFFSET - 3 {
            return None;
        }
        self.main.get((self.stretch.code? + at) as usize..)?.first_chunk().copied().map(u32::from_le_bytes)
    }

    #[inline(never)]
    fn go_on(&mut self, left: i32, clocks: u32, irq: bool) -> Option<i32> {
        if self.stretch.unused != 0 {
            return None;
        }
        self.take(left);
        let before = self.chip_left;
        self.due(clocks);
        let inputs = self.inputs();
        if self.left < SHORTEST_STRETCH
            || self.frames != self.stretch.frames
            || inputs.nmi
            || inputs.irq && irq
            || before != self.chip_left
        {
            // The stretch gives back what it had left, which is not for the event that is next now.
            self.stretch.unused = self.left - left;
            self.left = left;
            return None;
        }
        self.stretch.is_ready = self.is_chip_ready();
        Some(self.left)
    }

    #[inline(never)]
    fn read(&mut self, address: u32, wide: bool, left: i32) -> (u32, i32) {
        let entry = self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        let from = match entry & KIND_MASK {
            KIND_MAIN => &self.main[..],
            KIND_ROM => self.cartridge.memories().0,
            KIND_CHIP_ROM if self.chip_left.rom => self.cartridge.memories().0,
            _ => return self.read_elsewhere(entry, address, wide, left),
        };
        if wide && address & OFFSET == OFFSET {
            return (NOWHERE, left);
        }
        value(from, (entry & START_MASK | address & OFFSET) as usize, wide, entry & SPEED_MASK, left)
    }

    #[inline(never)]
    fn write(&mut self, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32) {
        let entry = self.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        if entry & KIND_MASK != KIND_MAIN {
            return self.write_elsewhere(entry, address, value, wide, left);
        }
        if wide && address & OFFSET == OFFSET {
            return (NOWHERE, left);
        }
        let at = (entry & START_MASK | address & OFFSET) as usize;
        put(&mut self.main[..], at, value, wide, entry & SPEED_MASK, left)
    }

    #[inline(always)]
    fn read_low(&mut self, address: u32, wide: bool, left: i32) -> (u32, i32) {
        let at = address as usize;
        if at < LOW_MEMORY - 1 {
            value(&self.main[..LOW_MEMORY], at, wide, LOW_SPEED, left)
        } else {
            Memory::read(self, address, wide, left)
        }
    }

    #[inline(always)]
    fn write_low(&mut self, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32) {
        let at = address as usize;
        if at < LOW_MEMORY - 1 {
            put(&mut self.main[..LOW_MEMORY], at, value, wide, LOW_SPEED, left)
        } else {
            Memory::write(self, address, value, wide, left)
        }
    }
}

/// The bus for a time around that is recorded. Everything happens as without it.
struct Recorder<'a> {
    bus: &'a mut Bus,
    writes: &'a mut [Write; MOST_WRITES],
    count: usize,
    clocks: Time,
    last: Time,
    cycles: u32,
    open_bus: u8,
    inputs: Interrupts,
    /// Whether it can still be a wait.
    is_still: bool,
    watch: &'a mut Watch,
}

impl Recorder<'_> {
    fn took(&mut self, clocks: Time) {
        self.last = self.clocks;
        self.clocks += clocks;
        self.cycles += 1;
    }

    /// Checks whether reading `address` at `read_clock` can be part of a passed wait, updating
    /// `self.watch` and `self.is_still`. `true` is that the SA-1 can change it, so that the value counts.
    #[inline]
    fn check_read(&mut self, address: u32, read_clock: Time) -> bool {
        if !self.is_still {
            return false;
        }
        let entry = self.bus.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        match entry & KIND_MASK {
            KIND_MAIN | KIND_ROM | KIND_RAM => false,
            _ => self.check_read_other(entry, address, read_clock),
        }
    }

    #[inline(never)]
    fn check_read_other(&mut self, entry: u32, address: u32, read_clock: Time) -> bool {
        let clock = self.bus.clock_of(read_clock);
        match entry & KIND_MASK {
            KIND_ROM_PARTIAL => {
                if self.bus.cartridge.rom((entry & START_MASK) | (address & OFFSET)).is_none() {
                    self.is_still = false;
                }
                false
            }
            KIND_CHIP | KIND_CHIP_ROM | KIND_CHIP_NEW => {
                let (rom, ram) = self.bus.cartridge.memories();
                if self.bus.chip.as_ref().is_some_and(|chip| chip.is_still(address, rom)) {
                    false
                } else if self.cycles > 0
                    && read_clock < self.bus.next
                    && self
                        .bus
                        .chip
                        .as_ref()
                        .is_some_and(|chip| chip.is_still_now(address, clock, rom, ram))
                {
                    self.watch.sa1_wait = true;
                    false
                } else {
                    self.is_still = self.cycles > 0;
                    self.is_still
                }
            }
            KIND_REGISTERS => {
                let low = address as u16;
                let is_chip = self.bus.has_chip_register(low);
                if self.cycles == 0 || read_clock >= self.bus.next && !is_chip {
                    self.is_still = false;
                    return false;
                }
                match low {
                    0x4212 => {
                        let bits = self.bus.hvbjoy_bits_at(read_clock);
                        match self.watch.hvbjoy {
                            None => self.watch.hvbjoy = Some(bits),
                            Some(prev) if prev == bits => {}
                            _ => self.is_still = false,
                        }
                        false
                    }
                    0x2140..=0x217F if !self.bus.exact => true,
                    0x4210 => {
                        if !self.bus.nmi_flag && read_clock < self.bus.nmi_at {
                            self.watch.rdnmi = true;
                        } else {
                            self.is_still = false;
                        }
                        false
                    }
                    _ if is_chip => {
                        let (rom, ram) = self.bus.cartridge.memories();
                        let reg_addr = u32::from(low);
                        if read_clock < self.bus.next && self
                            .bus
                            .chip
                            .as_ref()
                            .is_some_and(|chip| chip.is_still_now(reg_addr, clock, rom, ram))
                        {
                            self.watch.sa1_wait = true;
                            false
                        } else {
                            true
                        }
                    }
                    _ => {
                        self.is_still = false;
                        false
                    }
                }
            }
            _ => {
                self.is_still = false;
                false
            }
        }
    }

    /// Whether main memory is as it was before all the writes.
    fn left_memory(&self) -> bool {
        let writes = &self.writes[..self.count];
        writes.iter().enumerate().all(|(index, write)| {
            let is_first = writes[..index].iter().all(|earlier| earlier.at != write.at);
            !is_first || self.bus.main[write.at] == write.before
        })
    }
}

impl crate::cpu::Bus for Recorder<'_> {
    fn read(&mut self, address: u32) -> u8 {
        let clocks = self.bus.clocks(address)as Time;
        let is_watched = self.check_read(address, self.bus.clock() + clocks);
        self.took(clocks);
        self.open_bus = crate::cpu::Bus::read(self.bus, address);
        if is_watched && let 0x2140..=0x217F = address & 0x40_FFFF {
            self.is_still &= self.watch.ports.add(address, self.open_bus);
        } else if is_watched {
            let (_, ram) = self.bus.cartridge.memories();
            self.is_still &= self.bus.chip.as_ref().is_some_and(|chip| {
                chip.watch(&mut self.watch.sa1, address, self.open_bus, ram)
            });
        }
        self.open_bus
    }

    fn read_vector(&mut self, address: u32) -> u8 {
        self.is_still = false;
        self.bus.read_vector(address)
    }

    fn write(&mut self, address: u32, value: u8) {
        let entry = self.bus.pages[(address >> PAGE_BITS) as usize & (PAGES - 1)];
        match (entry & KIND_MASK, self.writes.get_mut(self.count)) {
            (KIND_MAIN, Some(write)) => {
                let at = ((entry & START_MASK) | (address & OFFSET)) as usize & (MAIN_MEMORY - 1);
                *write = Write { at, before: self.bus.main[at], value };
                self.count += 1;
            }
            // The same as before to a sound port changes nothing. Programs do so until the other side answers.
            (KIND_REGISTERS, _)
                if !self.bus.exact
                    && matches!(address & 0xFFFF, 0x2140..=0x217F)
                    && self.bus.sent[address as usize & 3] == value => {}
            _ => self.is_still = false,
        }
        self.took(self.bus.clocks(address) as Time);
        self.open_bus = value;
        crate::cpu::Bus::write(self.bus, address, value);
    }

    fn idle(&mut self) {
        self.took(6);
        self.bus.idle();
    }

    fn interrupts(&mut self) -> Interrupts {
        let inputs = self.bus.interrupts();
        self.is_still &= inputs == self.inputs;
        inputs
    }

    fn acknowledge_nmi(&mut self) {
        self.is_still = false;
        self.bus.acknowledge_nmi();
    }
}

impl Bus {
    /// Runs common instructions up to one that is not, an interrupt or the end of the picture. `true` is that it
    /// went back somewhere.
    #[inline]
    fn stretch(&mut self, cpu: &mut Cpu, rom: &[u8]) -> bool {
        let inputs = self.inputs();
        if self.left < SHORTEST_STRETCH || inputs.nmi || inputs.irq && cpu.p & flag::I == 0 {
            return false;
        }
        self.stretch = Stretch { code: None, is_ready: self.is_chip_ready(), frames: self.frames, unused: 0 };
        let done = cpu.stretch(self, rom, self.left);
        self.take(done.left);
        self.left += self.stretch.unused;
        done.went_back
    }

    /// The bytes of the program at an address.
    fn program<const N: usize>(&mut self, location: u32) -> Option<&[u8; N]> {
        let entry = self.pages[(location >> PAGE_BITS) as usize & (PAGES - 1)];
        let memory = match entry & KIND_MASK {
            KIND_MAIN => &self.main[..],
            KIND_ROM | KIND_CHIP_ROM => self.cartridge.memories().0,
            _ => return None,
        };
        let at = (entry & START_MASK | location & OFFSET) as usize;
        memory.get(at..at + N)?.first_chunk()
    }

    /// The wait at which the processor is, if it is one of those that games mostly have: a comparison of a port
    /// with a register or a byte of the direct page, and BNE back to it. It changes nothing but what
    /// it sets again the next time.
    fn port_wait(&mut self, cpu: &Cpu) -> Option<PortWait> {
        let location = cpu.location();
        let entry = self.pages[(location >> PAGE_BITS) as usize & (PAGES - 1)];
        let code: [u8; 8] = *self.program(location)?;
        let (narrow_a, narrow_x) = (cpu.p & flag::M != 0, cpu.p & flag::X != 0);
        // Its bytes, its cycles without those, the clocks of what it reads after the port, and the value.
        let (bytes, more, then, value) = match code {
            [0xCD, _, _, 0xD0, 0xFB, ..] if narrow_a => (5, 2, 0, cpu.a as u8),
            [0xEC, _, _, 0xD0, 0xFB, ..] if narrow_x => (5, 2, 0, cpu.x as u8),
            [0xCC, _, _, 0xD0, 0xFB, ..] if narrow_x => (5, 2, 0, cpu.y as u8),
            // This one gives up at some time: CMP, BEQ to its end, DEX, BNE.
            [0xCD, _, _, 0xF0, 0..=0x7F, 0xCA, 0xD0, 0xF8] if narrow_a => (8, 3, 6, cpu.a as u8),
            [0xCF, _, _, 0, 0xD0, 0xFA, ..] if narrow_a => (6, 2, 0, cpu.a as u8),
            [0xAD, _, _, 0x45, direct, 0xD0, 0xF9, _] if narrow_a && cpu.d & 0xFF == 0 => {
                let at = usize::from(cpu.d) + usize::from(direct);
                let value = self.main[..LOW_MEMORY as usize].get(at)?;
                (7, 3, LOW_SPEED as Time, *value)
            }
            _ => return None,
        };
        let has_registers = code[0] == 0xCF || cpu.dbr & 0x40 == 0;
        if cpu.e || !has_registers || !matches!((code[1], code[2]), (0x40..=0x7F, 0x21)) {
            return None;
        }
        let fetch = clocks_from(entry, location) as Time;
        let first = if code[0] == 0xCF { 4 } else { 3 };
        // The port and the cycle in which it goes back take 6.
        Some(PortWait {
            port: usize::from(code[1] & 3),
            value,
            clocks: bytes * fetch + 12 + then,
            read: first * fetch + 6,
            cycles: bytes as u32 + more,
            counts: code[3] == 0xF0,
        })
    }

    /// Passes a wait for the sound side, but for the last time around or two.
    fn pass_port_wait(&mut self, wait: &PortWait, frame: u32, cpu: &mut Cpu) {
        let inputs = self.inputs();
        let mask = if cpu.p & flag::X != 0 { 0xFF } else { 0xFFFF };
        // How many times around come before the last one.
        let mut most = if wait.counts { Time::from(cpu.x.wrapping_sub(1) & mask) } else { NEVER };
        while !self.exact && self.left > 0 && self.frames == frame && self.inputs() == inputs {
            let until = self.clock_of(self.next);
            let there = self.sound.run_until_port(wait.port, wait.value, self.master_clock(), until);
            let there = self.time_of(there);
            if there < self.next {
                let clocks = there - self.clock() - wait.read;
                let times = if clocks > 0 { (clocks - 1) / wait.clocks + 1 } else { 0 };
                let times = times.min(self.left / wait.clocks).min(most);
                self.pass(times * wait.clocks);
                self.cycles = self.cycles.wrapping_add(times as u32 * wait.cycles);
                most -= times;
                break;
            }
            let times = self.left / wait.clocks;
            if times >= most {
                self.pass(most * wait.clocks);
                most = 0;
                break;
            }
            most -= times;
            // As in other waits, this can be a part of a round too early or too late.
            self.jump();
        }
        if wait.counts {
            cpu.x = (most + 1) as u16 & mask;
        }
    }

    /// The low byte of the line that the processor waits for, if it does as Star Fox while it loads:
    ///
    /// ```text
    /// wait: SEP #$20
    ///       LDA $2137    ; latches the counters
    ///       LDA $213D
    ///       XBA
    ///       LDA $213D
    ///       XBA
    ///       CMP $xxxx
    ///       BNE wait
    /// ```
    fn line_wait(&mut self, cpu: &Cpu) -> Option<u8> {
        let &[0xE2, 0x20, 0xAD, 0x37, 0x21, 0xAD, 0x3D, 0x21, 0xEB, 0xAD, 0x3D, 0x21, 0xEB, 0xCD, low, high, 0xD0, 0xEE] =
            self.program(cpu.location())?
        else {
            return None;
        };
        if self.exact || cpu.e || cpu.dbr & 0x40 != 0 {
            return None;
        }
        self.main[..LOW_MEMORY].get(usize::from(u16::from_le_bytes([low, high]))).copied()
    }

    /// Passes a wait for a line up to its start.
    fn pass_line_wait(&mut self, line: u8, frame: u32) {
        let inputs = self.inputs();
        while self.left > 0 && self.frames == frame && self.inputs() == inputs && self.line.number as u8 != line {
            // As in other waits, this can be a part of a round too early or too late.
            self.jump();
        }
    }

    /// The wait for the SA-1's message at which the processor is, if it is that.
    fn message_wait(&mut self, cpu: &Cpu) -> Option<MessageWait> {
        if self.exact || self.chip.as_ref()?.sa1().is_none() {
            return None;
        }
        let location = cpu.location();
        let [0x2C, 0x00, 0x23, 0xF0, 0xFB, 0x2C, low, high @ 0x30..=0x37, branch @ (0x10 | 0x30), 0xF6] =
            *self.program(location)?
        else {
            return None;
        };
        // The byte after $2300 is not there, and reads as the one before it. Messages are in the low bits.
        let mask = cpu.a as u8;
        if cpu.e || cpu.p & flag::M != 0 || cpu.dbr & 0x40 != 0 || low == 0xFF || cpu.a > 0xF {
            return None;
        }
        Some(MessageWait {
            mask,
            flag: u16::from_le_bytes([low, high & 7]),
            waits_for: branch == 0x30,
            fetch: self.clocks(location) as Time,
        })
    }

    /// Passes a wait for the SA-1's message, but for the last time around.
    fn pass_message_wait(&mut self, wait: &MessageWait, frame: u32) {
        let inputs = self.inputs();
        while self.left > 0 && self.frames == frame && self.inputs() == inputs {
            let Some(sa1) = self.chip.as_ref().and_then(|chip| chip.sa1()) else { return };
            let Some((watched, has_message)) = sa1.message_wait(wait.mask, wait.flag, wait.waits_for) else { return };
            // Each round reads its program, and two bytes and a cycle to go back for each half. They take 6 clocks.
            let (round, read, cycles) = match has_message {
                false => (5 * wait.fetch + 18, 3 * wait.fetch + 6, 8),
                true => (10 * wait.fetch + 30, 8 * wait.fetch + 18, 15),
            };
            let ahead = self.run_chip_ahead(&watched);
            if ahead >= self.next {
                // As in other waits, this can be a part of a round too early or too late.
                self.jump();
                continue;
            }
            if ahead == 0 {
                // The chip's DMA writes too.
                return;
            }
            let there = (ahead + 1).max(self.clock());
            let clocks = there - self.clock() - read;
            let times = if clocks > 0 { (clocks - 1) / round + 1 } else { 0 };
            let times = times.min(self.left / round);
            self.pass(times * round);
            self.cycles = self.cycles.wrapping_add(times as u32 * cycles);
            // Now it is as after the change. The chip then most likely waits for an answer, and runs up to there.
            let clock = self.clock_of(there);
            if let Some(chip) = &mut self.chip {
                let (rom, ram) = self.cartridge.memories();
                chip.turn(clock, rom, ram);
            }
            self.look_at_chip();
        }
    }

    /// Passes the time until the picture ends, or an interrupt comes.
    fn pass_picture(&mut self, frame: u32) {
        let inputs = self.inputs();
        while self.left > 0 && self.frames == frame && self.inputs() == inputs {
            self.jump();
        }
    }

    /// Both interrupts as they were when the last event came.
    fn inputs(&self) -> Interrupts {
        Interrupts { nmi: self.nmi_latch, irq: self.irq_flag || self.chip_irq }
    }

    /// Goes to the next time at which something is due, and does it.
    fn jump(&mut self) {
        let clocks = self.left;
        self.pass(clocks);
        self.cycles = self.cycles.wrapping_add(clocks as u32 / 8);
        self.due(8);
    }

    /// Passes the cycles of WAI before which nothing is due, and says how many there were.
    fn pass_wai(&mut self) -> u32 {
        if self.left <= 0 || self.inputs() != Interrupts::default() {
            return 0;
        }
        let cycles = (self.left as u32).div_ceil(6);
        self.pass((cycles * 6) as Time);
        self.cycles = self.cycles.wrapping_add(cycles);
        cycles
    }

    /// Writes to main memory, without time.
    fn write_again(&mut self, writes: &[Write]) {
        for write in writes {
            self.main[write.at] = write.value;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::cartridge::{Map, tests::rom};
    use crate::{Console, Log};

    #[test]
    fn waits_for_a_line_are_passed_and_end_in_it() {
        let wait = [0xE2, 0x20, 0xAD, 0x37, 0x21, 0xAD, 0x3D, 0x21, 0xEB, 0xAD, 0x3D, 0x21, 0xEB, 0xCD, 0xDB, 0x16, 0xD0, 0xEE];
        // For lines 222 and 10 in turn, and it counts them: LDA #, STA $16DB, the wait, INC $10 or $11.
        let turn = |line, count| [&[0xA9, line, 0x8D, 0xDB, 0x16][..], &wait, &[0xE6, count]].concat();
        let mut program = [&[0x18, 0xFB, 0xE2, 0x30][..], &turn(222, 0x10), &turn(10, 0x11)].concat();
        program.extend([0x80, (-(program.len() as i8 - 4) - 2) as u8]);
        let mut rom = rom(1 << 20, Map::LoRom, 0, 0);
        rom[..program.len()].copy_from_slice(&program);
        rom[0x7FFC..0x7FFE].copy_from_slice(&0x8000u16.to_le_bytes());
        let [fast, slow] = [false, true].map(|off| {
            let mut console = Console::load(&rom).unwrap();
            console.waits.off = off;
            let mut log = Log::new();
            let counts = (0..20).map(|_| {
                console.run_frame([0; 2], &mut log);
                [console.main_memory()[0x10], console.main_memory()[0x11]]
            });
            (counts.collect::<alloc::vec::Vec<_>>(), console.waits.passed[1])
        });
        assert_eq!(fast.0, slow.0);
        assert!(fast.0[19][0] >= 19 && fast.0[19][1] >= 19, "{:?}", fast.0);
        // A picture has about 45,000 cycles.
        assert!(fast.1 > 600_000 && slow.1 == 0, "{} and {} cycles were passed", fast.1, slow.1);
    }

    /// Donkey Kong Country reads the product as soon as it is there.
    #[test]
    fn products_are_there_after_8_cycles_with_fast_rom() {
        // CLC, XCE, SEP #$20, LDA #1, STA $420D, JML $80800D, REP #$20.
        let start = [0x18, 0xFB, 0xE2, 0x20, 0xA9, 1, 0x8D, 0x0D, 0x42, 0x5C, 0x0D, 0x80, 0x80, 0xC2, 0x20];
        // LDA #$28FF, STA $4202, LDA $4216 twice, STA $10, BRA to the first.
        let around = [0xA9, 0xFF, 0x28, 0x8D, 0x02, 0x42, 0xAD, 0x16, 0x42, 0xAD, 0x16, 0x42, 0x85, 0x10, 0x80, 0xF0];
        let program = [&start[..], &around].concat();
        let mut rom = rom(1 << 20, Map::LoRom, 0, 0);
        rom[..program.len()].copy_from_slice(&program);
        rom[0x7FFC..0x7FFE].copy_from_slice(&0x8000u16.to_le_bytes());
        for off in [true, false] {
            let mut console = Console::load(&rom).unwrap();
            console.waits.off = off;
            console.run_frame([0; 2], &mut Log::new());
            assert_eq!(console.main_memory()[0x10..0x12], (0xFF * 0x28u16).to_le_bytes(), "single steps: {off}");
        }
    }

    /// Star Fox writes its graphics word by word while the picture is off.
    #[test]
    fn words_come_to_the_picture_chip_on_both_sides() {
        // CLC, XCE, SEP #$20, LDA #$80, STA $2100, STA $2115, REP #$30, LDA #$1234, STA $2116, LDX #$1000.
        let start = [0x18, 0xFB, 0xE2, 0x20, 0xA9, 0x80, 0x8D, 0, 0x21, 0x8D, 0x15, 0x21, 0xC2, 0x30, 0xA9, 0x34, 0x12, 0x8D, 0x16, 0x21, 0xA2, 0, 0x10];
        // TXA, STA $2118, XBA, STA $2118, DEX, BNE to the first. Then only the low byte: SEP #$20, STA $2118.
        let around = [0x8A, 0x8D, 0x18, 0x21, 0xEB, 0x8D, 0x18, 0x21, 0xCA, 0xD0, 0xF5, 0xE2, 0x20, 0x8D, 0x18, 0x21];
        // With addresses, from $5000 down: REP #$20, LDX #$5000, STX $2116, STX $2118, DEX, CPX #$4000, BNE to STX.
        let placed = [0xC2, 0x20, 0xA2, 0, 0x50, 0x8E, 0x16, 0x21, 0x8E, 0x18, 0x21, 0xCA, 0xE0, 0, 0x40, 0xD0, 0xF4];
        // Bytes at $6000: LDX #$6000, STX $2116, LDX #$1000, SEP #$20, TXA, STA $2118, XBA, STA $2119, DEX, BNE to TXA.
        let single = [0xA2, 0, 0x60, 0x8E, 0x16, 0x21, 0xA2, 0, 0x10, 0xE2, 0x20, 0x8A, 0x8D, 0x18, 0x21, 0xEB, 0x8D, 0x19, 0x21, 0xEB, 0xCA, 0xD0, 0xF4];
        // Words to both ports in turn: REP #$20, LDX #$800, TXA, STA $2118, STA $2119, DEX, BNE to TXA. It stays.
        let odd = [0xC2, 0x20, 0xA2, 0, 0x08, 0x8A, 0x8D, 0x18, 0x21, 0x8D, 0x19, 0x21, 0xCA, 0xD0, 0xF6, 0x80, 0xFE];
        let program = [&start[..], &around, &placed, &single, &odd].concat();
        let mut rom = rom(1 << 20, Map::LoRom, 0, 0);
        rom[..program.len()].copy_from_slice(&program);
        rom[0x7FFC..0x7FFE].copy_from_slice(&0x8000u16.to_le_bytes());
        let mut words = alloc::vec![0u16; 0x8000];
        for (n, x) in (1..=0x1000u16).rev().enumerate() {
            words[0x1234 + 2 * n] = x;
            words[0x1235 + 2 * n] = x.swap_bytes();
        }
        words[0x3234] = 0;
        for x in 0x4001..=0x5000u16 {
            words[usize::from(x)] = x;
        }
        let mut both = alloc::vec![];
        for off in [true, false] {
            let mut console = Console::load(&rom).unwrap();
            let mut painter = crate::Painter::new(console.video());
            console.waits.off = off;
            let mut log = Log::new();
            for _ in 0..8 {
                console.run_frame([0; 2], &mut log);
                painter.follow(&log, true, |_| ());
            }
            assert!(console.bus.ppu.vram()[..0x6000] == words[..0x6000], "words, single steps: {off}");
            assert!(console.bus.ppu.vram() == painter.vram(), "both sides, single steps: {off}");
            words.copy_from_slice(console.bus.ppu.vram());
            assert!([0x6000..0x7000, 0x7000..0x8000].iter().all(|part| words[part.clone()].iter().any(|&word| word > 0xFF)));
            both.push(words.clone());
        }
        assert!(both[0] == both[1], "bytes");
    }
}
