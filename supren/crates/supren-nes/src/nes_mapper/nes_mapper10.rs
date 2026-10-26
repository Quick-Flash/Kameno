/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_16k};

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
pub struct nes_mapper10_t {
    pub prg_bank: u8,
    pub chr_bank: [[u8; 2]; 2],
    pub latch: [u8; 2],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper10_update_prg(mut nes: *mut nes) {
    let mut r: *mut nes_mapper10_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper10_t;
    let mut num_16k: u16 = (*nes).nes_rom.prg_rom_size;
    nes_load_prgrom_16k(nes, 0_u8, u16::from((*r).prg_bank) % num_16k);
    nes_load_prgrom_16k(nes, 1_u8, num_16k.wrapping_sub(1));
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper10_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut nes_mapper10_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper10_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper10_t>() as usize,
    );
    (*r).latch[0] = 1;
    (*r).latch[1] = 1;
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    mapper10_update_prg(nes);
    nes_load_chrrom_4k(
        nes,
        0_u8,
        u16::from((*r).chr_bank[0][usize::from((*r).latch[0])]),
    );
    nes_load_chrrom_4k(
        nes,
        1_u8,
        u16::from((*r).chr_bank[1][usize::from((*r).latch[1])]),
    );
    nes_ppu_screen_mirrors(
        nes,
        if (*nes).nes_rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        },
    );
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut nes_mapper10_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper10_t;
    match address & 0xf000 {
        40960 => {
            (*r).prg_bank = data & 0x0f;
            mapper10_update_prg(nes);
        }
        45056 => {
            (*r).chr_bank[0][0] = data & 0x1f;
            if (*r).latch[0] == 0 {
                nes_load_chrrom_4k(nes, 0_u8, u16::from((*r).chr_bank[0][0]));
            }
        }
        49152 => {
            (*r).chr_bank[0][1] = data & 0x1f;
            if (*r).latch[0] == 1 {
                nes_load_chrrom_4k(nes, 0_u8, u16::from((*r).chr_bank[0][1]));
            }
        }
        53248 => {
            (*r).chr_bank[1][0] = data & 0x1f;
            if (*r).latch[1] == 0 {
                nes_load_chrrom_4k(nes, 1_u8, u16::from((*r).chr_bank[1][0]));
            }
        }
        57344 => {
            (*r).chr_bank[1][1] = data & 0x1f;
            if (*r).latch[1] == 1 {
                nes_load_chrrom_4k(nes, 1_u8, u16::from((*r).chr_bank[1][1]));
            }
        }
        61440 => {
            nes_ppu_screen_mirrors(
                nes,
                if data & 1 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                },
            );
        }
        _ => {}
    };
}
unsafe fn nes_mapper_ppu(mut nes: *mut nes, mut address: u16) {
    let mut r: *mut nes_mapper10_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper10_t;
    if (0x0fd8..=0x0fdf).contains(&address) {
        (*r).latch[0] = 0;
        nes_load_chrrom_4k(nes, 0_u8, u16::from((*r).chr_bank[0][0]));
    } else if (0x0fe8..=0x0fef).contains(&address) {
        (*r).latch[0] = 1;
        nes_load_chrrom_4k(nes, 0_u8, u16::from((*r).chr_bank[0][1]));
    } else if (0x1fd8..=0x1fdf).contains(&address) {
        (*r).latch[1] = 0;
        nes_load_chrrom_4k(nes, 1_u8, u16::from((*r).chr_bank[1][0]));
    } else if (0x1fe8..=0x1fef).contains(&address) {
        (*r).latch[1] = 1;
        nes_load_chrrom_4k(nes, 1_u8, u16::from((*r).chr_bank[1][1]));
    }
}
pub unsafe fn nes_mapper10_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_ppu = Some(nes_mapper_ppu as unsafe fn(*mut nes, u16) -> ())
        as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_ppu_tile_min = 0xfd_u8;
    (*nes).nes_mapper.mapper_ppu_tile_max = 0xfe_u8;
    NES_OK
}
