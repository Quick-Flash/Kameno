/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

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
pub struct mapper82_register {
    pub chr: [u8; 6],
    pub ram_permission: [u8; 3],
    pub chr_mode: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper82_update_chr(mut nes: *mut nes) {
    let mut r: *mut mapper82_register = (*nes).nes_mapper.mapper_register as *mut mapper82_register;
    if (*nes).nes_rom.chr_rom_size as i32 == 0_i32 {
        return;
    }
    if (*r).chr_mode as i32 == 0_i32 {
        nes_load_chrrom_1k(
            nes,
            0_u8,
            ((*r).chr[0_usize] as u32 & 0xfe_u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            1_u8,
            ((*r).chr[0_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            2_u8,
            ((*r).chr[1_usize] as u32 & 0xfe_u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            3_u8,
            ((*r).chr[1_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
        );
        nes_load_chrrom_1k(nes, 4_u8, (*r).chr[2_usize] as u16);
        nes_load_chrrom_1k(nes, 5_u8, (*r).chr[3_usize] as u16);
        nes_load_chrrom_1k(nes, 6_u8, (*r).chr[4_usize] as u16);
        nes_load_chrrom_1k(nes, 7_u8, (*r).chr[5_usize] as u16);
    } else {
        nes_load_chrrom_1k(nes, 0_u8, (*r).chr[2_usize] as u16);
        nes_load_chrrom_1k(nes, 1_u8, (*r).chr[3_usize] as u16);
        nes_load_chrrom_1k(nes, 2_u8, (*r).chr[4_usize] as u16);
        nes_load_chrrom_1k(nes, 3_u8, (*r).chr[5_usize] as u16);
        nes_load_chrrom_1k(
            nes,
            4_u8,
            ((*r).chr[0_usize] as u32 & 0xfe_u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            5_u8,
            ((*r).chr[0_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            6_u8,
            ((*r).chr[1_usize] as u32 & 0xfe_u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            7_u8,
            ((*r).chr[1_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
        );
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper82_register>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper82_register = (*nes).nes_mapper.mapper_register as *mut mapper82_register;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper82_register>() as usize,
    );
    let mut prg_banks: u8 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    nes_load_prgrom_8k(nes, 0_u8, 0_u16);
    nes_load_prgrom_8k(nes, 1_u8, 0_u16);
    nes_load_prgrom_8k(nes, 2_u8, 0_u16);
    nes_load_prgrom_8k(
        nes,
        3_u8,
        (prg_banks as u32).wrapping_sub(1_u32) as u8 as u16,
    );
    mapper82_update_chr(nes);
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    if !(*nes).nes_mapper.mapper_register.is_null() {
        nes_free((*nes).nes_mapper.mapper_register);
        (*nes).nes_mapper.mapper_register = NULL;
    }
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper82_register = (*nes).nes_mapper.mapper_register as *mut mapper82_register;
    if r.is_null() {
        return;
    }
    match address as i32 {
        32496..=32501 => {
            (*r).chr[(address as u32 & 0x7_u32) as usize] = data;
            mapper82_update_chr(nes);
        }
        32502 => {
            (*r).chr_mode = ((data as i32 >> 1_i32) as u32 & 0x1_u32) as u8;
            if (*nes).nes_rom.four_screen as i32 == 0_i32 {
                nes_ppu_screen_mirrors(
                    nes,
                    (if data as u32 & 0x1_u32 != 0 {
                        NES_MIRROR_VERTICAL as i32
                    } else {
                        NES_MIRROR_HORIZONTAL as i32
                    }) as u32,
                );
            }
            mapper82_update_chr(nes);
        }
        32503..=32505 => {
            (*r).ram_permission[((address as u32).wrapping_sub(0x7ef7_u32) & 0x3_u32) as usize] =
                data;
        }
        32506 => {
            nes_load_prgrom_8k(nes, 0_u8, (data as i32 >> 2_i32) as u16);
        }
        32507 => {
            nes_load_prgrom_8k(nes, 1_u8, (data as i32 >> 2_i32) as u16);
        }
        32508 => {
            nes_load_prgrom_8k(nes, 2_u8, (data as i32 >> 2_i32) as u16);
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper82_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
