/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! DMA and HDMA: the eight channels and their registers, and what they do on the [`Bus`].
//!
//! The documents are "DMA and HDMA" and "Timing" of the Super Famicom Development Wiki (anomie's
//! documents, <https://wiki.superfamicom.org/dma-and-hdma>), the SNESdev Wiki's "DMA
//! registers" and fullsnes. These are guesses, as they do not say:
//!
//! - **HDMA takes 18 clocks** besides its channels and bytes. The documents say "about 18", and
//!   that is likely because it is lined up as a DMA is.
//! - **In a line, HDMA first sends for all channels,** and then goes on in all their tables.
//! - **A channel that is turned on in the middle of a frame** sends nothing until its table says so.
//! - **HDMA or refresh in the middle of a DMA** only adds its own clocks.
//! - The A-bus reads open bus as the last byte on the bus.


use crate::bus::{Bus, MAIN_MEMORY, OFFSET, Time, block_of};
use crate::cartridge::PAGE_BITS;
use crate::ppu::Beam;

/// What HDMA takes besides its channels and bytes.
const HDMA_CLOCKS: Time = 18;

/// Fewer bytes than this are moved one by one.
const SHORTEST_BLOCK: usize = 4;
/// The most bytes that are moved at once from the memory that the SA-1 has too.
const SHARED_BLOCK: usize = 128;

/// What is added to the B-bus address for each byte of a unit, and how many there are.
pub(crate) const UNITS: [(usize, [u8; 4]); 8] = [
    (1, [0, 0, 0, 0]),
    (2, [0, 1, 0, 1]),
    (2, [0, 0, 0, 0]),
    (4, [0, 0, 1, 1]),
    (4, [0, 1, 2, 3]),
    (4, [0, 1, 0, 1]),
    (2, [0, 0, 0, 0]),
    (4, [0, 0, 1, 1]),
];

/// One channel: its registers, $43x0 to $43xB, and what HDMA keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Channel {
    control: u8,
    b_address: u8,
    a_address: u16,
    a_bank: u8,
    /// How many bytes DMA still has to send, or HDMA's indirect address.
    count: u16,
    indirect_bank: u8,
    table: u16,
    lines: u8,
    unused: u8,
    /// HDMA sends a unit in the next line.
    send: bool,
    /// HDMA is at the end of its table in this frame.
    ended: bool,
}

/// The channels of a mask, from the first one on.
fn ones(mut mask: u8) -> impl Iterator<Item = usize> {
    core::iter::from_fn(move || {
        let index = mask.trailing_zeros() as usize;
        (mask != 0).then(|| {
            mask &= mask - 1;
            index & 7
        })
    })
}

impl Channel {
    const POWER_ON: Self = Self {
        control: 0xFF,
        b_address: 0xFF,
        a_address: 0xFFFF,
        a_bank: 0xFF,
        count: 0xFFFF,
        indirect_bank: 0xFF,
        table: 0xFFFF,
        lines: 0xFF,
        unused: 0xFF,
        send: false,
        ended: false,
    };

    const fn to_a_bus(self) -> bool {
        self.control & 0x80 != 0
    }

    const fn indirect(&self) -> bool {
        self.control & 0x40 != 0
    }

    const fn unit(&self) -> (usize, [u8; 4]) {
        UNITS[(self.control & 7) as usize]
    }
}

/// All channels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dma {
    channels: [Channel; 8],
    /// MDMAEN: the channels that were started, and those of a running DMA that are not done.
    pub(crate) started: u8,
    /// How many of the processor's cycles come before it stops for the DMA.
    pub(crate) delay: u8,
    /// HDMAEN.
    pub(crate) hdma: u8,
}

impl Dma {

    /// As it is when the console is turned on.
    #[must_use]
    pub const fn new() -> Self {
        Self { channels: [Channel::POWER_ON; 8], started: 0, delay: 0, hdma: 0 }
    }

    /// Writes MDMAEN. After one more cycle, the processor stops.
    pub(crate) fn start(&mut self, channels: u8) {
        (self.started, self.delay) = (channels, 1);
    }

