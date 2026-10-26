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
pub struct mapper112_register_t {
    pub reg_select: u8,
    pub prg: [u8; 2],
    pub chr: [u8; 6],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper112_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper112_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper112_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper112_register_t>() as usize,
    );
    let prg_banks: u16 = u16::from((*nes).nes_rom.prg_rom_size).wrapping_mul(2);
    nes_load_prgrom_8k(nes, 0_u8, 0_u16);
    nes_load_prgrom_8k(nes, 1_u8, 1_u16);
    nes_load_prgrom_8k(nes, 2_u8, prg_banks.wrapping_sub(2));
    nes_load_prgrom_8k(nes, 3_u8, prg_banks.wrapping_sub(1));
    if (*nes).nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    } else {
        nes_load_chrrom_1k(nes, 0_u8, 0_u16);
        nes_load_chrrom_1k(nes, 1_u8, 1_u16);
        nes_load_chrrom_1k(nes, 2_u8, 0_u16);
        nes_load_chrrom_1k(nes, 3_u8, 1_u16);
        let mut i: i32 = 4_i32;
        while i < 8_i32 {
            nes_load_chrrom_1k(nes, i as u8, 0_u16);
            i += 1;
        }
    };
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper112_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper112_register_t;
    match address as u32 & 0xe000_u32 {
        32768 => {
            (*r).reg_select = (data as u32 & 0x7_u32) as u8;
        }
        40960 => match (*r).reg_select {
            0 => {
                (*r).prg[0_usize] = data;
                nes_load_prgrom_8k(nes, 0_u8, (*r).prg[0_usize] as u16);
            }
            1 => {
                (*r).prg[1_usize] = data;
                nes_load_prgrom_8k(nes, 1_u8, (*r).prg[1_usize] as u16);
            }
            2 => {
                (*r).chr[0_usize] = data;
                nes_load_chrrom_1k(
                    nes,
                    0_u8,
                    ((*r).chr[0_usize] as u32).wrapping_mul(2_u32) as u8 as u16,
                );
                nes_load_chrrom_1k(
                    nes,
                    1_u8,
                    ((*r).chr[0_usize] as u32)
                        .wrapping_mul(2_u32)
                        .wrapping_add(1_u32) as u8 as u16,
                );
            }
            3 => {
                (*r).chr[1_usize] = data;
                nes_load_chrrom_1k(
                    nes,
                    2_u8,
                    ((*r).chr[1_usize] as u32).wrapping_mul(2_u32) as u8 as u16,
                );
                nes_load_chrrom_1k(
                    nes,
                    3_u8,
                    ((*r).chr[1_usize] as u32)
                        .wrapping_mul(2_u32)
                        .wrapping_add(1_u32) as u8 as u16,
                );
            }
            4 => {
                (*r).chr[2_usize] = data;
                nes_load_chrrom_1k(nes, 4_u8, (*r).chr[2_usize] as u16);
            }
            5 => {
                (*r).chr[3_usize] = data;
                nes_load_chrrom_1k(nes, 5_u8, (*r).chr[3_usize] as u16);
            }
            6 => {
                (*r).chr[4_usize] = data;
                nes_load_chrrom_1k(nes, 6_u8, (*r).chr[4_usize] as u16);
            }
            7 => {
                (*r).chr[5_usize] = data;
                nes_load_chrrom_1k(nes, 7_u8, (*r).chr[5_usize] as u16);
            }
            _ => {}
        },
        57344 if (*nes).nes_rom.four_screen == 0 => {
            nes_ppu_screen_mirrors(
                nes,
                if data & 1 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                },
            );
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper112_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
