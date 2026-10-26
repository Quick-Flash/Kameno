/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper95_t {
    pub reg_select: u8,
    pub prg: [u8; 2],
    pub chr: [u8; 6],
    pub mirror_cache: [u8; 8],
    pub last_ppu_slot: u8,
    pub current_mirror: u8,
    pub in_background: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper95_apply_mirror(mut nes: *mut nes, mut slot: u8) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    let mirror: u8 = ((*r).mirror_cache[(slot as u32 & 0x7_u32) as usize] as u32 & 0x1_u32) as u8;
    if (*r).current_mirror as i32 == mirror as i32 {
        return;
    }
    (*r).current_mirror = mirror;
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
            &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(mirror as isize)
                as *mut u8;
        (*nes)
            .nes_ppu
            .c2rust_unnamed_7
            .c2rust_unnamed
            .name_table_mirrors[i as usize] =
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize];
        i = i.wrapping_add(1);
    }
}
unsafe fn mapper95_sync(mut nes: *mut nes) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    let prg_count: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    nes_load_prgrom_8k(nes, 0_u8, (*r).prg[0_usize] as u16);
    nes_load_prgrom_8k(nes, 1_u8, (*r).prg[1_usize] as u16);
    nes_load_prgrom_8k(
        nes,
        2_u8,
        (if prg_count as u32 > 1_u32 {
            (prg_count as u32).wrapping_sub(2_u32) as u16 as u32
        } else {
            0_u32
        }) as u16,
    );
    nes_load_prgrom_8k(
        nes,
        3_u8,
        (if prg_count as u32 > 0_u32 {
            (prg_count as u32).wrapping_sub(1_u32) as u16 as u32
        } else {
            0_u32
        }) as u16,
    );
    mapper95_apply_mirror(nes, (*r).last_ppu_slot);
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        return;
    }
    nes_load_chrrom_1k(nes, 0_u8, ((*r).chr[0_usize] as u32 & 0x1e_u32) as u16);
    nes_load_chrrom_1k(
        nes,
        1_u8,
        ((*r).chr[0_usize] as u32 & 0x1e_u32).wrapping_add(1_u32) as u16,
    );
    nes_load_chrrom_1k(nes, 2_u8, ((*r).chr[1_usize] as u32 & 0x1e_u32) as u16);
    nes_load_chrrom_1k(
        nes,
        3_u8,
        ((*r).chr[1_usize] as u32 & 0x1e_u32).wrapping_add(1_u32) as u16,
    );
    nes_load_chrrom_1k(nes, 4_u8, (*r).chr[2_usize] as u16);
    nes_load_chrrom_1k(nes, 5_u8, (*r).chr[3_usize] as u16);
    nes_load_chrrom_1k(nes, 6_u8, (*r).chr[4_usize] as u16);
    nes_load_chrrom_1k(nes, 7_u8, (*r).chr[5_usize] as u16);
}
unsafe fn mapper95_state_reapply(mut nes: *mut nes) {
    mapper95_sync(nes);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper95_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper95_t>() as usize,
    );
    (*r).current_mirror = 0xff_u8;
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper95_sync(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    match address as u32 & 0xf001_u32 {
        32768 => {
            (*r).reg_select = data;
        }
        32769 => match (*r).reg_select as u32 & 0x7_u32 {
            0 => {
                (*r).chr[0_usize] = (data as u32 & 0x1f_u32) as u8;
                (*r).mirror_cache[1_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                (*r).mirror_cache[0_usize] = (*r).mirror_cache[1_usize];
                mapper95_sync(nes);
            }
            1 => {
                (*r).chr[1_usize] = (data as u32 & 0x1f_u32) as u8;
                (*r).mirror_cache[3_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                (*r).mirror_cache[2_usize] = (*r).mirror_cache[3_usize];
                mapper95_sync(nes);
            }
            2 => {
                (*r).chr[2_usize] = (data as u32 & 0x1f_u32) as u8;
                (*r).mirror_cache[4_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                mapper95_sync(nes);
            }
            3 => {
                (*r).chr[3_usize] = (data as u32 & 0x1f_u32) as u8;
                (*r).mirror_cache[5_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                mapper95_sync(nes);
            }
            4 => {
                (*r).chr[4_usize] = (data as u32 & 0x1f_u32) as u8;
                (*r).mirror_cache[6_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                mapper95_sync(nes);
            }
            5 => {
                (*r).chr[5_usize] = (data as u32 & 0x1f_u32) as u8;
                (*r).mirror_cache[7_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                mapper95_sync(nes);
            }
            6 => {
                (*r).prg[0_usize] = data;
                mapper95_sync(nes);
            }
            7 => {
                (*r).prg[1_usize] = data;
                mapper95_sync(nes);
            }
            _ => {}
        },
        _ => {}
    };
}
unsafe fn nes_mapper_ppu(mut nes: *mut nes, mut address: u16) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    if r.is_null() || (*r).in_background == 0 || address as u32 >= 0x2000_u32 {
        return;
    }
    (*r).last_ppu_slot = (address as i32 >> 10_u32) as u8;
    mapper95_apply_mirror(nes, (*r).last_ppu_slot);
}
unsafe fn nes_mapper_render_screen(mut nes: *mut nes, mut mode: u8) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    if r.is_null() {
        return;
    }
    (*r).in_background = (if mode as i32 != 0 { 1_u32 } else { 0_u32 }) as u8;
    if (*r).in_background != 0 {
        mapper95_apply_mirror(nes, (*r).last_ppu_slot);
    }
}
pub unsafe fn nes_mapper95_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper95_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_ppu = Some(nes_mapper_ppu as unsafe fn(*mut nes, u16) -> ())
        as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_ppu_tile_min = 0_u8;
    (*nes).nes_mapper.mapper_ppu_tile_max = 0xff_u8;
    (*nes).nes_mapper.mapper_render_screen =
        Some(nes_mapper_render_screen as unsafe fn(*mut nes, u8) -> ())
            as Option<unsafe fn(*mut nes, u8) -> ()>;
    NES_OK
}