    /// Whether no DMA is started, and HDMA cannot write to memory until a register is written: it only
    /// sends to the B-bus, and not to the port for main memory.
    pub(crate) fn leaves_memory(&self) -> bool {
        let is_safe = |channel: &Channel| {
            let (size, offsets) = channel.unit();
            let mut to =
                offsets[..size].iter().map(|&offset| channel.b_address.wrapping_add(offset));
            !channel.to_a_bus() && to.all(|address| address != 0x80)
        };
        let on = (0..8).filter(|index| self.hdma & 1 << index != 0);
        self.started == 0 && on.into_iter().all(|index| is_safe(&self.channels[index]))
    }

    /// Reads $4300 to $437F, if there is something.
    pub(crate) fn read(&self, address: u16) -> Option<u8> {
        let channel = &self.channels[usize::from(address >> 4 & 7)];
        Some(match address & 0x0F {
            0x0 => channel.control,
            0x1 => channel.b_address,
            0x2 => channel.a_address as u8,
            0x3 => (channel.a_address >> 8) as u8,
            0x4 => channel.a_bank,
            0x5 => channel.count as u8,
            0x6 => (channel.count >> 8) as u8,
            0x7 => channel.indirect_bank,
            0x8 => channel.table as u8,
            0x9 => (channel.table >> 8) as u8,
            0xA => channel.lines,
            0xB | 0xF => channel.unused,
            _ => return None,
        })
    }

    /// Writes one of them.
    pub(crate) fn write(&mut self, address: u16, value: u8) {
        let channel = &mut self.channels[usize::from(address >> 4 & 7)];
        let low = |word: u16| word & 0xFF00 | u16::from(value);
        let high = |word: u16| word & 0x00FF | u16::from(value) << 8;
        match address & 0x0F {
            0x0 => channel.control = value,
            0x1 => channel.b_address = value,
            0x2 => channel.a_address = low(channel.a_address),
            0x3 => channel.a_address = high(channel.a_address),
            0x4 => channel.a_bank = value,
            0x5 => channel.count = low(channel.count),
            0x6 => channel.count = high(channel.count),
            0x7 => channel.indirect_bank = value,
            0x8 => channel.table = low(channel.table),
            0x9 => channel.table = high(channel.table),
            0xA => channel.lines = value,
            0xB | 0xF => channel.unused = value,
            _ => {}
        }
    }
}

impl Bus {
    /// Runs all channels that were started. `next` is how many clocks the processor's next cycle has.
    ///
    /// The two waits are never 0: the first one is up to a multiple of 8 clocks since the
    /// console was turned on, and the second up to a multiple of `next` since the
    /// processor stopped ("Timing").
    pub(crate) fn run_dma(&mut self, next: Time) {
        let stopped = self.clock();
        self.pass(8 - self.clock() % 8);
        self.pass(8);
        for index in 0..8 {
            if self.dma.started & 1 << index != 0 {
                self.pass(8);
                self.run_channel(index);
                self.dma.started &= !(1 << index);
            }
        }
        self.pass(next - (self.clock() - stopped) % next);
        self.arm();
    }

    fn run_channel(&mut self, index: usize) {
        let (size, offsets) = self.dma.channels[index].unit();
        let mut byte = 0;
        let packed = self.begins_packed(index);
        loop {
            if self.clock() >= self.next_pause() {
                self.pause_dma();
                // HDMA on the same channel ends it.
                if self.dma.started & 1 << index == 0 {
                    return;
                }
            }
            if let Some(moved) = self.send_block(index, byte, packed).or_else(|| self.keep_block(index, packed)) {
                byte += moved;
                if self.dma.channels[index].count == 0 {
                    return;
                }
                continue;
            }
            let channel = &mut self.dma.channels[index];
            let address = u32::from(channel.a_bank) << 16 | u32::from(channel.a_address);
            channel.a_address = match channel.control >> 3 & 3 {
                0 => channel.a_address.wrapping_add(1),
                2 => channel.a_address.wrapping_sub(1),
                _ => channel.a_address,
            };
            channel.count = channel.count.wrapping_sub(1);
            let (to_a_bus, left) = (channel.to_a_bus(), channel.count);
            let b_address = channel.b_address.wrapping_add(offsets[byte % size]);
            if packed {
                let mut value = [0];
                self.unpack(&mut value);
                self.pass(8);
                self.open_bus = value[0];
                self.write_b(b_address, value[0]);
            } else {
                self.transfer(address, b_address, to_a_bus);
            }
            byte += 1;
            if left == 0 {
                return;
            }
        }
    }

