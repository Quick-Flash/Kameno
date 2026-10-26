/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper206_t {
    pub reg_select: u8,
    pub chr: [u8; 6],
    pub prg: [u8; 2],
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
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper206_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper206_t = (*nes).nes_mapper.mapper_register as *mut mapper206_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper206_t>() as usize,
    );
    let mut last: u8 = ((*nes).nes_rom.prg_rom_size as u32)
        .wrapping_mul(2_u32)
        .wrapping_sub(1_u32) as u8;
    nes_load_prgrom_8k(nes, 0_u8, 0_u16);
    nes_load_prgrom_8k(nes, 1_u8, 1_u16);
    nes_load_prgrom_8k(nes, 2_u8, (last as u32).wrapping_sub(1_u32) as u8 as u16);
    nes_load_prgrom_8k(nes, 3_u8, last as u16);
    if (*nes).nes_rom.chr_rom_size as i32 == 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    } else {
        let mut i: i32 = 0_i32;
        while i < 8_i32 {
            nes_load_chrrom_1k(nes, i as u8, 0_u16);
            i += 1;
        }
    };
}
#[inline]
unsafe fn mapper206_load_chr_2k(mut nes: *mut nes, mut slot: u8, mut bank: u8) {
    let mut base: u16 = (bank as u32 & 0xfe_u32) as u16;
    nes_load_chrrom_1k(nes, slot, base);
    nes_load_chrrom_1k(
        nes,
        (slot as u32).wrapping_add(1_u32) as u8,
        (base as u32).wrapping_add(1_u32) as u16,
    );
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper206_t = (*nes).nes_mapper.mapper_register as *mut mapper206_t;
    if address as u32 & 1_u32 != 0 {
        let mut bank: u8 = (data as u32 & 0x3f_u32) as u8;
        match (*r).reg_select as i32 {
            0 => {
                (*r).chr[0_usize] = bank;
                mapper206_load_chr_2k(nes, 0_u8, bank);
            }
            1 => {
                (*r).chr[1_usize] = bank;
                mapper206_load_chr_2k(nes, 2_u8, bank);
            }
            2 => {
                (*r).chr[2_usize] = bank;
                nes_load_chrrom_1k(nes, 4_u8, bank as u16);
            }
            3 => {
                (*r).chr[3_usize] = bank;
                nes_load_chrrom_1k(nes, 5_u8, bank as u16);
            }
            4 => {
                (*r).chr[4_usize] = bank;
                nes_load_chrrom_1k(nes, 6_u8, bank as u16);
            }
            5 => {
                (*r).chr[5_usize] = bank;
                nes_load_chrrom_1k(nes, 7_u8, bank as u16);
            }
            6 => {
                (*r).prg[0_usize] = bank;
                nes_load_prgrom_8k(nes, 0_u8, bank as u16);
            }
            7 => {
                (*r).prg[1_usize] = bank;
                nes_load_prgrom_8k(nes, 1_u8, bank as u16);
            }
            _ => {}
        }
    } else {
        (*r).reg_select = (data as u32 & 0x7_u32) as u8;
    };
}
pub unsafe fn nes_mapper206_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
