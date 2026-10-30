/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::nes_apu_expansion_write;

use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k, nes_load_prgrom_16k};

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
pub struct mapper26_register_t {
    pub prg16: u8,
    pub prg8: u8,
    pub chr: [u8; 8],
    pub mirror: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_enable: u8,
    pub irq_enable_ack: u8,
    pub irq_cycle_mode: u8,
    pub irq_cycle_accum: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_VRC6: i32 = 1_i32;
pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper26() = mapper26_register_t {
            prg16: 0,
            prg8: 0,
            chr: [0; 8],
            mirror: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_enable: 0,
            irq_enable_ack: 0,
            irq_cycle_mode: 0,
            irq_cycle_accum: 0,
        };
        let prg_banks = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_8k(2_u8, 0_u16, nes);
        nes_load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1), nes);
        if nes.nes_rom.chr_rom_size != 0 {
            for i in 0..8_u8 {
                nes_load_chrrom_1k(i, 0_u16, nes);
            }
        }
    }
}
static mut vrc6b_mirror_table: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
#[inline]
unsafe fn vrc6b_normalize(addr: u16) -> u16 {
    (addr & 0xfffc) | ((addr & 1) << 1) | ((addr >> 1) & 1)
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        nes_apu_expansion_write(nes, address, data);
        let addr = vrc6b_normalize(address);
        match addr & 0xf000 {
            32768 => {
                nes.nes_mapper.state.mapper26().prg16 = data & 0x0f;
                nes_load_prgrom_16k(0_u8, nes.nes_mapper.state.mapper26_ref().prg16 as u16, nes);
            }
            45056 => {
                if addr & 0x3 == 3 {
                    nes.nes_mapper.state.mapper26().mirror = (data >> 2) & 0x3;
                    if nes.nes_rom.four_screen == 0 {
                        let mirror_type =
                            vrc6b_mirror_table[nes.nes_mapper.state.mapper26_ref().mirror as usize];
                        nes_ppu_screen_mirrors(nes, mirror_type);
                    }
                }
            }
            49152 => {
                if addr & 0x3 == 0 {
                    nes.nes_mapper.state.mapper26().prg8 = data & 0x1f;
                    nes_load_prgrom_8k(2_u8, nes.nes_mapper.state.mapper26_ref().prg8 as u16, nes);
                }
            }
            53248 | 57344 => {
                if nes.nes_rom.chr_rom_size != 0 {
                    let idx = usize::from(((addr >> 12).wrapping_sub(0xd) * 4) | (addr & 3));
                    nes.nes_mapper.state.mapper26().chr[idx] = data;
                    let chr_banks = nes.nes_rom.chr_rom_size.wrapping_mul(8);
                    nes_load_chrrom_1k(
                        idx as u8,
                        u16::from(nes.nes_mapper.state.mapper26_ref().chr[idx]) % chr_banks,
                        nes,
                    );
                }
            }
            61440 => match addr & 0x3 {
                0 => {
                    nes.nes_mapper.state.mapper26().irq_latch = data;
                    nes.nes_cpu.irq_pending = 0_u8;
                }
                1 => {
                    nes.nes_mapper.state.mapper26().irq_cycle_accum = 0_u16;
                    nes.nes_mapper.state.mapper26().irq_cycle_mode = data & 0x4;
                    nes.nes_mapper.state.mapper26().irq_enable = data & 0x2;
                    nes.nes_mapper.state.mapper26().irq_enable_ack = data & 1;
                    if data & 0x2 != 0 {
                        nes.nes_mapper.state.mapper26().irq_counter =
                            nes.nes_mapper.state.mapper26().irq_latch;
                    }
                    nes.nes_cpu.irq_pending = 0_u8;
                }
                2 => {
                    nes.nes_cpu.irq_pending = 0_u8;
                    nes.nes_mapper.state.mapper26().irq_enable =
                        nes.nes_mapper.state.mapper26().irq_enable_ack;
                }
                _ => {}
            },
            _ => {}
        };
    }
}
unsafe fn mapper26_irq_tick(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper26_ref().irq_counter == 0xff {
            nes.nes_mapper.state.mapper26().irq_counter = nes.nes_mapper.state.mapper26().irq_latch;
            nes_cpu_irq(nes);
        } else {
            nes.nes_mapper.state.mapper26().irq_counter =
                nes.nes_mapper.state.mapper26().irq_counter.wrapping_add(1);
        };
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, mut cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper26_ref().irq_enable == 0 {
            return;
        }
        if nes.nes_mapper.state.mapper26_ref().irq_cycle_mode != 0 {
            loop {
                let fresh0 = cycles;
                cycles = cycles.wrapping_sub(1);
                if !(fresh0 != 0) {
                    break;
                }
                mapper26_irq_tick(nes);
            }
            return;
        }
        nes.nes_mapper.state.mapper26().irq_cycle_accum = nes
            .nes_mapper
            .state
            .mapper26()
            .irq_cycle_accum
            .wrapping_add(cycles.wrapping_mul(3));
        while nes.nes_mapper.state.mapper26_ref().irq_cycle_accum >= 341 {
            nes.nes_mapper.state.mapper26().irq_cycle_accum -= 341;
            mapper26_irq_tick(nes);
        }
    }
}
pub unsafe fn nes_mapper26_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M26Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M26Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M26CpuClock);
    nes.nes_mapper.mapper_audio = NES_APU_EXP_VRC6 as u8;
    NES_OK
}