    /// Whether the cartridge's chip unpacks what this channel sends.
    fn begins_packed(&mut self, index: usize) -> bool {
        let channel = &self.dma.channels[index];
        let address = u32::from(channel.a_bank) << 16 | u32::from(channel.a_address);
        let Some(chip) = self.chip.as_mut().filter(|_| !channel.to_a_bus()) else { return false };
        chip.begin_dma(index, address, self.cartridge.memories().0)
    }

    fn unpack(&mut self, bytes: &mut [u8]) {
        if let Some(chip) = &mut self.chip {
            chip.unpack(self.cartridge.memories().0, bytes);
        }
    }

    /// Moves as many bytes at once as it can from memory to the picture chips: none of them may be at a
    /// time when something else is due. `byte` is how many came before, and `packed` that the chip has them.
    /// Says how many it moved.
    #[inline]
    fn send_block(&mut self, index: usize, byte: usize, packed: bool) -> Option<usize> {
        let channel = &mut self.dma.channels[index];
        let port = channel.b_address;
        if channel.to_a_bus() || !matches!(port, 0x04 | 0x18 | 0x19 | 0x22) || channel.control & 0x10 != 0 {
            return None;
        }
        // Each byte is written at the end of its 8 clocks.
        let free = (self.block_end() - self.clock() - 1) / 8;
        let channel = &mut self.dma.channels[index];
        let is_fixed = channel.control & 8 != 0 && !packed;
        let address = u32::from(channel.a_bank) << 16 | u32::from(channel.a_address);
        let in_page = if is_fixed { usize::MAX } else { ((OFFSET + 1) - (address & OFFSET)) as usize };
        let left = usize::from(channel.count.wrapping_sub(1)) + 1;
        let count = usize::try_from(free).ok()?.min(left).min(in_page);
        if count < SHORTEST_BLOCK {
            return None;
        }
        let unit = channel.control & 7;
        let at = self.beam();
        let size = if is_fixed { 1 } else { count };
        let mut shared = [0; SHARED_BLOCK];
        let is_shared = !is_fixed
            && shared.get_mut(..count.min(SHARED_BLOCK)).is_some_and(|it| {
                if packed {
                    self.unpack(it);
                }
                packed || self.read_shared(address, it)
            });
        let count = if is_shared { count.min(SHARED_BLOCK) } else { count };
        // The page of the vectors. The SA-1 always answers for it, but only the main processor changes them.
        let is_vector = is_fixed && address >> PAGE_BITS == 0xFFFF >> PAGE_BITS && self.chip.is_some();
        let vector = if is_vector { [self.read_a(address)] } else { [0] };
        let source = match shared.get(..count) {
            _ if is_vector => &vector[..],
            Some(shared) if is_shared => shared,
            _ => block_of(&self.pages, &self.main, &self.cartridge, self.chip_left, address, size)?,
        };
        let bytes = self.log.block(port, unit, byte, count, at);
        match (source, is_fixed) {
            ([value], true) => bytes.fill(*value),
            _ => bytes.copy_from_slice(source),
        }
        self.open_bus = bytes.last().copied()?;
        self.ppu.write_block(port, unit, byte, bytes, at);
        let channel = &mut self.dma.channels[index];
        if !is_fixed {
            channel.a_address = channel.a_address.wrapping_add(count as u16);
        }
        channel.count = channel.count.wrapping_sub(count as u16);
        self.pass(count as Time * 8);
        Some(count)
    }

