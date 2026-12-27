/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use alloc::{boxed::Box, vec};

const BLOCK_BYTES: usize = 8;
const PROGRAM_CYCLES: u32 = 115_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EepromSize {
    Bytes512,
    Bytes8K,
}

impl EepromSize {
    const fn len(self) -> usize {
        match self {
            Self::Bytes512 => 512,
            Self::Bytes8K => 8192,
        }
    }

    const fn address_bits(self) -> u8 {
        match self {
            Self::Bytes512 => 6,
            Self::Bytes8K => 14,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Command,
    Address {
        read: bool,
        bits: u8,
        value: u16,
    },
    WriteData {
        address: usize,
        bits: u8,
        value: u64,
    },
    WriteStop {
        address: usize,
        value: u64,
    },
    ReadStop {
        address: usize,
    },
    ReadBits {
        address: usize,
        bit: u8,
    },
}

/// GBA EEPROM serial device. A transfer is one bit per DMA halfword access;
/// callers select the cartridge capacity from ROM/DMA command sizing.
pub(crate) struct Eeprom {
    size: EepromSize,
    bytes: Box<[u8]>,
    state: State,
    command_first: Option<bool>,
    busy_cycles: u32,
    dirty: bool,
}

impl Eeprom {
    pub(crate) fn new(size: EepromSize) -> Self {
        Self {
            size,
            bytes: vec![0xff; size.len()].into_boxed_slice(),
            state: State::Command,
            command_first: None,
            busy_cycles: 0,
            dirty: false,
        }
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> bool {
        if bytes.len() != self.bytes.len() {
            return false;
        }
        self.bytes.copy_from_slice(bytes);
        self.dirty = false;
        self.reset();
        true
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub(crate) fn mark_clean(&mut self) {
        self.dirty = false;
    }

    pub(crate) fn advance(&mut self, cycles: u32) {
        self.busy_cycles = self.busy_cycles.saturating_sub(cycles);
    }

    pub(crate) fn reset(&mut self) {
        self.state = State::Command;
        self.command_first = None;
    }

    /// Clock a single SI bit into the chip. `EepromSize` is selected explicitly
    /// by the cartridge configuration or inferred from the ROM/DMA command.
    pub(crate) fn write_bit(&mut self, bit: u16) {
        let one = bit & 1 != 0;
        match self.state {
            State::Command => {
                if let Some(first) = self.command_first.take() {
                    // 10 = write, 11 = read; unsupported command returns idle.
                    self.state = match (first, one) {
                        (true, false) => State::Address {
                            read: false,
                            bits: 0,
                            value: 0,
                        },
                        (true, true) => State::Address {
                            read: true,
                            bits: 0,
                            value: 0,
                        },
                        _ => State::Command,
                    };
                } else {
                    self.command_first = Some(one);
                }
            }
            State::Address { read, bits, value } => {
                let next = (value << 1) | u16::from(one);
                if bits + 1 == self.size.address_bits() {
                    let address =
                        (usize::from(next) & ((self.size.len() / BLOCK_BYTES) - 1)) * BLOCK_BYTES;
                    self.state = if read {
                        State::ReadStop { address }
                    } else {
                        State::WriteData {
                            address,
                            bits: 0,
                            value: 0,
                        }
                    };
                } else {
                    self.state = State::Address {
                        read,
                        bits: bits + 1,
                        value: next,
                    };
                }
            }
            State::WriteData {
                address,
                bits,
                value,
            } => {
                let next = (value << 1) | u64::from(one);
                self.state = if bits + 1 == 64 {
                    State::WriteStop {
                        address,
                        value: next,
                    }
                } else {
                    State::WriteData {
                        address,
                        bits: bits + 1,
                        value: next,
                    }
                };
            }
            State::WriteStop { address, value } => {
                if !one {
                    for index in 0..BLOCK_BYTES {
                        let shift = 56 - index * 8;
                        self.bytes[address + index] = (value >> shift) as u8;
                    }
                    self.dirty = true;
                    self.busy_cycles = PROGRAM_CYCLES;
                }
                self.state = State::Command;
                self.command_first = None;
            }
            // The read command's last bit is followed by four dummy zero
            // bits, then the 64 data bits. The chip ignores that bit: A Link
            // to the Past sends a one when it checks its save.
            State::ReadStop { address } => self.state = State::ReadBits { address, bit: 0 },
            State::ReadBits { .. } => self.state = State::Command,
        }
    }

    /// Clock one SO bit out. The first four bits after a read command are 0;
    /// idle and post-write output is 1 when ready and 0 while programming.
    pub(crate) fn read_bit(&mut self) -> u16 {
        match self.state {
            State::ReadBits { address, bit } if bit < 68 => {
                if bit < 4 {
                    self.state = State::ReadBits {
                        address,
                        bit: bit + 1,
                    };
                    return 0;
                }
                let data_bit = bit - 4;
                let value =
                    (self.bytes[address + usize::from(data_bit / 8)] >> (7 - data_bit % 8)) & 1;
                self.state = if bit == 67 {
                    State::Command
                } else {
                    State::ReadBits {
                        address,
                        bit: bit + 1,
                    }
                };
                u16::from(value)
            }
            _ => u16::from(self.busy_cycles == 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn send(e: &mut Eeprom, bit: bool) {
        e.write_bit(u16::from(bit));
    }
    fn send_num(e: &mut Eeprom, value: u64, bits: u8) {
        for shift in (0..bits).rev() {
            send(e, (value >> shift) & 1 != 0);
        }
    }
    fn write_block(e: &mut Eeprom, addr: u16, data: u64) {
        send_num(e, 0b10, 2);
        send_num(e, u64::from(addr), e.size.address_bits());
        send_num(e, data, 64);
        send(e, false);
    }
    fn read_block(e: &mut Eeprom, addr: u16) -> Vec<u16> {
        send_num(e, 0b11, 2);
        send_num(e, u64::from(addr), e.size.address_bits());
        send(e, false);
        (0..68).map(|_| e.read_bit()).collect()
    }

    #[test]
    fn read_write_dummy_bits_and_dirty_persistence() {
        let mut e = Eeprom::new(EepromSize::Bytes512);
        write_block(&mut e, 3, 0x0123_4567_89ab_cdef);
        assert_eq!(
            &e.bytes()[24..32],
            &[1, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]
        );
        assert!(e.is_dirty());
        assert_eq!(e.read_bit(), 0);
        e.advance(PROGRAM_CYCLES);
        assert_eq!(e.read_bit(), 1);
        let out = read_block(&mut e, 3);
        assert_eq!(&out[..4], &[0, 0, 0, 0]);
        let value = out[4..].iter().fold(0u64, |v, b| (v << 1) | u64::from(*b));
        assert_eq!(value, 0x0123_4567_89ab_cdef);
        let snapshot = e.bytes().to_vec();
        let mut loaded = Eeprom::new(EepromSize::Bytes512);
        assert!(loaded.load(&snapshot));
        assert!(!loaded.is_dirty());
        assert!(!loaded.load(&[0; 8]));
    }

    #[test]
    fn read_ignores_the_stop_bit() {
        let mut e = Eeprom::new(EepromSize::Bytes8K);
        write_block(&mut e, 14, 0x5449_4e49_ffff_ffff);
        send_num(&mut e, 0b11, 2);
        send_num(&mut e, 14, 14);
        send(&mut e, true);
        let value = (0..68).fold(0u128, |v, _| (v << 1) | u128::from(e.read_bit()));
        assert_eq!(value, 0x5449_4e49_ffff_ffff);
    }

    #[test]
    fn address_wraps_to_capacity_and_large_chip_uses_fourteen_bits() {
        let mut small = Eeprom::new(EepromSize::Bytes512);
        write_block(&mut small, 64 + 5, 0xaabb_ccdd_eeff_0011);
        assert_eq!(
            &small.bytes()[40..48],
            &[0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff, 0, 0x11]
        );
        let mut large = Eeprom::new(EepromSize::Bytes8K);
        write_block(&mut large, 1024 + 7, 0xdead_beef_1122_3344);
        assert_eq!(
            &large.bytes()[56..64],
            &[0xde, 0xad, 0xbe, 0xef, 0x11, 0x22, 0x33, 0x44]
        );
    }
}
