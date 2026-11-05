/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper42 {
    pub chr_bank: u8,
    pub prg_bank: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub irq_enable: u8,
    pub irq_counter: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper42 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let last: u8 = state.prg_bank_count.wrapping_sub(1);
        let slast: u8 = (if state.prg_bank_count >= 2 {
            (state.prg_bank_count as u32).wrapping_sub(2_u32)
        } else {
            0_u32
        }) as u8;
        v.load_prgrom_8k(0_u8, (state.prg_bank % state.prg_bank_count) as u16);
        v.load_prgrom_8k(1_u8, u16::from(last.wrapping_sub(3)));
        v.load_prgrom_8k(2_u8, slast as u16);
        v.load_prgrom_8k(3_u8, last as u16);
        if state.chr_bank_count > 0 {
            let mut chr8: u8 = state.chr_bank_count / 8;
            if chr8 == 0 {
                chr8 = 1_u8;
            }
            v.load_chrrom_8k(0_u8, (state.chr_bank % chr8) as u16);
        }
    }
}
impl MapperHooks for Mapper42 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper42 {
            chr_bank: 0,
            prg_bank: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
            irq_enable: 0,
            irq_counter: 0,
        };
        if self.chr_bank_count == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address >= 0xe000 {
            let m = &mut *self;
            m.chr_bank = data & 0xf;
            m.prg_bank = (data >> 4) & 0xf;
            self.update_banks(v);
        } else if address >= 0x8000 && address & 0x2000 != 0 {
            if data & 1 != 0 {
                let m = &mut *self;
                m.irq_enable = 1_u8;
                m.irq_counter = 0_u16;
            } else {
                self.irq_enable = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
        }
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        self.irq_counter = self.irq_counter.wrapping_add(cycles);
        if self.irq_counter >= 0x8000 {
            let m = &mut *self;
            m.irq_counter &= 0x7fff;
            v.irq();
        }
    }
}
pub fn nes_mapper42_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
