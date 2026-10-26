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
pub struct mapper215_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub outer_prg: u8,
    pub outer_chr: u8,
    pub mode: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper215_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper215_t = (*nes).nes_mapper.mapper_register as *mut mapper215_t;
    let prg_mode = ((*m).bank_select >> 6) & 1;
    let chr_mode = ((*m).bank_select >> 7) & 1;
    let mut op: u8 = (*m).outer_prg;
    let mut oc: u8 = (*m).outer_chr;
    let mut last: u8 = ((*m).prg_bank_count as u32).wrapping_sub(1_u32) as u8;
    let mut slast: u8 = ((*m).prg_bank_count as u32).wrapping_sub(2_u32) as u8;
    if prg_mode as u32 == 0_u32 {
        nes_load_prgrom_8k(
            nes,
            0_u8,
            u16::from(op.wrapping_add((*m).bank_values[6]) % (*m).prg_bank_count),
        );
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from(op.wrapping_add((*m).bank_values[7]) % (*m).prg_bank_count),
        );
        nes_load_prgrom_8k(nes, 2_u8, slast as u16);
        nes_load_prgrom_8k(nes, 3_u8, last as u16);
    } else {
        nes_load_prgrom_8k(nes, 0_u8, slast as u16);
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from(op.wrapping_add((*m).bank_values[7]) % (*m).prg_bank_count),
        );
        nes_load_prgrom_8k(
            nes,
            2_u8,
            u16::from(op.wrapping_add((*m).bank_values[6]) % (*m).prg_bank_count),
        );
        nes_load_prgrom_8k(nes, 3_u8, last as u16);
    }
    if (*m).chr_bank_count as u32 == 0_u32 {
        return;
    }
    if chr_mode as u32 == 0_u32 {
        nes_load_chrrom_1k(
            nes,
            0_u8,
            (oc as u32)
                .wrapping_add((*m).bank_values[0_usize] as u32 & 0xfe_u32)
                .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            1_u8,
            (oc as u32)
                .wrapping_add((*m).bank_values[0_usize] as u32 | 0x1_u32)
                .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            2_u8,
            (oc as u32)
                .wrapping_add((*m).bank_values[1_usize] as u32 & 0xfe_u32)
                .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            3_u8,
            (oc as u32)
                .wrapping_add((*m).bank_values[1_usize] as u32 | 0x1_u32)
                .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            4_u8,
            u16::from(oc.wrapping_add((*m).bank_values[2]) % (*m).chr_bank_count),
        );
        nes_load_chrrom_1k(
            nes,
            5_u8,
            u16::from(oc.wrapping_add((*m).bank_values[3]) % (*m).chr_bank_count),
        );
        nes_load_chrrom_1k(
            nes,
            6_u8,
            u16::from(oc.wrapping_add((*m).bank_values[4]) % (*m).chr_bank_count),
        );
        nes_load_chrrom_1k(
            nes,
            7_u8,
            u16::from(oc.wrapping_add((*m).bank_values[5]) % (*m).chr_bank_count),
        );
    } else {
        nes_load_chrrom_1k(
            nes,
            0_u8,
            u16::from(oc.wrapping_add((*m).bank_values[2]) % (*m).chr_bank_count),
        );
        nes_load_chrrom_1k(
            nes,
            1_u8,
            u16::from(oc.wrapping_add((*m).bank_values[3]) % (*m).chr_bank_count),
        );
        nes_load_chrrom_1k(
            nes,
            2_u8,
            u16::from(oc.wrapping_add((*m).bank_values[4]) % (*m).chr_bank_count),
        );
        nes_load_chrrom_1k(
            nes,
            3_u8,
            u16::from(oc.wrapping_add((*m).bank_values[5]) % (*m).chr_bank_count),
        );
        nes_load_chrrom_1k(
            nes,
            4_u8,
            (oc as u32)
                .wrapping_add((*m).bank_values[0_usize] as u32 & 0xfe_u32)
                .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            5_u8,
            (oc as u32)
                .wrapping_add((*m).bank_values[0_usize] as u32 | 0x1_u32)
                .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            6_u8,
            (oc as u32)
                .wrapping_add((*m).bank_values[1_usize] as u32 & 0xfe_u32)
                .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            7_u8,
            (oc as u32)
                .wrapping_add((*m).bank_values[1_usize] as u32 | 0x1_u32)
                .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
        );
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper215_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper215_t = (*nes).nes_mapper.mapper_register as *mut mapper215_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper215_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    (*m).bank_values[6_usize] = 0_u8;
    (*m).bank_values[7_usize] = 1_u8;
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper215_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper215_t = (*nes).nes_mapper.mapper_register as *mut mapper215_t;
    match address as u32 & 0xe001_u32 {
        32768 => {
            (*m).bank_select = data;
            mapper215_update_banks(nes);
        }
        32769 => {
            let mut reg: u8 = ((*m).bank_select as u32 & 0x7_u32) as u8;
            (*m).bank_values[reg as usize] = data;
            mapper215_update_banks(nes);
        }
        40960 => {
            (*m).mirroring = (data as u32 & 1_u32) as u8;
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
        40961 | _ => {}
    };
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper215_t = (*nes).nes_mapper.mapper_register as *mut mapper215_t;
    match address as u32 & 0x7_u32 {
        0 => {
            (*m).outer_prg = (data as u32 & 0x3f_u32) as u8;
            mapper215_update_banks(nes);
        }
        1 => {
            (*m).outer_chr = (data as u32 & 0xff_u32) as u8;
            mapper215_update_banks(nes);
        }
        7 => {
            (*m).mode = data;
            mapper215_update_banks(nes);
        }
        _ => {}
    };
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut mapper215_t = (*nes).nes_mapper.mapper_register as *mut mapper215_t;
    if !(*nes).nes_ppu.mask.show_background() && !(*nes).nes_ppu.mask.show_sprites() {
        return;
    }
    if (*m).irq_counter == 0 || (*m).irq_reload != 0 {
        (*m).irq_counter = (*m).irq_latch;
    } else {
        (*m).irq_counter = (*m).irq_counter.wrapping_sub(1);
    }
    if (*m).irq_counter == 0 && (*m).irq_enabled != 0 {
        nes_cpu_irq(nes);
    }
    (*m).irq_reload = 0_u8;
}
pub unsafe fn nes_mapper215_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
