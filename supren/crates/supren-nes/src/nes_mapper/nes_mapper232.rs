/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper232_reg_t {
    pub outer: u8,
    pub inner: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper232_update(mut nes: *mut nes) {
    let mut r: *mut mapper232_reg_t = (*nes).nes_mapper.mapper_register as *mut mapper232_reg_t;
    let mut base: u8 = (((*r).outer as i32) << 2_i32) as u8;
    let mut inner: u8 = (base as u32 | (*r).inner as u32 & 0x3_u32) as u8;
    let mut last: u8 = (base as u32 | 0x3_u32) as u8;
    nes_load_prgrom_16k(nes, 0_u8, inner as u16);
    nes_load_prgrom_16k(nes, 1_u8, last as u16);
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper232_reg_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper232_reg_t = (*nes).nes_mapper.mapper_register as *mut mapper232_reg_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper232_reg_t>() as usize,
    );
    (*r).outer = 3_u8;
    mapper232_update(nes);
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper232_reg_t = (*nes).nes_mapper.mapper_register as *mut mapper232_reg_t;
    if (address as u32) < 0xc000_u32 {
        (*r).outer = ((data as i32 >> 3_i32) as u32 & 0x3_u32) as u8;
    } else {
        (*r).inner = (data as u32 & 0x3_u32) as u8;
    }
    mapper232_update(nes);
}
pub unsafe fn nes_mapper232_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
