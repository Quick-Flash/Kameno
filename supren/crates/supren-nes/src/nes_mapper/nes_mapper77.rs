/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_32k};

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
pub struct nes_mapper77_t {
    pub latch: u8,
    pub chr_ram: [u8; 6144],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
pub const MAPPER77_CHR_PAGE_SIZE: u32 = 0x800_u32;
unsafe fn mapper77_map_chr_ram(mut nes: *mut nes, mut m: *mut nes_mapper77_t) {
    let mut page: u8 = 0_u8;
    while (page as u32) < 3_u32 {
        let mut base: *mut u8 = (&raw mut (*m).chr_ram as *mut u8)
            .offset((page as u16 as u32).wrapping_mul(MAPPER77_CHR_PAGE_SIZE) as isize);
        let mut slot: u8 = (page as u32).wrapping_add(1_u32).wrapping_mul(2_u32) as u8;
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[slot as usize] = base;
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [(slot as u32).wrapping_add(1_u32) as usize] = base.offset(0x400_isize);
        page = page.wrapping_add(1);
    }
}
unsafe fn mapper77_sync(mut nes: *mut nes) {
    let mut m: *mut nes_mapper77_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper77_t;
    if m.is_null() {
        return;
    }
    nes_load_prgrom_32k(nes, 0_u8, ((*m).latch as u32 & 0xf_u32) as u16);
    if (*nes).nes_rom.chr_rom_size as u32 > 0_u32 {
        let chr_bank: u16 = u16::from((*m).latch >> 4).wrapping_mul(2);
        nes_load_chrrom_1k(nes, 0_u8, chr_bank);
        nes_load_chrrom_1k(nes, 1_u8, (chr_bank as u32).wrapping_add(1_u32) as u16);
    } else {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[0_usize] =
            &raw mut (*m).chr_ram as *mut u8;
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[1_usize] =
            (&raw mut (*m).chr_ram as *mut u8).offset(0x400_isize);
    }
    mapper77_map_chr_ram(nes, m);
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper77_state_reapply(mut nes: *mut nes) {
    mapper77_sync(nes);
    nes_ppu_screen_mirrors(nes, NES_MIRROR_FOUR_SCREEN);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper77_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper77_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper77_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper77_t>() as usize,
    );
    mapper77_sync(nes);
    nes_ppu_screen_mirrors(nes, NES_MIRROR_FOUR_SCREEN);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper77_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper77_t;
    if m.is_null() {
        return;
    }
    let mut bank: *mut u8 = (*nes).nes_cpu.prg_banks[((address >> 13) - 4) as usize];
    if !bank.is_null() {
        data &= *bank.add((address & 0x1fff) as usize);
    }
    (*m).latch = data;
    mapper77_sync(nes);
}
pub unsafe fn nes_mapper77_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper77_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
