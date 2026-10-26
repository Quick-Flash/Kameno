/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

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
pub struct mapper6_register_t {
    pub latch: u8,
    pub mirroring: u8,
    pub irq_enabled: u8,
    pub ffe_alt_mode: u8,
    pub irq_counter: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
pub const NES_ERROR: i32 = -(1_i32);
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper6_update_mirroring(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper6_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper6_register_t;
    match (*mapper_reg).mirroring {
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
    };
}
unsafe fn mapper6_ensure_chr_ram(mut nes: *mut nes) -> i32 {
    if (*nes).nes_rom.chr_rom_size != 0 {
        return NES_OK;
    }
    if !(*nes).nes_rom.chr_rom.is_null() {
        nes_free((*nes).nes_rom.chr_rom as *mut ());
        (*nes).nes_rom.chr_rom = ::core::ptr::null_mut::<u8>();
    }
    (*nes).nes_rom.chr_rom = nes_malloc(0x8000_i32) as *mut u8;
    if (*nes).nes_rom.chr_rom.is_null() {
        return NES_ERROR;
    }
    nes_memset((*nes).nes_rom.chr_rom as *mut (), 0_i32, 0x8000_usize);
    NES_OK
}
unsafe fn mapper6_update_prg(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper6_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper6_register_t;
    let prg_bank_count = (*nes).nes_rom.prg_rom_size.max(1);
    let switch_bank = u16::from((*mapper_reg).latch >> 2) % prg_bank_count;
    let fixed_bank = prg_bank_count.wrapping_sub(1);
    nes_load_prgrom_16k(nes, 0_u8, switch_bank);
    nes_load_prgrom_16k(nes, 1_u8, fixed_bank);
}
unsafe fn mapper6_update_chr(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper6_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper6_register_t;
    let chr_bank = (*mapper_reg).latch & 0x03;
    if (*nes).nes_rom.chr_rom_size != 0 {
        nes_load_chrrom_8k(nes, 0_u8, u16::from(chr_bank) % (*nes).nes_rom.chr_rom_size);
        return;
    }
    for i in 0..8_usize {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[i] = (*nes)
            .nes_rom
            .chr_rom
            .add(usize::from(chr_bank) * 0x2000 + i * 1024);
    }
}
unsafe fn mapper6_state_reapply(mut nes: *mut nes) {
    mapper6_update_mirroring(nes);
    mapper6_update_prg(nes);
    mapper6_update_chr(nes);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper6_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut mapper_reg: *mut mapper6_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper6_register_t;
    nes_memset(
        mapper_reg as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper6_register_t>() as usize,
    );
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    if mapper6_ensure_chr_ram(nes) != NES_OK {
        return;
    }
    (*mapper_reg).ffe_alt_mode = 1_u8;
    (*mapper_reg).mirroring = if (*nes).nes_rom.mirroring_type != 0 {
        2
    } else {
        3
    };
    (*mapper_reg).latch = 0_u8;
    mapper6_update_prg(nes);
    mapper6_update_chr(nes);
    mapper6_update_mirroring(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut mapper_reg: *mut mapper6_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper6_register_t;
    (*mapper_reg).latch = data;
    mapper6_update_prg(nes);
    mapper6_update_chr(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut mapper_reg: *mut mapper6_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper6_register_t;
    match address {
        17150 => {
            (*mapper_reg).ffe_alt_mode = u8::from(data & 0x80 == 0);
            (*mapper_reg).mirroring = if data & 0x10 != 0 { 1 } else { 0 };
            mapper6_update_mirroring(nes);
        }
        17151 => {
            (*mapper_reg).mirroring = if data & 0x10 != 0 { 3 } else { 2 };
            mapper6_update_mirroring(nes);
        }
        17665 => {
            (*mapper_reg).irq_enabled = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        17666 => {
            (*mapper_reg).irq_counter = (*mapper_reg).irq_counter & 0xff00 | u16::from(data);
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        17667 => {
            (*mapper_reg).irq_counter = (*mapper_reg).irq_counter & 0x00ff | (u16::from(data) << 8);
            (*mapper_reg).irq_enabled = 1_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut mapper_reg: *mut mapper6_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper6_register_t;
    if (*mapper_reg).irq_enabled == 0 {
        return;
    }
    if (*mapper_reg).irq_counter.overflowing_add(cycles).1 {
        (*mapper_reg).irq_counter = (*mapper_reg).irq_counter.wrapping_add(cycles);
        (*mapper_reg).irq_enabled = 0_u8;
        nes_cpu_irq(nes);
        return;
    }
    (*mapper_reg).irq_counter = (*mapper_reg).irq_counter.wrapping_add(cycles);
}
pub unsafe fn nes_mapper6_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper6_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    0_i32
}
