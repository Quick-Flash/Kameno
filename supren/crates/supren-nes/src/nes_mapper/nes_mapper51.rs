/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::nes_memset;

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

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
pub struct mapper51_t {
    pub bank: u8,
    pub mode: u8,
    pub window_page: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper51_apply(mut nes: *mut nes) {
    let mut m: *mut mapper51_t = (*nes).nes_mapper.mapper_register as *mut mapper51_t;
    if (*m).mode as u32 & 0x1_u32 != 0 {
        nes_load_prgrom_32k(nes, 0_u8, (*m).bank as u16);
        (*m).window_page = (0x23_u32 | (((*m).bank as u16 as i32) << 2_i32) as u32) as u16;
    } else {
        nes_load_prgrom_16k(
            nes,
            0_u8,
            (((*m).bank as u16 as i32) << 1_i32 | (*m).mode as i32 >> 1_i32) as u16,
        );
        nes_load_prgrom_16k(
            nes,
            1_u8,
            ((((*m).bank as u16 as i32) << 1_i32) as u32 | 0x7_u32) as u16,
        );
        (*m).window_page = (0x2f_u32 | (((*m).bank as u16 as i32) << 2_i32) as u32) as u16;
    }
    nes_ppu_screen_mirrors(
        nes,
        (if (*m).mode as u32 == 0x3_u32 {
            NES_MIRROR_HORIZONTAL as i32
        } else {
            NES_MIRROR_VERTICAL as i32
        }) as u32,
    );
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper51_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper51_t = (*nes).nes_mapper.mapper_register as *mut mapper51_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper51_t>() as usize,
    );
    (*m).bank = 0_u8;
    (*m).mode = 1_u8;
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    mapper51_apply(nes);
}
unsafe fn mapper51_write_register(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper51_t = (*nes).nes_mapper.mapper_register as *mut mapper51_t;
    if (address as u32) < 0x8000_u32 {
        (*m).mode = ((data as i32 >> 3_i32) as u32 & 0x2_u32
            | (data as i32 >> 1_i32) as u32 & 0x1_u32) as u8;
    } else if address as u32 >= 0xc000_u32 && address as u32 <= 0xdfff_u32 {
        (*m).bank = (data as u32 & 0xf_u32) as u8;
        (*m).mode = ((data as i32 >> 3_i32) as u32 & 0x2_u32 | (*m).mode as u32 & 0x1_u32) as u8;
    } else {
        (*m).bank = (data as u32 & 0xf_u32) as u8;
    }
    mapper51_apply(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    mapper51_write_register(nes, address, data);
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    mapper51_write_register(nes, address, data);
}
unsafe fn nes_mapper_read_sram(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper51_t = (*nes).nes_mapper.mapper_register as *mut mapper51_t;
    let offset: u16 = (address as u32 & 0x1fff_u32) as u16;
    if (*nes).nes_rom.prg_rom.is_null() {
        return 0_u8;
    }
    let total_8k: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    let mut page: u16 = (*m).window_page;
    if total_8k as u32 != 0_u32 && page as i32 >= total_8k as i32 {
        page = (page as i32 % total_8k as i32) as u16;
    }
    *(*nes).nes_rom.prg_rom.offset(
        (page as u32)
            .wrapping_mul(8192_u32)
            .wrapping_add(offset as u32) as isize,
    )
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper51_apply(nes);
}
pub unsafe fn nes_mapper51_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_sram =
        Some(nes_mapper_read_sram as unsafe fn(*mut nes, u16) -> u8)
            as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
