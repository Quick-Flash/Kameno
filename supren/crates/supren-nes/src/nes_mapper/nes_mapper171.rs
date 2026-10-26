/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::nes_memset;

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper171_t {
    pub chr: [u8; 2],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper171_apply(mut nes: *mut nes) {
    let mut m: *mut mapper171_t = (*nes).nes_mapper.mapper_register as *mut mapper171_t;
    nes_load_chrrom_4k(nes, 0_u8, (*m).chr[0_usize] as u16);
    nes_load_chrrom_4k(nes, 1_u8, (*m).chr[1_usize] as u16);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper171_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper171_t = (*nes).nes_mapper.mapper_register as *mut mapper171_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper171_t>() as usize,
    );
    nes_load_prgrom_32k(nes, 0_u8, 0_u16);
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    mapper171_apply(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper171_t = (*nes).nes_mapper.mapper_register as *mut mapper171_t;
    if (address as u32) < 0xf000_u32 {
        return;
    }
    if address as u32 & 0xf080_u32 == 0xf000_u32 {
        (*m).chr[0_usize] = data;
    } else {
        (*m).chr[1_usize] = data;
    }
    mapper171_apply(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper171_apply(nes);
}
pub unsafe fn nes_mapper171_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
