/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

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
pub struct mapper32_register_t {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub prg_mode: u8,
    pub prg_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper32_update_prg(mut nes: *mut nes) {
    let mut r: *mut mapper32_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper32_register_t;
    let last = (*r).prg_bank_count.wrapping_sub(1);
    let slast = (*r).prg_bank_count.wrapping_sub(2);
    if (*r).prg_mode == 0 {
        nes_load_prgrom_8k(
            nes,
            0_u8,
            u16::from((*r).prg[0]) % u16::from((*r).prg_bank_count),
        );
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from((*r).prg[1]) % u16::from((*r).prg_bank_count),
        );
        nes_load_prgrom_8k(nes, 2_u8, u16::from(slast));
        nes_load_prgrom_8k(nes, 3_u8, u16::from(last));
    } else {
        nes_load_prgrom_8k(nes, 0_u8, u16::from(slast));
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from((*r).prg[1]) % u16::from((*r).prg_bank_count),
        );
        nes_load_prgrom_8k(
            nes,
            2_u8,
            u16::from((*r).prg[0]) % u16::from((*r).prg_bank_count),
        );
        nes_load_prgrom_8k(nes, 3_u8, u16::from(last));
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper32_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper32_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper32_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper32_register_t>() as usize,
    );
    (*r).prg_bank_count = (*nes).nes_rom.prg_rom_size.wrapping_mul(2) as u8;
    let last = (*r).prg_bank_count.wrapping_sub(1);
    let slast = (*r).prg_bank_count.wrapping_sub(2);
    nes_load_prgrom_8k(nes, 0_u8, 0_u16);
    nes_load_prgrom_8k(nes, 1_u8, 0_u16);
    nes_load_prgrom_8k(nes, 2_u8, u16::from(slast));
    nes_load_prgrom_8k(nes, 3_u8, u16::from(last));
    if (*nes).nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    } else {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper32_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper32_register_t;
    match address & 0xf000 {
        32768 => {
            (*r).prg[0] = data & 0x1f;
            mapper32_update_prg(nes);
        }
        36864 => {
            (*r).mirror = data & 1;
            (*r).prg_mode = (data >> 1) & 1;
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
            mapper32_update_prg(nes);
        }
        40960 => {
            (*r).prg[1] = data & 0x1f;
            mapper32_update_prg(nes);
        }
        45056 => {
            let slot = (address & 0x7) as u8;
            (*r).chr[slot as usize] = data;
            if (*nes).nes_rom.chr_rom_size != 0 {
                let chr_banks = (*nes).nes_rom.chr_rom_size.wrapping_mul(8);
                nes_load_chrrom_1k(
                    nes,
                    slot,
                    u16::from((*r).chr[usize::from(slot)]) % chr_banks,
                );
            }
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper32_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
