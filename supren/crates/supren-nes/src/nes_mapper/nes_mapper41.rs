/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper41_t {
    pub outer: u8,
    pub inner_chr: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper41_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper41_t = (*nes).nes_mapper.mapper_register as *mut mapper41_t;
    let mut prg32: u8 = ((*m).prg_bank_count as u32).wrapping_div(4_u32) as u8;
    let mut chr8: u8 = ((*m).chr_bank_count as u32).wrapping_div(8_u32) as u8;
    if prg32 as u32 == 0_u32 {
        prg32 = 1_u8;
    }
    if chr8 as u32 == 0_u32 {
        chr8 = 1_u8;
    }
    let mut prg: u8 = ((*m).outer as u32 & 0x7_u32).wrapping_rem(prg32 as u32) as u8;
    let mut chr_outer: u8 = ((*m).outer >> 3) & 0x7;
    let mut chr: u8 = (chr_outer as u32)
        .wrapping_mul(4_u32)
        .wrapping_add(if (*m).outer as u32 & 0x40_u32 != 0 {
            (*m).inner_chr as u32 & 0x3_u32
        } else {
            0_u32
        })
        .wrapping_rem(chr8 as u32) as u8;
    nes_load_prgrom_32k(nes, 0_u8, prg as u16);
    nes_load_chrrom_8k(nes, 0_u8, chr as u16);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper41_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper41_t = (*nes).nes_mapper.mapper_register as *mut mapper41_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper41_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    mapper41_update_banks(nes);
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper41_t = (*nes).nes_mapper.mapper_register as *mut mapper41_t;
    if address as u32 <= 0x67ff_u32 {
        (*m).outer = (data as u32 & 0x7f_u32) as u8;
        mapper41_update_banks(nes);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper41_t = (*nes).nes_mapper.mapper_register as *mut mapper41_t;
    if (*m).outer as u32 & 0x40_u32 != 0 {
        (*m).inner_chr = (data as u32 & 0x3_u32) as u8;
        mapper41_update_banks(nes);
    }
}
pub unsafe fn nes_mapper41_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