    /// Moves as many bytes at once as it can into memory: through its port ($2180), or as copies of a byte of the
    /// multiplier's result, which some games clear memory with. As in [`Bus::send_block`], nothing else is due.
    #[inline(never)]
    fn keep_block(&mut self, index: usize, packed: bool) -> Option<usize> {
        let channel = &self.dma.channels[index];
        let (port, to_a_bus) = (channel.b_address, channel.to_a_bus());
        if !matches!((port, to_a_bus), (0x80, false) | (0x34..=0x36, true))
            || packed
            || self.is_exact()
            // It goes up, or the port gets the same again and again, and a unit is only this port.
            || channel.control & if to_a_bus { 0x18 } else { 0x10 } != 0
            || !matches!(channel.control & 7, 0 | 2 | 6)
        {
            return None;
        }
        let is_fixed = channel.control & 8 != 0;
        let address = u32::from(channel.a_bank) << 16 | u32::from(channel.a_address);
        let in_page = if is_fixed { usize::MAX } else { ((OFFSET + 1) - (address & OFFSET)) as usize };
        let left = usize::from(channel.count.wrapping_sub(1)) + 1;
        let free = usize::try_from((self.block_end() - self.clock() - 1) / 8).ok()?;
        let count = free.min(left).min(in_page);
        if count < SHORTEST_BLOCK {
            return None;
        }
        let count = if to_a_bus {
            if !self.ppu.is_product_still() {
                return None;
            }
            // It is not read before it is clear that there is a place for it.
            self.block_mut(address, count)?;
            let value = self.read_b(port);
            self.block_mut(address, count)?.fill(value);
            self.open_bus = value;
            count
        } else {
            if Self::is_main_memory(address) {
                return None;
            }
            let count = count.min(SHARED_BLOCK).min(MAIN_MEMORY - self.main_address as usize);
            let mut buffer = [0; SHARED_BLOCK];
            let bytes = buffer.get_mut(..count)?;
            if is_fixed {
                bytes.fill(*block_of(&self.pages, &self.main, &self.cartridge, self.chip_left, address, 1)?.first()?);
            } else if !self.read_shared(address, bytes) {
                let from = block_of(&self.pages, &self.main, &self.cartridge, self.chip_left, address, count)?;
                bytes.copy_from_slice(from);
            }
            self.open_bus = bytes.last().copied()?;
            self.write_main(bytes);
            count
        };
        let channel = &mut self.dma.channels[index];
        if !is_fixed {
            channel.a_address = channel.a_address.wrapping_add(count as u16);
        }
        channel.count = channel.count.wrapping_sub(count as u16);
        self.pass(count as Time * 8);
        Some(count)
    }

    /// Moves a byte, which takes 8 clocks, whatever is at both ends.
    fn transfer(&mut self, address: u32, b_address: u8, to_a_bus: bool) {
        self.pass(8);
        // Main memory cannot be at both ends. Then nothing is written to the port, or what is on
        // the bus is written to memory, and the port's address does not move on.
        let memory_twice = b_address == 0x80 && Self::is_main_memory(address);
        if to_a_bus {
            let value = if memory_twice { self.open_bus } else { self.read_b(b_address) };
            self.open_bus = value;
            self.write_a(address, value);
        } else {
            let value = self.read_a(address);
            if !memory_twice {
                self.write_b(b_address, value);
            }
        }
    }

    fn is_main_memory(address: u32) -> bool {
        address >> 17 == 0x7E >> 1 || address & 0x40_E000 == 0
    }

    /// Whether the A-bus reaches an address. It cannot reach the B-bus, or most of the processor's own
    /// registers. The documents differ on those: this is what fullsnes measured for reads.
    pub(crate) fn a_bus_reaches(address: u32) -> bool {
        address & 0x40_0000 != 0
            || !matches!(address & 0xFFFF, 0x2100..0x2200 | 0x4000..0x4210 | 0x4300..0x4380)
    }

    fn read_a(&mut self, address: u32) -> u8 {
        if Self::a_bus_reaches(address) {
            self.open_bus = self.load(address);
        }
        self.open_bus
    }

    fn write_a(&mut self, address: u32, value: u8) {
        if Self::a_bus_reaches(address) {
            self.store(address, value);
        }
    }

    fn read_table(&mut self, index: usize) -> u8 {
        let channel = &mut self.dma.channels[index];
        let address = u32::from(channel.a_bank) << 16 | u32::from(channel.table);
        channel.table = channel.table.wrapping_add(1);
        self.pass(8);
        self.read_a(address)
    }

    /// The start of a frame: each channel that is on begins its table.
    pub(crate) fn set_up_hdma(&mut self) {
        for channel in &mut self.dma.channels {
            (channel.send, channel.ended) = (false, false);
        }
        let on = self.dma.hdma;
        if on == 0 {
            return;
        }
        // A DMA on the same channel ends.
        self.dma.started &= !on;
        self.pass(HDMA_CLOCKS);
        for index in (0..8).filter(|index| on & 1 << index != 0) {
            let channel = &mut self.dma.channels[index];
            channel.table = channel.a_address;
            self.next_entry(index, false);
        }
    }

