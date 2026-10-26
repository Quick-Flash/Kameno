/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper144_t {
    pub reg: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper144_sync(mut nes: *mut nes) {
    let mut m: *mut mapper144_t = (*nes).nes_mapper.mapper_register as *mut mapper144_t;
    let prg_count32: u16 = ((*nes).nes_rom.prg_rom_size as i32 >> 1_u32) as u16;
    if prg_count32 as u32 > 0_u32 {
        nes_load_prgrom_32k(
            nes,
            0_u8,
            ((*m).reg as u32 & 0xf_u32).wrapping_rem(prg_count32 as u32) as u8 as u16,
        );
    }
    if (*nes).nes_rom.chr_rom_size as u32 > 0_u32 {
        let chr_count: u16 = (*nes).nes_rom.chr_rom_size;
        nes_load_chrrom_8k(
            nes,
            0_u8,
            (((*m).reg as i32 >> 4_u32) as u32 & 0xf_u32).wrapping_rem(chr_count as u32) as u8
                as u16,
        );
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    let mut m: *mut mapper144_t =
        nes_malloc(::core::mem::size_of::<mapper144_t>() as i32) as *mut mapper144_t;
    if !m.is_null() {
        nes_memset(
            m as *mut (),
            0_i32,
            ::core::mem::size_of::<mapper144_t>() as usize,
        );
    }
    (*nes).nes_mapper.mapper_register = m as *mut ();
    nes_load_prgrom_32k(nes, 0_u8, 0_u16);
    if (*nes).nes_rom.chr_rom_size as u32 > 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    if !(*nes).nes_mapper.mapper_register.is_null() {
        nes_free((*nes).nes_mapper.mapper_register);
        (*nes).nes_mapper.mapper_register = NULL;
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    if (address as u32) < 0xc000_u32 {
        return;
    }
    let mut m: *mut mapper144_t = (*nes).nes_mapper.mapper_register as *mut mapper144_t;
    if m.is_null() {
        return;
    }
    (*m).reg = data;
    mapper144_sync(nes);
}
pub unsafe fn nes_mapper144_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
