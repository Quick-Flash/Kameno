/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper159_t {
    // SAFETY: see above.
    unsafe { s.mapper159() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper159_t {
    // SAFETY: see above.
    unsafe { s.mapper159_ref() }
}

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
pub struct mapper159_t {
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
unsafe fn mapper159_update_banks(nes: &mut nes) {
    let m = *state_ref(&nes.nes_mapper.state);
    let mut prg16: u8 = (m.prg_bank_count as u32).wrapping_div(2_u32) as u8;
    if prg16 as u32 == 0_u32 {
        prg16 = 1_u8;
    }
    nes_load_prgrom_16k(0, u16::from(m.prg) % u16::from(prg16), nes);
    nes_load_prgrom_16k(1_u8, (prg16 as u32).wrapping_sub(1_u32) as u16, nes);
    if m.chr_bank_count as u32 > 0_u32 {
        let mut i: u8 = 0_u8;
        while (i as u32) < 8_u32 {
            nes_load_chrrom_1k(i, u16::from(m.chr[i as usize]) % m.chr_bank_count, nes);
            i = i.wrapping_add(1);
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper159_t {
            chr: [0; 8],
            prg: 0,
            irq_enable: 0,
            irq_counter: 0,
            irq_latch: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2) as u8,
            chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8),
            eeprom: [0xff; 128],
            eeprom_state: 0,
            eeprom_word: 0,
            eeprom_shift: 0,
            eeprom_bit_count: 0,
            eeprom_scl: 0,
            eeprom_sda: 0,
            eeprom_out: 0,
        };
        if state_ref(&nes.nes_mapper.state).chr_bank_count == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper159_update_banks(nes);
        nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
    }
}
unsafe fn mapper159_eeprom_start(m: &mut mapper159_t) {
    m.eeprom_state = MAPPER159_EEPROM_ADDRESS as u8;
    m.eeprom_word = 0_u8;
    m.eeprom_shift = 0_u8;
    m.eeprom_bit_count = 0_u8;
}
unsafe fn mapper159_eeprom_write(m: &mut mapper159_t, data: u8) {
    unsafe {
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
                    if (m.eeprom_bit_count as u32) < 7_u32 {
                        m.eeprom_word = (m.eeprom_word << 1 | sda) & 0x7f;
                    } else if sda != 0 {
                        m.eeprom_state = MAPPER159_EEPROM_READ as u8;
                    } else {
                        m.eeprom_state = MAPPER159_EEPROM_WRITE as u8;
                    }
                    m.eeprom_bit_count = m.eeprom_bit_count.wrapping_add(1);
                }
                2 => {
                    if m.eeprom_bit_count as u32 == 8_u32 {
                        m.eeprom_out = 0_u8;
                        m.eeprom_shift = 0_u8;
                        m.eeprom_bit_count = 0_u8;
                    } else {
                        m.eeprom_shift = m.eeprom_shift << 1 | sda;
                        m.eeprom_bit_count = m.eeprom_bit_count.wrapping_add(1);
                        if m.eeprom_bit_count as u32 == 8_u32 {
                            m.eeprom[m.eeprom_word as usize] = m.eeprom_shift;
                            m.eeprom_word =
                                ((m.eeprom_word as u32).wrapping_add(1_u32) & 0x7f_u32) as u8;
                        }
                    }
                }
                3 => {
                    if m.eeprom_bit_count as u32 == 8_u32 {
                        m.eeprom_out = 0_u8;
                        m.eeprom_shift = m.eeprom[m.eeprom_word as usize];
                        m.eeprom_word =
                            ((m.eeprom_word as u32).wrapping_add(1_u32) & 0x7f_u32) as u8;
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
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let reg = (address & 0xf) as u8;
        match reg {
            0..=7 => {
                state(&mut nes.nes_mapper.state).chr[reg as usize] = data;
                mapper159_update_banks(nes);
            }
            8 => {
                state(&mut nes.nes_mapper.state).prg = (data as u32 & 0xf_u32) as u8;
                mapper159_update_banks(nes);
            }
            9 => match data as u32 & 0x3_u32 {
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
                let m = state(&mut nes.nes_mapper.state);
                m.irq_enable = (data as u32 & 0x1_u32) as u8;
                m.irq_counter = m.irq_latch;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            11 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_latch = (m.irq_latch & 0xff00) | u16::from(data);
            }
            12 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_latch = (m.irq_latch & 0xff) | (u16::from(data) << 8);
            }
            13 => {
                mapper159_eeprom_write(state(&mut nes.nes_mapper.state), data);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, _address: u16) -> u8 {
    0xe7 | (state_ref(&nes.nes_mapper.state).eeprom_out << 4)
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    if state_ref(&nes.nes_mapper.state).irq_enable == 0 {
        return;
    }
    if state_ref(&nes.nes_mapper.state).irq_counter <= cycles {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = 0_u16;
        m.irq_enable = 0_u8;
        nes_cpu_irq(nes);
    } else {
        state(&mut nes.nes_mapper.state).irq_counter -= cycles;
    };
}
pub(crate) unsafe fn nes_mapper_write_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        nes_mapper_write(nes, address, data);
    }
}
pub unsafe fn nes_mapper159_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M159Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M159Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M159WriteSram);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M159ReadSram);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M159CpuClock);
    NES_OK
}
