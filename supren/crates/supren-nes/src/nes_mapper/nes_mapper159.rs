/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper159 {
    pub chr: [u8; 8],
    pub prg: u8,
    pub irq_enable: u8,
    pub irq_counter: u16,
    pub irq_latch: u16,
    pub prg_bank_count: u8,
    pub chr_bank_count: u16,
    pub eeprom: [u8; 128],
    pub eeprom_state: u8,
    pub eeprom_word: u8,
    pub eeprom_shift: u8,
    pub eeprom_bit_count: u8,
    pub eeprom_scl: u8,
    pub eeprom_sda: u8,
    pub eeprom_out: u8,
}
pub const MAPPER159_EEPROM_READ: u32 = 3;
pub const MAPPER159_EEPROM_WRITE: u32 = 2;
pub const MAPPER159_EEPROM_ADDRESS: u32 = 1;
pub const MAPPER159_EEPROM_STANDBY: u32 = 0;
pub const NES_OK: i32 = 0_i32;
impl Mapper159 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let mut prg16: u8 = m.prg_bank_count / 2;
        if prg16 == 0 {
            prg16 = 1_u8;
        }
        v.load_prgrom_16k(0, u16::from(m.prg) % u16::from(prg16));
        v.load_prgrom_16k(1_u8, u16::from(prg16).wrapping_sub(1));
        if m.chr_bank_count > 0 {
            let mut i: u8 = 0_u8;
            while i < 8 {
                v.load_chrrom_1k(i, u16::from(m.chr[i as usize]) % m.chr_bank_count);
                i = i.wrapping_add(1);
            }
        }
    }
}
impl MapperHooks for Mapper159 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper159 {
            chr: [0; 8],
            prg: 0,
            irq_enable: 0,
            irq_counter: 0,
            irq_latch: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
            eeprom: [0xff; 128],
            eeprom_state: 0,
            eeprom_word: 0,
            eeprom_shift: 0,
            eeprom_bit_count: 0,
            eeprom_scl: 0,
            eeprom_sda: 0,
            eeprom_out: 0,
        };
        if self.chr_bank_count == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_banks(v);
        v.screen_mirrors(NES_MIRROR_VERTICAL);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let reg = (address & 0xf) as u8;
        match reg {
            0..=7 => {
                self.chr[reg as usize] = data;
                self.update_banks(v);
            }
            8 => {
                self.prg = data & 0xf;
                self.update_banks(v);
            }
            9 => match data & 0x3 {
                0 => {
                    v.screen_mirrors(NES_MIRROR_VERTICAL);
                }
                1 => {
                    v.screen_mirrors(NES_MIRROR_HORIZONTAL);
                }
                2 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
                }
                3 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
                }
                _ => {}
            },
            10 => {
                let m = &mut *self;
                m.irq_enable = data & 0x1;
                m.irq_counter = m.irq_latch;
                v.cpu.irq_pending = 0_u8;
            }
            11 => {
                let m = &mut *self;
                m.irq_latch = (m.irq_latch & 0xff00) | u16::from(data);
            }
            12 => {
                let m = &mut *self;
                m.irq_latch = (m.irq_latch & 0xff) | (u16::from(data) << 8);
            }
            13 => {
                mapper159_eeprom_write(&mut *self, data);
            }
            _ => {}
        };
    }

    fn read_sram(&mut self, _v: &mut MapperView<'_>, _address: u16) -> u8 {
        0xe7 | (self.eeprom_out << 4)
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        if self.irq_counter <= cycles {
            let m = &mut *self;
            m.irq_counter = 0_u16;
            m.irq_enable = 0_u8;
            v.irq();
        } else {
            self.irq_counter -= cycles;
        };
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.write(v, address, data);
    }
}
fn mapper159_eeprom_start(m: &mut Mapper159) {
    m.eeprom_state = MAPPER159_EEPROM_ADDRESS as u8;
    m.eeprom_word = 0_u8;
    m.eeprom_shift = 0_u8;
    m.eeprom_bit_count = 0_u8;
}
fn mapper159_eeprom_write(m: &mut Mapper159, data: u8) {
    let scl = (data >> 5) & 1;
    let sda = (data >> 6) & 1;
    if m.eeprom_scl != 0 && scl != 0 {
        if m.eeprom_sda != 0 && sda == 0 {
            mapper159_eeprom_start(m);
        } else if m.eeprom_sda == 0 && sda != 0 {
            m.eeprom_state = MAPPER159_EEPROM_STANDBY as u8;
        }
    } else if m.eeprom_scl == 0 && scl != 0 {
        match m.eeprom_state {
            1 => {
                if m.eeprom_bit_count < 7 {
                    m.eeprom_word = (m.eeprom_word << 1 | sda) & 0x7f;
                } else if sda != 0 {
                    m.eeprom_state = MAPPER159_EEPROM_READ as u8;
                } else {
                    m.eeprom_state = MAPPER159_EEPROM_WRITE as u8;
                }
                m.eeprom_bit_count = m.eeprom_bit_count.wrapping_add(1);
            }
            2 => {
                if m.eeprom_bit_count == 8 {
                    m.eeprom_out = 0_u8;
                    m.eeprom_shift = 0_u8;
                    m.eeprom_bit_count = 0_u8;
                } else {
                    m.eeprom_shift = m.eeprom_shift << 1 | sda;
                    m.eeprom_bit_count = m.eeprom_bit_count.wrapping_add(1);
                    if m.eeprom_bit_count == 8 {
                        m.eeprom[m.eeprom_word as usize] = m.eeprom_shift;
                        m.eeprom_word = m.eeprom_word.wrapping_add(1) & 0x7f;
                    }
                }
            }
            3 => {
                if m.eeprom_bit_count == 8 {
                    m.eeprom_out = 0_u8;
                    m.eeprom_shift = m.eeprom[m.eeprom_word as usize];
                    m.eeprom_word = m.eeprom_word.wrapping_add(1) & 0x7f;
                    m.eeprom_bit_count = 0_u8;
                } else {
                    m.eeprom_out = m.eeprom_shift >> 7;
                    m.eeprom_shift <<= 1;
                    m.eeprom_bit_count = m.eeprom_bit_count.wrapping_add(1);
                }
            }
            _ => {}
        }
    }
    m.eeprom_scl = scl;
    m.eeprom_sda = sda;
}
pub fn nes_mapper159_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
