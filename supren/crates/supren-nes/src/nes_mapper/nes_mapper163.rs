/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_32k};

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
pub struct nes_mapper163_t {
    pub reg: [u8; 5],
    pub toggle: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper163_sync_prg(mut nes: *mut nes) {
    let mut m: *mut nes_mapper163_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper163_t;
    if m.is_null() {
        return;
    }
    let mut prg: u8 =
        ((*m).reg[0_usize] as u32 & 0xf_u32 | ((*m).reg[2_usize] as u32 & 0xf_u32) << 4_u32) as u8;
    let mut prg_count: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u16;
    if prg_count as u32 == 0_u32 {
        prg_count = 1_u16;
    }
    nes_load_prgrom_32k(nes, 0_u8, (prg as u16 as i32 % prg_count as i32) as u16);
}
unsafe fn mapper163_select_chr_page(mut nes: *mut nes, mut des: u8, mut bank: u8) {
    let mut base: *mut u8 = (*nes)
        .nes_rom
        .chr_rom
        .offset((bank as u32).wrapping_mul(4096_u32) as isize);
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [(des as u32).wrapping_mul(4_u32).wrapping_add(i as u32) as usize] =
            base.offset((i as u32).wrapping_mul(1024_u32) as isize);
        i = i.wrapping_add(1);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper163_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper163_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper163_t;
    (*m).reg[0_usize] = 0_u8;
    (*m).reg[1_usize] = 0_u8;
    (*m).reg[2_usize] = 0_u8;
    (*m).reg[3_usize] = 0_u8;
    (*m).reg[4_usize] = 0_u8;
    (*m).toggle = 1_u8;
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    if (*nes).nes_rom.chr_rom_size as u32 > 0_u32 {
        nes_load_chrrom_4k(nes, 0_u8, 0_u16);
        nes_load_chrrom_4k(nes, 1_u8, 0_u16);
    } else {
        mapper163_select_chr_page(nes, 0_u8, 0_u8);
        mapper163_select_chr_page(nes, 1_u8, 0_u8);
    }
    mapper163_sync_prg(nes);
    nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper163_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper163_t;
    if m.is_null() {
        return;
    }
    if (address as u32) < 0x5000_u32 {
        return;
    }
    if address as u32 == 0x5101_u32 {
        if (*m).reg[4_usize] as u32 != 0_u32 && data as u32 == 0_u32 {
            (*m).toggle = ((*m).toggle as u32 ^ 1_u32) as u8;
        }
        (*m).reg[4_usize] = data;
        return;
    }
    if address as u32 == 0x5100_u32 && data as u32 == 6_u32 {
        let mut prg_count: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u16;
        if prg_count as u32 == 0_u32 {
            prg_count = 1_u16;
        }
        nes_load_prgrom_32k(nes, 0_u8, (3_u32).wrapping_rem(prg_count as u32) as u16);
        return;
    }
    match address as u32 & 0x7300_u32 {
        20480 => {
            (*m).reg[0_usize] = data;
            if data as u32 & 0x80_u32 == 0 && ((*nes).scanline as u32) < 128_u32 {
                if (*nes).nes_rom.chr_rom_size as u32 > 0_u32 {
                    nes_load_chrrom_4k(nes, 0_u8, 0_u16);
                    nes_load_chrrom_4k(nes, 1_u8, 1_u16);
                } else {
                    mapper163_select_chr_page(nes, 0_u8, 0_u8);
                    mapper163_select_chr_page(nes, 1_u8, 1_u8);
                }
            }
            mapper163_sync_prg(nes);
        }
        20736 => {
            (*m).reg[1_usize] = data;
            if data as u32 == 6_u32 {
                let mut prg_count_0: u16 =
                    ((*nes).nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u16;
                if prg_count_0 as u32 == 0_u32 {
                    prg_count_0 = 1_u16;
                }
                nes_load_prgrom_32k(nes, 0_u8, (3_u32).wrapping_rem(prg_count_0 as u32) as u16);
            }
        }
        20992 => {
            (*m).reg[2_usize] = data;
            mapper163_sync_prg(nes);
        }
        21248 => {
            (*m).reg[3_usize] = data;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut nes_mapper163_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper163_t;
    if m.is_null() {
        return 4_u8;
    }
    match address as u32 & 0x7700_u32 {
        20736 => {
            return (((*m).reg[3_usize] as i32 | (*m).reg[1_usize] as i32 | (*m).reg[0_usize] as i32)
                as u32
                | (*m).reg[2_usize] as u32 ^ 0xff_u32) as u8;
        }
        21760 => {
            return (if (*m).toggle as i32 != 0 {
                ((*m).reg[3_usize] as i32 | (*m).reg[0_usize] as i32) as u8 as u32
            } else {
                0_u32
            }) as u8;
        }
        _ => 4_u8,
    }
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut nes_mapper163_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper163_t;
    if m.is_null() || (*m).reg[0_usize] as u32 & 0x80_u32 == 0 {
        return;
    }
    if (*nes).scanline as u32 == 127_u32 {
        if (*nes).nes_rom.chr_rom_size as u32 > 0_u32 {
            nes_load_chrrom_4k(nes, 0_u8, 1_u16);
            nes_load_chrrom_4k(nes, 1_u8, 1_u16);
        } else {
            mapper163_select_chr_page(nes, 0_u8, 1_u8);
            mapper163_select_chr_page(nes, 1_u8, 1_u8);
        }
    } else if (*nes).scanline as u32 == 239_u32 {
        if (*nes).nes_rom.chr_rom_size as u32 > 0_u32 {
            nes_load_chrrom_4k(nes, 0_u8, 0_u16);
            nes_load_chrrom_4k(nes, 1_u8, 0_u16);
        } else {
            mapper163_select_chr_page(nes, 0_u8, 0_u8);
            mapper163_select_chr_page(nes, 1_u8, 0_u8);
        }
    }
}
pub unsafe fn nes_mapper163_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_apu = Some(nes_mapper_read_apu as unsafe fn(*mut nes, u16) -> u8)
        as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
