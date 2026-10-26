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
pub struct mapper12_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u16,
    pub chr_selection: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper12_chr(mut nes: *mut nes, mut slot: u8, mut page: u16) {
    let mut m: *mut mapper12_t = (*nes).nes_mapper.mapper_register as *mut mapper12_t;
    if slot < 4 && (*m).chr_selection & 0x01 != 0 || slot >= 4 && (*m).chr_selection & 0x10 != 0 {
        page = page.wrapping_add(0x100);
    }
    if (*m).chr_bank_count != 0 {
        page %= (*m).chr_bank_count;
    }
    nes_load_chrrom_1k(nes, slot, page);
}
unsafe fn mapper12_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper12_t = (*nes).nes_mapper.mapper_register as *mut mapper12_t;
    let prg_mode = (*m).bank_select & 0x40 == 0;
    let chr_mode = (*m).bank_select & 0x80 == 0;
    let last = (*m).prg_bank_count.wrapping_sub(1);
    let slast = (*m).prg_bank_count.wrapping_sub(2);
    if prg_mode {
        nes_load_prgrom_8k(
            nes,
            0_u8,
            u16::from((*m).bank_values[6]) % u16::from((*m).prg_bank_count),
        );
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from((*m).bank_values[7]) % u16::from((*m).prg_bank_count),
        );
        nes_load_prgrom_8k(nes, 2_u8, u16::from(slast));
        nes_load_prgrom_8k(nes, 3_u8, u16::from(last));
    } else {
        nes_load_prgrom_8k(nes, 0_u8, u16::from(slast));
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from((*m).bank_values[7]) % u16::from((*m).prg_bank_count),
        );
        nes_load_prgrom_8k(
            nes,
            2_u8,
            u16::from((*m).bank_values[6]) % u16::from((*m).prg_bank_count),
        );
        nes_load_prgrom_8k(nes, 3_u8, u16::from(last));
    }
    if (*m).chr_bank_count == 0 {
        return;
    }
    if chr_mode {
        mapper12_chr(nes, 0_u8, u16::from((*m).bank_values[0] & 0xfe));
        mapper12_chr(nes, 1_u8, u16::from((*m).bank_values[0] | 0x01));
        mapper12_chr(nes, 2_u8, u16::from((*m).bank_values[1] & 0xfe));
        mapper12_chr(nes, 3_u8, u16::from((*m).bank_values[1] | 0x01));
        mapper12_chr(nes, 4_u8, (*m).bank_values[2_usize] as u16);
        mapper12_chr(nes, 5_u8, (*m).bank_values[3_usize] as u16);
        mapper12_chr(nes, 6_u8, (*m).bank_values[4_usize] as u16);
        mapper12_chr(nes, 7_u8, (*m).bank_values[5_usize] as u16);
    } else {
        mapper12_chr(nes, 0_u8, (*m).bank_values[2_usize] as u16);
        mapper12_chr(nes, 1_u8, (*m).bank_values[3_usize] as u16);
        mapper12_chr(nes, 2_u8, (*m).bank_values[4_usize] as u16);
        mapper12_chr(nes, 3_u8, (*m).bank_values[5_usize] as u16);
        mapper12_chr(nes, 4_u8, u16::from((*m).bank_values[0] & 0xfe));
        mapper12_chr(nes, 5_u8, u16::from((*m).bank_values[0] | 0x01));
        mapper12_chr(nes, 6_u8, u16::from((*m).bank_values[1] & 0xfe));
        mapper12_chr(nes, 7_u8, u16::from((*m).bank_values[1] | 0x01));
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper12_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper12_t = (*nes).nes_mapper.mapper_register as *mut mapper12_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper12_t>() as usize,
    );
    (*m).prg_bank_count = (*nes)
        .nes_rom
        .prg_rom_size
        .wrapping_mul(2)
        .min(u16::from(u8::MAX)) as u8;
    (*m).chr_bank_count = (*nes).nes_rom.chr_rom_size.wrapping_mul(8);
    (*m).bank_values[6_usize] = 0_u8;
    (*m).bank_values[7_usize] = 1_u8;
    if (*nes).nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper12_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper12_t = (*nes).nes_mapper.mapper_register as *mut mapper12_t;
    match address & 0xe001 {
        32768 => {
            (*m).bank_select = data;
            mapper12_update_banks(nes);
        }
        32769 => {
            let reg = (*m).bank_select & 0x07;
            (*m).bank_values[usize::from(reg)] = data;
            mapper12_update_banks(nes);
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
    let mut m: *mut mapper12_t = (*nes).nes_mapper.mapper_register as *mut mapper12_t;
    (*m).chr_selection = data;
    mapper12_update_banks(nes);
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut mapper12_t = (*nes).nes_mapper.mapper_register as *mut mapper12_t;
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
pub unsafe fn nes_mapper12_init(mut nes: *mut nes) -> i32 {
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
