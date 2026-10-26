/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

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
pub struct mapper25_register_t {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub prg_swap: u8,
    pub irq_enable: u8,
    pub irq_enable_ack: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_cycle_mode: u8,
    pub irq_cycle_accum: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper25_decode_addr(mut address: u16) -> u16 {
    let mut reg = address & 0xf000;
    if address & 0x5 != 0 {
        reg |= 0x2;
    }
    if address & 0xa != 0 {
        reg |= 0x1;
    }
    reg
}
unsafe fn mapper25_update_prg(mut nes: *mut nes) {
    let mut r: *mut mapper25_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper25_register_t;
    let prg_banks = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    if prg_banks == 0 {
        return;
    }
    let fixed_8k = if prg_banks > 1 {
        prg_banks.wrapping_sub(2)
    } else {
        0
    };
    if (*r).prg_swap & 0x2 != 0 {
        nes_load_prgrom_8k(nes, 0_u8, fixed_8k);
        nes_load_prgrom_8k(nes, 2_u8, u16::from((*r).prg[0]) % prg_banks);
    } else {
        nes_load_prgrom_8k(nes, 0_u8, u16::from((*r).prg[0]) % prg_banks);
        nes_load_prgrom_8k(nes, 2_u8, fixed_8k);
    }
    nes_load_prgrom_8k(nes, 1_u8, u16::from((*r).prg[1]) % prg_banks);
    nes_load_prgrom_8k(nes, 3_u8, prg_banks.wrapping_sub(1));
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper25_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper25_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper25_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper25_register_t>() as usize,
    );
    (*r).prg[0_usize] = 0_u8;
    (*r).prg[1_usize] = 1_u8;
    mapper25_update_prg(nes);
    if (*nes).nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    } else {
        for i in 0..8_u8 {
            nes_load_chrrom_1k(nes, i, 0_u16);
        }
    }
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn mapper25_write_chr(
    mut r: *mut mapper25_register_t,
    mut nes: *mut nes,
    mut reg: u16,
    mut data: u8,
) {
    if (*nes).nes_rom.chr_rom_size == 0 {
        return;
    }
    let nibble = reg & 1;
    let sub = (reg >> 1) & 1;
    let block = (reg >> 12).wrapping_sub(0xb);
    let idx = usize::from(block * 2 + sub);
    if nibble == 0 {
        (*r).chr[idx] = ((*r).chr[idx] & 0xf0) | (data & 0x0f);
    } else {
        (*r).chr[idx] = ((*r).chr[idx] & 0x0f) | ((data & 0x0f) << 4);
    }
    let chr_banks = (*nes).nes_rom.chr_rom_size.wrapping_mul(8);
    nes_load_chrrom_1k(nes, idx as u8, u16::from((*r).chr[idx]) % chr_banks);
}
static mut vrc4_mirror_table: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
static mut vrc4d_mirror_table: [u32; 4] = [
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_VERTICAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper25_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper25_register_t;
    let reg: u16 = mapper25_decode_addr(address);
    match reg & 0xf003 {
        32768..=32771 => {
            (*r).prg[0] = data & 0x1f;
            mapper25_update_prg(nes);
        }
        40960..=40963 => {
            (*r).prg[1] = data & 0x1f;
            mapper25_update_prg(nes);
        }
        36864 | 36865 => {
            (*r).mirror = data & 0x3;
            if data != 0xff && (*nes).nes_rom.four_screen == 0 {
                nes_ppu_screen_mirrors(
                    nes,
                    *if (*nes).nes_rom.vrc4d != 0 {
                        &raw const vrc4d_mirror_table as *const u32
                    } else {
                        &raw const vrc4_mirror_table as *const u32
                    }
                    .offset((*r).mirror as isize),
                );
            }
        }
        36866 | 36867 => {
            (*r).prg_swap = data & 0x2;
            mapper25_update_prg(nes);
        }
        45056 | 45057 | 45058 | 45059 | 49152 | 49153 | 49154 | 49155 | 53248 | 53249 | 53250
        | 53251 | 57344 | 57345 | 57346 | 57347 => {
            mapper25_write_chr(r, nes, reg, data);
        }
        61440 => {
            (*nes).nes_cpu.irq_pending = 0_u8;
            (*r).irq_latch = ((*r).irq_latch & 0xf0) | (data & 0x0f);
        }
        61441 => {
            (*nes).nes_cpu.irq_pending = 0_u8;
            (*r).irq_latch = ((*r).irq_latch & 0x0f) | ((data & 0x0f) << 4);
        }
        61442 => {
            (*nes).nes_cpu.irq_pending = 0_u8;
            (*r).irq_cycle_accum = 0_u16;
            (*r).irq_counter = (*r).irq_latch;
            (*r).irq_cycle_mode = data & 0x4;
            (*r).irq_enable = data & 0x2;
            (*r).irq_enable_ack = data & 1;
        }
        61443 => {
            (*nes).nes_cpu.irq_pending = 0_u8;
            (*r).irq_enable = (*r).irq_enable_ack;
        }
        _ => {}
    };
}
unsafe fn mapper25_irq_tick(mut nes: *mut nes) {
    let mut r: *mut mapper25_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper25_register_t;
    if (*r).irq_counter == 0xff {
        (*r).irq_counter = (*r).irq_latch;
        nes_cpu_irq(nes);
    } else {
        (*r).irq_counter = (*r).irq_counter.wrapping_add(1);
    };
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut r: *mut mapper25_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper25_register_t;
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
            mapper25_irq_tick(nes);
        }
        return;
    }
    (*r).irq_cycle_accum = (*r).irq_cycle_accum.wrapping_add(cycles.wrapping_mul(3));
    while (*r).irq_cycle_accum >= 341 {
        (*r).irq_cycle_accum -= 341;
        mapper25_irq_tick(nes);
    }
}
pub unsafe fn nes_mapper25_init(mut nes: *mut nes) -> i32 {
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
