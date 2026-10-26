/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_8k};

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
pub struct mapper151_t {
    pub prg: [u8; 3],
    pub chr: [u8; 2],
    pub mirror: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper151_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper151_t = (*nes).nes_mapper.mapper_register as *mut mapper151_t;
    let mut last: u8 = ((*m).prg_bank_count as u32).wrapping_sub(1_u32) as u8;
    nes_load_prgrom_8k(
        nes,
        0_u8,
        ((*m).prg[0_usize] as i32 % (*m).prg_bank_count as i32) as u16,
    );
    nes_load_prgrom_8k(
        nes,
        1_u8,
        ((*m).prg[1_usize] as i32 % (*m).prg_bank_count as i32) as u16,
    );
    nes_load_prgrom_8k(
        nes,
        2_u8,
        ((*m).prg[2_usize] as i32 % (*m).prg_bank_count as i32) as u16,
    );
    nes_load_prgrom_8k(nes, 3_u8, last as u16);
    if (*m).chr_bank_count as u32 > 0_u32 {
        let mut c4: u8 = ((*m).chr_bank_count as u32).wrapping_div(4_u32) as u8;
        if c4 as u32 == 0_u32 {
            c4 = 1_u8;
        }
        nes_load_chrrom_4k(
            nes,
            0_u8,
            ((*m).chr[0_usize] as i32 % c4 as i32) as u8 as u16,
        );
        nes_load_chrrom_4k(
            nes,
            1_u8,
            ((*m).chr[1_usize] as i32 % c4 as i32) as u8 as u16,
        );
    }
    if (*nes).nes_rom.four_screen as i32 == 0_i32 {
        nes_ppu_screen_mirrors(
            nes,
            (if (*m).mirror as i32 != 0 {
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
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper151_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper151_t = (*nes).nes_mapper.mapper_register as *mut mapper151_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper151_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    if (*m).chr_bank_count as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper151_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper151_t = (*nes).nes_mapper.mapper_register as *mut mapper151_t;
    match address as u32 & 0xf000_u32 {
        32768 => {
            (*m).prg[0_usize] = (data as u32 & 0xf_u32) as u8;
            (*m).mirror = (data as u32 & 0x1_u32) as u8;
            mapper151_update_banks(nes);
        }
        40960 => {
            (*m).prg[1_usize] = (data as u32 & 0xf_u32) as u8;
            mapper151_update_banks(nes);
        }
        49152 => {
            (*m).prg[2_usize] = (data as u32 & 0xf_u32) as u8;
            mapper151_update_banks(nes);
        }
        57344 => {
            (*m).chr[0_usize] = (data as u32 & 0xf_u32) as u8;
            mapper151_update_banks(nes);
        }
        61440 => {
            (*m).chr[1_usize] = (data as u32 & 0xf_u32) as u8;
            mapper151_update_banks(nes);
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper151_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
