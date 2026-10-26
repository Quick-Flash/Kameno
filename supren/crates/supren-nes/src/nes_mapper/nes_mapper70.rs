/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::nes_free;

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
pub struct nes_mapper70_t {
    pub mirroring_control: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper70_uses_mirroring_control(mut nes: *mut nes) -> u8 {
    u8::from((*nes).nes_rom.prg_rom_size <= 8)
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper70_t>() as u16);
        (*nes).nes_mapper.mapper_register.is_null();
    }
    let mut m: *mut nes_mapper70_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper70_t;
    if !m.is_null() {
        (*m).mirroring_control = 0_u8;
    }
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(nes, 1_u8, (*nes).nes_rom.prg_rom_size.wrapping_sub(1));
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    nes_ppu_screen_mirrors(
        nes,
        if mapper70_uses_mirroring_control(nes) != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_AUTO
        },
    );
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper70_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper70_t;
    let mut mirror_control: u8 = mapper70_uses_mirroring_control(nes);
    if mirror_control != 0 && !m.is_null() {
        if data as u32 & 0x80_u32 != 0 {
            (*m).mirroring_control = 1_u8;
        }
        if (*m).mirroring_control != 0 {
            nes_ppu_screen_mirrors(
                nes,
                if data & 0x80 != 0 {
                    NES_MIRROR_ONE_SCREEN1
                } else {
                    NES_MIRROR_ONE_SCREEN0
                },
            );
        }
    }
    nes_load_prgrom_16k(
        nes,
        0_u8,
        (u16::from(data >> 4) & if mirror_control != 0 { 0x7 } else { 0xf }),
    );
    nes_load_chrrom_8k(nes, 0_u8, u16::from(data & 0x0f));
}
pub unsafe fn nes_mapper70_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
