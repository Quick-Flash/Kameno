/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_mapper164_t {
    pub prg_bank: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper164_update_prg(mut nes: *mut nes) {
    let mut m: *mut nes_mapper164_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper164_t;
    let mut prg_32k_banks: u16 = ((*nes).nes_rom.prg_rom_size as i32 / 2_i32) as u16;
    if prg_32k_banks as i32 == 0_i32 {
        prg_32k_banks = 1_u16;
    }
    nes_load_prgrom_32k(
        nes,
        0_u8,
        ((*m).prg_bank as i32 % prg_32k_banks as i32) as u16,
    );
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper164_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper164_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper164_t;
    (*m).prg_bank = 0xf_u8;
    nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
    if (*nes).nes_rom.chr_rom_size as i32 == 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    } else {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper164_update_prg(nes);
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper164_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper164_t;
    match address as u32 & 0x7300_u32 {
        20480 => {
            (*m).prg_bank = ((*m).prg_bank as u32 & 0xf0_u32 | data as u32 & 0xf_u32) as u8;
            mapper164_update_prg(nes);
        }
        20736 => {
            (*m).prg_bank =
                ((*m).prg_bank as u32 & 0xf_u32 | (data as u32 & 0xf_u32) << 4_i32) as u8;
            mapper164_update_prg(nes);
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper164_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
