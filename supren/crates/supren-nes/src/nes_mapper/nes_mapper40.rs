/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper40_t {
    pub prg_bank: u8,
    pub prg_bank_count: u8,
    pub irq_enable: u8,
    pub irq_counter: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper40_update_banks(nes: &mut nes) {
    unsafe {
        let state = *nes.nes_mapper.state.mapper40_ref();
        let last: u8 = (state.prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        let slast: u8 = (state.prg_bank_count as u32).wrapping_sub(2_u32) as u8;
        nes_load_prgrom_8k(0_u8, (state.prg_bank % state.prg_bank_count) as u16, nes);
        nes_load_prgrom_8k(
            1_u8,
            (state.prg_bank as u32)
                .wrapping_add(1_u32)
                .wrapping_rem(state.prg_bank_count as u32) as u8 as u16,
            nes,
        );
        nes_load_prgrom_8k(2_u8, slast as u16, nes);
        nes_load_prgrom_8k(3_u8, last as u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper40() = mapper40_t {
            prg_bank: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            irq_enable: 0,
            irq_counter: 0,
        };
        mapper40_update_banks(nes);
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe000_u32 {
            32768 => {
                nes.nes_mapper.state.mapper40().irq_enable = 0_u8;
                nes.nes_mapper.state.mapper40().irq_counter = 0_u16;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            40960 => {
                nes.nes_mapper.state.mapper40().irq_enable = 1_u8;
                nes.nes_mapper.state.mapper40().irq_counter = 0_u16;
            }
            49152 => {
                nes.nes_mapper.state.mapper40().prg_bank = (data as u32 & 0x7_u32) as u8;
                mapper40_update_banks(nes);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper40_ref().irq_enable == 0 {
            return;
        }
        nes.nes_mapper.state.mapper40().irq_counter = nes
            .nes_mapper
            .state
            .mapper40()
            .irq_counter
            .wrapping_add(cycles);
        if nes.nes_mapper.state.mapper40_ref().irq_counter as u32 >= 4096_u32 {
            nes.nes_mapper.state.mapper40().irq_counter =
                (nes.nes_mapper.state.mapper40().irq_counter as u32).wrapping_sub(4096_u32) as u16;
            nes_cpu_irq(nes);
        }
    }
}
pub unsafe fn nes_mapper40_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M40Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M40Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M40CpuClock);
    NES_OK
}
