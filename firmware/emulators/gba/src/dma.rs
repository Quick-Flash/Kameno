/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trigger {
    Immediate = 0,
    VBlank = 1,
    HBlank = 2,
    Fifo = 3,
}

#[derive(Default)]
pub(crate) struct Channel {
    source: u32,
    destination: u32,
    count: u16,
    control: u16,
    current_source: u32,
    current_destination: u32,
    remaining: u32,
    first: bool,
}

pub(crate) struct Transfer {
    pub source: u32,
    pub destination: u32,
    pub word: bool,
    pub sequential: bool,
    pub remaining: u32,
}

impl Channel {
    pub fn active(&self) -> bool {
        self.remaining != 0
    }

    pub fn control(&self) -> u16 {
        self.control
    }

    pub fn write(&mut self, index: usize, offset: u32, value: u16) {
        match offset {
            0 => self.source = (self.source & 0xffff_0000) | u32::from(value),
            2 => self.source = (self.source & 0xffff) | (u32::from(value & 0x0fff) << 16),
            4 => self.destination = (self.destination & 0xffff_0000) | u32::from(value),
            6 => self.destination = (self.destination & 0xffff) | (u32::from(value & 0x0fff) << 16),
            8 => self.count = value,
            10 => {
                let was_enabled = self.enabled();
                self.control = value & if index == 3 { 0xffe0 } else { 0xf7e0 };
                if !self.enabled() {
                    self.remaining = 0;
                } else if !was_enabled {
                    self.current_source =
                        self.source & if index == 0 { 0x07ff_ffff } else { 0x0fff_ffff };
                    self.current_destination =
                        self.destination & if index == 3 { 0x0fff_ffff } else { 0x07ff_ffff };
                    self.trigger(index, Trigger::Immediate);
                }
            }
            _ => {}
        }
    }

    pub fn trigger(&mut self, index: usize, trigger: Trigger) {
        if !self.enabled() || self.remaining != 0 || self.timing() != trigger as u16 {
            return;
        }
        let limit = if index == 3 { 0x1_0000 } else { 0x4000 };
        let count = u32::from(self.count) & (limit - 1);
        self.remaining = if trigger == Trigger::Fifo {
            4
        } else if count == 0 {
            limit
        } else {
            count
        };
        self.first = true;
    }

    pub fn trigger_fifo(&mut self, index: usize, requests: u8) {
        if requests & self.feeds(index) != 0 {
            self.trigger(index, Trigger::Fifo);
        }
    }

    /// The sound FIFO this channel refills on request (bit 0: A, 1: B).
    pub fn feeds(&self, index: usize) -> u8 {
        if !(1..=2).contains(&index) || !self.enabled() || self.timing() != Trigger::Fifo as u16 {
            return 0;
        }
        match self.destination & !3 {
            0x0400_00a0 => 1,
            0x0400_00a4 => 2,
            _ => 0,
        }
    }

    pub fn transfer(&self) -> Option<Transfer> {
        (self.remaining != 0).then(|| {
            let word = self.control & (1 << 10) != 0 || self.timing() == Trigger::Fifo as u16;
            let align = if word { !3 } else { !1 };
            Transfer {
                source: self.current_source & align,
                destination: self.current_destination & align,
                word,
                sequential: !self.first,
                remaining: self.remaining,
            }
        })
    }

    /// How each unit of `transfer` moves its source and destination modes.
    fn modes(&self, transfer: &Transfer) -> (u16, u16) {
        let src_mode = if transfer.source >= 0x0800_0000 && transfer.source < 0x0e00_0000 {
            0 // Game Pak ROM DMA increments the source.
        } else {
            (self.control >> 7) & 3
        };
        let dest_mode = if self.timing() == Trigger::Fifo as u16 {
            2
        } else {
            (self.control >> 5) & 3
        };
        (src_mode, dest_mode)
    }

    /// The source and destination steps of each unit of `transfer`.
    pub fn steps(&self, transfer: &Transfer) -> (u32, u32) {
        let width = if transfer.word { 4 } else { 2 };
        let (src_mode, dest_mode) = self.modes(transfer);
        (Self::advance_address(0, src_mode, width), Self::advance_address(0, dest_mode, width))
    }

    /// Retire `units` units of a transfer, not its last, that ended at
    /// `source` and `destination`.
    pub fn retire(&mut self, units: u32, source: u32, destination: u32) {
        debug_assert!(units < self.remaining);
        self.current_source = source;
        self.current_destination = destination;
        self.first = false;
        self.remaining -= units;
    }

    /// Retire a transfer and return whether this channel raised its IRQ.
    pub fn finish(&mut self, transfer: &Transfer) -> bool {
        let width = if transfer.word { 4 } else { 2 };
        let (src_mode, dest_mode) = self.modes(transfer);
        self.current_source = Self::advance_address(transfer.source, src_mode, width);
        self.current_destination = Self::advance_address(transfer.destination, dest_mode, width);
        self.first = false;
        self.remaining -= 1;
        if self.remaining != 0 {
            return false;
        }

        if self.control & (1 << 9) == 0 || self.timing() == 0 {
            self.control &= !(1 << 15);
        } else if dest_mode == 3 {
            self.current_destination = self.destination;
        }
        self.control & (1 << 14) != 0
    }

    fn enabled(&self) -> bool {
        self.control & (1 << 15) != 0
    }

    fn timing(&self) -> u16 {
        (self.control >> 12) & 3
    }

    fn advance_address(address: u32, mode: u16, width: u32) -> u32 {
        match mode {
            1 => address.wrapping_sub(width),
            2 => address,
            _ => address.wrapping_add(width),
        }
    }
}
