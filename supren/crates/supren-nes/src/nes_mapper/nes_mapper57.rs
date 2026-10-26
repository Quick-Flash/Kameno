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
pub struct mapper57_register_t {
    pub reg: [u8; 2],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper57_update(mut nes: *mut nes) {
    let mut r: *mut mapper57_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper57_register_t;
    let reg0: u8 = (*r).reg[0_usize];
    let reg1: u8 = (*r).reg[1_usize];
    if (*nes).nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            if reg1 & 0x8 != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            },
        );
    }
    if (*nes).nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(
            nes,
            0_u8,
            u16::from((reg0 & 0x40) >> 3) | (u16::from(reg0 | reg1) & 0x7),
        );
    }
    if reg1 & 0x10 != 0 {
        let bank: u16 = u16::from((reg1 >> 5) & 0x6);
        nes_load_prgrom_16k(nes, 0_u8, bank);
        nes_load_prgrom_16k(nes, 1_u8, (bank as u32).wrapping_add(1_u32) as u16);
    } else {
        let bank_0: u16 = u16::from((reg1 >> 5) & 0x7);
        nes_load_prgrom_16k(nes, 0_u8, bank_0);
        nes_load_prgrom_16k(nes, 1_u8, bank_0);
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper57_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper57_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper57_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper57_register_t>() as usize,
    );
    mapper57_update(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper57_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper57_register_t;
    if r.is_null() {
        return;
    }
    match address as u32 & 0x8800_u32 {
        32768 => {
            (*r).reg[0_usize] = data;
        }
        34816 => {
            (*r).reg[1_usize] = data;
        }
        _ => return,
    }
    mapper57_update(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper57_update(nes);
}
pub unsafe fn nes_mapper57_init(mut nes: *mut nes) -> i32 {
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
