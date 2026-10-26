/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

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
pub struct mapper235_t {
    pub cmd: u16,
    pub unrom_data: u8,
    pub unrom: u8,
    pub open_bus: u8,
    pub last_data: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper235_sync(mut nes: *mut nes) {
    let mut m: *mut mapper235_t = (*nes).nes_mapper.mapper_register as *mut mapper235_t;
    if m.is_null() {
        return;
    }
    let prg_16k_pages: u16 = (*nes).nes_rom.prg_rom_size;
    if (*m).unrom != 0 {
        nes_load_prgrom_16k(
            nes,
            0_u8,
            ((prg_16k_pages as u32).wrapping_sub(1_u32) & 0xf8_u32
                | (*m).unrom_data as u32 & 0x7_u32) as u16,
        );
        nes_load_prgrom_16k(
            nes,
            1_u8,
            ((prg_16k_pages as u32).wrapping_sub(1_u32) & 0xf8_u32 | 0x7_u32) as u16,
        );
        if (*nes).nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
        (*m).open_bus = 0_u8;
        return;
    }
    let bank: u16 = (((*m).cmd as u32 & 0x300_u32) >> 3_i32 | (*m).cmd as u32 & 0x1f_u32) as u16;
    if bank as i32 >= ((*nes).nes_rom.prg_rom_size as i32 >> 1_i32) as u16 as i32 {
        (*m).open_bus = 1_u8;
        return;
    }
    (*m).open_bus = 0_u8;
    if (*m).cmd as u32 & 0x800_u32 != 0 {
        let page: u16 =
            (((bank as i32) << 1_i32) as u32 | ((*m).cmd as i32 >> 12_i32) as u32 & 0x1_u32) as u16;
        nes_load_prgrom_16k(nes, 0_u8, page);
        nes_load_prgrom_16k(nes, 1_u8, page);
    } else {
        nes_load_prgrom_32k(nes, 0_u8, bank);
    }
    if (*nes).nes_rom.four_screen as i32 == 0_i32 {
        if (*m).cmd as u32 & 0x400_u32 != 0 {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
        } else {
            nes_ppu_screen_mirrors(
                nes,
                (if ((*m).cmd as i32 >> 13_i32) as u32 & 0x1_u32 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
unsafe fn nes_mapper_read_prg(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper235_t = (*nes).nes_mapper.mapper_register as *mut mapper235_t;
    if !m.is_null() && (*m).open_bus as i32 != 0 {
        (*m).open_bus = 0_u8;
        return (*m).last_data;
    }
    *(*nes).nes_cpu.prg_banks
        [((address as i32 >> 13_i32) as u32).wrapping_sub(4_u32) as u8 as usize]
        .offset((address as u32 & 0x1fff_u32) as isize)
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper235_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper235_t = (*nes).nes_mapper.mapper_register as *mut mapper235_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper235_t>() as usize,
    );
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    mapper235_sync(nes);
    (*nes).nes_mapper.mapper_read_prg = Some(nes_mapper_read_prg as unsafe fn(*mut nes, u16) -> u8)
        as Option<unsafe fn(*mut nes, u16) -> u8>;
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper235_t = (*nes).nes_mapper.mapper_register as *mut mapper235_t;
    if m.is_null() {
        return;
    }
    (*m).cmd = address;
    (*m).unrom_data = data;
    (*m).last_data = data;
    mapper235_sync(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper235_sync(nes);
}
pub unsafe fn nes_mapper235_init(mut nes: *mut nes) -> i32 {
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
