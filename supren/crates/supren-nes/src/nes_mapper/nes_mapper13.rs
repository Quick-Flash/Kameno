/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper13_state_t {
    pub chr_bank: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const CHR_ROM_UNIT_SIZE: usize = 0x2000;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER13_CHR_RAM_SIZE: usize = CHR_ROM_UNIT_SIZE * 2;
pub const MAPPER13_CHR_BANK_SIZE: usize = 0x1000;
pub const MAPPER13_CHR_RAM_4K_BANKS: usize =
    MAPPER13_CHR_RAM_SIZE.wrapping_div(MAPPER13_CHR_BANK_SIZE);
unsafe fn mapper13_map_chr_ram(mut nes: *mut nes, mut bank: u8) {
    let mut chr_ram: *mut u8 = (*nes).nes_rom.chr_rom;
    if chr_ram.is_null() {
        return;
    }
    bank %= MAPPER13_CHR_RAM_4K_BANKS as u8;
    for i in 0..4_usize {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[i] = chr_ram.add(1024 * i);
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[4 + i] =
            chr_ram.add(1024 * (usize::from(bank) * 4 + i));
    }
}
unsafe fn mapper13_select_chr(mut nes: *mut nes, mut bank: u8) {
    bank &= 0x03;
    if (*nes).nes_rom.chr_rom_size != 0 {
        nes_load_chrrom_4k(nes, 0_u8, 0_u16);
        nes_load_chrrom_4k(nes, 1_u8, u16::from(bank));
    } else {
        mapper13_map_chr_ram(nes, bank);
    };
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    if !(*nes).nes_mapper.mapper_data.is_null() {
        if (*nes).nes_rom.chr_rom == (*nes).nes_mapper.mapper_data as *mut u8 {
            (*nes).nes_rom.chr_rom = ::core::ptr::null_mut::<u8>();
        }
        nes_free((*nes).nes_mapper.mapper_data);
        (*nes).nes_mapper.mapper_data = NULL;
    }
}
unsafe fn mapper13_state_reapply(mut nes: *mut nes) {
    let mut r: *mut mapper13_state_t = (*nes).nes_mapper.mapper_register as *mut mapper13_state_t;
    if !r.is_null() {
        mapper13_select_chr(nes, (*r).chr_bank);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    nes_load_prgrom_32k(nes, 0_u8, 0_u16);
    if (*nes).nes_rom.chr_rom_size == 0 {
        let mut chr_ram: *mut u8 = nes_malloc(MAPPER13_CHR_RAM_SIZE as i32) as *mut u8;
        if !chr_ram.is_null() {
            nes_memset(chr_ram as *mut (), 0_i32, MAPPER13_CHR_RAM_SIZE as usize);
            if !(*nes).nes_rom.chr_rom.is_null() {
                nes_free((*nes).nes_rom.chr_rom as *mut ());
            }
            (*nes).nes_rom.chr_rom = chr_ram;
            (*nes).nes_mapper.mapper_data = chr_ram as *mut ();
        }
    }
    mapper13_select_chr(nes, 0_u8);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    mapper13_select_chr(nes, data);
    if !(*nes).nes_mapper.mapper_register.is_null() {
        (*((*nes).nes_mapper.mapper_register as *mut mapper13_state_t)).chr_bank = data;
    }
}
pub unsafe fn nes_mapper13_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    if (*nes).nes_mapper.mapper_register.is_null() {
        nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper13_state_t>() as u16);
    }
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper13_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
