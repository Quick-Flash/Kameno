/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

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
pub struct mapper28_t {
    pub regs: [u8; 4],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper28_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper28_t = (*nes).nes_mapper.mapper_register as *mut mapper28_t;
    let prg_mode = ((*m).regs[3] >> 2) & 0x3;
    let outer = (*m).regs[1].wrapping_mul(2);
    let inner = (*m).regs[3] & 0x0f;
    let prg16 = ((*m).prg_bank_count / 2).max(1);
    let prg32 = (prg16 / 2).max(1);
    match prg_mode {
        0 | 1 => {
            let bank = u16::from((outer | (inner >> 1)) % prg32);
            nes_load_prgrom_32k(nes, 0_u8, bank);
        }
        2 => {
            nes_load_prgrom_16k(nes, 0_u8, u16::from(outer % prg16));
            nes_load_prgrom_16k(
                nes,
                1_u8,
                u16::from((outer | prg16.wrapping_sub(1)) % prg16),
            );
        }
        3 => {
            nes_load_prgrom_16k(nes, 0_u8, u16::from((outer | inner) % prg16));
            nes_load_prgrom_16k(nes, 1_u8, u16::from((outer | 0x0f) % prg16));
        }
        _ => {}
    }
    if (*m).chr_bank_count != 0 {
        let chr8 = ((*m).chr_bank_count / 8).max(1);
        nes_load_chrrom_8k(nes, 0_u8, u16::from((*m).regs[0] & 0x3) % u16::from(chr8));
    }
    if (*nes).nes_rom.four_screen == 0 {
        match (*m).regs[2] & 0x3 {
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
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper28_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper28_t = (*nes).nes_mapper.mapper_register as *mut mapper28_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper28_t>() as usize,
    );
    (*m).prg_bank_count = (*nes).nes_rom.prg_rom_size.wrapping_mul(2) as u8;
    (*m).chr_bank_count = (*nes).nes_rom.chr_rom_size.wrapping_mul(8) as u8;
    (*m).regs[3] = 0xc;
    if (*m).chr_bank_count == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper28_update_banks(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper28_t = (*nes).nes_mapper.mapper_register as *mut mapper28_t;
    if address == 0x5100 {
        (*m).reg_sel = data & 0x3;
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper28_t = (*nes).nes_mapper.mapper_register as *mut mapper28_t;
    (*m).regs[usize::from((*m).reg_sel)] = data;
    mapper28_update_banks(nes);
}
pub unsafe fn nes_mapper28_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
