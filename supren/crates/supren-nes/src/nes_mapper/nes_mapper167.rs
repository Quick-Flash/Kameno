/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper167_t {
    pub regs: [u8; 4],
    pub accum: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper167_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper167_t = (*nes).nes_mapper.mapper_register as *mut mapper167_t;
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        nes_load_prgrom_8k(
            nes,
            i,
            ((*m).regs[i as usize] as u32).wrapping_rem(if (*m).prg_bank_count as u32 > 0_u32 {
                (*m).prg_bank_count as u32
            } else {
                1_u32
            }) as u16,
        );
        i = i.wrapping_add(1);
    }
    if (*m).chr_bank_count as u32 > 0_u32 {
        let mut chr8: u8 = ((*m).chr_bank_count as u32).wrapping_div(8_u32) as u8;
        if chr8 as u32 == 0_u32 {
            chr8 = 1_u8;
        }
        nes_load_chrrom_8k(nes, 0_u8, ((*m).accum as i32 % chr8 as i32) as u8 as u16);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper167_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper167_t = (*nes).nes_mapper.mapper_register as *mut mapper167_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper167_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    if (*m).chr_bank_count as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper167_update_banks(nes);
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper167_t = (*nes).nes_mapper.mapper_register as *mut mapper167_t;
    let mut idx: u8 = ((address as i32 >> 13_u32) as u32 & 0x3_u32) as u8;
    (*m).accum = ((((*m).accum as i32) << 2_u32) as u32 | data as u32 & 0x3_u32) as u8;
    (*m).regs[idx as usize] = ((*m).accum as u32 & 0x1f_u32) as u8;
    mapper167_update_banks(nes);
}
pub unsafe fn nes_mapper167_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
