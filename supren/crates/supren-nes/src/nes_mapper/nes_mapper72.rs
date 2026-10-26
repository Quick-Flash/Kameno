/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::nes_free;

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper72_reg_t {
    pub prg: u8,
    pub chr: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper72_reg_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper72_reg_t = (*nes).nes_mapper.mapper_register as *mut mapper72_reg_t;
    (*r).prg = 0_u8;
    (*r).chr = 0_u8;
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(
        nes,
        1_u8,
        u16::from((*nes).nes_rom.prg_rom_size).wrapping_sub(1),
    );
    if (*nes).nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper72_reg_t = (*nes).nes_mapper.mapper_register as *mut mapper72_reg_t;
    if data & 0x80 != 0 {
        (*r).prg = data & 0xf;
        nes_load_prgrom_16k(nes, 0_u8, (*r).prg as u16);
    }
    if data & 0x40 != 0 {
        (*r).chr = data & 0xf;
        if (*nes).nes_rom.chr_rom_size > 0 {
            nes_load_chrrom_8k(nes, 0_u8, (*r).chr as u16);
        }
    }
}
pub unsafe fn nes_mapper72_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
