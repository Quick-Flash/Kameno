/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The sound side: the sound processor, its memory, timers and ports, and the S-DSP.
//!
//! **It only runs when something could tell.** The main processor brings it up to its own time before
//! it uses a port, and at the end of a frame ([`Sound::catch_up`]). It never runs past that time,
//! as the sound processor can stop after any cycle. Within that:
//!
//! - **The sound processor does whole instructions** while there is time for the longest one.
//! - **The S-DSP is behind it,** and catches up before something could tell ([`late`]).
//! - **Waits are passed** ([`wait`]).
//!
//! [`Sound::set_exact`] does none of these.
//!
//! The documents are the SNESdev Wiki's "S-SMP" (<https://snes.nesdev.org/wiki/S-SMP>) and "Timing",
//! and "SNES APU Memory and I/O Map" and "SNES APU SPC700 I/O Ports" in fullsnes
//! (<https://problemkaputt.de/fullsnes.htm>). What is not there, or a guess:
//!
//! - **The clock is 1.024 MHz,** which is what its crystal says. Consoles that people measured
//!   are up to about 0.5% faster, and no two are the same. A fixed ratio to the main clock keeps
//!   the console deterministic. This one is a choice.
//! - A port that is read and written at the same time gives one of the two values, and not both
//!   with OR.
//! - TEST's waits, and what it does to reading memory, are missing. Only whether memory can be
//!   written and the timers run is there. The S-DSP can always write.
//! - What memory has when the console is turned on is one pattern that was seen: 32 bytes of 0 and 32 of
//!   $FF, again and again. Other chips have others.

#[allow(unused_imports)]
use alloc::{borrow::ToOwned, boxed::Box, format, string::{String, ToString}, vec, vec::Vec};

mod late;
mod stretch;
mod timer;
mod wait;

use crate::dsp::{Dsp, RAM_SIZE};
use crate::spc::{Bus, Spc700};

use crate::boot;
use crate::cartridge::Video;
use late::{Flags, Late};
use timer::Timer;
use wait::{Wait, registers};

/// Room for 2,048 samples, left and right. A frame has at most about 650.
const SAMPLES: usize = 2 * 2048;

/// TEST when the console is turned on: memory can be written, and the timers run.
const TEST: u8 = 0x0A;

/// The sound processor's cycles for each master clock, as a fraction. The main clock is 945/44 MHz
/// with NTSC, and 21.28137 MHz with PAL ("Timing").
const fn ratio(video: Video) -> (u32, u32) {
    match video {
        // 1,024,000 * 44 / 945,000,000
        Video::Ntsc => (5_632, 118_125),
        // 1,024,000 / 21,281,370
        Video::Pal => (102_400, 2_128_137),
    }
}

/// All of the sound side.
#[derive(Clone, Debug)]
pub struct Sound {
    cpu: Spc700,
    rest: Rest,
    ratio: (u32, u32),
    /// The master clock that it was last brought up to.
    clock: u64,
    /// What is left of a cycle, in parts of the ratio.
    part: u32,
    /// A switch: see [`Sound::set_exact`].
    exact: bool,
    /// The cycle that it was last brought up to. The sound processor can be past it, by a part of an
    /// instruction, if `is_loose`.
    due: u64,
    is_loose: bool,
    wait: Wait,
}

/// What the main processor read from the ports.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PortsRead([Option<u8>; 4]);

impl PortsRead {
    pub(crate) const NONE: Self = Self([None; 4]);

    pub(crate) const fn is_empty(&self) -> bool {
        matches!(self.0, [None, None, None, None])
    }

    /// Adds a byte. False if there was another value before.
    pub(crate) fn add(&mut self, port: u32, value: u8) -> bool {
        *self.0[port as usize & 3].get_or_insert(value) == value
    }

    fn is_same(&self, ports: [u8; 4]) -> bool {
        self.0.iter().zip(ports).all(|(read, port)| read.is_none_or(|read| read == port))
    }
}

