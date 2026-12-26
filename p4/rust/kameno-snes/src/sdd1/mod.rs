/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The S-DD1 of Street Fighter Alpha 2 and Star Ocean: four windows of 1 MB into the ROM, and DMA that unpacks
//! what it reads there. All is from fullsnes (<https://problemkaputt.de/fullsnes.htm>), "SNES Cart S-DD1".
//!
//! That a DMA takes as long as without the chip is a guess.

mod unpack;

use unpack::Unpacker;

/// The chip, without the cartridge's ROM.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sdd1 {
    /// $4800 and $4801: the DMA channels that are unpacked, and those that are for the next time.
    channels: [u8; 2],
    /// $4804 to $4807: where the windows are, in MB.
    windows: [u8; 4],
    unpacker: Unpacker,
}

impl Sdd1 {
    pub(crate) fn new() -> Self {
        Self { channels: [0; 2], windows: [0, 1, 2, 3], unpacker: Unpacker::default() }
    }

    pub(crate) const fn windows(&self) -> [u8; 4] {
        self.windows
    }

    /// Whether an address is in one of the windows.
    pub(crate) const fn answers(address: u32) -> bool {
        address >= 0xC0_0000
    }

    pub(crate) const fn has_register(address: u16) -> bool {
        matches!(address, 0x4800..0x4808)
    }

    /// Where an address of the windows is in the ROM.
    pub(crate) fn rom_address(&self, address: u32, size: usize) -> usize {
        let window = self.windows[(address >> 20 & 3) as usize];
        (usize::from(window) << 20 | (address & 0xF_FFFF) as usize) % size.max(1)
    }

    pub(crate) fn read(&self, address: u32, rom: &[u8]) -> Option<u8> {
        if Self::answers(address) {
            return rom.get(self.rom_address(address, rom.len())).copied();
        }
        match address as u16 {
            low @ 0x4800..=0x4801 => Some(self.channels[usize::from(low & 1)]),
            low @ 0x4804..=0x4807 => Some(self.windows[usize::from(low & 3)]),
            _ => None,
        }
    }

    pub(crate) fn write(&mut self, address: u32, value: u8) {
        if Self::answers(address) {
            return;
        }
        match address as u16 {
            low @ 0x4800..=0x4801 => self.channels[usize::from(low & 1)] = value,
            low @ 0x4804..=0x4807 => self.windows[usize::from(low & 3)] = value,
            _ => {}
        }
    }

    /// A DMA channel starts to read from an address. Whether [`Sdd1::unpack`] has its bytes.
    pub(crate) fn begin(&mut self, channel: usize, address: u32, rom: &[u8]) -> bool {
        let bit = 1 << channel;
        if self.channels[0] & self.channels[1] & bit == 0 || !Self::answers(address) {
            return false;
        }
        self.channels[1] &= !bit;
        self.unpacker = Unpacker::new(rom, self.rom_address(address, rom.len()));
        true
    }

    /// The next bytes of that DMA.
    pub(crate) fn unpack(&mut self, rom: &[u8], bytes: &mut [u8]) {
        self.unpacker.take(rom, bytes);
    }
}
