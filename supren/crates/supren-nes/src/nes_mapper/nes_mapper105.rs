/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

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
pub struct mapper105_t {
    pub shift: u8,
    pub shift_count: u8,
    pub regs: [u8; 4],
    pub irq_counter: u32,
    pub irq_enabled: u8,
    pub init_state: u8,
    pub prg16_count: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER105_IRQ_PERIOD: u32 = 0x20000000_u32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
    if !(*nes).nes_rom.sram.is_null() {
        nes_free((*nes).nes_rom.sram as *mut ());
        (*nes).nes_rom.sram = ::core::ptr::null_mut::<u8>();
    }
}
unsafe fn mapper105_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper105_t = (*nes).nes_mapper.mapper_register as *mut mapper105_t;
    if (*m).init_state as u32 == 0_u32 && (*m).regs[1_usize] as u32 & 0x10_u32 == 0 {
        (*m).init_state = 1_u8;
    } else if (*m).init_state as u32 == 1_u32 && (*m).regs[1_usize] as u32 & 0x10_u32 != 0 {
        (*m).init_state = 2_u8;
    }
    if (*m).regs[1_usize] as u32 & 0x10_u32 != 0 {
        (*m).irq_enabled = 0_u8;
        (*m).irq_counter = 0_u32;
        (*nes).nes_cpu.irq_pending = 0_u8;
    } else {
        (*m).irq_enabled = 1_u8;
    }
    if ((*m).init_state as u32) < 2_u32 {
        nes_load_prgrom_32k(nes, 0_u8, 0_u16);
    } else if (*m).regs[1_usize] as u32 & 0x8_u32 != 0 {
        let mut prg_reg: u8 = ((*m).regs[3_usize] as u32 & 0x7_u32 | 0x8_u32) as u8;
        let prg_mode = ((*m).regs[0] >> 2) & 0x3;
        match prg_mode {
            0 | 1 => {
                nes_load_prgrom_32k(nes, 0_u8, ((prg_reg as u32 & 0xe_u32) >> 1_u32) as u16);
            }
            2 => {
                nes_load_prgrom_16k(
                    nes,
                    0_u8,
                    (0x8_u32).wrapping_rem((*m).prg16_count as u32) as u16,
                );
                nes_load_prgrom_16k(nes, 1, u16::from(prg_reg) % (*m).prg16_count);
            }
            _ => {
                nes_load_prgrom_16k(nes, 0, u16::from(prg_reg) % (*m).prg16_count);
                nes_load_prgrom_16k(
                    nes,
                    1_u8,
                    ((*m).prg16_count as u32).wrapping_sub(1_u32) as u16,
                );
            }
        }
    } else {
        nes_load_prgrom_32k(
            nes,
            0_u8,
            (((*m).regs[1_usize] as u32 & 0x6_u32) >> 1_u32) as u16,
        );
    }
    if (*nes).nes_rom.four_screen == 0 {
        match (*m).regs[0_usize] as u32 & 0x3_u32 {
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
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper105_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper105_t = (*nes).nes_mapper.mapper_register as *mut mapper105_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper105_t>() as usize,
    );
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    (*m).prg16_count = (*nes).nes_rom.prg_rom_size;
    if (*m).prg16_count as u32 == 0_u32 {
        (*m).prg16_count = 1_u16;
    }
    (*m).regs[0_usize] = 0xc_u8;
    (*m).regs[1_usize] = 0x10_u8;
    mapper105_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper105_t = (*nes).nes_mapper.mapper_register as *mut mapper105_t;
    if data as u32 & 0x80_u32 != 0 {
        (*m).shift = 0_u8;
        (*m).shift_count = 0_u8;
        (*m).regs[0_usize] = ((*m).regs[0_usize] as u32 | 0xc_u32) as u8;
        mapper105_update_banks(nes);
        return;
    }
    (*m).shift = ((*m).shift >> 1) | ((data & 1) << 4);
    (*m).shift_count = (*m).shift_count.wrapping_add(1);
    if (*m).shift_count as u32 == 5_u32 {
        let reg = ((address >> 13) & 0x3) as u8;
        (*m).regs[reg as usize] = ((*m).shift as u32 & 0x1f_u32) as u8;
        (*m).shift = 0_u8;
        (*m).shift_count = 0_u8;
        mapper105_update_banks(nes);
    }
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut mapper105_t = (*nes).nes_mapper.mapper_register as *mut mapper105_t;
    if (*m).irq_enabled == 0 {
        return;
    }
    (*m).irq_counter = (*m).irq_counter.wrapping_add(cycles as u32);
    if (*m).irq_counter >= MAPPER105_IRQ_PERIOD {
        (*m).irq_enabled = 0_u8;
        nes_cpu_irq(nes);
    }
}
pub unsafe fn nes_mapper105_init(mut nes: *mut nes) -> i32 {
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
