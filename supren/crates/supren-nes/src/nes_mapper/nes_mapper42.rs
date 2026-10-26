/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper42_t {
    pub chr_bank: u8,
    pub prg_bank: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub irq_enable: u8,
    pub irq_counter: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper42_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper42_t = (*nes).nes_mapper.mapper_register as *mut mapper42_t;
    let mut last: u8 = ((*m).prg_bank_count as u32).wrapping_sub(1_u32) as u8;
    let mut slast: u8 = (if (*m).prg_bank_count as u32 >= 2_u32 {
        ((*m).prg_bank_count as u32).wrapping_sub(2_u32)
    } else {
        0_u32
    }) as u8;
    nes_load_prgrom_8k(nes, 0_u8, ((*m).prg_bank % (*m).prg_bank_count) as u16);
    nes_load_prgrom_8k(nes, 1_u8, (last as u32).wrapping_sub(3_u32) as u8 as u16);
    nes_load_prgrom_8k(nes, 2_u8, slast as u16);
    nes_load_prgrom_8k(nes, 3_u8, last as u16);
    if (*m).chr_bank_count as u32 > 0_u32 {
        let mut chr8: u8 = ((*m).chr_bank_count as u32).wrapping_div(8_u32) as u8;
        if chr8 as u32 == 0_u32 {
            chr8 = 1_u8;
        }
        nes_load_chrrom_8k(nes, 0_u8, ((*m).chr_bank % chr8) as u16);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper42_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper42_t = (*nes).nes_mapper.mapper_register as *mut mapper42_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper42_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    if (*m).chr_bank_count as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper42_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper42_t = (*nes).nes_mapper.mapper_register as *mut mapper42_t;
    if address as u32 >= 0xe000_u32 {
        (*m).chr_bank = (data as u32 & 0xf_u32) as u8;
        (*m).prg_bank = (data >> 4) & 0xf;
        mapper42_update_banks(nes);
    } else if address as u32 >= 0x8000_u32 && address as u32 & 0x2000_u32 != 0 {
        if data as u32 & 1_u32 != 0 {
            (*m).irq_enable = 1_u8;
            (*m).irq_counter = 0_u16;
        } else {
            (*m).irq_enable = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
    }
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut mapper42_t = (*nes).nes_mapper.mapper_register as *mut mapper42_t;
    if (*m).irq_enable == 0 {
        return;
    }
    (*m).irq_counter = (*m).irq_counter.wrapping_add(cycles);
    if (*m).irq_counter as u32 >= 0x8000_u32 {
        (*m).irq_counter = ((*m).irq_counter as u32 & 0x7fff_u32) as u16;
        nes_cpu_irq(nes);
    }
}
pub unsafe fn nes_mapper42_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    NES_OK
}
