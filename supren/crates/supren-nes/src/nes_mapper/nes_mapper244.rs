/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
static mut mapper244_prg_perm: [[u8; 4]; 4] = [
    [0_u8, 1_u8, 2_u8, 3_u8],
    [3_u8, 2_u8, 1_u8, 0_u8],
    [0_u8, 2_u8, 1_u8, 3_u8],
    [3_u8, 1_u8, 2_u8, 0_u8],
];
static mut mapper244_chr_perm: [[u8; 8]; 8] = [
    [0_u8, 1_u8, 2_u8, 3_u8, 4_u8, 5_u8, 6_u8, 7_u8],
    [0_u8, 2_u8, 1_u8, 3_u8, 4_u8, 6_u8, 5_u8, 7_u8],
    [0_u8, 1_u8, 4_u8, 5_u8, 2_u8, 3_u8, 6_u8, 7_u8],
    [0_u8, 4_u8, 1_u8, 5_u8, 2_u8, 6_u8, 3_u8, 7_u8],
    [0_u8, 4_u8, 2_u8, 6_u8, 1_u8, 5_u8, 3_u8, 7_u8],
    [0_u8, 2_u8, 4_u8, 6_u8, 1_u8, 3_u8, 5_u8, 7_u8],
    [7_u8, 6_u8, 5_u8, 4_u8, 3_u8, 2_u8, 1_u8, 0_u8],
    [7_u8, 6_u8, 5_u8, 4_u8, 3_u8, 2_u8, 1_u8, 0_u8],
];
unsafe fn nes_mapper_apply(mut nes: *mut nes) {
    let mut reg: *mut u8 = (*nes).nes_mapper.mapper_register as *mut u8;
    nes_load_prgrom_32k(nes, 0_u8, *reg.offset(0_isize) as u16);
    if (*nes).nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, *reg.offset(1_isize) as u16);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(nes, 2_u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut reg: *mut u8 = (*nes).nes_mapper.mapper_register as *mut u8;
    *reg.offset(0_isize) = 0_u8;
    *reg.offset(1_isize) = 0_u8;
    nes_mapper_apply(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut reg: *mut u8 = (*nes).nes_mapper.mapper_register as *mut u8;
    if data as u32 & 0x8_u32 != 0 {
        *reg.offset(1_isize) = mapper244_chr_perm
            [((data as i32 >> 4_i32) as u32 & 0x7_u32) as usize][(data as u32 & 0x7_u32) as usize];
    } else {
        *reg.offset(0_isize) = mapper244_prg_perm
            [((data as i32 >> 4_i32) as u32 & 0x3_u32) as usize][(data as u32 & 0x3_u32) as usize];
    }
    nes_mapper_apply(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    nes_mapper_apply(nes);
}
pub unsafe fn nes_mapper244_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
