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
pub struct mapper22_register_t {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
#[inline]
unsafe fn mapper22_prg_bank(mut nes: *mut nes, mut bank: u8) -> u16 {
    let prg_banks = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    if prg_banks == 0 {
        0
    } else {
        u16::from(bank) % prg_banks
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper22_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper22_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper22_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper22_register_t>() as usize,
    );
    let prg_banks = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    (*r).prg[0_usize] = 0_u8;
    (*r).prg[1_usize] = 1_u8;
    nes_load_prgrom_8k(nes, 0_u8, mapper22_prg_bank(nes, (*r).prg[0_usize]));
    nes_load_prgrom_8k(nes, 1_u8, mapper22_prg_bank(nes, (*r).prg[1_usize]));
    nes_load_prgrom_8k(nes, 2_u8, prg_banks.wrapping_sub(2));
    nes_load_prgrom_8k(nes, 3_u8, prg_banks.wrapping_sub(1));
    if (*nes).nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    } else {
        for i in 0..8_u8 {
            nes_load_chrrom_1k(nes, i, 0_u16);
        }
    };
}
unsafe fn mapper22_write_chr(
    mut r: *mut mapper22_register_t,
    mut nes: *mut nes,
    mut addr: u16,
    mut data: u8,
) {
    if (*nes).nes_rom.chr_rom_size == 0 {
        return;
    }
    let nibble = (addr >> 1) & 1;
    let sub = addr & 1;
    let block = (addr >> 12).wrapping_sub(0xb);
    let idx = usize::from(block * 2 + sub);
    let ndata = (data >> 1) & 0x0f;
    if nibble == 0 {
        (*r).chr[idx] = ((*r).chr[idx] & 0xf0) | ndata;
    } else {
        (*r).chr[idx] = ((*r).chr[idx] & 0x0f) | (ndata << 4);
    }
    let chr_banks = (*nes).nes_rom.chr_rom_size.wrapping_mul(8);
    nes_load_chrrom_1k(nes, idx as u8, u16::from((*r).chr[idx]) % chr_banks);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper22_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper22_register_t;
    match address & 0xf000 {
        32768 => {
            (*r).prg[0] = data & 0x1f;
            nes_load_prgrom_8k(nes, 0_u8, mapper22_prg_bank(nes, (*r).prg[0_usize]));
        }
        36864 => {
            (*r).mirror = data & 1;
            if (*nes).nes_rom.four_screen == 0 {
                nes_ppu_screen_mirrors(
                    nes,
                    if (*r).mirror != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    },
                );
            }
        }
        40960 => {
            (*r).prg[1] = data & 0x1f;
            nes_load_prgrom_8k(nes, 1_u8, mapper22_prg_bank(nes, (*r).prg[1_usize]));
        }
        45056 | 49152 | 53248 | 57344 => {
            mapper22_write_chr(r, nes, address, data);
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper22_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
