/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_16k};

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
pub struct nes_mapper68_t {
    pub chr: [u8; 4],
    pub nt_bank: [u8; 2],
    pub prg: u8,
    pub nt_from_rom: u8,
    pub mirror_mode: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
#[inline]
unsafe fn mapper68_load_chr2k(mut nes: *mut nes, mut slot: u8, mut bank: u8) {
    let num_1k: u16 = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    if num_1k as u32 == 0_u32 {
        return;
    }
    nes_load_chrrom_1k(
        nes,
        slot.wrapping_mul(2),
        (bank as u32)
            .wrapping_mul(2_u32)
            .wrapping_rem(num_1k as u32) as u16,
    );
    nes_load_chrrom_1k(
        nes,
        slot.wrapping_mul(2).wrapping_add(1),
        (bank as u32)
            .wrapping_mul(2_u32)
            .wrapping_add(1_u32)
            .wrapping_rem(num_1k as u32) as u16,
    );
}
unsafe fn mapper68_update_nt(mut nes: *mut nes) {
    let mut r: *mut nes_mapper68_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper68_t;
    if (*r).nt_from_rom == 0 {
        match (*r).mirror_mode {
            0 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
            }
            1 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
            }
            2 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
            }
            3 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
            }
            _ => {}
        }
        return;
    }
    let mut num_1k: u16 = u16::from((*nes).nes_rom.chr_rom_size).wrapping_mul(8);
    if num_1k as u32 == 0_u32 {
        return;
    }
    let mut p0: *mut u8 = (*nes)
        .nes_rom
        .chr_rom
        .add((u16::from((*r).nt_bank[0] & 0x7f) % num_1k) as usize * 0x400);
    let mut p1: *mut u8 = (*nes)
        .nes_rom
        .chr_rom
        .add((u16::from((*r).nt_bank[1] & 0x7f) % num_1k) as usize * 0x400);
    let mut nt: *mut *mut u8 =
        &raw mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table as *mut *mut u8;
    let mut ntm: *mut *mut u8 = &raw mut (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors as *mut *mut u8;
    match (*r).mirror_mode {
        0 => {
            let fresh0 = &mut *nt.offset(1_isize);
            *fresh0 = p0;
            let fresh1 = &mut *nt.offset(0_isize);
            *fresh1 = *fresh0;
            let fresh2 = &mut *nt.offset(3_isize);
            *fresh2 = p1;
            let fresh3 = &mut *nt.offset(2_isize);
            *fresh3 = *fresh2;
        }
        1 => {
            let fresh4 = &mut *nt.offset(2_isize);
            *fresh4 = p0;
            let fresh5 = &mut *nt.offset(0_isize);
            *fresh5 = *fresh4;
            let fresh6 = &mut *nt.offset(3_isize);
            *fresh6 = p1;
            let fresh7 = &mut *nt.offset(1_isize);
            *fresh7 = *fresh6;
        }
        2 => {
            let fresh8 = &mut *nt.offset(3_isize);
            *fresh8 = p0;
            let fresh9 = &mut *nt.offset(2_isize);
            *fresh9 = *fresh8;
            let fresh10 = &mut *nt.offset(1_isize);
            *fresh10 = *fresh9;
            let fresh11 = &mut *nt.offset(0_isize);
            *fresh11 = *fresh10;
        }
        3 => {
            let fresh12 = &mut *nt.offset(3_isize);
            *fresh12 = p1;
            let fresh13 = &mut *nt.offset(2_isize);
            *fresh13 = *fresh12;
            let fresh14 = &mut *nt.offset(1_isize);
            *fresh14 = *fresh13;
            let fresh15 = &mut *nt.offset(0_isize);
            *fresh15 = *fresh14;
        }
        _ => {}
    }
    let fresh16 = &mut *ntm.offset(0_isize);
    *fresh16 = *nt.offset(0_isize);
    let fresh17 = &mut *ntm.offset(1_isize);
    *fresh17 = *nt.offset(1_isize);
    let fresh18 = &mut *ntm.offset(2_isize);
    *fresh18 = *nt.offset(2_isize);
    let fresh19 = &mut *ntm.offset(3_isize);
    *fresh19 = *nt.offset(3_isize);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper68_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut nes_mapper68_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper68_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper68_t>() as usize,
    );
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(
        nes,
        1_u8,
        u16::from((*nes).nes_rom.prg_rom_size).wrapping_sub(1),
    );
    let mut i: u8 = 0_u8;
    while i < 4 {
        (*r).chr[i as usize] = i;
        mapper68_load_chr2k(nes, i, i);
        i = i.wrapping_add(1);
    }
    nes_ppu_screen_mirrors(
        nes,
        if (*nes).nes_rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        },
    );
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut nes_mapper68_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper68_t;
    match address & 0xf000 {
        32768 => {
            (*r).chr[0_usize] = data;
            mapper68_load_chr2k(nes, 0_u8, data);
        }
        36864 => {
            (*r).chr[1_usize] = data;
            mapper68_load_chr2k(nes, 1_u8, data);
        }
        40960 => {
            (*r).chr[2_usize] = data;
            mapper68_load_chr2k(nes, 2_u8, data);
        }
        45056 => {
            (*r).chr[3_usize] = data;
            mapper68_load_chr2k(nes, 3_u8, data);
        }
        49152 => {
            (*r).nt_bank[0] = data | 0x80;
            if (*r).nt_from_rom != 0 {
                mapper68_update_nt(nes);
            }
        }
        53248 => {
            (*r).nt_bank[1] = data | 0x80;
            if (*r).nt_from_rom != 0 {
                mapper68_update_nt(nes);
            }
        }
        57344 => {
            (*r).mirror_mode = data & 0x3;
            (*r).nt_from_rom = (data >> 4) & 1;
            mapper68_update_nt(nes);
        }
        61440 => {
            (*r).prg = data & 0xf;
            nes_load_prgrom_16k(
                nes,
                0_u8,
                (u16::from((*r).prg) % (*nes).nes_rom.prg_rom_size) as u16,
            );
        }
        _ => {}
    };
}
unsafe fn mapper68_state_reapply(mut nes: *mut nes) {
    mapper68_update_nt(nes);
}
pub unsafe fn nes_mapper68_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper68_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