/// What the sound processor is connected to.
#[derive(Clone, Debug)]
struct Rest {
    ram: Box<[u8; RAM_SIZE]>,
    dsp: Dsp,
    /// The cycles since the console was turned on. During one, it is how many came before it. So the
    /// timers tick in the same cycles as the S-DSP's steps that they belong to (snes-dsp, "Power-on
    /// and reset").
    now: u64,
    timers: [Timer; 3],
    /// What each side wrote for the other one.
    to_sound: [u8; 4],
    to_main: [u8; 4],
    dsp_address: u8,
    test: u8,
    /// Whether our boot program is at $FFC0.
    boot: bool,
    samples: Vec<i16>,
    /// How far the S-DSP is behind. It is not behind when a state is saved.
    late: Late,
    /// The pages where reads need the slow path (echo writes or active boot ROM).
    read_flags: Flags,
    /// The pages where writes need the slow path (S-DSP reads/writes or protected RAM).
    write_flags: Flags,
    /// Whether anything changed, or could, since a [`Wait`] last looked, and the timers that were
    /// read and had nothing (bits).
    changed: bool,
    timers_read: u8,
    /// Whether the main processor waits for a port, and whether one changed since. Then nothing more runs.
    ends_at_port: bool,
    has_ended: bool,
    /// How many cycles of waits were passed, for tests.
    passed: u64,
}

impl Sound {

    /// The sound side as it is turned on, at master clock 0.
    #[must_use]
    pub fn new(video: Video) -> Self {
        let mut ram = Box::new([0; RAM_SIZE]);
        for (at, byte) in ram.iter_mut().enumerate() {
            *byte = if at & 0x20 == 0 { 0 } else { 0xFF };
        }
        let rest = Rest {
            ram,
            dsp: Dsp::new(),
            now: 0,
            timers: [Timer::new(7), Timer::new(7), Timer::new(4)],
            to_sound: [0; 4],
            to_main: [0; 4],
            dsp_address: 0xFF,
            test: TEST,
            boot: true,
            samples: Vec::with_capacity(SAMPLES),
            late: Late::at(0),
            read_flags: Flags::ALL,
            write_flags: Flags::ALL,
            changed: false,
            timers_read: 0,
            ends_at_port: false,
            has_ended: false,
            passed: 0,
        };
        let cpu = Spc700::new(boot_vector());
        Self {
            cpu,
            rest,
            ratio: ratio(video),
            clock: 0,
            part: 0,
            exact: false,
            due: 0,
            is_loose: false,
            wait: Wait::new(),
        }
    }

    /// For tests and tools: the sound processor and the S-DSP go in step, one cycle at a time, and no
    /// wait is passed. The result is the same.
    pub fn set_exact(&mut self, on: bool) {
        self.exact = on;
    }

    /// The sound processor always ends its instruction, so it can be up to 11 cycles too far. That saves the slow
    /// single cycles whenever the main processor uses a port. Nobody can hear or see it.
    pub(crate) fn set_loose(&mut self, on: bool) {
        self.is_loose = on;
    }

    /// Runs on for as long as the ports have what the main processor read, and says until when that is.
    pub(crate) fn run_ahead(&mut self, read: &PortsRead, until: u64) -> u64 {
        while self.clock < until && read.is_same(self.rest.to_main) {
            self.rest.ends_at_port = true;
            self.run_to(until);
            self.rest.ends_at_port = false;
            if core::mem::take(&mut self.rest.has_ended) {
                self.go_back(self.due.saturating_sub(self.rest.now));
            }
        }
        self.clock
    }

    /// Runs on until a port has a value, but not past `until`, and says when that was.
    pub(crate) fn run_until_port(&mut self, port: usize, value: u8, until: u64) -> u64 {
        while self.clock < until && self.rest.to_main[port & 3] != value {
            self.rest.ends_at_port = true;
            self.run_to(until);
            self.rest.ends_at_port = false;
            if core::mem::take(&mut self.rest.has_ended) {
                self.go_back(self.due.saturating_sub(self.rest.now));
            }
        }
        self.clock
    }

    /// Takes cycles that did not run from the time that it was brought up to.
    fn go_back(&mut self, count: u64) {
        let (cycles, clocks) = self.ratio;
        self.due -= count;
        let (whole, part) = divide(self.part, count, clocks, cycles);
        self.clock -= whole;
        self.part = part;
    }

    /// Runs up to a master clock, which is not before the last one, with all that it made.
    #[cfg(test)]
    pub fn catch_up(&mut self, clock: u64) {
        self.run_to(clock);
        self.rest.finish();
    }

    /// As [`Sound::catch_up`], but only with the samples that are whole.
    pub(crate) fn finish_samples(&mut self, clock: u64) {
        self.run_to(clock);
        self.rest.finish_samples();
    }

    /// Runs up to a master clock, as far as the main processor can see it: the S-DSP can be behind.
    pub fn run_to(&mut self, clock: u64) {
        // It was run ahead.
        if clock <= self.clock {
            return;
        }
        let (cycles, clocks) = self.ratio;
        let (whole, part) = divide(self.part, clock - self.clock, cycles, clocks);
        self.clock = clock;
        self.due += whole;
        self.part = part;
        if self.exact {
            while self.rest.now < self.due && !self.rest.has_ended {
                self.exact_cycle();
            }
        } else {
            self.run();
        }
    }

