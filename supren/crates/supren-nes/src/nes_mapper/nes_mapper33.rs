/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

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
pub struct mapper33_t {
    pub tc0690: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper33_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    nes_memset(
        (*nes).nes_mapper.mapper_register,
        0_i32,
        ::core::mem::size_of::<mapper33_t>() as usize,
    );
    let prg_banks = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    nes_load_prgrom_8k(nes, 0_u8, 0_u16);
    nes_load_prgrom_8k(nes, 1_u8, 1_u16);
    nes_load_prgrom_8k(nes, 2_u8, prg_banks.wrapping_sub(2));
    nes_load_prgrom_8k(nes, 3_u8, prg_banks.wrapping_sub(1));
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper33_t = (*nes).nes_mapper.mapper_register as *mut mapper33_t;
    match address & 0xe003 {
        32768 => {
            nes_load_prgrom_8k(nes, 0_u8, u16::from(data & 0x3f));
            if !m.is_null() && (*m).tc0690 == 0 && (*nes).nes_rom.four_screen == 0 {
                let mt = if data & 0x40 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                };
                nes_ppu_screen_mirrors(nes, mt);
            }
        }
        32769 => {
            nes_load_prgrom_8k(nes, 1_u8, u16::from(data & 0x3f));
        }
        32770 => {
            nes_load_chrrom_1k(nes, 0_u8, u16::from(data).wrapping_mul(2));
            nes_load_chrrom_1k(nes, 1_u8, u16::from(data).wrapping_mul(2).wrapping_add(1));
        }
        32771 => {
            nes_load_chrrom_1k(nes, 2_u8, u16::from(data).wrapping_mul(2));
            nes_load_chrrom_1k(nes, 3_u8, u16::from(data).wrapping_mul(2).wrapping_add(1));
        }
        40960 => {
            nes_load_chrrom_1k(nes, 4_u8, u16::from(data));
        }
        40961 => {
            nes_load_chrrom_1k(nes, 5_u8, u16::from(data));
        }
        40962 => {
            nes_load_chrrom_1k(nes, 6_u8, u16::from(data));
        }
        40963 => {
            nes_load_chrrom_1k(nes, 7_u8, u16::from(data));
        }
        57344 => {
            if !m.is_null() {
                (*m).tc0690 = 1_u8;
            }
            if (*nes).nes_rom.four_screen == 0 {
                let mt_0 = if data & 0x40 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                };
                nes_ppu_screen_mirrors(nes, mt_0);
            }
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper33_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
