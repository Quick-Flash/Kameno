/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper162_t {
    pub regs: [u8; 4],
    pub prg_page_count: u16,
    pub chr_page_count: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper162_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper162_t = (*nes).nes_mapper.mapper_register as *mut mapper162_t;
    let mut page: u16 = 0;
    match (*m).regs[3_usize] as u32 & 0x5_u32 {
        0 => {
            page = ((*m).regs[0_usize] as u32 & 0xc_u32
                | (*m).regs[1_usize] as u32 & 0x2_u32
                | ((*m).regs[2_usize] as u32 & 0xf_u32) << 4_i32) as u16;
        }
        1 => {
            page = ((*m).regs[0_usize] as u32 & 0xc_u32
                | ((*m).regs[2_usize] as u32 & 0xf_u32) << 4_i32) as u16;
        }
        4 => {
            page = ((*m).regs[0_usize] as u32 & 0xe_u32
                | ((*m).regs[1_usize] as i32 >> 1_i32) as u32 & 0x1_u32
                | ((*m).regs[2_usize] as u32 & 0xf_u32) << 4_i32) as u16;
        }
        _ => {
            page = ((*m).regs[0_usize] as u32 & 0xf_u32
                | ((*m).regs[2_usize] as u32 & 0xf_u32) << 4_i32) as u16;
        }
    }
    if (*m).prg_page_count as u32 != 0_u32 {
        page = (page as i32 % (*m).prg_page_count as i32) as u16;
    }
    nes_load_prgrom_16k(nes, 0_u8, (page as u32).wrapping_mul(2_u32) as u16);
    nes_load_prgrom_16k(
        nes,
        1_u8,
        (page as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u16,
    );
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper162_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper162_t = (*nes).nes_mapper.mapper_register as *mut mapper162_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper162_t>() as usize,
    );
    (*m).prg_page_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u16;
    (*m).chr_page_count = (*nes).nes_rom.chr_rom_size;
    (*m).regs[0_usize] = 3_u8;
    (*m).regs[1_usize] = 0_u8;
    (*m).regs[2_usize] = 0_u8;
    (*m).regs[3_usize] = 7_u8;
    mapper162_update_banks(nes);
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper162_t = (*nes).nes_mapper.mapper_register as *mut mapper162_t;
    (*m).regs[((address as i32 >> 8_i32) as u32 & 0x3_u32) as usize] = data;
    mapper162_update_banks(nes);
}
pub unsafe fn nes_mapper162_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
