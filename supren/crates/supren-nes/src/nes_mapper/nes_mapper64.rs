/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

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
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper64_update_banks(nes: &mut nes) {
    unsafe {
        let prg_count: u8 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
        if nes.nes_mapper.state.mapper64_ref().cmd as u32 & 0x40_u32 != 0 {
            nes_load_prgrom_8k(
                0_u8,
                (nes.nes_mapper.state.mapper64_ref().regs[15] % prg_count) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                (nes.nes_mapper.state.mapper64_ref().regs[6] % prg_count) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                (nes.nes_mapper.state.mapper64_ref().regs[7] % prg_count) as u16,
                nes,
            );
        } else {
            nes_load_prgrom_8k(
                0_u8,
                (nes.nes_mapper.state.mapper64_ref().regs[6] % prg_count) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                (nes.nes_mapper.state.mapper64_ref().regs[7] % prg_count) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                (nes.nes_mapper.state.mapper64_ref().regs[15] % prg_count) as u16,
                nes,
            );
        }
        nes_load_prgrom_8k(3_u8, u16::from(prg_count).wrapping_sub(1), nes);
        if nes.nes_rom.chr_rom_size == 0 {
            return;
        }
        let chr_count: u8 = (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
        let inv: u8 = (if nes.nes_mapper.state.mapper64_ref().cmd as u32 & 0x80_u32 != 0 {
            4_u32
        } else {
            0_u32
        }) as u8;
        nes_load_chrrom_1k(
            (inv as u32) as u8,
            (nes.nes_mapper.state.mapper64_ref().regs[0] % chr_count) as u16,
            nes,
        );
        nes_load_chrrom_1k(
            (2_u32 ^ inv as u32) as u8,
            (nes.nes_mapper.state.mapper64_ref().regs[1] % chr_count) as u16,
            nes,
        );
        nes_load_chrrom_1k(
            (4_u32 ^ inv as u32) as u8,
            (nes.nes_mapper.state.mapper64_ref().regs[2] % chr_count) as u16,
            nes,
        );
        nes_load_chrrom_1k(
            (5_u32 ^ inv as u32) as u8,
            (nes.nes_mapper.state.mapper64_ref().regs[3] % chr_count) as u16,
            nes,
        );
        nes_load_chrrom_1k(
            (6_u32 ^ inv as u32) as u8,
            (nes.nes_mapper.state.mapper64_ref().regs[4] % chr_count) as u16,
            nes,
        );
        nes_load_chrrom_1k(
            (7_u32 ^ inv as u32) as u8,
            (nes.nes_mapper.state.mapper64_ref().regs[5] % chr_count) as u16,
            nes,
        );
        if nes.nes_mapper.state.mapper64_ref().cmd as u32 & 0x20_u32 != 0 {
            nes_load_chrrom_1k(
                (1_u32 ^ inv as u32) as u8,
                (nes.nes_mapper.state.mapper64_ref().regs[8] % chr_count) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                (3_u32 ^ inv as u32) as u8,
                (nes.nes_mapper.state.mapper64_ref().regs[9] % chr_count) as u16,
                nes,
            );
        } else {
            nes_load_chrrom_1k(
                (1_u32 ^ inv as u32) as u8,
                (nes.nes_mapper.state.mapper64_ref().regs[0_usize] as u32)
                    .wrapping_add(1_u32)
                    .wrapping_rem(chr_count as u32) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                (3_u32 ^ inv as u32) as u8,
                (nes.nes_mapper.state.mapper64_ref().regs[1_usize] as u32)
                    .wrapping_add(1_u32)
                    .wrapping_rem(chr_count as u32) as u8 as u16,
                nes,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper64() = nes_mapper64_t {
            cmd: 0,
            regs: [0xff; 16],
            irq_mode: 0,
            irq_enable: 0,
            irq_counter: 0,
            irq_latch: 0,
            need_reload: 0,
            irq_delay: 0,
            force_clock: 0,
            irq_cycle_accum: 0,
        };
        mapper64_update_banks(nes);
        nes_ppu_screen_mirrors(
            nes,
            if nes.nes_rom.mirroring_type != 0 {
                NES_MIRROR_VERTICAL
            } else {
                NES_MIRROR_HORIZONTAL
            },
        );
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xf001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper64().cmd = data;
            }
            32769 => {
                let reg: u8 = (nes.nes_mapper.state.mapper64_ref().cmd as u32 & 0xf_u32) as u8;
                nes.nes_mapper.state.mapper64().regs[reg as usize] = data;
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
                nes.nes_mapper.state.mapper64().irq_latch = data;
            }
            49153 => {
                if nes.nes_mapper.state.mapper64_ref().irq_mode != 0 && data & 1 == 0 {
                    nes.nes_mapper.state.mapper64().force_clock = 1_u8;
                }
                nes.nes_mapper.state.mapper64().irq_mode = (data as u32 & 0x1_u32) as u8;
                nes.nes_mapper.state.mapper64().need_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper64().irq_enable = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper64().irq_enable = 1_u8;
            }
            _ => {}
        };
    }
}
unsafe fn mapper64_clock_irq(nes: &mut nes, delay: u8) {
    unsafe {
        if nes.nes_mapper.state.mapper64_ref().need_reload != 0 {
            nes.nes_mapper.state.mapper64().irq_counter =
                (if nes.nes_mapper.state.mapper64().irq_latch as u32 <= 1_u32 {
                    (nes.nes_mapper.state.mapper64().irq_latch as u32).wrapping_add(1_u32)
                } else {
                    (nes.nes_mapper.state.mapper64().irq_latch as u32).wrapping_add(2_u32)
                }) as u8;
            nes.nes_mapper.state.mapper64().need_reload = 0_u8;
        } else if nes.nes_mapper.state.mapper64_ref().irq_counter as u32 == 0_u32 {
            nes.nes_mapper.state.mapper64().irq_counter =
                (nes.nes_mapper.state.mapper64().irq_latch as u32).wrapping_add(1_u32) as u8;
        }
        nes.nes_mapper.state.mapper64().irq_counter =
            nes.nes_mapper.state.mapper64().irq_counter.wrapping_sub(1);
        if nes.nes_mapper.state.mapper64_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper64_ref().irq_enable != 0
        {
            nes.nes_mapper.state.mapper64().irq_delay = delay;
        }
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper64_ref().irq_delay as u32 != 0_u32 {
            nes.nes_mapper.state.mapper64().irq_delay =
                nes.nes_mapper.state.mapper64().irq_delay.wrapping_sub(1);
            if nes.nes_mapper.state.mapper64_ref().irq_delay as u32 == 0_u32 {
                nes_cpu_irq(nes);
            }
        }
        if nes.nes_mapper.state.mapper64_ref().irq_mode != 0
            || nes.nes_mapper.state.mapper64_ref().force_clock != 0
        {
            nes.nes_mapper.state.mapper64().irq_cycle_accum = nes
                .nes_mapper
                .state
                .mapper64()
                .irq_cycle_accum
                .wrapping_add(cycles);
            while nes.nes_mapper.state.mapper64_ref().irq_cycle_accum as u32 >= 4_u32 {
                nes.nes_mapper.state.mapper64().irq_cycle_accum =
                    (nes.nes_mapper.state.mapper64().irq_cycle_accum as u32).wrapping_sub(4_u32)
                        as u16;
                mapper64_clock_irq(nes, 1_u8);
                nes.nes_mapper.state.mapper64().force_clock = 0_u8;
            }
        }
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper64_ref().irq_delay as u32 != 0_u32 {
            nes.nes_mapper.state.mapper64().irq_delay =
                nes.nes_mapper.state.mapper64().irq_delay.wrapping_sub(1);
            if nes.nes_mapper.state.mapper64_ref().irq_delay as u32 == 0_u32 {
                nes_cpu_irq(nes);
            }
        }
        if nes.nes_mapper.state.mapper64_ref().irq_mode != 0 {
            return;
        }
        mapper64_clock_irq(nes, 2_u8);
    }
}
pub unsafe fn nes_mapper64_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M64Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M64Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M64Hsync);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M64CpuClock);
    NES_OK
}
