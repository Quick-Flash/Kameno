/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper40 {
    pub prg_bank: u8,
    pub prg_bank_count: u8,
    pub irq_enable: u8,
    pub irq_counter: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper40 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let last: u8 = state.prg_bank_count.wrapping_sub(1);
        let slast: u8 = state.prg_bank_count.wrapping_sub(2);
        v.load_prgrom_8k(0_u8, (state.prg_bank % state.prg_bank_count) as u16);
        v.load_prgrom_8k(
            1_u8,
            (state.prg_bank as u32)
                .wrapping_add(1_u32)
                .wrapping_rem(state.prg_bank_count as u32) as u8 as u16,
        );
        v.load_prgrom_8k(2_u8, slast as u16);
        v.load_prgrom_8k(3_u8, last as u16);
    }
}
impl MapperHooks for Mapper40 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper40 {
            prg_bank: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            irq_enable: 0,
            irq_counter: 0,
        };
        self.update_banks(v);
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xe000 {
            32768 => {
                let m = &mut *self;
                m.irq_enable = 0_u8;
                m.irq_counter = 0_u16;
                v.cpu.irq_pending = 0_u8;
            }
            40960 => {
                let m = &mut *self;
                m.irq_enable = 1_u8;
                m.irq_counter = 0_u16;
            }
            49152 => {
                self.prg_bank = data & 0x7;
                self.update_banks(v);
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        self.irq_counter = self.irq_counter.wrapping_add(cycles);
        if self.irq_counter >= 4096 {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_sub(4096);
            v.irq();
        }
    }
}
pub fn nes_mapper40_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
