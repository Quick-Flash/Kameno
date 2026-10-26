/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::nes_apu_expansion_write;

use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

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
pub struct mapper85_register_t {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub irq_latch: u8,
    pub irq_counter: u16,
    pub irq_enable: u8,
    pub irq_enable_ack: u8,
    pub irq_cycle_mode: u8,
    pub irq_cycle_accum: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_VRC7: i32 = 5_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper85_set_chr_bank(mut nes: *mut nes, mut slot: u8, mut bank: u8) {
    if (*nes).nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_1k(nes, slot, bank as u16);
    } else {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[slot as usize] = (*nes)
            .nes_rom
            .chr_rom
            .offset((bank as u32 & 7_u32).wrapping_mul(1024_u32) as isize);
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper85_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper85_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper85_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper85_register_t>() as usize,
    );
    let mut prg_banks: u16 = ((*nes).nes_rom.prg_rom_size as i32 * 2_i32) as u16;
    nes_load_prgrom_8k(nes, 0_u8, 0_u16);
    nes_load_prgrom_8k(nes, 1_u8, 0_u16);
    nes_load_prgrom_8k(nes, 2_u8, 0_u16);
    nes_load_prgrom_8k(nes, 3_u8, (prg_banks as u32).wrapping_sub(1_u32) as u16);
    let mut i: i32 = 0_i32;
    while i < 8_i32 {
        mapper85_set_chr_bank(nes, i as u8, 0_u8);
        i += 1;
    }
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    if (*nes).nes_rom.four_screen as i32 == 0_i32 {
        nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
    }
}
static mut vrc7_mirror_table: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper85_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper85_register_t;
    if address as u32 & 0x10_u32 != 0 && address as u32 & 0xf010_u32 != 0x9010_u32 {
        address = ((address as u32 | 0x8_u32) & !(0x10_u32)) as u16;
    }
    if address as u32 >= 0xa000_u32 && address as u32 <= 0xdfff_u32 {
        let idx: u8 = ((address as i32 >> 14_u32) as u32 & 1_u32)
            .wrapping_mul(2_u32)
            .wrapping_add((address as i32 >> 12_u32) as u32 & 1_u32)
            .wrapping_mul(2_u32)
            .wrapping_add((address as i32 >> 3_u32) as u32 & 1_u32) as u8;
        (*r).chr[idx as usize] = data;
        mapper85_set_chr_bank(nes, idx, (*r).chr[idx as usize]);
        return;
    }
    match address as u32 & 0xf038_u32 {
        32768 => {
            (*r).prg[0_usize] = data;
            nes_load_prgrom_8k(nes, 0_u8, (*r).prg[0_usize] as u16);
        }
        32776 => {
            (*r).prg[1_usize] = data;
            nes_load_prgrom_8k(nes, 1_u8, (*r).prg[1_usize] as u16);
        }
        36864 => {
            (*r).prg[2_usize] = data;
            nes_load_prgrom_8k(nes, 2_u8, (*r).prg[2_usize] as u16);
        }
        36880 | 36912 => {
            nes_apu_expansion_write(nes, address, data);
        }
        57344 => {
            nes_apu_expansion_write(nes, address, data);
            (*r).mirror = (data as u32 & 0x3_u32) as u8;
            if (*nes).nes_rom.four_screen as i32 == 0_i32 {
                nes_ppu_screen_mirrors(nes, vrc7_mirror_table[(*r).mirror as usize]);
            }
        }
        57352 => {
            (*r).irq_latch = data;
        }
        61440 => {
            (*r).irq_cycle_accum = 0_u16;
            (*r).irq_cycle_mode = (data as u32 & 0x4_u32) as u8;
            (*r).irq_enable = (data as u32 & 0x2_u32) as u8;
            (*r).irq_enable_ack = (data as u32 & 0x1_u32) as u8;
            if data as u32 & 0x2_u32 != 0 {
                (*r).irq_counter = (*r).irq_latch as u16;
            }
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        61448 => {
            (*nes).nes_cpu.irq_pending = 0_u8;
            (*r).irq_enable = (*r).irq_enable_ack;
        }
        _ => {}
    };
}
unsafe fn mapper85_irq_tick(mut nes: *mut nes) {
    let mut r: *mut mapper85_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper85_register_t;
    (*r).irq_counter = (*r).irq_counter.wrapping_add(1);
    if (*r).irq_counter as u32 & 0x100_u32 != 0 {
        (*r).irq_counter = (*r).irq_latch as u16;
        nes_cpu_irq(nes);
    }
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut r: *mut mapper85_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper85_register_t;
    if (*r).irq_enable == 0 {
        return;
    }
    if (*r).irq_cycle_mode != 0 {
        loop {
            let fresh0 = cycles;
            cycles = cycles.wrapping_sub(1);
            if !(fresh0 != 0) {
                break;
            }
            mapper85_irq_tick(nes);
        }
        return;
    }
    (*r).irq_cycle_accum =
        ((*r).irq_cycle_accum as u32).wrapping_add((cycles as u32).wrapping_mul(3_u32)) as u16;
    while (*r).irq_cycle_accum as u32 >= 341_u32 {
        (*r).irq_cycle_accum = ((*r).irq_cycle_accum as u32).wrapping_sub(341_u32) as u16;
        mapper85_irq_tick(nes);
    }
}
pub unsafe fn nes_mapper85_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_audio = NES_APU_EXP_VRC7 as u8;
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
