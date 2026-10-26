/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper173_t {
    pub regs: [u8; 4],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper173_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper173_t = (*nes).nes_mapper.mapper_register as *mut mapper173_t;
    let mut prg32: u8 = ((*m).prg_bank_count as u32).wrapping_div(4_u32) as u8;
    let mut chr8: u8 = ((*m).chr_bank_count as u32).wrapping_div(8_u32) as u8;
    if prg32 as u32 == 0_u32 {
        prg32 = 1_u8;
    }
    if chr8 as u32 == 0_u32 {
        chr8 = 1_u8;
    }
    nes_load_prgrom_32k(
        nes,
        0_u8,
        (((*m).regs[1_usize] as i32 >> 2_u32) % prg32 as i32) as u16,
    );
    nes_load_chrrom_8k(
        nes,
        0_u8,
        (((*m).regs[0_usize] as i32 >> 2_u32) % chr8 as i32) as u8 as u16,
    );
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper173_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper173_t = (*nes).nes_mapper.mapper_register as *mut mapper173_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper173_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    mapper173_update_banks(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper173_t = (*nes).nes_mapper.mapper_register as *mut mapper173_t;
    if address as u32 & 0xff_u32 == 0_u32 {
        (*m).reg_sel = (data as u32 & 0x3_u32) as u8;
    } else if address as u32 & 0xff_u32 == 0x1_u32 {
        let mut d: u8 = (data as i32 >> 1_u32 | (data as i32) << 7_u32) as u8;
        (*m).regs[(*m).reg_sel as usize] = d;
        mapper173_update_banks(nes);
    }
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper173_t = (*nes).nes_mapper.mapper_register as *mut mapper173_t;
    let mut d: u8 = (*m).regs[0_usize];
    ((d as i32) << 1_u32 | d as i32 >> 7_u32) as u8
}
pub unsafe fn nes_mapper173_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_apu = Some(nes_mapper_read_apu as unsafe fn(*mut nes, u16) -> u8)
        as Option<unsafe fn(*mut nes, u16) -> u8>;
    NES_OK
}
