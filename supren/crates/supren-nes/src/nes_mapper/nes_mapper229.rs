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
pub struct mapper229_register_t {
    pub last_addr: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper229_update(mut nes: *mut nes) {
    let mut r: *mut mapper229_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper229_register_t;
    let address: u16 = (*r).last_addr;
    if (*nes).nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, (address as u32 & 0xff_u32) as u16);
    }
    if address as u32 & 0x1e_u32 == 0_u32 {
        nes_load_prgrom_32k(nes, 0_u8, 0_u16);
    } else {
        let bank: u16 = (address as u32 & 0x1f_u32) as u16;
        nes_load_prgrom_16k(nes, 0_u8, bank);
        nes_load_prgrom_16k(nes, 1_u8, bank);
    }
    if (*nes).nes_rom.four_screen as i32 == 0_i32 {
        nes_ppu_screen_mirrors(
            nes,
            (if address as u32 & 0x20_u32 != 0 {
                NES_MIRROR_HORIZONTAL as i32
            } else {
                NES_MIRROR_VERTICAL as i32
            }) as u32,
        );
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper229_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper229_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper229_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper229_register_t>() as usize,
    );
    if (*nes).nes_rom.chr_rom_size as i32 == 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    (*r).last_addr = 0x8000_u16;
    mapper229_update(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper229_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper229_register_t;
    if r.is_null() {
        return;
    }
    (*r).last_addr = address;
    mapper229_update(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper229_update(nes);
}
pub unsafe fn nes_mapper229_init(mut nes: *mut nes) -> i32 {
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
