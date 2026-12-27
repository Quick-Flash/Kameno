/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> SystemBus<R, I> {
    pub(super) fn refresh_dma_channel(&mut self, index: usize) {
        let mask = 1 << index;
        if self.dma[index].active() {
            self.dma_active |= mask;
        } else {
            self.dma_active &= !mask;
        }
    }

    pub(super) fn refresh_dma(&mut self) {
        for index in 0..self.dma.len() {
            self.refresh_dma_channel(index);
        }
    }

    /// Run the highest-priority DMA channel for one unit, and on while
    /// nothing else can happen: before the next event, with plain memory on
    /// both sides (no I/O, save or BIOS), no other channel can start or
    /// preempt it and nothing reads the time.
    pub(super) fn dma_step(&mut self) -> bool {
        if self.dma_active == 0 {
            return false;
        }
        let index = self.dma_active.trailing_zeros() as usize;
        let Some(mut transfer) = self.dma[index].transfer() else {
            self.refresh_dma_channel(index);
            return false;
        };
        if transfer.destination >> 24 == 4 && self.dma_registers(index, &transfer) {
            return true;
        }
        loop {
            self.dma_unit(index, &transfer);
            match self.dma[index].transfer() {
                Some(next)
                    if self.now() < self.next_event()
                        && matches!(next.source >> 24, 2 | 3 | 5..=0xc)
                        && matches!(next.destination >> 24, 2 | 3 | 5..=7) =>
                {
                    if self.dma_bulk(index, &next) {
                        match self.dma[index].transfer() {
                            Some(next) if self.now() < self.next_event() => transfer = next,
                            _ => break,
                        }
                    } else {
                        transfer = next;
                    }
                }
                _ => break,
            }
        }
        self.refresh_dma_channel(index);
        true
    }

    /// Run a whole transfer to [`LINE_REGISTERS`] or a refill of a sound
    /// FIFO at once, if it ends before the next event: nothing can happen in
    /// between. Games do hundreds of these a frame. Whether it ran.
    fn dma_registers(&mut self, index: usize, transfer: &Transfer) -> bool {
        let units = transfer.remaining;
        let (source_step, destination_step) = self.dma[index].steps(transfer);
        let source_last = transfer.source.wrapping_add(source_step.wrapping_mul(units - 1));
        let last = transfer.destination.wrapping_add(destination_step.wrapping_mul(units - 1));
        let fifo = matches!(transfer.destination, 0x0400_00a0 | 0x0400_00a4) && destination_step == 0 && transfer.word && units == 4;
        let word = transfer.word;
        let most = self.bus_cycles(transfer.source, MemoryAccess::NonSeq, word)
            + self.bus_cycles(transfer.destination, MemoryAccess::NonSeq, word);
        if transfer.sequential
            || !(fifo || LINE_REGISTERS.contains(&transfer.destination) && LINE_REGISTERS.contains(&last))
            || !matches!(transfer.source >> 24, 2 | 3 | 8..=12)
            || source_last >> 24 != transfer.source >> 24
            || self.now() + u64::from(2 + units * most) >= self.next_event()
        {
            return false;
        }
        if fifo {
            self.catch_up_audio();
        }
        let (mut from, mut to) = (transfer.source, transfer.destination);
        self.ticks += 2;
        // Per-line effects from a table in work RAM, thousands of units a
        // frame (Final Fantasy VI): the time is counted once.
        let table = !fifo && from >> 24 <= 3;
        if table {
            let cost = |access| self.bus_cycles(from, access, word) + self.bus_cycles(to, access, word);
            self.ticks += cost(MemoryAccess::NonSeq) + (units - 1) * cost(MemoryAccess::Seq);
            for _ in 0..units {
                // The word around it; halfwords count twice in the latch.
                let value = if from >> 24 == 2 { self.ewram.read_32(from) } else { self.iwram.read_32(from) };
                self.dma_latch = if word { value } else { (value >> ((from & 2) * 8) & 0xffff) * 0x1_0001 };
                self.video.regs.write(to & 0x3fe, self.dma_latch as u16);
                if word {
                    self.video.regs.write((to + 2) & 0x3fe, (self.dma_latch >> 16) as u16);
                }
                from = from.wrapping_add(source_step);
                to = to.wrapping_add(destination_step);
            }
        }
        for unit in 0..if table { 0 } else { units } {
            let access = if unit == 0 { MemoryAccess::NonSeq } else { MemoryAccess::Seq };
            self.dma_latch = if word {
                self.load_32(from, access)
            } else {
                u32::from(self.load_16(from, access)) * 0x1_0001
            };
            self.ticks += self.bus_cycles(to, access, word);
            let (low, high) = (self.dma_latch as u16, (self.dma_latch >> 16) as u16);
            if fifo {
                self.audio.write(to, low);
                self.audio.write(to + 2, high);
            } else {
                self.write_io(to, low);
                if word {
                    self.write_io(to + 2, high);
                }
            }
            from = from.wrapping_add(source_step);
            to = to.wrapping_add(destination_step);
        }
        if fifo {
            self.update_next_timer();
        }
        self.effects = self.effects.wrapping_add(units);
        self.work.dma_units = self.work.dma_units.wrapping_add(units);
        self.dma[index].retire(units - 1, source_last, last);
        let end = Transfer { source: source_last, destination: last, word, sequential: true, remaining: 1 };
        if self.dma[index].finish(&end) {
            self.irq_flags |= 1 << (8 + index);
        }
        self.refresh_dma_channel(index);
        true
    }

    /// Run the units `dma_step` would run next one at a time, but in one
    /// go: work RAM or cartridge to work RAM or video memory, all before the
    /// next event and the transfer's last unit (which `dma_unit` retires).
    /// Whether it ran any.
    fn dma_bulk(&mut self, index: usize, transfer: &Transfer) -> bool {
        let (source, destination) = (transfer.source >> 24, transfer.destination >> 24);
        if !transfer.sequential || !matches!(source, 2 | 3 | 8..=12) || !matches!(destination, 2 | 3 | 5..=7) {
            return false;
        }
        let word = transfer.word;
        let width = if word { 4 } else { 2 };
        let mut most = transfer.remaining - 1;
        if source >= 8 {
            // Up to the next 128 KiB boundary, where the unit costs more. The
            // whole run must be plain ROM, past the clock's port at 0xC4.
            let offset = transfer.source & ROM_MASK;
            most = most.min((0x2_0000 - offset % 0x2_0000) / width);
            if offset % 0x2_0000 == 0 || offset < 0x100 || (offset + most * width) as usize > self.rom.as_ref().len() * 4 {
                return false;
            }
        }
        let cost = self.bus_cycles(transfer.source, MemoryAccess::Seq, word)
            + self.bus_cycles(transfer.destination, MemoryAccess::Seq, word);
        // Units start while the time is before the next event.
        let until = self.next_event().saturating_sub(self.now());
        let units = until.div_ceil(u64::from(cost)).min(u64::from(most)) as u32;
        let (source_step, destination_step) = self.dma[index].steps(transfer);
        let source_end = transfer.source.wrapping_add(source_step.wrapping_mul(units));
        let destination_end = transfer.destination.wrapping_add(destination_step.wrapping_mul(units));
        // Both sides stay in their regions (the last unit's addresses too).
        if units == 0 || source_end >> 24 != source || destination_end >> 24 != destination {
            return false;
        }
        let (from, mut to) = (transfer.source, transfer.destination);
        // A fill (a fixed source) of VRAM forwards, short of the mirror.
        let offset = to & 0x1_ffff;
        if destination == 6 && source_step == 0 && destination_step == width && offset + units * width <= 0x1_8000 {
            let value = if word {
                if source == 2 { self.ewram.read_32(from) } else { self.iwram.read_32(from) }
            } else {
                let half = u32::from(if source == 2 { self.ewram.read_16(from) } else { self.iwram.read_16(from) });
                half | half << 16
            };
            self.video.fill_vram(offset, units * width, value);
            self.dma_latch = value;
            to = to.wrapping_add(units * width);
        } else {
            to = self.dma_copy(transfer, units, source_step, destination_step);
        }
        let from = from.wrapping_add(source_step.wrapping_mul(units));
        self.ticks += units * cost;
        self.effects = self.effects.wrapping_add(units);
        self.work.dma_units = self.work.dma_units.wrapping_add(units);
        self.dma[index].retire(units, from, to);
        true
    }

    /// `dma_bulk`'s units one at a time; returns the next destination.
    fn dma_copy(&mut self, transfer: &Transfer, units: u32, source_step: u32, destination_step: u32) -> u32 {
        let (source, destination, word) = (transfer.source >> 24, transfer.destination >> 24, transfer.word);
        let (mut from, mut to) = (transfer.source, transfer.destination);
        for _ in 0..units {
            if word {
                let value = match source {
                    2 => self.ewram.read_32(from),
                    3 => self.iwram.read_32(from),
                    _ => self.cartridge_word((from & ROM_MASK) as usize).unwrap_or(0),
                };
                match destination {
                    2 => self.ewram.write_32(to, value),
                    3 => self.iwram.write_32(to, value),
                    _ => {
                        self.video.write_16(to, value as u16);
                        self.video.write_16(to + 2, (value >> 16) as u16);
                    }
                }
                self.dma_latch = value;
            } else {
                let value = match source {
                    2 => self.ewram.read_16(from),
                    3 => self.iwram.read_16(from),
                    _ => (self.cartridge_word((from & ROM_MASK) as usize).unwrap_or(0) >> ((from & 2) * 8)) as u16,
                };
                match destination {
                    2 => self.ewram.write_16(to, value),
                    3 => self.iwram.write_16(to, value),
                    _ => self.video.write_16(to, value),
                }
                self.dma_latch = u32::from(value) | u32::from(value) << 16;
            }
            #[cfg(feature = "jit")]
            if destination <= 3 {
                self.code.write(to);
            }
            from = from.wrapping_add(source_step);
            to = to.wrapping_add(destination_step);
        }
        to
    }

    fn dma_unit(&mut self, index: usize, transfer: &Transfer) {
        self.work.dma_units = self.work.dma_units.wrapping_add(1);
        let access = if transfer.sequential {
            MemoryAccess::Seq
        } else {
            MemoryAccess::NonSeq
        };
        if !transfer.sequential {
            self.ticks += 2;
            if index == 3
                && !transfer.word
                && self.save.is_eeprom(transfer.destination, self.rom_len())
            {
                self.save.configure_eeprom_dma(transfer.remaining);
            }
        }
        if transfer.word {
            if transfer.source >= 0x0200_0000 {
                self.dma_latch = self.load_32(transfer.source, access);
            }
            self.store_32(transfer.destination, self.dma_latch, access);
        } else {
            if transfer.source >= 0x0200_0000 {
                let word = u32::from(self.load_16(transfer.source, access));
                self.dma_latch = word | word << 16;
            }
            self.store_16(transfer.destination, self.dma_latch as u16, access);
        }
        if self.dma[index].finish(transfer) {
            self.irq_flags |= 1 << (8 + index);
        }
    }

}
