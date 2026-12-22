/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::eeprom::{Eeprom, EepromSize};
use alloc::{boxed::Box, vec};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SaveType {
    #[default]
    None,
    Sram,
    Flash64,
    Flash128,
    EepromAuto,
    Eeprom512,
    Eeprom8K,
}

impl SaveType {
    /// SDK identification strings provide the default. The frontend may
    /// override the type for homebrew and carts with conflicting signatures.
    pub fn detect(rom: &[u8]) -> Self {
        if contains(rom, b"FLASH1M_V") {
            Self::Flash128
        } else if contains(rom, b"FLASH512_V") || contains(rom, b"FLASH_V") {
            Self::Flash64
        } else if contains(rom, b"SRAM_V") || contains(rom, b"SRAM_F_V") {
            Self::Sram
        } else if contains(rom, b"EEPROM_V") {
            Self::EepromAuto
        } else {
            Self::None
        }
    }

    fn byte_len(self) -> usize {
        match self {
            Self::None | Self::EepromAuto | Self::Eeprom512 | Self::Eeprom8K => 0,
            Self::Sram => 32 * 1024,
            Self::Flash64 => 64 * 1024,
            Self::Flash128 => 128 * 1024,
        }
    }
}

fn contains(rom: &[u8], marker: &[u8]) -> bool {
    // Compare only where the first byte matches: this scans the whole ROM.
    let Some(&first) = marker.first() else { return true };
    rom.iter()
        .enumerate()
        .filter(|&(_, &byte)| byte == first)
        .any(|(start, _)| rom.get(start..start + marker.len()) == Some(marker))
}

#[derive(Clone, Copy, Default)]
enum FlashState {
    #[default]
    Idle,
    Unlock,
    Command,
    Erase,
    EraseUnlock,
    EraseCommand,
    Program,
    SelectBank,
}

/// Cycles the flash chip is busy after programming a byte and after an
/// erase (as in mGBA). Games poll for the end; without the wait they would
/// write several times more bytes a frame than on a real cartridge.
const PROGRAM_CYCLES: u64 = 650;
const ERASE_CYCLES: u64 = 30_000;

pub(crate) struct Save {
    kind: SaveType,
    bytes: Box<[u8]>,
    dirty: bool,
    ids: bool,
    bank: u8,
    state: FlashState,
    /// The flash chip is busy until this cycle.
    busy_until: u64,
    eeprom: Option<Eeprom>,
    eeprom_selected: bool,
    eeprom_at: u64,
}

impl Save {
    pub(crate) fn new(kind: SaveType) -> Self {
        Self {
            kind,
            bytes: vec![0xff; kind.byte_len()].into_boxed_slice(),
            dirty: false,
            ids: false,
            bank: 0,
            state: FlashState::default(),
            busy_until: 0,
            eeprom: match kind {
                SaveType::EepromAuto | SaveType::Eeprom512 => {
                    Some(Eeprom::new(EepromSize::Bytes512))
                }
                SaveType::Eeprom8K => Some(Eeprom::new(EepromSize::Bytes8K)),
                _ => None,
            },
            eeprom_selected: kind != SaveType::EepromAuto,
            eeprom_at: 0,
        }
    }

