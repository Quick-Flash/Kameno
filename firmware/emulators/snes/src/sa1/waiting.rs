/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Loops of the SA-1's program that only wait.
//!
//! A step that goes back can end one round of a loop. **When the processor is then exactly as after the last
//! step that went back, and nothing was different in between, the next round is the same, and so are
//! all after it.** They are until something from outside changes:
//!
//! - **The main processor** writes something. Until then, the chip runs up to that time, and everything
//!   here is forgotten.
//! - **The timer** sets its flag, which could also be an interrupt. No round counts that could get there.
//! - **DMA and character conversion** write by themselves. While there are any, no loop is found. Only a write
//!   starts one.
//!
//! "Nothing was different" means that nothing was written, and that the program read only memory, CFR, and
//! registers that are always 0. The results of the arithmetic depend on the time, and so do the
//! timer's counters. Reading variable-length data can change it. An NMI that was entered, and a flag of
//! the timer that was set, count as a difference too.
//!
//! What is here follows from how the chip ran. It is no part of a state, or of a comparison.

use crate::cpu::Cpu;

use crate::sa1::chip::{Chip, Side};
use crate::sa1::timing::LONGEST;

/// The bytes of I-RAM that a round of a loop reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reads {
    at: [u16; 8],
    /// Too large if there are more, or if it reads something else too.
    count: usize,
}

impl Reads {
    pub(crate) const NONE: Self = Self { at: [0; 8], count: 0 };
    const OTHERS: usize = usize::MAX;

    pub(crate) fn add(&mut self, at: u16) {
        match self.at.get_mut(self.count) {
            Some(next) => {
                *next = at;
                self.count += 1;
            }
            None => self.count = Self::OTHERS,
        }
    }

    pub(crate) fn add_others(&mut self) {
        self.count = Self::OTHERS;
    }

    /// Whether it could read a byte of I-RAM, or that and the next one.
    fn has(&self, at: u16, wide: bool) -> bool {
        self.at.get(..self.count).is_none_or(|all| all.iter().any(|&read| read == at || wide && read == at + 1))
    }

    fn has_others(&self) -> bool {
        self.count == Self::OTHERS
    }
}

/// What was found.
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    /// The processor after the last step that went back, and its time.
    cpu: Cpu,
    clock: u64,
    /// Whether something was different since then.
    pub changed: bool,
    /// How long a round takes, if it waits.
    round: u64,
    /// All steps that begin before this time are in rounds that are the same. 0 is that it does not
    /// wait.
    until: u64,
    /// What it reads while it waits, if that was looked for.
    reads: Option<Reads>,
}

/// Two chips that are the same do the same, whatever was found.
impl PartialEq for Waiting {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Waiting {}

impl Waiting {
    pub(crate) fn new() -> Self {
        Self { cpu: Cpu::new(), clock: 0, changed: true, round: 1, until: 0, reads: None }
    }

    /// Something from outside is different now.
    pub(crate) fn forget(&mut self) {
        (self.changed, self.until, self.reads) = (true, 0, None);
    }

    /// The time before which the program changes nothing. 0 is that this is not known.
    #[inline(always)]
    pub(crate) fn until(&self) -> u64 {
        self.until
    }

    /// Passes all whole rounds up to a time. After it, the loop may end.
    #[inline]
    pub(crate) fn pass(&mut self, chip: &mut Chip, clock: u64) {
        if self.until != 0 {
            let end = clock.min(self.until);
            chip.clock += end.saturating_sub(chip.clock) / self.round * self.round;
            if clock > self.until {
                self.forget();
            }
        }
    }

    /// Whether the program waits at a time, and does not read a byte or two of I-RAM, or any of BW-RAM for [`None`].
    pub(crate) fn ignores(&mut self, at: Option<(u16, bool)>, clock: u64, chip: &mut Chip, rom: &[u8], ram: &mut [u8]) -> bool {
        if self.until == 0 || clock > self.until {
            return false;
        }
        if self.reads.is_none() {
            self.reads = Some(self.find_reads(chip, rom, ram));
        }
        let Some(reads) = &self.reads else { return false };
        at.map_or(!reads.has_others(), |(at, wide)| !reads.has(at, wide))
    }

    /// Runs one more round, which changes nothing, to see what it reads.
    fn find_reads(&self, chip: &mut Chip, rom: &[u8], ram: &mut [u8]) -> Reads {
        const MOST_STEPS: usize = 16;
        let clock = chip.clock;
        let mut side = Side::new(chip, rom, ram, clock, None);
        let mut cpu = self.cpu;
        for _ in 0..MOST_STEPS {
            cpu.step(&mut side);
            if cpu == self.cpu {
                let reads = side.reads;
                chip.clock = clock;
                return reads;
            }
        }
        chip.clock = clock;
        Reads { count: Reads::OTHERS, ..Reads::NONE }
    }

    /// Turns the time back to that of a write, or to where the wait began. All rounds are the same, so the
    /// chip did not do anything since then.
    pub(crate) fn turn_back(&self, chip: &mut Chip, clock: u64) {
        if self.until != 0 && clock < chip.now && self.clock < chip.now && chip.clock >= self.clock {
            let clock = clock.max(self.clock);
            chip.clock = self.clock + (clock - self.clock).div_ceil(self.round) * self.round;
            chip.now = clock;
        }
    }

    /// A step went back, or stayed where it is. Finds out if it waits, and passes all rounds up to a time.
    #[inline]
    pub(crate) fn went_back(&mut self, cpu: &Cpu, side: &mut Side, clock: u64) {
        // In a loop that waits, all that is here stays right.
        if self.until != 0 {
            return;
        }
        let now = side.clock();
        if !self.changed && self.cpu == *cpu && now > self.clock && !side.chip.is_unsettled() {
            // It can be much too early, when the timer's flag does not matter.
            let until = side.chip.timer.at.saturating_sub(LONGEST);
            if until > now && side.chip.dma.conversion.is_none() {
                (self.round, self.until) = (now - self.clock, until);
                side.sync();
                self.pass(side.chip, clock);
                return side.take_clock();
            }
        }
        (self.cpu, self.clock, self.changed) = (*cpu, now, false);
    }
}
