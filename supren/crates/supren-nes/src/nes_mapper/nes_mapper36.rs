/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper36_t {
    pub reg: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper36_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper36_t = (*nes).nes_mapper.mapper_register as *mut mapper36_t;
    let prg32 = ((*m).prg_bank_count / 4).max(1);
    let chr8 = ((*m).chr_bank_count / 8).max(1);
    nes_load_prgrom_32k(nes, 0_u8, u16::from(((*m).reg >> 6) & 1) % u16::from(prg32));
    nes_load_chrrom_8k(nes, 0_u8, u16::from(((*m).reg >> 4) & 1) % u16::from(chr8));
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper36_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper36_t = (*nes).nes_mapper.mapper_register as *mut mapper36_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper36_t>() as usize,
    );
    (*m).prg_bank_count = (*nes).nes_rom.prg_rom_size.wrapping_mul(2) as u8;
    (*m).chr_bank_count = (*nes).nes_rom.chr_rom_size.wrapping_mul(8) as u8;
    mapper36_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper36_t = (*nes).nes_mapper.mapper_register as *mut mapper36_t;
    (*m).reg = data;
    mapper36_update_banks(nes);
}
pub unsafe fn nes_mapper36_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