    /// Reads the next entry of a table. `last` says that no later channel is active.
    fn next_entry(&mut self, index: usize, last: bool) {
        let lines = self.read_table(index);
        self.read_indirect(index, lines, last);
    }

    fn read_indirect(&mut self, index: usize, lines: u8, last: bool) {
        if self.dma.channels[index].indirect() {
            let first = self.read_table(index);
            self.dma.channels[index].count = if lines == 0 && last {
                // Only one byte is read, as the high one.
                u16::from(first) << 8
            } else {
                u16::from_le_bytes([first, self.read_table(index)])
            };
        }
        let channel = &mut self.dma.channels[index];
        (channel.lines, channel.send, channel.ended) = (lines, true, lines == 0);
    }

    /// The channels that are on and not at the end of their table.
    fn active_hdma(&self) -> u8 {
        let running = |index: &usize| !self.dma.channels[*index].ended;
        self.dma.hdma & (0..8).filter(running).fold(0, |active, index| active | 1 << index)
    }

    /// HDMA in a line.
    pub(crate) fn run_hdma(&mut self) {
        let active = self.active_hdma();
        if active == 0 {
            return;
        }
        self.dma.started &= !active;
        self.pass(HDMA_CLOCKS);
        for index in ones(active) {
            if self.dma.channels[index].send {
                self.send_unit(index);
            }
        }
        for index in ones(active) {
            let channel = &mut self.dma.channels[index];
            channel.lines = channel.lines.wrapping_sub(1);
            channel.send = channel.lines & 0x80 != 0;
            if channel.lines & 0x7F == 0 {
                self.next_entry(index, active >> index == 1);
            } else {
                // It reads the table all the same, and does not use it.
                self.pass(8);
            }
        }
    }

    /// The same as [`Bus::send_unit`] for what most channels do: from plain memory to the picture chips, with
    /// nothing due before its end. False if nothing was done.
    #[inline]
    fn send_unit_to_pictures(&mut self, index: usize, size: usize, offsets: [u8; 4]) -> bool {
        let channel = &self.dma.channels[index];
        let (bank, address) = if channel.indirect() {
            (channel.indirect_bank, channel.count)
        } else {
            (channel.a_bank, channel.table)
        };
        let from = u32::from(bank) << 16 | u32::from(address);
        let port = channel.b_address;
        let ends_in = self.event - self.clock();
        if channel.to_a_bus() || port >= 0x3C || from & OFFSET > OFFSET - 4 || ends_in <= size as Time * 8 {
            return false;
        }
        if !Self::a_bus_reaches(from) {
            return false;
        }
        let bytes = block_of(&self.pages, &self.main, &self.cartridge, self.chip_left, from, 4);
        let Some(bytes) = bytes.and_then(|bytes| bytes.first_chunk::<4>()).copied() else { return false };
        let bytes = &bytes[..size];
        let first = Beam { clock: self.beam().clock + 8, ..self.beam() };
        self.log.write_unit(bytes.iter().zip(offsets).map(|(&value, offset)| (port + offset, value)), first);
        for ((&value, offset), clock) in bytes.iter().zip(offsets).zip((first.clock..).step_by(8)) {
            self.ppu.write(port + offset, value, Beam { clock, ..first });
        }
        self.pass(size as Time * 8);
        self.open_bus = bytes[size - 1];
        let channel = &mut self.dma.channels[index];
        let address = if channel.indirect() { &mut channel.count } else { &mut channel.table };
        *address = address.wrapping_add(size as u16);
        true
    }

    fn send_unit(&mut self, index: usize) {
        let (size, offsets) = self.dma.channels[index].unit();
        if self.send_unit_to_pictures(index, size, offsets) {
            return;
        }
        for offset in &offsets[..size] {
            let channel = &mut self.dma.channels[index];
            let (bank, address) = if channel.indirect() {
                (channel.indirect_bank, &mut channel.count)
            } else {
                (channel.a_bank, &mut channel.table)
            };
            let from = u32::from(bank) << 16 | u32::from(*address);
            *address = address.wrapping_add(1);
            let b_address = channel.b_address.wrapping_add(*offset);
            let to_a_bus = channel.to_a_bus();
            self.transfer(from, b_address, to_a_bus);
        }
    }
}
