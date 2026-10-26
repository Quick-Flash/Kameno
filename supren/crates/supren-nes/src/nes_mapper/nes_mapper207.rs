/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper207_register_t {
    pub chr: [u8; 6],
    pub prg: [u8; 3],
    pub ram_permission: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper207_update_chr(mut nes: *mut nes) {
    let mut r: *mut mapper207_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper207_register_t;
    nes_load_chrrom_1k(nes, 0_u8, (*r).chr[0_usize] as u16);
    nes_load_chrrom_1k(
        nes,
        1_u8,
        ((*r).chr[0_usize] as u32).wrapping_add(1_u32) as u16,
    );
    nes_load_chrrom_1k(nes, 2_u8, (*r).chr[1_usize] as u16);
    nes_load_chrrom_1k(
        nes,
        3_u8,
        ((*r).chr[1_usize] as u32).wrapping_add(1_u32) as u16,
    );
    nes_load_chrrom_1k(nes, 4_u8, (*r).chr[2_usize] as u16);
    nes_load_chrrom_1k(nes, 5_u8, (*r).chr[3_usize] as u16);
    nes_load_chrrom_1k(nes, 6_u8, (*r).chr[4_usize] as u16);
    nes_load_chrrom_1k(nes, 7_u8, (*r).chr[5_usize] as u16);
}
unsafe fn mapper207_update_prg(mut nes: *mut nes) {
    let mut r: *mut mapper207_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper207_register_t;
    let total_8k: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    nes_load_prgrom_8k(nes, 0_u8, (*r).prg[0_usize] as u16);
    nes_load_prgrom_8k(nes, 1_u8, (*r).prg[1_usize] as u16);
    nes_load_prgrom_8k(nes, 2_u8, (*r).prg[2_usize] as u16);
    nes_load_prgrom_8k(
        nes,
        3_u8,
        (if total_8k as u32 != 0_u32 {
            (total_8k as u32).wrapping_sub(1_u32) as u16 as u32
        } else {
            0_u32
        }) as u16,
    );
}
unsafe fn mapper207_update_nt(mut nes: *mut nes) {
    let mut r: *mut mapper207_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper207_register_t;
    if (*nes).nes_rom.four_screen != 0 {
        return;
    }
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[0_usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024])
            .offset((*(&raw mut (*r).chr as *mut u8).offset(0_isize) as i32 >> 7_i32) as isize)
            as *mut u8;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[1_usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024])
            .offset((*(&raw mut (*r).chr as *mut u8).offset(0_isize) as i32 >> 7_i32) as isize)
            as *mut u8;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[2_usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024])
            .offset((*(&raw mut (*r).chr as *mut u8).offset(1_isize) as i32 >> 7_i32) as isize)
            as *mut u8;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[3_usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024])
            .offset((*(&raw mut (*r).chr as *mut u8).offset(1_isize) as i32 >> 7_i32) as isize)
            as *mut u8;
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[0_usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[0_usize];
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[1_usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[1_usize];
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[2_usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[2_usize];
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[3_usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[3_usize];
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper207_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper207_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper207_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper207_register_t>() as usize,
    );
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    if (*nes).nes_rom.chr_rom_size as i32 == 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper207_update_chr(nes);
    mapper207_update_prg(nes);
    mapper207_update_nt(nes);
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper207_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper207_register_t;
    match address as i32 {
        32496 => {
            (*r).chr[0_usize] = data;
            mapper207_update_chr(nes);
            mapper207_update_nt(nes);
        }
        32497 => {
            (*r).chr[1_usize] = data;
            mapper207_update_chr(nes);
            mapper207_update_nt(nes);
        }
        32498 => {
            (*r).chr[2_usize] = data;
            mapper207_update_chr(nes);
        }
        32499 => {
            (*r).chr[3_usize] = data;
            mapper207_update_chr(nes);
        }
        32500 => {
            (*r).chr[4_usize] = data;
            mapper207_update_chr(nes);
        }
        32501 => {
            (*r).chr[5_usize] = data;
            mapper207_update_chr(nes);
        }
        32504 | 32505 => {
            (*r).ram_permission = data;
        }
        32506 | 32507 => {
            (*r).prg[0_usize] = data;
            mapper207_update_prg(nes);
        }
        32508 | 32509 => {
            (*r).prg[1_usize] = data;
            mapper207_update_prg(nes);
        }
        32510 | 32511 => {
            (*r).prg[2_usize] = data;
            mapper207_update_prg(nes);
        }
        32502 | 32503 | _ => {}
    };
}
unsafe fn mapper207_ram_index(mut address: u16) -> u16 {
    (0x1f00_u32).wrapping_add(address as u32 & 0x7f_u32) as u16
}
unsafe fn nes_mapper_read_sram(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut r: *mut mapper207_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper207_register_t;
    if address as u32 & 0xff00_u32 != 0x7f00_u32 || (*r).ram_permission as u32 != 0xa3_u32 {
        return 0_u8;
    }
    if (*nes).nes_rom.sram.is_null() {
        return 0_u8;
    }
    *(*nes)
        .nes_rom
        .sram
        .offset(mapper207_ram_index(address) as isize)
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper207_update_chr(nes);
    mapper207_update_prg(nes);
    mapper207_update_nt(nes);
}
pub unsafe fn nes_mapper207_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_sram =
        Some(nes_mapper_read_sram as unsafe fn(*mut nes, u16) -> u8)
            as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
