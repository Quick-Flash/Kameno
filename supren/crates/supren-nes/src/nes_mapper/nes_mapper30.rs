/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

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
pub struct mapper30_t {
    pub prg_bank: u8,
    pub chr_bank: u8,
    pub mirror: u8,
    pub prg_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const CHR_ROM_UNIT_SIZE: usize = 0x2000;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER30_CHR_RAM_SIZE: usize = CHR_ROM_UNIT_SIZE * 4;
pub const MAPPER30_CHR_BANK_SIZE: usize = CHR_ROM_UNIT_SIZE;
pub const MAPPER30_CHR_BANKS: usize = MAPPER30_CHR_RAM_SIZE / MAPPER30_CHR_BANK_SIZE;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    if !(*nes).nes_mapper.mapper_data.is_null() {
        if (*nes).nes_rom.chr_rom == (*nes).nes_mapper.mapper_data as *mut u8 {
            (*nes).nes_rom.chr_rom = ::core::ptr::null_mut::<u8>();
        }
        nes_free((*nes).nes_mapper.mapper_data);
        (*nes).nes_mapper.mapper_data = NULL;
    }
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper30_map_chr_ram(mut nes: *mut nes, mut bank: u8) {
    let mut chr_ram: *mut u8 = (*nes).nes_rom.chr_rom;
    if chr_ram.is_null() {
        return;
    }
    bank %= MAPPER30_CHR_BANKS as u8;
    for i in 0..8_usize {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[i] =
            chr_ram.add(1024 * (usize::from(bank) * 8 + i));
    }
}
unsafe fn mapper30_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper30_t = (*nes).nes_mapper.mapper_register as *mut mapper30_t;
    let prg16 = ((*m).prg_bank_count / 2).max(1);
    nes_load_prgrom_16k(nes, 0_u8, u16::from((*m).prg_bank) % u16::from(prg16));
    nes_load_prgrom_16k(nes, 1_u8, u16::from(prg16.wrapping_sub(1)));
    if (*nes).nes_rom.chr_rom_size == 0 {
        mapper30_map_chr_ram(nes, (*m).chr_bank);
    } else {
        nes_load_chrrom_8k(nes, 0_u8, (*m).chr_bank as u16);
    }
    if (*nes).nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            if (*m).mirror != 0 {
                NES_MIRROR_ONE_SCREEN1
            } else {
                NES_MIRROR_ONE_SCREEN0
            },
        );
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper30_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper30_t = (*nes).nes_mapper.mapper_register as *mut mapper30_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper30_t>() as usize,
    );
    (*m).prg_bank_count = (*nes).nes_rom.prg_rom_size.wrapping_mul(2) as u8;
    if (*nes).nes_rom.chr_rom_size == 0 {
        let mut chr_ram: *mut u8 = nes_malloc(MAPPER30_CHR_RAM_SIZE as i32) as *mut u8;
        if !chr_ram.is_null() {
            nes_memset(chr_ram as *mut (), 0_i32, MAPPER30_CHR_RAM_SIZE);
            if !(*nes).nes_rom.chr_rom.is_null() {
                nes_free((*nes).nes_rom.chr_rom as *mut ());
            }
            (*nes).nes_rom.chr_rom = chr_ram;
            (*nes).nes_mapper.mapper_data = chr_ram as *mut ();
        }
    }
    mapper30_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper30_t = (*nes).nes_mapper.mapper_register as *mut mapper30_t;
    (*m).prg_bank = data & 0x1f;
    (*m).chr_bank = (data >> 5) & 0x3;
    (*m).mirror = data >> 7;
    mapper30_update_banks(nes);
}
unsafe fn mapper30_state_reapply(mut nes: *mut nes) {
    mapper30_update_banks(nes);
}
pub unsafe fn nes_mapper30_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper30_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
