/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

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
pub struct nes_mapper18_t {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub irq_enable: u8,
    pub irq_counter: u16,
    pub irq_latch: u16,
    pub irq_mask: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper18_update_prg(mut nes: *mut nes) {
    let mut m: *mut nes_mapper18_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper18_t;
    let prg_count = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    nes_load_prgrom_8k(nes, 0_u8, u16::from((*m).prg[0]) % prg_count);
    nes_load_prgrom_8k(nes, 1_u8, u16::from((*m).prg[1]) % prg_count);
    nes_load_prgrom_8k(nes, 2_u8, u16::from((*m).prg[2]) % prg_count);
    nes_load_prgrom_8k(nes, 3_u8, prg_count.wrapping_sub(1));
}
unsafe fn mapper18_update_chr(mut nes: *mut nes) {
    let mut m: *mut nes_mapper18_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper18_t;
    if (*nes).nes_rom.chr_rom_size == 0 {
        return;
    }
    let chr_count = (*nes).nes_rom.chr_rom_size.wrapping_mul(8);
    for i in 0..8_u8 {
        nes_load_chrrom_1k(nes, i, u16::from((*m).chr[usize::from(i)]) % chr_count);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper18_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper18_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper18_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper18_t>() as usize,
    );
    (*m).prg[0_usize] = 0_u8;
    (*m).prg[1_usize] = 1_u8;
    (*m).prg[2_usize] = 2_u8;
    (*m).irq_mask = 0xffff_u16;
    for i in 0..8_usize {
        (*m).chr[i] = i as u8;
    }
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    mapper18_update_prg(nes);
    mapper18_update_chr(nes);
    if (*nes).nes_rom.mirroring_type != 0 {
        nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
    } else {
        nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
    };
}
unsafe fn mapper18_reload_irq(mut nes: *mut nes) {
    let mut m: *mut nes_mapper18_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper18_t;
    (*nes).nes_cpu.irq_pending = 0_u8;
    (*m).irq_counter = (*m).irq_latch;
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper18_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper18_t;
    let nibble_sel = address & 1;
    match address & 0xf000 {
        32768 => {
            let idx = usize::from((address >> 1) & 1);
            if nibble_sel == 0 {
                (*m).prg[idx] = ((*m).prg[idx] & 0xf0) | (data & 0x0f);
            } else {
                (*m).prg[idx] = ((*m).prg[idx] & 0x0f) | ((data & 0x0f) << 4);
            }
            mapper18_update_prg(nes);
        }
        36864 => {
            if address & 0x3 <= 1 {
                if nibble_sel == 0 {
                    (*m).prg[2] = ((*m).prg[2] & 0xf0) | (data & 0x0f);
                } else {
                    (*m).prg[2] = ((*m).prg[2] & 0x0f) | ((data & 0x0f) << 4);
                }
                mapper18_update_prg(nes);
            }
        }
        40960 | 45056 | 49152 | 53248 => {
            let chr_idx = usize::from(((address.wrapping_sub(0xa000) >> 11) | (address >> 1)) & 7);
            if nibble_sel == 0 {
                (*m).chr[chr_idx] = ((*m).chr[chr_idx] & 0xf0) | (data & 0x0f);
            } else {
                (*m).chr[chr_idx] = ((*m).chr[chr_idx] & 0x0f) | ((data & 0x0f) << 4);
            }
            mapper18_update_chr(nes);
        }
        57344 => {
            let shift = (address & 0x3) * 4;
            let mask = !(0x000f_u16 << shift);
            (*m).irq_latch = ((*m).irq_latch & mask) | (u16::from(data & 0x0f) << shift);
        }
        61440 => match address & 0x3 {
            0 => {
                mapper18_reload_irq(nes);
            }
            1 => {
                (*nes).nes_cpu.irq_pending = 0_u8;
                if data & 0x8 != 0 {
                    (*m).irq_mask = 0xf_u16;
                } else if data & 0x4 != 0 {
                    (*m).irq_mask = 0xff_u16;
                } else if data & 0x2 != 0 {
                    (*m).irq_mask = 0xfff_u16;
                } else {
                    (*m).irq_mask = 0xffff_u16;
                }
                (*m).irq_enable = data & 1;
            }
            2 => match data & 0x3 {
                0 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
                }
                1 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
                }
                2 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
                }
                3 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
                }
                _ => {}
            },
            3 | _ => {}
        },
        _ => {}
    };
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut nes_mapper18_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper18_t;
    if (*m).irq_enable == 0 || cycles == 0 {
        return;
    }
    let masked = (*m).irq_counter & (*m).irq_mask;
    if masked == 0 {
        return;
    }
    if cycles >= masked {
        (*m).irq_counter = (*m).irq_counter.wrapping_sub(masked);
        nes_cpu_irq(nes);
    } else {
        (*m).irq_counter -= cycles;
    };
}
pub unsafe fn nes_mapper18_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    NES_OK
}
