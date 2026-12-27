/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Running the SA-1 ahead while the main processor only waits for it.
//!
//! The main processor often reads the same bytes again and again, until the SA-1's program changes one of
//! them. Then it does nothing that the SA-1 could see, so the chip runs in one go up to just before
//! the first write that could change such a byte, or the main processor's interrupt. That write is
//! held as always, so the main processor sees it at its exact clock.

use super::Sa1;
use super::chip::{Place, Write};
use super::map::{self, Area, Low};

/// The most bytes that a wait can read.
const MOST_BYTES: usize = 4;

/// What the main processor reads while it waits.
#[derive(Clone, Copy, Debug)]
pub struct Watched {
    /// Addresses of the main processor, and what it read there.
    bytes: [(u32, u8); MOST_BYTES],
    count: usize,
    /// All of them are between these places in the memories. The second one is not included.
    pub(super) from: u32,
    pub(super) to: u32,
}

impl Watched {
    /// Where BW-RAM begins when both memories are counted as one.
    pub(super) const BW_RAM: u32 = 0x800;

    pub const NONE: Self = Self { bytes: [(0, 0); MOST_BYTES], count: 0, from: u32::MAX, to: 0 };

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Whether a write to memory could change one of them.
    #[inline(always)]
    pub(super) fn has(&self, place: Place, at: u32) -> bool {
        let at = if place == Place::BwRam { at + Self::BW_RAM } else { at };
        self.from <= at && at < self.to
    }

    /// Whether the main processor could see a write that is held.
    pub(super) fn stops(&self, write: &Write) -> bool {
        match write.place {
            // Its interrupt and flags, and what starts DMA or conversions.
            Place::Register => matches!(write.at, 0x2209 | 0x2230..=0x224F),
            place => self.has(place, write.at),
        }
    }
}

/// How far the chip runs ahead (clocks) of a main processor that reads the same again: about three lines.
pub(crate) const POLL_AHEAD: u64 = 4096;

/// The same for one that does something else.
const TURN_AHEAD: u64 = 1024;

/// What the main processor read last, from an even address on. It often reads two bytes at once.
#[derive(Clone, Copy, Debug)]
pub(super) struct Polled {
    from: u32,
    values: [Option<u8>; 2],
}

impl Polled {
    pub(super) const NONE: [Self; 2] = [Self { from: u32::MAX, values: [None; 2] }; 2];
}

/// What the main processor did last changes nothing in the chip.
impl PartialEq for Polled {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Polled {}

/// How far the chip may be behind (clocks) when the main processor uses its memory. It then only gets there
/// that much later, and all accesses still have one order, so nothing that waits can miss anything.
const MOST_BEHIND: u64 = 128;

#[inline(always)]
fn put(to: &mut [u8], at: usize, value: u16, wide: bool) {
    if wide {
        if let Some(bytes) = to.get_mut(at..at + 2) {
            bytes.copy_from_slice(&value.to_le_bytes());
        }
    } else if let Some(byte) = to.get_mut(at) {
        *byte = value as u8;
    }
}

impl Sa1 {
    /// A time, or the one up to which the chip ran if that was just before: starting it costs more than a few of
    /// its instructions.
    #[must_use]
    pub fn about(&self, clock: u64) -> u64 {
        if clock.saturating_sub(self.chip.now) <= MOST_BEHIND { self.chip.now } else { clock }
    }

    /// Whether [`Sa1::peek`] is what the main processor reads at a time, without running the chip: it ran that
    /// far already, or waits.
    #[must_use]
    pub fn is_ready(&self, clock: u64) -> bool {
        self.chip.dma.conversion.is_none() && (clock <= self.chip.now + MOST_BEHIND || self.waits(clock))
    }

    /// Has to come before a write of the main processor, which can be earlier than the time up to which the
    /// chip ran ahead. A program that waits for it then sees it at once.
    pub fn turn_back(&mut self, clock: u64) {
        self.waiting.turn_back(&mut self.chip, clock);
    }

    /// Writes a byte or two to memory if the chip's program only waits, and for something else. It goes on waiting then,
    /// and does not have to run. False if nothing was done.
    pub fn write_unseen(&mut self, address: u32, value: u16, wide: bool, clock: u64, rom: &[u8], ram: &mut [u8]) -> bool {
        let Self { chip, waiting, .. } = self;
        let at = match address & 0x40_F000 {
            0x3000 if address & 0x800 == 0 => {
                let at = address as u16 & 0x7FF;
                // Protection is for pages of 256 bytes.
                if wide && at & 0xFF == 0xFF || !waiting.ignores(Some((at, wide)), clock, chip, rom, ram) {
                    return false;
                }
                if map::can_write_i_ram(chip.map.main_writes_i_ram, at.into()) {
                    put(&mut chip.i_ram, at.into(), value, wide);
                }
                return true;
            }
            0x6000 | 0x7000 => chip.map.main_window(address as u16),
            _ if address >> 20 == 4 => address,
            _ => return false,
        };
        if wide && at & 0xFF == 0xFF || !waiting.ignores(None, clock, chip, rom, ram) {
            return false;
        }
        if chip.map.can_write_bw_ram(at)
            && let Some(at) = map::in_ram(at, ram.len())
        {
            put(ram, at, value, wide);
        }
        true
    }

