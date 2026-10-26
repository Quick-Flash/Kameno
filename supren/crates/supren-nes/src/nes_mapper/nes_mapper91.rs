/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper91_register_t {
    pub chr: [u8; 4],
    pub prg: [u8; 2],
    pub irq_enable: u8,
    pub irq_counter: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper91_load_chr2(mut nes: *mut nes, mut slot: u8, mut bank: u8) {
    let mut base: u16 = 0;
    if (*nes).nes_rom.chr_rom_size as u32 > 0_u32 {
        let mut chr2_count: u16 = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(4_u32) as u16;
        base = ((bank as i32 % chr2_count as i32) as u32).wrapping_mul(2_u32) as u16;
    } else {
        base = (slot as u32).wrapping_mul(2_u32) as u16;
    }
    nes_load_chrrom_1k(nes, (slot as u32).wrapping_mul(2_u32) as u8, base);
    nes_load_chrrom_1k(
        nes,
        (slot as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
        (base as u32).wrapping_add(1_u32) as u16,
    );
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper91_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper91_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper91_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper91_register_t>() as usize,
    );
    let mut prg_banks: u16 = ((*nes).nes_rom.prg_rom_size as i32 * 2_i32) as u16;
    nes_load_prgrom_8k(nes, 0_u8, 0_u16);
    nes_load_prgrom_8k(nes, 1_u8, 0_u16);
    nes_load_prgrom_8k(nes, 2_u8, (prg_banks as u32).wrapping_sub(2_u32) as u16);
    nes_load_prgrom_8k(nes, 3_u8, (prg_banks as u32).wrapping_sub(1_u32) as u16);
    mapper91_load_chr2(nes, 0_u8, 0_u8);
    mapper91_load_chr2(nes, 1_u8, 0_u8);
    mapper91_load_chr2(nes, 2_u8, 0_u8);
    mapper91_load_chr2(nes, 3_u8, 0_u8);
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper91_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper91_register_t;
    match address as u32 & 0x7003_u32 {
        24576 => {
            (*r).chr[0_usize] = data;
            mapper91_load_chr2(nes, 0_u8, data);
        }
        24577 => {
            (*r).chr[1_usize] = data;
            mapper91_load_chr2(nes, 1_u8, data);
        }
        24578 => {
            (*r).chr[2_usize] = data;
            mapper91_load_chr2(nes, 2_u8, data);
        }
        24579 => {
            (*r).chr[3_usize] = data;
            mapper91_load_chr2(nes, 3_u8, data);
        }
        28672 => {
            (*r).prg[0_usize] = data;
            nes_load_prgrom_8k(nes, 0_u8, (*r).prg[0_usize] as u16);
        }
        28673 => {
            (*r).prg[1_usize] = data;
            nes_load_prgrom_8k(nes, 1_u8, (*r).prg[1_usize] as u16);
        }
        28674 => {
            (*r).irq_enable = 0_u8;
            (*r).irq_counter = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        28675 => {
            (*r).irq_enable = 1_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut r: *mut mapper91_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper91_register_t;
    if (*r).irq_enable == 0 {
        return;
    }
    if ((*r).irq_counter as u32) < 8_u32 {
        (*r).irq_counter = (*r).irq_counter.wrapping_add(1);
        if (*r).irq_counter as u32 >= 8_u32 {
            nes_cpu_irq(nes);
        }
    }
}
pub unsafe fn nes_mapper91_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
