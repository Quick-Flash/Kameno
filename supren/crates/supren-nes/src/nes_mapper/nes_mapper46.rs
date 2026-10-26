/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper46_reg_t {
    pub outer_prg: u8,
    pub outer_chr: u8,
    pub inner_prg: u8,
    pub inner_chr: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper46_update(mut nes: *mut nes) {
    let mut r: *mut mapper46_reg_t = (*nes).nes_mapper.mapper_register as *mut mapper46_reg_t;
    let mut prg: u16 = (u16::from((*r).outer_prg) << 1) | (u16::from((*r).inner_prg) & 1);
    let mut chr: u8 = ((*r).outer_chr << 1) | ((*r).inner_chr & 1);
    nes_load_prgrom_32k(nes, 0_u8, prg);
    if (*nes).nes_rom.chr_rom_size != 0 {
        nes_load_chrrom_8k(nes, 0_u8, chr as u16);
    }
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper46_reg_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    nes_memset(
        (*nes).nes_mapper.mapper_register,
        0_i32,
        ::core::mem::size_of::<mapper46_reg_t>() as usize,
    );
    mapper46_update(nes);
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper46_reg_t = (*nes).nes_mapper.mapper_register as *mut mapper46_reg_t;
    (*r).outer_prg = (data as u32 & 0xf_u32) as u8;
    (*r).outer_chr = (data >> 4) & 0xf;
    mapper46_update(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper46_reg_t = (*nes).nes_mapper.mapper_register as *mut mapper46_reg_t;
    (*r).inner_prg = (data as u32 & 0x1_u32) as u8;
    (*r).inner_chr = (data >> 4) & 1;
    mapper46_update(nes);
}
pub unsafe fn nes_mapper46_init(mut nes: *mut nes) -> i32 {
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
