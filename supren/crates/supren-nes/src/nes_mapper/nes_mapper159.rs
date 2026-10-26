/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_16k};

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
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper159_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper159_t = (*nes).nes_mapper.mapper_register as *mut mapper159_t;
    let mut prg16: u8 = ((*m).prg_bank_count as u32).wrapping_div(2_u32) as u8;
    if prg16 as u32 == 0_u32 {
        prg16 = 1_u8;
    }
    nes_load_prgrom_16k(nes, 0, u16::from((*m).prg) % u16::from(prg16));
    nes_load_prgrom_16k(nes, 1_u8, (prg16 as u32).wrapping_sub(1_u32) as u16);
    if (*m).chr_bank_count as u32 > 0_u32 {
        let mut i: u8 = 0_u8;
        while (i as u32) < 8_u32 {
            nes_load_chrrom_1k(
                nes,
                i,
                u16::from((*m).chr[i as usize]) % (*m).chr_bank_count,
            );
            i = i.wrapping_add(1);
        }
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper159_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper159_t = (*nes).nes_mapper.mapper_register as *mut mapper159_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper159_t>() as usize,
    );
    nes_memset(
        &raw mut (*m).eeprom as *mut u8 as *mut (),
        0xff_i32,
        ::core::mem::size_of::<[u8; 128]>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    if (*m).chr_bank_count as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper159_update_banks(nes);
    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
}
unsafe fn mapper159_eeprom_start(mut m: *mut mapper159_t) {
    (*m).eeprom_state = MAPPER159_EEPROM_ADDRESS as u8;
    (*m).eeprom_word = 0_u8;
    (*m).eeprom_shift = 0_u8;
    (*m).eeprom_bit_count = 0_u8;
}
unsafe fn mapper159_eeprom_write(mut m: *mut mapper159_t, mut data: u8) {
    let scl = (data >> 5) & 1;
    let sda = (data >> 6) & 1;
    if (*m).eeprom_scl != 0 && scl != 0 {
        if (*m).eeprom_sda != 0 && sda == 0 {
            mapper159_eeprom_start(m);
        } else if (*m).eeprom_sda == 0 && sda != 0 {
            (*m).eeprom_state = MAPPER159_EEPROM_STANDBY as u8;
        }
    } else if (*m).eeprom_scl == 0 && scl != 0 {
        match (*m).eeprom_state {
            1 => {
                if ((*m).eeprom_bit_count as u32) < 7_u32 {
                    (*m).eeprom_word = ((*m).eeprom_word << 1 | sda) & 0x7f;
                } else if sda != 0 {
                    (*m).eeprom_state = MAPPER159_EEPROM_READ as u8;
                } else {
                    (*m).eeprom_state = MAPPER159_EEPROM_WRITE as u8;
                }
                (*m).eeprom_bit_count = (*m).eeprom_bit_count.wrapping_add(1);
            }
            2 => {
                if (*m).eeprom_bit_count as u32 == 8_u32 {
                    (*m).eeprom_out = 0_u8;
                    (*m).eeprom_shift = 0_u8;
                    (*m).eeprom_bit_count = 0_u8;
                } else {
                    (*m).eeprom_shift = (*m).eeprom_shift << 1 | sda;
                    (*m).eeprom_bit_count = (*m).eeprom_bit_count.wrapping_add(1);
                    if (*m).eeprom_bit_count as u32 == 8_u32 {
                        (*m).eeprom[(*m).eeprom_word as usize] = (*m).eeprom_shift;
                        (*m).eeprom_word =
                            (((*m).eeprom_word as u32).wrapping_add(1_u32) & 0x7f_u32) as u8;
                    }
                }
            }
            3 => {
                if (*m).eeprom_bit_count as u32 == 8_u32 {
                    (*m).eeprom_out = 0_u8;
                    (*m).eeprom_shift = (*m).eeprom[(*m).eeprom_word as usize];
                    (*m).eeprom_word =
                        (((*m).eeprom_word as u32).wrapping_add(1_u32) & 0x7f_u32) as u8;
                    (*m).eeprom_bit_count = 0_u8;
                } else {
                    (*m).eeprom_out = (*m).eeprom_shift >> 7;
                    (*m).eeprom_shift <<= 1;
                    (*m).eeprom_bit_count = (*m).eeprom_bit_count.wrapping_add(1);
                }
            }
            _ => {}
        }
    }
    (*m).eeprom_scl = scl;
    (*m).eeprom_sda = sda;
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper159_t = (*nes).nes_mapper.mapper_register as *mut mapper159_t;
    let reg = (address & 0xf) as u8;
    match reg {
        0..=7 => {
            (*m).chr[reg as usize] = data;
            mapper159_update_banks(nes);
        }
        8 => {
            (*m).prg = (data as u32 & 0xf_u32) as u8;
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
            (*m).irq_enable = (data as u32 & 0x1_u32) as u8;
            (*m).irq_counter = (*m).irq_latch;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        11 => {
            (*m).irq_latch = ((*m).irq_latch & 0xff00) | u16::from(data);
        }
        12 => {
            (*m).irq_latch = ((*m).irq_latch & 0xff) | (u16::from(data) << 8);
        }
        13 => {
            mapper159_eeprom_write(m, data);
        }
        _ => {}
    };
}
unsafe fn nes_mapper_read_sram(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper159_t = (*nes).nes_mapper.mapper_register as *mut mapper159_t;
    0xe7 | ((*m).eeprom_out << 4)
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut mapper159_t = (*nes).nes_mapper.mapper_register as *mut mapper159_t;
    if (*m).irq_enable == 0 {
        return;
    }
    if (*m).irq_counter <= cycles {
        (*m).irq_counter = 0_u16;
        (*m).irq_enable = 0_u8;
        nes_cpu_irq(nes);
    } else {
        (*m).irq_counter -= cycles;
    };
}
pub unsafe fn nes_mapper159_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_sram =
        Some(nes_mapper_read_sram as unsafe fn(*mut nes, u16) -> u8)
            as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    NES_OK
}
