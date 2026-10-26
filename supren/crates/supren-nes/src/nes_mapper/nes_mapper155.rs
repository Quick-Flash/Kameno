/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{
    nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k,
};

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
pub struct mapper155_t {
    pub shift_reg: u8,
    pub shift_count: u8,
    pub control: u8,
    pub chr0: u8,
    pub chr1: u8,
    pub prg: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper155_apply(mut nes: *mut nes) {
    let mut m: *mut mapper155_t = (*nes).nes_mapper.mapper_register as *mut mapper155_t;
    let mut mirror: u8 = ((*m).control as u32 & 0x3_u32) as u8;
    match mirror as i32 {
        0 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
        }
        1 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
        }
        2 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
        _ => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
        }
    }
    let mut prg_mode: u8 = (((*m).control as i32 >> 2_u32) as u32 & 0x3_u32) as u8;
    if (*m).prg_bank_count as u32 > 0_u32 {
        let mut prg_banks16: u8 = ((*m).prg_bank_count as u32).wrapping_div(2_u32) as u8;
        if prg_banks16 as u32 == 0_u32 {
            prg_banks16 = 1_u8;
        }
        match prg_mode as i32 {
            0 | 1 => {
                nes_load_prgrom_32k(
                    nes,
                    0_u8,
                    (((*m).prg as i32 >> 1_u32) as u32).wrapping_rem(
                        if (prg_banks16 as u32).wrapping_div(2_u32) > 0_u32 {
                            (prg_banks16 as u32).wrapping_div(2_u32)
                        } else {
                            1_u32
                        },
                    ) as u16,
                );
            }
            2 => {
                nes_load_prgrom_16k(nes, 0_u8, 0_u16);
                nes_load_prgrom_16k(nes, 1_u8, ((*m).prg as i32 % prg_banks16 as i32) as u16);
            }
            3 => {
                nes_load_prgrom_16k(nes, 0_u8, ((*m).prg as i32 % prg_banks16 as i32) as u16);
                nes_load_prgrom_16k(nes, 1_u8, (prg_banks16 as u32).wrapping_sub(1_u32) as u16);
            }
            _ => {}
        }
    }
    if (*m).chr_bank_count as u32 > 0_u32 {
        let mut chr_mode: u8 = (((*m).control as i32 >> 4_u32) as u32 & 1_u32) as u8;
        let mut chr4: u8 = ((*m).chr_bank_count as u32).wrapping_div(4_u32) as u8;
        let mut chr8: u8 = ((*m).chr_bank_count as u32).wrapping_div(8_u32) as u8;
        if chr4 as u32 == 0_u32 {
            chr4 = 1_u8;
        }
        if chr8 as u32 == 0_u32 {
            chr8 = 1_u8;
        }
        if chr_mode != 0 {
            nes_load_chrrom_4k(nes, 0_u8, ((*m).chr0 as i32 % chr4 as i32) as u8 as u16);
            nes_load_chrrom_4k(nes, 1_u8, ((*m).chr1 as i32 % chr4 as i32) as u8 as u16);
        } else {
            nes_load_chrrom_8k(
                nes,
                0_u8,
                (((*m).chr0 as i32 >> 1_u32) % chr8 as i32) as u8 as u16,
            );
        }
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper155_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper155_t = (*nes).nes_mapper.mapper_register as *mut mapper155_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper155_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    (*m).control = 0xc_u8;
    if (*m).chr_bank_count as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper155_apply(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper155_t = (*nes).nes_mapper.mapper_register as *mut mapper155_t;
    if data as u32 & 0x80_u32 != 0 {
        (*m).shift_reg = 0_u8;
        (*m).shift_count = 0_u8;
        (*m).control = ((*m).control as u32 | 0xc_u32) as u8;
        mapper155_apply(nes);
        return;
    }
    (*m).shift_reg =
        ((*m).shift_reg as u32 | (data as u32 & 1_u32) << (*m).shift_count as i32) as u8;
    (*m).shift_count = (*m).shift_count.wrapping_add(1);
    if ((*m).shift_count as u32) < 5_u32 {
        return;
    }
    let mut val: u8 = ((*m).shift_reg as u32 & 0x1f_u32) as u8;
    (*m).shift_reg = 0_u8;
    (*m).shift_count = 0_u8;
    match (address as i32 >> 13_u32) as u32 & 0x3_u32 {
        0 => {
            (*m).control = val;
        }
        1 => {
            (*m).chr0 = val;
        }
        2 => {
            (*m).chr1 = val;
        }
        3 => {
            (*m).prg = (val as u32 & 0xf_u32) as u8;
        }
        _ => {}
    }
    mapper155_apply(nes);
}
pub unsafe fn nes_mapper155_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