    /// Runs the cycles that are due. The main processor changes nothing while they run.
    fn run(&mut self) {
        let Self { cpu, rest, wait, .. } = self;
        let end = self.due;
        while rest.now < end && !cpu.at_instruction_start() {
            rest.look_ahead(1);
            cpu.cycle(rest);
        }
        let most = u64::from(Spc700::MOST_CYCLES);
        // The last one may end later if that is allowed.
        let room = if self.is_loose { 1 } else { most };
        while rest.now + room <= end && !rest.has_ended && cpu.at_instruction_start() {
            rest.look_ahead(most);
            if stretch::stretch(cpu, rest, wait, end, room) {
                continue;
            }
            let pc = cpu.pc;
            cpu.instruction(rest);
            // Every loop goes back somewhere.
            if cpu.pc <= pc {
                wait.look(registers(cpu), rest, end);
            }
        }
        // Short tails can still run whole instructions when the next opcode fits.
        while rest.now < end && !rest.has_ended && cpu.at_instruction_start() {
            rest.look_ahead(1);
            let pc = cpu.pc;
            if !rest.read_flags.is_plain(pc.into()) || (pc & 0xFFF0) == 0x00F0 {
                break;
            }
            let bound = u64::from(Spc700::max_cycles(rest.ram[usize::from(pc)]));
            if rest.now + bound > end {
                break;
            }
            rest.look_ahead(bound);
            cpu.instruction(rest);
            if cpu.pc <= pc {
                wait.look(registers(cpu), rest, end);
            }
        }
        while rest.now < end && !rest.has_ended {
            rest.look_ahead(1);
            cpu.cycle(rest);
        }
    }

    /// One cycle, with the S-DSP in step.
    fn exact_cycle(&mut self) {
        // It uses the memory first in each cycle.
        self.rest.finish();
        self.rest.catch_up_to(self.rest.now + 1);
        self.cpu.cycle(&mut self.rest);
    }

    /// The main processor reads one of the four ports.
    pub fn read_port(&mut self, port: u32, clock: u64) -> u8 {
        self.run_to(clock);
        self.rest.to_main[port as usize & 3]
    }

    /// The main processor writes one.
    pub fn write_port(&mut self, port: u32, value: u8, clock: u64) {
        /// Master clocks of three cycles. Programs write several ports one after the other, and each start of
        /// the sound processor takes long.
        const NEAR: u64 = 64;
        if !self.is_loose || clock > self.clock + NEAR {
            self.run_to(clock);
        }
        let port = &mut self.rest.to_sound[port as usize & 3];
        self.rest.changed |= *port != value;
        *port = value;
    }

    /// Puts a program into memory and starts it.
    #[cfg(test)]
    pub(crate) fn start(&mut self, program: &[u8], at: u16) {
        self.rest.ram[usize::from(at)..][..program.len()].copy_from_slice(program);
        self.rest.boot = false;
        self.rest.sync_flags();
        self.cpu.reset(at);
        self.wait = Wait::new();
    }

    /// What was made since [`Sound::clear_samples`], left and right in turn. It is all there after
    /// [`Sound::catch_up`].
    #[must_use]
    pub fn samples(&self) -> &[i16] {
        &self.rest.samples
    }

    /// The master clock that it was last brought up to.
    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// Forgets these. If nobody does for longer than a frame, later ones are left out.
    pub fn clear_samples(&mut self) {
        self.rest.samples.clear();
    }
}

/// `(part + count * by) / through`, and what is left. Nearly all counts are small, and 64 bits take long.
#[inline]
fn divide(part: u32, count: u64, by: u32, through: u32) -> (u64, u32) {
    if let Ok(count) = u32::try_from(count)
        && let Some(all) = count.checked_mul(by).and_then(|all| all.checked_add(part))
    {
        return ((all / through).into(), all % through);
    }
    let all = u64::from(part) + count * u64::from(by);
    (all / u64::from(through), (all % u64::from(through)) as u32)
}

fn boot_vector() -> u16 {
    u16::from_le_bytes([boot::PROGRAM[0x3E], boot::PROGRAM[0x3F]])
}

