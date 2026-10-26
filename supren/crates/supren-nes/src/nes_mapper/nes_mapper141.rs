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
pub struct mapper141_t {
    pub regs: [u8; 8],
    pub reg_sel: u8,
    pub prg_bank_count32: u8,
    pub chr_bank_count: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper141_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper141_t = (*nes).nes_mapper.mapper_register as *mut mapper141_t;
    if (*m).prg_bank_count32 as u32 > 0_u32 {
        let mut prg32: u8 = ((*m).regs[5_usize] as i32 % (*m).prg_bank_count32 as i32) as u8;
        nes_load_prgrom_32k(nes, 0_u8, prg32 as u16);
    }
    if (*m).chr_bank_count as u32 > 0_u32 {
        let mut total_2k: u16 = ((*m).chr_bank_count as u32).wrapping_div(2_u32) as u16;
        if total_2k as u32 == 0_u32 {
            total_2k = 1_u16;
        }
        let mut chrHigh: u8 = (((*m).regs[4_usize] as u32 & 0x7_u32) << 3_u32) as u8;
        let mut p: u8 = 0_u8;
        while (p as u32) < 4_u32 {
            let mut page: u16 = ((((chrHigh as u32 | (*m).regs[p as usize] as u32 & 0x7_u32) as u16
                as i32)
                << 1_u32) as u32
                | p as u32 & 1_u32) as u16;
            page = (page as i32 % total_2k as i32) as u16;
            nes_load_chrrom_1k(
                nes,
                (p as u32).wrapping_mul(2_u32) as u8,
                (page as u32).wrapping_mul(2_u32) as u16,
            );
            nes_load_chrrom_1k(
                nes,
                (p as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
                (page as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u16,
            );
            p = p.wrapping_add(1);
        }
    }
    if (*nes).nes_rom.four_screen as i32 == 0_i32 {
        nes_ppu_screen_mirrors(
            nes,
            (if (*m).regs[4_usize] as u32 & 1_u32 != 0 {
                NES_MIRROR_HORIZONTAL as i32
            } else {
                NES_MIRROR_VERTICAL as i32
            }) as u32,
        );
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper141_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper141_t = (*nes).nes_mapper.mapper_register as *mut mapper141_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper141_t>() as usize,
    );
    (*m).prg_bank_count32 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u8;
    if (*m).prg_bank_count32 as u32 == 0_u32 {
        (*m).prg_bank_count32 = 1_u8;
    }
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    mapper141_update_banks(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper141_t = (*nes).nes_mapper.mapper_register as *mut mapper141_t;
    if address as u32 & 0xff_u32 == 0_u32 {
        (*m).reg_sel = (data as u32 & 0x7_u32) as u8;
    } else if address as u32 & 0xff_u32 == 0x1_u32 {
        (*m).regs[(*m).reg_sel as usize] = data;
        mapper141_update_banks(nes);
    }
}
pub unsafe fn nes_mapper141_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