    /// Reads a byte at a time as [`Sa1::read`] does. When the main processor got the same one before, it
    /// likely waits for another. Then the chip runs ahead to just before that byte changes, and the next
    /// reads do not have to run it. **So the main processor can see other bytes too early, and the chip its
    /// writes too late,** by up to [`POLL_AHEAD`].
    pub fn poll(&mut self, address: u32, clock: u64, rom: &[u8], ram: &mut [u8]) -> Option<u8> {
        let value = self.read(address, clock, rom, ram);
        let from = address & !1;
        // The last one is first. Waits often look at two places in turn.
        if self.polled[0].from != from {
            self.polled.swap(0, 1);
            if self.polled[0].from != from {
                self.polled[0] = Polled { from, values: [None; 2] };
            }
        }
        let [low, high] = &mut self.polled[0].values;
        let before = core::mem::replace(if address & 1 == 0 { low } else { high }, value);
        if value.is_some() && before == value && self.chip.now <= clock {
            let mut watched = Watched::NONE;
            // The flags have no place, and are always watched.
            let is_watched = [from, from + 1].into_iter().all(|at| match self.peek(at, rom, ram) {
                Some(value) => at & 0xFFFF == 0x2300 || self.watch(&mut watched, at, value, ram),
                None => true,
            });
            if is_watched {
                self.run_ahead(&watched, clock + POLL_AHEAD, rom, ram);
            }
        }
        value
    }

    /// Adds a byte that the main processor just read. `false` is that it cannot be watched.
    #[must_use]
    pub fn watch(&self, watched: &mut Watched, address: u32, value: u8, ram: &[u8]) -> bool {
        let in_bw_ram = |at| map::in_ram(at, ram.len()).map(|at| at as u32 + Watched::BW_RAM);
        let at = match map::area(address) {
            Area::BwRam => in_bw_ram(address),
            Area::Low(low) => match map::low(low) {
                Low::Window => in_bw_ram(self.chip.map.main_window(low)),
                Low::IRam => Some(u32::from(low & 0x7FF)),
                // The flags have no place in the memories. All others are open bus, or never change.
                Low::Register if low == 0x2300 => None,
                Low::Register => return true,
                _ => return false,
            },
            _ => return false,
        };
        if let Some(at) = at {
            (watched.from, watched.to) = (watched.from.min(at), watched.to.max(at + 1));
        }
        let known = watched.bytes.iter().take(watched.count).find(|byte| byte.0 == address);
        if let Some(known) = known {
            return known.1 == value;
        }
        let Some(byte) = watched.bytes.get_mut(watched.count) else { return false };
        *byte = (address, value);
        watched.count += 1;
        true
    }

    /// What a wait for a message with one of these bits reads, and whether it has one but the flag, bit 15 of a
    /// word in I-RAM, is still this. [`None`] if it does not wait.
    #[must_use]
    pub fn message_wait(&self, mask: u8, flag: u16, is: bool) -> Option<(Watched, bool)> {
        let message = self.chip.signals.read_main_flags();
        let mut watched = Watched::NONE;
        watched.bytes[0] = (0x2300, message);
        watched.count = 1;
        if message & mask == 0 {
            return Some((watched, false));
        }
        let at = flag & 0x7FF;
        let high = *self.chip.i_ram.get(usize::from(at) + 1)?;
        if (high & 0x80 != 0) != is {
            return None;
        }
        watched.bytes[1] = (0x3001 + u32::from(at), high);
        watched.count = 2;
        (watched.from, watched.to) = (u32::from(at), u32::from(at) + 2);
        Some((watched, true))
    }

    /// Runs at least up to a time, and further if only the memory can change: starting it costs as much as many of
    /// its instructions. The main processor's interrupt still comes at its time. **But the main processor can see
    /// other bytes too early, and the chip its writes too late,** by up to [`TURN_AHEAD`].
    pub fn turn(&mut self, clock: u64, rom: &[u8], ram: &mut [u8]) {
        if self.chip.held_until(&Watched::NONE) <= clock {
            let chip = &mut self.chip;
            if clock > chip.now && clock - chip.now <= MOST_BEHIND && !chip.dma.writes_by_itself() && chip.dma.conversion.is_none() {
                // Its program already did that, and mostly waits for an answer now.
                chip.settle(clock, rom, ram);
                chip.now = clock;
                self.waiting.forget();
            } else {
                self.run_to(clock, rom, ram);
            }
        }
        if self.run_ahead(&Watched::NONE, clock + TURN_AHEAD, rom, ram) < clock {
            self.run_to(clock, rom, ram);
        }
    }

    /// Runs up to a time, or to just before one of these bytes or the main processor's interrupt could
    /// change. Gives the time up to which (inclusive) they do not. It is 0 if one is different already.
    pub fn run_ahead(&mut self, watched: &Watched, clock: u64, rom: &[u8], ram: &mut [u8]) -> u64 {
        let mut bytes = watched.bytes.iter().take(watched.count);
        if self.chip.dma.writes_by_itself()
            || self.chip.dma.conversion.is_some()
            || !bytes.all(|byte| self.peek(byte.0, rom, ram) == Some(byte.1))
        {
            return 0;
        }
        let held = self.chip.held_until(watched);
        if held <= clock {
            return held.saturating_sub(1);
        }
        if clock > self.chip.now {
            self.run::<true>(clock, Some(watched), rom, ram);
        }
        self.chip.now
    }
}