impl Rest {
    #[inline(never)]
    fn read_register(&mut self, address: u16) -> u8 {
        match address {
            0xF2 => self.dsp_address,
            0xF3 => {
                if Dsp::is_status(self.dsp_address) {
                    self.catch_up_to(self.now + 1);
                    self.changed = true;
                }
                self.dsp.read(self.dsp_address)
            }
            0xF4..=0xF7 => self.to_sound[usize::from(address - 0xF4)],
            // They act as memory.
            0xF8 | 0xF9 => self.ram[usize::from(address)],
            0xFD..=0xFF => {
                let timer = address - 0xFD;
                let value = self.timers[usize::from(timer)].read(self.now);
                // Reading clears it.
                self.changed |= value != 0;
                self.timers_read |= 1 << timer;
                value
            }
            // The others can only be written.
            _ => 0,
        }
    }

    #[inline(never)]
    fn write_register(&mut self, address: u16, value: u8) {
        let now = self.now;
        self.changed |= match address {
            0xF2 => self.dsp_address != value,
            0xF3 => self.dsp.write_matters(self.dsp_address, value),
            0xF4..=0xF7 => self.to_main[usize::from(address - 0xF4)] != value,
            // They act as memory.
            0xF8 | 0xF9 => false,
            _ => true,
        };
        match address {
            0xF0 => {
                let before = self.test & 0x02;
                self.test = value;
                if value & 0x02 != before {
                    self.sync_flags();
                }
                let running = value & 0x09 == 0x08;
                self.timers.iter_mut().for_each(|timer| timer.set_running(running, now));
            }
            0xF1 => {
                for (bit, timer) in self.timers.iter_mut().enumerate() {
                    timer.set_on(value & 1 << bit != 0, now);
                }
                if value & 0x10 != 0 {
                    self.to_sound[..2].fill(0);
                }
                if value & 0x20 != 0 {
                    self.to_sound[2..].fill(0);
                }
                let boot = value & 0x80 != 0;
                if self.boot != boot {
                    self.boot = boot;
                    self.sync_flags();
                }
            }
            0xF2 => self.dsp_address = value,
            0xF3 if self.dsp.write_matters(self.dsp_address, value) => {
                self.catch_up_to(now + 1);
                self.dsp.write(self.dsp_address, value);
                if Dsp::decides_access(self.dsp_address) {
                    self.late.forget();
                }
            }
            0xF4..=0xF7 => {
                let port = &mut self.to_main[usize::from(address - 0xF4)];
                self.has_ended |= self.ends_at_port && *port != value;
                *port = value;
            }
            0xFA..=0xFC => self.timers[usize::from(address - 0xFA)].set_target(value, now),
            _ => {}
        }
    }

    #[inline(never)]
    fn read_slow(&mut self, address: u16) -> u8 {
        if self.late.is_written(address) {
            self.before_read(address);
        }
        let value = match address {
            0xF0..=0xFF => self.read_register(address),
            0xFFC0.. if self.boot => boot::PROGRAM[usize::from(address - 0xFFC0)],
            _ => self.ram[usize::from(address)],
        };
        self.now += 1;
        value
    }

    #[inline(never)]
    fn write_slow(&mut self, address: u16, value: u8) {
        // Writes to the ports and behind the boot program go to the memory too.
        if self.test & 0x02 != 0 {
            if self.late.is_used(address) {
                self.before_write(address, value);
            }
            let byte = &mut self.ram[usize::from(address)];
            self.changed |= *byte != value;
            *byte = value;
        }
        if let 0xF0..=0xFF = address {
            self.write_register(address, value);
        }
        self.now += 1;
    }
}

/// Each call is one cycle.
impl Bus for Rest {
    #[inline(always)]
    fn read(&mut self, address: u16) -> u8 {
        if self.read_flags.is_plain(address.into()) && (address & 0xFFF0) != 0x00F0 {
            let value = self.ram[usize::from(address)];
            self.now += 1;
            return value;
        }
        self.read_slow(address)
    }

    #[inline(always)]
    fn write(&mut self, address: u16, value: u8) {
        if self.write_flags.is_plain(address.into()) && (address & 0xFFF0) != 0x00F0 {
            let byte = &mut self.ram[usize::from(address)];
            self.changed |= *byte != value;
            *byte = value;
            self.now += 1;
            return;
        }
        self.write_slow(address, value);
    }

