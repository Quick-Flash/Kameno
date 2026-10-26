/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper73_register_t {
    pub irq_latch: u16,
    pub irq_counter: u16,
    pub irq_enable: u8,
    pub irq_enable_after_ack: u8,
    pub irq_mode: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper73_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper73_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper73_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper73_register_t>() as usize,
    );
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(
        nes,
        1_u8,
        ((*nes).nes_rom.prg_rom_size as u32).wrapping_sub(1_u32) as u16,
    );
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper73_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper73_register_t;
    match address as u32 & 0xf000_u32 {
        32768 => {
            (*r).irq_latch =
                ((*r).irq_latch as u32 & 0xfff0_u32 | (data as u32 & 0xf_u32) as u16 as u32) as u16;
        }
        36864 => {
            (*r).irq_latch = ((*r).irq_latch as u32 & 0xff0f_u32
                | ((data as u32 & 0xf_u32) << 4_i32) as u16 as u32)
                as u16;
        }
        40960 => {
            (*r).irq_latch = ((*r).irq_latch as u32 & 0xf0ff_u32
                | ((data as u32 & 0xf_u32) << 8_i32) as u16 as u32)
                as u16;
        }
        45056 => {
            (*r).irq_latch = ((*r).irq_latch as u32 & 0xfff_u32
                | ((data as u32 & 0xf_u32) << 12_i32) as u16 as u32)
                as u16;
        }
        49152 => {
            (*r).irq_enable_after_ack = (data as u32 & 0x1_u32) as u8;
            (*r).irq_mode = (data >> 2) & 1;
            if data as u32 & 0x2_u32 != 0 {
                (*r).irq_enable = 1_u8;
                (*r).irq_counter = (*r).irq_latch;
            } else {
                (*r).irq_enable = 0_u8;
            }
        }
        53248 => {
            (*r).irq_enable = (*r).irq_enable_after_ack;
            (*nes).nes_cpu.irq_pending = 0_u8;
            if (*r).irq_enable_after_ack != 0 {
                (*r).irq_counter = (*r).irq_latch;
            }
        }
        61440 => {
            nes_load_prgrom_16k(nes, 0_u8, (data as u32 & 0xf_u32) as u16);
        }
        _ => {}
    };
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut r: *mut mapper73_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper73_register_t;
    if (*r).irq_enable == 0 {
        return;
    }
    if (*r).irq_mode == 0 {
        let mut lo: u8 = (*r).irq_counter as u8;
        if u16::from(lo) <= cycles {
            (*r).irq_counter = (*r).irq_latch;
            (*r).irq_enable = (*r).irq_enable_after_ack;
            nes_cpu_irq(nes);
        } else {
            (*r).irq_counter =
                ((*r).irq_counter & 0xff00) | u16::from(lo.wrapping_sub(cycles as u8));
        }
    } else if (*r).irq_counter <= cycles {
        (*r).irq_counter = (*r).irq_latch;
        (*r).irq_enable = (*r).irq_enable_after_ack;
        nes_cpu_irq(nes);
    } else {
        (*r).irq_counter = (*r).irq_counter.wrapping_sub(cycles);
    };
}
pub unsafe fn nes_mapper73_init(mut nes: *mut nes) -> i32 {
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
