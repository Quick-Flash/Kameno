/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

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
pub struct mapper37_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub outer: u8,
    pub wram_enable: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper37_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper37_t = (*nes).nes_mapper.mapper_register as *mut mapper37_t;
    let mut ex: u8 = (*m).outer;
    let prg_mode = ((*m).bank_select >> 6) & 1;
    let chr_mode = ((*m).bank_select >> 7) & 1;
    let prg_base = (ex.wrapping_shl(2) & 0x10) | (if ex & 3 == 3 { 8 } else { 0 });
    let prg_mask = ex.wrapping_shl(1) | 7;
    let total_prg = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    let last = total_prg.wrapping_sub(1) as u8;
    let slast = total_prg.wrapping_sub(2) as u8;
    if prg_mode == 0 {
        nes_load_prgrom_8k(
            nes,
            0_u8,
            u16::from(prg_base | ((*m).bank_values[6] & prg_mask)),
        );
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from(prg_base | ((*m).bank_values[7] & prg_mask)),
        );
        nes_load_prgrom_8k(nes, 2_u8, u16::from(prg_base | (slast & prg_mask)));
        nes_load_prgrom_8k(nes, 3_u8, u16::from(prg_base | (last & prg_mask)));
    } else {
        nes_load_prgrom_8k(nes, 0_u8, u16::from(prg_base | (slast & prg_mask)));
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from(prg_base | ((*m).bank_values[7] & prg_mask)),
        );
        nes_load_prgrom_8k(
            nes,
            2_u8,
            u16::from(prg_base | ((*m).bank_values[6] & prg_mask)),
        );
        nes_load_prgrom_8k(nes, 3_u8, u16::from(prg_base | (last & prg_mask)));
    }
    if (*nes).nes_rom.chr_rom_size == 0 {
        return;
    }
    let chr_hi = u16::from(ex.wrapping_shl(5) & 0x80);
    if chr_mode == 0 {
        nes_load_chrrom_1k(nes, 0_u8, chr_hi | u16::from((*m).bank_values[0] & 0xfe));
        nes_load_chrrom_1k(nes, 1_u8, chr_hi | u16::from((*m).bank_values[0] | 1));
        nes_load_chrrom_1k(nes, 2_u8, chr_hi | u16::from((*m).bank_values[1] & 0xfe));
        nes_load_chrrom_1k(nes, 3_u8, chr_hi | u16::from((*m).bank_values[1] | 1));
        nes_load_chrrom_1k(nes, 4_u8, chr_hi | u16::from((*m).bank_values[2]));
        nes_load_chrrom_1k(nes, 5_u8, chr_hi | u16::from((*m).bank_values[3]));
        nes_load_chrrom_1k(nes, 6_u8, chr_hi | u16::from((*m).bank_values[4]));
        nes_load_chrrom_1k(nes, 7_u8, chr_hi | u16::from((*m).bank_values[5]));
    } else {
        nes_load_chrrom_1k(nes, 0_u8, chr_hi | u16::from((*m).bank_values[2]));
        nes_load_chrrom_1k(nes, 1_u8, chr_hi | u16::from((*m).bank_values[3]));
        nes_load_chrrom_1k(nes, 2_u8, chr_hi | u16::from((*m).bank_values[4]));
        nes_load_chrrom_1k(nes, 3_u8, chr_hi | u16::from((*m).bank_values[5]));
        nes_load_chrrom_1k(nes, 4_u8, chr_hi | u16::from((*m).bank_values[0] & 0xfe));
        nes_load_chrrom_1k(nes, 5_u8, chr_hi | u16::from((*m).bank_values[0] | 1));
        nes_load_chrrom_1k(nes, 6_u8, chr_hi | u16::from((*m).bank_values[1] & 0xfe));
        nes_load_chrrom_1k(nes, 7_u8, chr_hi | u16::from((*m).bank_values[1] | 1));
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper37_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper37_t = (*nes).nes_mapper.mapper_register as *mut mapper37_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper37_t>() as usize,
    );
    (*m).bank_values[6_usize] = 0_u8;
    (*m).bank_values[7_usize] = 1_u8;
    if (*nes).nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper37_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper37_t = (*nes).nes_mapper.mapper_register as *mut mapper37_t;
    match address & 0xe001 {
        32768 => {
            (*m).bank_select = data;
            mapper37_update_banks(nes);
        }
        32769 => {
            let reg = (*m).bank_select & 0x7;
            (*m).bank_values[usize::from(reg)] = data;
            mapper37_update_banks(nes);
        }
        40960 => {
            (*m).mirroring = data & 1;
            if (*nes).nes_rom.four_screen == 0 {
                nes_ppu_screen_mirrors(
                    nes,
                    if (*m).mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    },
                );
            }
        }
        40961 => {
            (*m).wram_enable = u8::from(data & 0x80 != 0);
        }
        49152 => {
            (*m).irq_latch = data;
        }
        49153 => {
            (*m).irq_reload = 1_u8;
        }
        57344 => {
            (*m).irq_enabled = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        57345 => {
            (*m).irq_enabled = 1_u8;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper37_t = (*nes).nes_mapper.mapper_register as *mut mapper37_t;
    if (*m).wram_enable == 0 {
        return;
    }
    (*m).outer = data & 0x7;
    mapper37_update_banks(nes);
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut mapper37_t = (*nes).nes_mapper.mapper_register as *mut mapper37_t;
    if !(*nes).nes_ppu.mask.show_background() && !(*nes).nes_ppu.mask.show_sprites() {
        return;
    }
    if (*m).irq_counter == 0 || (*m).irq_reload != 0 {
        (*m).irq_reload = 0_u8;
        (*m).irq_counter = (*m).irq_latch;
    } else {
        (*m).irq_counter = (*m).irq_counter.wrapping_sub(1);
    }
    if (*m).irq_counter == 0 && (*m).irq_enabled != 0 {
        nes_cpu_irq(nes);
    }
}
pub unsafe fn nes_mapper37_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
