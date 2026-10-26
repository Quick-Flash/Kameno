/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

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
pub struct nes_mapper64_t {
    pub cmd: u8,
    pub regs: [u8; 16],
    pub irq_mode: u8,
    pub irq_enable: u8,
    pub irq_counter: u8,
    pub irq_latch: u8,
    pub need_reload: u8,
    pub irq_delay: u8,
    pub force_clock: u8,
    pub irq_cycle_accum: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper64_update_banks(mut nes: *mut nes) {
    let mut m: *mut nes_mapper64_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper64_t;
    let prg_count: u8 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    if (*m).cmd as u32 & 0x40_u32 != 0 {
        nes_load_prgrom_8k(nes, 0_u8, ((*m).regs[15] % prg_count) as u16);
        nes_load_prgrom_8k(nes, 1_u8, ((*m).regs[6] % prg_count) as u16);
        nes_load_prgrom_8k(nes, 2_u8, ((*m).regs[7] % prg_count) as u16);
    } else {
        nes_load_prgrom_8k(nes, 0_u8, ((*m).regs[6] % prg_count) as u16);
        nes_load_prgrom_8k(nes, 1_u8, ((*m).regs[7] % prg_count) as u16);
        nes_load_prgrom_8k(nes, 2_u8, ((*m).regs[15] % prg_count) as u16);
    }
    nes_load_prgrom_8k(nes, 3_u8, u16::from(prg_count).wrapping_sub(1));
    if (*nes).nes_rom.chr_rom_size == 0 {
        return;
    }
    let chr_count: u8 = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    let inv: u8 = (if (*m).cmd as u32 & 0x80_u32 != 0 {
        4_u32
    } else {
        0_u32
    }) as u8;
    nes_load_chrrom_1k(nes, (inv as u32) as u8, ((*m).regs[0] % chr_count) as u16);
    nes_load_chrrom_1k(
        nes,
        (2_u32 ^ inv as u32) as u8,
        ((*m).regs[1] % chr_count) as u16,
    );
    nes_load_chrrom_1k(
        nes,
        (4_u32 ^ inv as u32) as u8,
        ((*m).regs[2] % chr_count) as u16,
    );
    nes_load_chrrom_1k(
        nes,
        (5_u32 ^ inv as u32) as u8,
        ((*m).regs[3] % chr_count) as u16,
    );
    nes_load_chrrom_1k(
        nes,
        (6_u32 ^ inv as u32) as u8,
        ((*m).regs[4] % chr_count) as u16,
    );
    nes_load_chrrom_1k(
        nes,
        (7_u32 ^ inv as u32) as u8,
        ((*m).regs[5] % chr_count) as u16,
    );
    if (*m).cmd as u32 & 0x20_u32 != 0 {
        nes_load_chrrom_1k(
            nes,
            (1_u32 ^ inv as u32) as u8,
            ((*m).regs[8] % chr_count) as u16,
        );
        nes_load_chrrom_1k(
            nes,
            (3_u32 ^ inv as u32) as u8,
            ((*m).regs[9] % chr_count) as u16,
        );
    } else {
        nes_load_chrrom_1k(
            nes,
            (1_u32 ^ inv as u32) as u8,
            ((*m).regs[0_usize] as u32)
                .wrapping_add(1_u32)
                .wrapping_rem(chr_count as u32) as u8 as u16,
        );
        nes_load_chrrom_1k(
            nes,
            (3_u32 ^ inv as u32) as u8,
            ((*m).regs[1_usize] as u32)
                .wrapping_add(1_u32)
                .wrapping_rem(chr_count as u32) as u8 as u16,
        );
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper64_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper64_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper64_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper64_t>() as usize,
    );
    nes_memset(
        &raw mut (*m).regs as *mut u8 as *mut (),
        0xff_i32,
        ::core::mem::size_of::<[u8; 16]>() as usize,
    );
    mapper64_update_banks(nes);
    if (*nes).nes_rom.mirroring_type != 0 {
        nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
    } else {
        nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
    };
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper64_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper64_t;
    match address as u32 & 0xf001_u32 {
        32768 => {
            (*m).cmd = data;
        }
        32769 => {
            let reg: u8 = ((*m).cmd as u32 & 0xf_u32) as u8;
            (*m).regs[reg as usize] = data;
            mapper64_update_banks(nes);
        }
        40960 => {
            nes_ppu_screen_mirrors(
                nes,
                if data & 1 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                },
            );
        }
        49152 => {
            (*m).irq_latch = data;
        }
        49153 => {
            if (*m).irq_mode != 0 && data & 1 == 0 {
                (*m).force_clock = 1_u8;
            }
            (*m).irq_mode = (data as u32 & 0x1_u32) as u8;
            (*m).need_reload = 1_u8;
        }
        57344 => {
            (*m).irq_enable = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        57345 => {
            (*m).irq_enable = 1_u8;
        }
        _ => {}
    };
}
unsafe fn mapper64_clock_irq(mut nes: *mut nes, mut delay: u8) {
    let mut m: *mut nes_mapper64_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper64_t;
    if (*m).need_reload != 0 {
        (*m).irq_counter = (if (*m).irq_latch as u32 <= 1_u32 {
            ((*m).irq_latch as u32).wrapping_add(1_u32)
        } else {
            ((*m).irq_latch as u32).wrapping_add(2_u32)
        }) as u8;
        (*m).need_reload = 0_u8;
    } else if (*m).irq_counter as u32 == 0_u32 {
        (*m).irq_counter = ((*m).irq_latch as u32).wrapping_add(1_u32) as u8;
    }
    (*m).irq_counter = (*m).irq_counter.wrapping_sub(1);
    if (*m).irq_counter == 0 && (*m).irq_enable != 0 {
        (*m).irq_delay = delay;
    }
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut nes_mapper64_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper64_t;
    if (*m).irq_delay as u32 != 0_u32 {
        (*m).irq_delay = (*m).irq_delay.wrapping_sub(1);
        if (*m).irq_delay as u32 == 0_u32 {
            nes_cpu_irq(nes);
        }
    }
    if (*m).irq_mode != 0 || (*m).force_clock != 0 {
        (*m).irq_cycle_accum = (*m).irq_cycle_accum.wrapping_add(cycles);
        while (*m).irq_cycle_accum as u32 >= 4_u32 {
            (*m).irq_cycle_accum = ((*m).irq_cycle_accum as u32).wrapping_sub(4_u32) as u16;
            mapper64_clock_irq(nes, 1_u8);
            (*m).force_clock = 0_u8;
        }
    }
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut nes_mapper64_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper64_t;
    if (*m).irq_delay as u32 != 0_u32 {
        (*m).irq_delay = (*m).irq_delay.wrapping_sub(1);
        if (*m).irq_delay as u32 == 0_u32 {
            nes_cpu_irq(nes);
        }
    }
    if (*m).irq_mode != 0 {
        return;
    }
    mapper64_clock_irq(nes, 2_u8);
}
pub unsafe fn nes_mapper64_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    NES_OK
}
