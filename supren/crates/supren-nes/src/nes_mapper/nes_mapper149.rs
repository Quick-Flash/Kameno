/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::nes_memset;

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper149_register_t {
    pub chr: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper149_update(mut nes: *mut nes) {
    let mut r: *mut mapper149_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper149_register_t;
    if (*nes).nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, (*r).chr as u16);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper149_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper149_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper149_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper149_register_t>() as usize,
    );
    nes_load_prgrom_32k(nes, 0_u8, 0_u16);
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    mapper149_update(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper149_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper149_register_t;
    (*r).chr = ((data as i32 >> 7_i32) as u32 & 0x1_u32) as u8;
    mapper149_update(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper149_update(nes);
}
pub unsafe fn nes_mapper149_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
