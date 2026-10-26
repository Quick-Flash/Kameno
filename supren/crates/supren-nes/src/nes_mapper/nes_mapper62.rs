/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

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
pub struct mapper62_t {
    pub bank: u8,
    pub mode: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper62_sync(mut nes: *mut nes) {
    let mut m: *mut mapper62_t = (*nes).nes_mapper.mapper_register as *mut mapper62_t;
    if m.is_null() {
        return;
    }
    let prg_page: u8 = (((*m).mode & 0x3f00) >> 8 | (*m).mode & 0x40) as u8;
    let chr_page: u8 = (((*m).mode & 0x1f) << 2 | u16::from((*m).bank & 0x3)) as u8;
    if (*m).mode & 0x20 != 0 {
        nes_load_prgrom_16k(nes, 0_u8, prg_page as u16);
        nes_load_prgrom_16k(nes, 1_u8, prg_page as u16);
    } else {
        nes_load_prgrom_16k(nes, 0_u8, u16::from(prg_page & 0xfe));
        nes_load_prgrom_16k(nes, 1_u8, u16::from(prg_page & 0xfe).wrapping_add(1));
    }
    if (*nes).nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(nes, 0_u8, chr_page as u16);
    }
    if (*nes).nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            if (*m).mode & 0x80 != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            },
        );
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper62_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper62_t = (*nes).nes_mapper.mapper_register as *mut mapper62_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper62_t>() as usize,
    );
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(nes, 1_u8, 1_u16);
    if (*nes).nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    if (*nes).nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper62_t = (*nes).nes_mapper.mapper_register as *mut mapper62_t;
    if m.is_null() {
        return;
    }
    (*m).mode = (address as u32 & 0x3fff_u32) as u16;
    (*m).bank = (data as u32 & 0x3_u32) as u8;
    mapper62_sync(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper62_sync(nes);
}
pub unsafe fn nes_mapper62_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
