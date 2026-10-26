/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper99_t {
    pub latch: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper99_update(mut nes: *mut nes) {
    let mut m: *mut mapper99_t = (*nes).nes_mapper.mapper_register as *mut mapper99_t;
    nes_load_prgrom_32k(nes, 0_u8, 0_u16);
    if (*m).prg_bank_count as u32 > 0_u32 {
        nes_load_prgrom_8k(
            nes,
            0_u8,
            ((*m).latch as u32 & 0x4_u32).wrapping_rem((*m).prg_bank_count as u32) as u16,
        );
    }
    if (*m).chr_bank_count as u32 > 0_u32 {
        nes_load_chrrom_8k(
            nes,
            0_u8,
            (((*m).latch as i32 >> 2_i32) as u32 & 0x1_u32).wrapping_rem((*m).chr_bank_count as u32)
                as u16,
        );
    }
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper99_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper99_t = (*nes).nes_mapper.mapper_register as *mut mapper99_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper99_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = (*nes).nes_rom.chr_rom_size as u8;
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    if (*m).chr_bank_count as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper99_update(nes);
}
unsafe fn nes_mapper_io_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    if address as u32 != 0x4016_u32 {
        return;
    }
    let mut m: *mut mapper99_t = (*nes).nes_mapper.mapper_register as *mut mapper99_t;
    if (*m).latch as i32 == data as i32 {
        return;
    }
    (*m).latch = data;
    mapper99_update(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper99_update(nes);
}
pub unsafe fn nes_mapper99_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_io_write =
        Some(nes_mapper_io_write as unsafe fn(*mut nes, u16, u8) -> ())
            as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