    #[inline(always)]
    fn idle(&mut self) {
        self.now += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The main processor's side: each use of a port takes some clocks.
    struct Main {
        sound: Sound,
        clock: u64,
    }

    impl Main {
        fn new(video: Video) -> Self {
            Self { sound: Sound::new(video), clock: 0 }
        }

        fn read(&mut self, port: u32) -> u8 {
            self.clock += 30;
            self.sound.read_port(port, self.clock)
        }

        fn write(&mut self, port: u32, value: u8) {
            self.clock += 30;
            self.sound.write_port(port, value, self.clock);
        }

        fn wait(&mut self, port: u32, value: u8) {
            let end = self.clock + 1_000_000;
            while self.read(port) != value {
                assert!(self.clock < end, "port {port} is not {value:02X}");
            }
        }

        /// Sends a program by the protocol, and starts it.
        fn start(&mut self, program: &[u8], at: u16) {
            self.wait(0, 0xAA);
            self.wait(1, 0xBB);
            let [low, high] = at.to_le_bytes();
            self.write(2, low);
            self.write(3, high);
            self.write(1, 1);
            self.write(0, 0xCC);
            self.wait(0, 0xCC);
            for (n, &byte) in program.iter().enumerate() {
                self.write(1, byte);
                self.write(0, n as u8);
                self.wait(0, n as u8);
            }
            self.write(2, low);
            self.write(3, high);
            self.write(1, 0);
            let signal = match (program.len() as u8).wrapping_add(1) {
                0 => 1,
                signal => signal,
            };
            self.write(0, signal);
            self.wait(0, signal);
        }
    }

    #[test]
    fn a_second_has_32000_samples_and_1024000_cycles() {
        for (video, clocks) in [(Video::Ntsc, 945_000_000 / 44), (Video::Pal, 21_281_370)] {
            let mut sound = Sound::new(video);
            let mut samples = 0;
            for frame in 1..=60 {
                sound.catch_up(clocks * frame / 60);
                samples += sound.samples().len() / 2;
                sound.clear_samples();
            }
            assert!(sound.rest.now.abs_diff(1_024_000) <= 1, "{}", sound.rest.now);
            assert!(samples.abs_diff(32_000) <= 1, "{samples}");
        }
    }

    #[test]
    fn a_program_is_sent_started_and_answers() {
        let mut main = Main::new(Video::Ntsc);
        // It adds 1 to what is in port 2, and shows the sum in port 3.
        let program = [
            0xE4, 0xF6, // mov a, $f6
            0xBC, //       inc a
            0xC4, 0xF7, // mov $f7, a
            0x2F, 0xF9, // bra the start
        ];
        main.start(&program, 0x0200);
        assert_eq!(&main.sound.rest.ram[0x200..0x207], &program);
        for value in [0x00, 0x41, 0xFF] {
            main.write(2, value);
            main.wait(3, value.wrapping_add(1));
        }
    }

    #[test]
    fn catching_up_late_is_the_same_as_for_each_clock() {
        // It turns on all timers, adds up what they count, and shows that in port 3. It also
        // plays with the S-DSP: noise on voice 0, with echo.
        let program = [
            0x8F, 0x03, 0xFA, 0x8F, 0x05, 0xFB, 0x8F, 0x02, 0xFC, 0x8F, 0x07, 0xF1, // timers
            0x8F, 0x6C, 0xF2, 0x8F, 0x1F, 0xF3, 0x8F, 0x3D, 0xF2, 0x8F, 0x01,
            0xF3, // FLG, NON
            0x8F, 0x07, 0xF2, 0x8F, 0x7F, 0xF3, 0x8F, 0x00, 0xF2, 0x8F, 0x7F,
            0xF3, // GAIN, VOL
            0x8F, 0x0C, 0xF2, 0x8F, 0x7F, 0xF3, 0x8F, 0x4C, 0xF2, 0x8F, 0x01,
            0xF3, // MVOL, KON
            0x60, 0x84, 0xFD, 0x60, 0x84, 0xFE, 0x60, 0x84, 0xFF, // clrc, adc a, each output
            0x60, 0x84, 0xF6, 0xC4, 0xF7, // and what is in port 2; mov $f7, a
            0xC5, 0x00, 0x30, 0x2F, 0xED, // mov !$3000, a; bra to the first clrc
        ];
        let mut often = Main::new(Video::Pal);
        often.start(&program, 0x0200);
        let mut late = Main { sound: often.sound.clone(), clock: often.clock };
        let mut sounds = [false; 2];
        for step in 0..400u32 {
            let clocks = u64::from(step.wrapping_mul(2_654_435_761) >> 18);
            for _ in 0..clocks {
                often.clock += 1;
                often.sound.catch_up(often.clock);
            }
            late.clock += clocks;
            for main in [&mut often, &mut late] {
                if step % 3 == 0 {
                    main.write(2, step as u8);
                }
            }
            assert_eq!(often.read(3), late.read(3), "{step}");
            // The S-DSP is only behind until the sound is used.
            for main in [&mut often, &mut late] {
                main.sound.catch_up(main.clock);
            }
            assert_eq!(often.sound.samples(), late.sound.samples(), "{step}");
            sounds[usize::from(often.sound.samples().iter().any(|&sample| sample != 0))] = true;
            often.sound.clear_samples();
            late.sound.clear_samples();
        }
        assert_eq!(often.sound.cpu, late.sound.cpu);
        assert_eq!(often.sound.rest.ram, late.sound.rest.ram);
        assert_eq!(often.sound.rest.dsp, late.sound.rest.dsp);
        assert_eq!(often.sound.rest.now, late.sound.rest.now);
        assert!(sounds[1], "the voice is not heard, so this tests less than it says");
    }

    fn random(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    /// A program that does what music programs do, again and again, from $0400 on. It waits for
    /// timers and for port 0, plays, uses the echo's memory, and changes itself.
    fn music(seed: &mut u64) -> Vec<u8> {
        let mut program = vec![0x8F, 0x03, 0xFA, 0x8F, 0x20, 0xFB, 0x8F, 0x09, 0xFC];
        program.extend([0x8F, 0x07, 0xF1]); // all timers are on
        program.extend([0x8F, 0x6C, 0xF2, 0x8F, (random(seed) as u8) & 0x3F, 0xF3]); // FLG
        // The directory is at $3000, and the blocks are somewhere after it.
        program.extend([0x8F, 0x5D, 0xF2, 0x8F, 0x30, 0xF3]);
        let start = 0x0400 + program.len() as u16;
        for _ in 0..4 + random(seed) % 12 {
            let [a, b, c, d, ..] = random(seed).to_le_bytes();
            let timer = 0xFD + a % 3;
            match random(seed) % 14 {
                // A wait for a timer: mov y, timer; beq back
                0 | 1 => program.extend([0xEB, timer, 0xF0, 0xFC]),
                // The same, and it writes the same value each time, or calls something.
                2 => program.extend([0x8F, b, 0x20, 0xE4, timer, 0xF0, 0xF9]),
                3 => program.extend([0x3F, 0x00, 0x03, 0xE4, timer, 0xF0, 0xF9]),
                // A wait for another value in port 0, which is also shown in port 1
                4 => program.extend([0xE4, 0xF4, 0xC4, 0xF5, 0x64, 0x22, 0xF0, 0xF8, 0xC4, 0x22]),
                // Registers of the S-DSP: any, and those that decide what it reads
                5 | 6 => program.extend([0x8F, a & 0x7F, 0xF2, 0x8F, b, 0xF3]),
                7 => {
                    let register =
                        [0x04, 0x13, 0x22, 0x33, 0x4C, 0x4C, 0x6D, 0x7D][usize::from(a % 8)];
                    let value = if register == 0x7D { b & 1 } else { b };
                    program.extend([0x8F, register, 0xF2, 0x8F, value, 0xF3]);
                }
                // A read of one, which goes to port 2
                8 => program.extend([0x8F, [0x7C, 0x08, 0x19, a][usize::from(b % 4)], 0xF2]),
                9 => program.extend([0xE4, 0xF3, 0xC4, 0xF6]),
                // Memory that the chip may use is added to, written and read
                10 => program.extend([0x60, 0x85, a, b, 0xC5, a, if b < 0x10 { 0x30 } else { b }]),
                // A count: mov x, #a; dec x; bne back
                11 => program.extend([0xCD, a, 0x1D, 0xD0, 0xFD]),
                // It changes the number of the next instruction: inc !here; mov $24, #n
                12 => {
                    let [low, high] = (0x0404 + program.len() as u16).to_le_bytes();
                    program.extend([0xAC, low, high, 0x8F, c, 0x24]);
                }
                // A timer is set up again, and a division
                _ => program.extend([0x8F, d, 0xFA + a % 3, 0xCD, 0x07, 0x9E]),
            }
        }
        let [low, high] = start.to_le_bytes();
        program.extend([0x5F, low, high]);
        program
    }

    #[test]
    fn being_behind_whole_instructions_and_passed_waits_are_the_same_as_each_cycle() {
        let mut seed = 0x0123_4567_89AB_CDEF;
        let (mut heard, mut passed) = (0, 0);
        for run in 0..120 {
            let video = if run % 2 == 0 { Video::Ntsc } else { Video::Pal };
            let mut fast = Sound::new(video);
            // Blocks of samples that loop, with their directory, and a subroutine that only returns
            for (at, byte) in fast.rest.ram[0x3000..].iter_mut().enumerate() {
                *byte = match at {
                    0..0x400 if at % 2 == 1 => 0x40 + (at >> 6) as u8,
                    _ => random(&mut seed) as u8,
                };
            }
            fast.rest.ram[0x0300] = 0x6F;
            let program = music(&mut seed);
            fast.start(&program, 0x0400);
            for register in [0x0C, 0x1C, 0x2C, 0x3C, 0x00, 0x11, 0x20, 0x31] {
                fast.rest.dsp.write(register, 0x7F);
            }
            for voice in 0..8 {
                fast.rest.dsp.write(voice << 4 | 3, 0x0F & random(&mut seed) as u8);
                fast.rest.dsp.write(voice << 4 | 7, 0x7F);
            }
            fast.rest.dsp.write(0x6C, 0x00);
            fast.rest.dsp.write(0x4C, 0xFF);
            let mut exact = fast.clone();
            exact.set_exact(true);
            let mut clock = 0;
            for step in 0..60 {
                clock += match random(&mut seed) % 4 {
                    0 => random(&mut seed) % 100,
                    1 => random(&mut seed) % 5_000,
                    _ => random(&mut seed) % 100_000,
                };
                let what = format!("run {run}, step {step}: {program:02X?}");
                let [port, value, kind, ..] = random(&mut seed).to_le_bytes();
                let sounds = [&mut fast, &mut exact];
                let seen = sounds.map(|sound| {
                    let seen = sound.read_port(port.into(), clock);
                    if kind % 2 == 0 {
                        sound.write_port((port >> 4).into(), value, clock);
                    }
                    seen
                });
                assert_eq!(seen[0], seen[1], "{what}");
                // What an instruction leaves in the other fields is not used again.
                let state = |sound: &Sound| (registers(&sound.cpu), sound.cpu.stage, sound.cpu.step);
                assert_eq!(state(&fast), state(&exact), "{what}");
                assert_eq!(fast.rest.now, exact.rest.now, "{what}");
                if step % 8 == 7 {
                    [&mut fast, &mut exact].into_iter().for_each(|sound| sound.catch_up(clock));
                    assert!(fast.rest.ram == exact.rest.ram && fast.rest.dsp == exact.rest.dsp, "{what}");
                    assert_eq!(fast.samples(), exact.samples(), "{what}");
                    heard += u32::from(fast.samples().iter().any(|&sample| sample != 0));
                    fast.clear_samples();
                    exact.clear_samples();
                }
            }
            passed += fast.rest.passed;
        }
        assert!(heard > 300, "heard {heard} times");
        assert!(passed > 1_000_000, "only {passed} cycles were passed");
    }

    #[test]
    fn stretches_do_the_same_as_single_instructions() {
        let mut seed = 0x0123_4567_89AB_CDEF;
        let mut start = Sound::new(Video::Ntsc);
        start.rest.write(0xF1, 0x07);
        let mut done = [0u32; 256];
        for _ in 0..60_000 {
            for _ in 0..16 {
                let [low, high, value, ..] = random(&mut seed).to_le_bytes();
                start.rest.ram[usize::from(u16::from_le_bytes([low, high]))] = value;
            }
            let [a, x, y, sp, psw, low, high, _] = random(&mut seed).to_le_bytes();
            let pc = u16::from_le_bytes([low, high]);
            for (at, byte) in random(&mut seed).to_le_bytes().into_iter().take(3).enumerate() {
                start.rest.ram[usize::from(pc.wrapping_add(at as u16))] = byte;
            }
            start.cpu = Spc700 { a, x, y, sp, psw, pc, ..Spc700::default() };
            start.rest.look_ahead(12);
            let opcode = start.rest.ram[usize::from(pc)];
            let mut one = start.clone();
            let mut other = start.clone();
            let end = start.rest.now + 1;
            if stretch::stretch(&mut one.cpu, &mut one.rest, &mut Wait::new(), end, 1) {
                other.cpu.instruction(&mut other.rest);
                let state = |sound: &Sound| (registers(&sound.cpu), sound.rest.now, sound.rest.timers.clone(), sound.rest.to_main, sound.rest.dsp_address);
                assert_eq!(format!("{:?}", state(&one)), format!("{:?}", state(&other)), "{opcode:02X}");
                assert!(one.rest.ram == other.rest.ram, "{opcode:02X}");
                done[usize::from(opcode)] += 1;
            }
            start.rest.now += 20;
        }
        assert!(done.iter().filter(|&&count| count != 0).count() > 200, "{done:?}");
    }

    #[test]
    fn the_boot_program_hides_memory_that_can_still_be_written() {
        let mut rest = Sound::new(Video::Ntsc).rest;
        rest.write(0xFFC0, 0x42);
        assert_eq!(rest.read(0xFFC0), boot::PROGRAM[0]);
        rest.write(0xF1, 0x00);
        assert_eq!(rest.read(0xFFC0), 0x42);
        rest.write(0xF1, 0x80);
        assert_eq!(rest.read(0xFFC0), boot::PROGRAM[0]);
    }

    #[test]
    fn a_loose_sound_side_is_at_most_an_instruction_ahead() {
        let mut seed = 0x0123_4567_89AB_CDEF;
        for _ in 0..40 {
            let mut strict = Sound::new(Video::Ntsc);
            let program = music(&mut seed);
            strict.rest.ram[0x0300] = 0x6F;
            strict.start(&program, 0x0400);
            let mut loose = strict.clone();
            loose.set_loose(true);
            let mut clock = 0;
            for _ in 0..200 {
                clock += random(&mut seed) % 5_000;
                [&mut strict, &mut loose].into_iter().for_each(|sound| sound.run_to(clock));
                assert_eq!(strict.rest.now, strict.due);
                assert!((loose.due..loose.due + u64::from(Spc700::MOST_CYCLES)).contains(&loose.rest.now));
                assert_eq!(loose.due, strict.due);
            }
        }
    }

    #[test]
    fn running_ahead_ends_when_a_port_changes() {
        // It waits for a while, and then writes 5 to the first port: mov x, #0; dec x; bne; mov $f4, #5; bra.
        let mut sound = Sound::new(Video::Ntsc);
        sound.start(&[0xCD, 0x00, 0x1D, 0xD0, 0xFD, 0x8F, 0x05, 0xF4, 0x2F, 0xFE], 0x0400);
        sound.set_loose(true);
        let mut read = PortsRead::NONE;
        assert!(read.add(0x2140, 0) && !read.add(0x2140, 1));
        assert_eq!(sound.run_ahead(&read, 5_000), 5_000);
        let clock = sound.run_ahead(&read, 1_000_000);
        // 256 times 6 cycles of 21 clocks.
        assert!((32_000..33_500).contains(&clock), "{clock}");
        assert_eq!(sound.read_port(0x2140, clock - 100), 5);
    }

    /// Reads a timer's output one cycle later each time, and gives the S-DSP's step of the cycles in
    /// which it is the first one that is not 0.
    fn first_tick(timer: usize, cycles: u32) -> Option<(u32, u8)> {
        (0..cycles).find_map(|wait| {
            let mut sound = Sound::new(Video::Ntsc);
            sound.rest.boot = false;
            sound.rest.timers[timer].set_target(1, 0);
            sound.rest.timers[timer].set_on(true, 0);
            // bra to itself, and mov a, $fd + timer, whose third cycle reads it
            sound.rest.ram[0x300..0x302].copy_from_slice(&[0x2F, 0xFE]);
            sound.rest.ram[0x200..0x202].copy_from_slice(&[0xE4, 0xFD + timer as u8]);
            sound.cpu = Spc700::new(0x300);
            (0..wait).for_each(|_| sound.exact_cycle());
            sound.cpu = Spc700::new(0x200);
            sound.exact_cycle();
            sound.exact_cycle();
            let step = sound.rest.dsp.next_step();
            sound.exact_cycle();
            (sound.cpu.a != 0).then_some((wait + 2, step))
        })
    }

    /// The S-DSP's steps and the timers have the same start: timer 2 ticks in steps 0 and 16, and the
    /// others in step 0 of every fourth sample (anomie's S-DSP document).
    #[test]
    fn the_timers_tick_in_the_documented_steps_of_the_dsp() {
        assert_eq!(first_tick(2, 100), Some((16, 16)));
        assert_eq!(first_tick(0, 300), Some((128, 0)));
        assert_eq!(first_tick(1, 300), Some((128, 0)));
    }

    #[test]
    fn control_clears_the_ports_in_pairs_and_test_protects_memory() {
        let mut rest = Sound::new(Video::Ntsc).rest;
        rest.to_sound = [1, 2, 3, 4];
        rest.write(0xF1, 0x10);
        assert_eq!(rest.to_sound, [0, 0, 3, 4]);
        rest.write(0xF1, 0x20);
        assert_eq!(rest.to_sound, [0; 4]);
        rest.write(0x1234, 1);
        rest.write(0xF0, 0x08);
        rest.write(0x1234, 2);
        assert_eq!(rest.read(0x1234), 1);
        // What can only be written reads as 0, and the ports are apart for each side.
        assert_eq!([0xF0, 0xF1, 0xFA, 0xFC].map(|at| rest.read(at)), [0; 4]);
        rest.write(0xF4, 9);
        assert_eq!((rest.read(0xF4), rest.to_main[0]), (0, 9));
    }

}