    pub(crate) fn kind(&self) -> SaveType {
        self.kind
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        self.eeprom.as_ref().map_or(&self.bytes, Eeprom::bytes)
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> bool {
        if self.kind == SaveType::EepromAuto {
            match bytes.len() {
                512 => self.select_eeprom(EepromSize::Bytes512),
                8192 => self.select_eeprom(EepromSize::Bytes8K),
                _ => return false,
            }
        }
        if let Some(eeprom) = self.eeprom.as_mut() {
            return eeprom.load(bytes);
        }
        if bytes.len() != self.bytes.len() {
            return false;
        }
        self.bytes.copy_from_slice(bytes);
        self.dirty = false;
        self.ids = false;
        self.bank = 0;
        self.state = FlashState::Idle;
        self.busy_until = 0;
        true
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.dirty || self.eeprom.as_ref().is_some_and(Eeprom::is_dirty)
    }

    pub(crate) fn mark_clean(&mut self) {
        self.dirty = false;
        if let Some(eeprom) = self.eeprom.as_mut() {
            eeprom.mark_clean();
        }
    }

    pub(crate) fn is_eeprom(&self, addr: u32, rom_len: usize) -> bool {
        self.eeprom.is_some()
            && addr >> 24 == 0x0d
            && (rom_len <= 16 * 1024 * 1024 || addr >= 0x0dff_ff00)
    }

    fn select_eeprom(&mut self, size: EepromSize) {
        let bytes = match size {
            EepromSize::Bytes512 => 512,
            EepromSize::Bytes8K => 8192,
        };
        if self.bytes().len() != bytes {
            self.eeprom = Some(Eeprom::new(size));
        }
        self.eeprom_selected = true;
    }

    pub(crate) fn configure_eeprom_dma(&mut self, halfwords: u32) {
        if self.eeprom_selected {
            return;
        }
        match halfwords {
            9 | 73 => self.select_eeprom(EepromSize::Bytes512),
            17 | 81 => self.select_eeprom(EepromSize::Bytes8K),
            _ => {}
        }
    }

    fn sync_eeprom(&mut self, now: u64) -> Option<&mut Eeprom> {
        let eeprom = self.eeprom.as_mut()?;
        let cycles = now.saturating_sub(self.eeprom_at).min(u64::from(u32::MAX)) as u32;
        self.eeprom_at = now;
        eeprom.advance(cycles);
        Some(eeprom)
    }

    pub(crate) fn eeprom_read(&mut self, now: u64) -> u16 {
        self.sync_eeprom(now).map_or(1, Eeprom::read_bit)
    }

    pub(crate) fn eeprom_write(&mut self, now: u64, value: u16) {
        if let Some(eeprom) = self.sync_eeprom(now) {
            eeprom.write_bit(value);
        }
    }

    /// The cycle the flash chip is done at (past: it is idle).
    pub(crate) fn busy_until(&self) -> u64 {
        self.busy_until
    }

    /// The byte at `addr`, or the flash chip's status while it is busy:
    /// bit 7 is the inverse of the data's ("not done yet") and bit 5 is
    /// clear (set, it tells the game that the chip failed).
    pub(crate) fn read(&self, addr: u16, now: u64) -> u8 {
        if now < self.busy_until {
            return !self.bytes[self.offset(addr)] & 0x80;
        }
        match (self.kind, self.ids, addr) {
            (
                SaveType::None | SaveType::EepromAuto | SaveType::Eeprom512 | SaveType::Eeprom8K,
                _,
                _,
            ) => 0xff,
            (SaveType::Flash64, true, 0) => 0x32,
            (SaveType::Flash64, true, 1) => 0x1b,
            (SaveType::Flash128, true, 0) => 0x62,
            (SaveType::Flash128, true, 1) => 0x13,
            _ => self.bytes[self.offset(addr)],
        }
    }

    fn offset(&self, addr: u16) -> usize {
        if self.kind == SaveType::Sram {
            usize::from(addr & 0x7fff)
        } else {
            (usize::from(self.bank) << 16) | usize::from(addr)
        }
    }

    pub(crate) fn write(&mut self, addr: u16, value: u8, now: u64) {
        match self.kind {
            SaveType::None | SaveType::EepromAuto | SaveType::Eeprom512 | SaveType::Eeprom8K => {}
            SaveType::Sram => self.write_byte(addr, value),
            SaveType::Flash64 | SaveType::Flash128 => self.write_flash(addr, value, now),
        }
    }

    fn write_byte(&mut self, addr: u16, value: u8) {
        let offset = self.offset(addr);
        let byte = &mut self.bytes[offset];
        self.dirty |= *byte != value;
        *byte = value;
    }

    fn write_flash(&mut self, addr: u16, value: u8, now: u64) {
        use FlashState::*;
        self.state = match (self.state, addr, value) {
            (Program, _, _) => {
                self.write_byte(addr, value);
                self.busy_until = now + PROGRAM_CYCLES;
                Idle
            }
            (SelectBank, 0, bank @ 0..=1) if self.kind == SaveType::Flash128 => {
                self.bank = bank;
                Idle
            }
            (Idle | Unlock, 0x5555, 0xaa) => Unlock,
            (Unlock, 0x2aaa, 0x55) => Command,
            (Command, 0x5555, 0x90) => {
                self.ids = true;
                Idle
            }
            (Command, 0x5555, 0x80) => Erase,
            (Command, 0x5555, 0xa0) => Program,
            (Command, 0x5555, 0xb0) if self.kind == SaveType::Flash128 => SelectBank,
            (Erase, 0x5555, 0xaa) => EraseUnlock,
            (EraseUnlock, 0x2aaa, 0x55) => EraseCommand,
            (EraseCommand, 0x5555, 0x10) => {
                self.dirty |= erase(&mut self.bytes);
                self.busy_until = now + ERASE_CYCLES;
                Idle
            }
            (EraseCommand, addr, 0x30) => {
                let start = self.offset(addr & 0xf000);
                self.dirty |= erase(&mut self.bytes[start..start + 0x1000]);
                self.busy_until = now + ERASE_CYCLES;
                Idle
            }
            (_, _, 0xf0) => {
                self.ids = false;
                Idle
            }
            _ => Idle,
        };
    }
}

fn erase(bytes: &mut [u8]) -> bool {
    let changed = bytes.iter().any(|&byte| byte != 0xff);
    bytes.fill(0xff);
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(save: &mut Save, addr: u16, value: u8) {
        save.write(0x5555, 0xaa, 0);
        save.write(0x2aaa, 0x55, 0);
        save.write(addr, value, 0);
    }

    #[test]
    fn flash_program_bank_erase_and_round_trip() {
        let mut save = Save::new(SaveType::Flash128);
        assert_eq!(save.read(0x0123, u64::MAX), 0xff);
        command(&mut save, 0x5555, 0x90);
        assert_eq!((save.read(0, u64::MAX), save.read(1, u64::MAX)), (0x62, 0x13));
        save.write(0x5555, 0xf0, 0);

        command(&mut save, 0x5555, 0xa0);
        save.write(0x0123, 0x55, 0);
        command(&mut save, 0x5555, 0xb0);
        save.write(0, 1, 0);
        assert_eq!(save.read(0x0123, u64::MAX), 0xff);
        command(&mut save, 0x5555, 0xa0);
        save.write(0x0123, 0x22, 0);
        assert!(save.is_dirty());

        let mut resumed = Save::new(SaveType::Flash128);
        assert!(!resumed.load(&[0]));
        assert!(resumed.load(save.bytes()));
        assert!(!resumed.is_dirty());
        assert_eq!(resumed.read(0x0123, u64::MAX), 0x55);
        command(&mut resumed, 0x5555, 0xb0);
        resumed.write(0, 1, 0);
        assert_eq!(resumed.read(0x0123, u64::MAX), 0x22);
        command(&mut resumed, 0x5555, 0x80);
        command(&mut resumed, 0x0123, 0x30);
        assert_eq!(resumed.read(0x0123, u64::MAX), 0xff);
        command(&mut resumed, 0x5555, 0xb0);
        resumed.write(0, 0, 0);
        assert_eq!(resumed.read(0x0123, u64::MAX), 0x55);
    }

    #[test]
    fn flash_reads_busy_after_programming_and_erasing() {
        let mut save = Save::new(SaveType::Flash128);
        command(&mut save, 0x5555, 0xa0);
        save.write(0x0123, 0x55, 1000);
        assert_eq!(save.read(0x0123, 1000 + PROGRAM_CYCLES - 1), 0x80);
        assert_eq!(save.read(0x0123, 1000 + PROGRAM_CYCLES), 0x55);
        command(&mut save, 0x5555, 0x80);
        save.write(0x5555, 0xaa, 0);
        save.write(0x2aaa, 0x55, 0);
        save.write(0x0000, 0x30, 5000);
        assert_eq!(save.read(0x0123, 5000 + ERASE_CYCLES - 1), 0x00);
        assert_eq!(save.read(0x0123, 5000 + ERASE_CYCLES), 0xff);
    }
}
