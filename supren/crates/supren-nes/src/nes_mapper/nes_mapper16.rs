/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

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
pub struct nes_mapper16_t {
    pub chr: [u8; 8],
    pub prg: u8,
    pub irq_enable: u8,
    pub irq_counter: u16,
    pub irq_latch: u16,
    pub eeprom: [u8; 256],
    pub eeprom_state: u8,
    pub eeprom_word: u8,
    pub eeprom_shift: u8,
    pub eeprom_bit_count: u8,
    pub eeprom_scl: u8,
    pub eeprom_sda: u8,
    pub eeprom_out: u8,
    pub eeprom_type: u8,
}
pub const MAPPER16_EEPROM_READ: u32 = 4;
pub const MAPPER16_EEPROM_WRITE: u32 = 3;
pub const MAPPER16_EEPROM_WORD: u32 = 2;
pub const MAPPER16_EEPROM_DEVICE: u32 = 1;
pub const MAPPER16_EEPROM_STANDBY: u32 = 0;
pub const MAPPER16_EEPROM_24C02: u32 = 2;
pub const MAPPER16_EEPROM_24C01: u32 = 1;
pub const MAPPER16_EEPROM_AUTO: u32 = 0;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper16_update_prg(nes: &mut nes) {
    unsafe {
        let m = *nes.nes_mapper.state.mapper16_ref();
        let last = nes.nes_rom.prg_rom_size.wrapping_sub(1);
        nes_load_prgrom_16k(0_u8, u16::from(m.prg) % nes.nes_rom.prg_rom_size, nes);
        nes_load_prgrom_16k(1_u8, last, nes);
    }
}
unsafe fn mapper16_update_chr(nes: &mut nes) {
    unsafe {
        let chr_count = nes.nes_rom.chr_rom_size.wrapping_mul(8);
        if chr_count == 0 {
            return;
        }
        for i in 0..8_u8 {
            nes_load_chrrom_1k(
                i,
                u16::from(nes.nes_mapper.state.mapper16_ref().chr[usize::from(i)]) % chr_count,
                nes,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        let mut chr = [0; 8];
        for (index, bank) in chr.iter_mut().enumerate() {
            *bank = index as u8;
        }
        *nes.nes_mapper.state.mapper16() = nes_mapper16_t {
            chr,
            prg: 0,
            irq_enable: 0,
            irq_counter: 0,
            irq_latch: 0,
            eeprom: [0xff; 256],
            eeprom_state: 0,
            eeprom_word: 0,
            eeprom_shift: 0,
            eeprom_bit_count: 0,
            eeprom_scl: 0,
            eeprom_sda: 0,
            eeprom_out: 0,
            eeprom_type: 0,
        };
        mapper16_update_prg(nes);
        mapper16_update_chr(nes);
        nes_ppu_screen_mirrors(
            nes,
            if nes.nes_rom.mirroring_type != 0 {
                NES_MIRROR_VERTICAL
            } else {
                NES_MIRROR_HORIZONTAL
            },
        );
    }
}
unsafe fn mapper16_eeprom_start(m: &mut nes_mapper16_t) {
    m.eeprom_state = MAPPER16_EEPROM_DEVICE as u8;
    m.eeprom_shift = 0_u8;
    m.eeprom_bit_count = 0_u8;
}
unsafe fn mapper16_eeprom_write(m: &mut nes_mapper16_t, data: u8) {
    unsafe {
        let scl = (data >> 5) & 1;
        let sda = (data >> 6) & 1;
        if m.eeprom_scl != 0 && scl != 0 {
            if m.eeprom_sda != 0 && sda == 0 {
                mapper16_eeprom_start(m);
            } else if m.eeprom_sda == 0 && sda != 0 {
                m.eeprom_state = MAPPER16_EEPROM_STANDBY as u8;
            }
        } else if m.eeprom_scl == 0 && scl != 0 {
            match m.eeprom_state {
                1 => {
                    m.eeprom_shift = (m.eeprom_shift << 1) | sda;
                    m.eeprom_bit_count = m.eeprom_bit_count.wrapping_add(1);
                    if m.eeprom_bit_count == 8 {
                        if m.eeprom_type == MAPPER16_EEPROM_AUTO as u8 {
                            m.eeprom_type = if m.eeprom_shift & 0xf0 == 0xa0 {
                                MAPPER16_EEPROM_24C02 as u8
                            } else {
                                MAPPER16_EEPROM_24C01 as u8
                            };
                        }
                        if m.eeprom_type == MAPPER16_EEPROM_24C02 as u8 {
                            if m.eeprom_shift & 0xf0 != 0xa0 {
                                m.eeprom_out = 1_u8;
                                m.eeprom_state = MAPPER16_EEPROM_STANDBY as u8;
                            } else if m.eeprom_shift & 1 != 0 {
                                m.eeprom_state = MAPPER16_EEPROM_READ as u8;
                            } else {
                                m.eeprom_state = MAPPER16_EEPROM_WORD as u8;
                                m.eeprom_shift = 0_u8;
                            }
                        } else {
                            m.eeprom_word = m.eeprom_shift >> 1;
                            if m.eeprom_shift & 1 != 0 {
                                m.eeprom_state = MAPPER16_EEPROM_READ as u8;
                            } else {
                                m.eeprom_state = MAPPER16_EEPROM_WRITE as u8;
                                m.eeprom_shift = 0_u8;
                            }
                        }
                    }
                }
                2 => {
                    if m.eeprom_bit_count == 8 {
                        m.eeprom_out = 0_u8;
                        m.eeprom_shift = 0_u8;
                        m.eeprom_bit_count = 0_u8;
                    } else {
                        m.eeprom_shift = (m.eeprom_shift << 1) | sda;
                        m.eeprom_bit_count = m.eeprom_bit_count.wrapping_add(1);
                        if m.eeprom_bit_count == 8 {
                            m.eeprom_word = m.eeprom_shift;
                            m.eeprom_state = MAPPER16_EEPROM_WRITE as u8;
                        }
                    }
                }
                3 => {
                    if m.eeprom_bit_count == 8 {
                        m.eeprom_out = 0_u8;
                        m.eeprom_shift = 0_u8;
                        m.eeprom_bit_count = 0_u8;
                    } else {
                        m.eeprom_shift = (m.eeprom_shift << 1) | sda;
                        m.eeprom_bit_count = m.eeprom_bit_count.wrapping_add(1);
                        if m.eeprom_bit_count == 8 {
                            let fresh0 = m.eeprom_word;
                            m.eeprom_word = m.eeprom_word.wrapping_add(1);
                            m.eeprom[fresh0 as usize] = m.eeprom_shift;
                        }
                    }
                }
                4 => {
                    if m.eeprom_bit_count == 8 {
                        m.eeprom_out = 0_u8;
                        let fresh1 = m.eeprom_word;
                        m.eeprom_word = m.eeprom_word.wrapping_add(1);
                        m.eeprom_shift = m.eeprom[fresh1 as usize];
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
}
unsafe fn mapper16_do_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0x000f {
            0..=7 => {
                nes.nes_mapper.state.mapper16().chr[usize::from(address & 0x7)] = data;
                mapper16_update_chr(nes);
            }
            8 => {
                nes.nes_mapper.state.mapper16().prg = data & 0x0f;
                mapper16_update_prg(nes);
            }
            9 => match data & 0x03 {
                0 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
                }
                1 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
                }
                2 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
                }
                3 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
                }
                _ => {}
            },
            10 => {
                nes.nes_mapper.state.mapper16().irq_enable = data & 1;
                nes.nes_cpu.irq_pending = 0_u8;
                nes.nes_mapper.state.mapper16().irq_counter =
                    nes.nes_mapper.state.mapper16().irq_latch;
            }
            11 => {
                nes.nes_mapper.state.mapper16().irq_latch =
                    nes.nes_mapper.state.mapper16().irq_latch & 0xff00 | u16::from(data);
            }
            12 => {
                nes.nes_mapper.state.mapper16().irq_latch =
                    nes.nes_mapper.state.mapper16().irq_latch & 0x00ff | (u16::from(data) << 8);
            }
            13 => {
                mapper16_eeprom_write(nes.nes_mapper.state.mapper16(), data);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, _address: u16) -> u8 {
    unsafe { 0xe7 | (nes.nes_mapper.state.mapper16_ref().eeprom_out << 4) }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper16_do_write(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper16_do_write(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper16_ref().irq_enable == 0 {
            return;
        }
        if nes.nes_mapper.state.mapper16_ref().irq_counter < cycles {
            nes.nes_mapper.state.mapper16().irq_counter = 0xffff_u16;
            nes.nes_mapper.state.mapper16().irq_enable = 0_u8;
            nes_cpu_irq(nes);
        } else {
            nes.nes_mapper.state.mapper16().irq_counter -= cycles;
        };
    }
}
pub unsafe fn nes_mapper16_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M16Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M16Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M16Sram);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M16ReadSram);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M16CpuClock);
    NES_OK
}
