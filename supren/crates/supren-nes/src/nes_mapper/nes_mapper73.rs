/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper73 {
    pub irq_latch: u16,
    pub irq_counter: u16,
    pub irq_enable: u8,
    pub irq_enable_after_ack: u8,
    pub irq_mode: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper73 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper73 {
            irq_latch: 0,
            irq_counter: 0,
            irq_enable: 0,
            irq_enable_after_ack: 0,
            irq_mode: 0,
        };
        v.load_prgrom_16k(0, 0);
        v.load_prgrom_16k(1, v.rom.prg_rom_size.wrapping_sub(1));
        v.load_chrrom_8k(0, 0);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf000 {
            32768 => {
                let m = &mut *self;
                m.irq_latch = m.irq_latch & 0xfff0 | u16::from(data & 0xf);
            }
            36864 => {
                let m = &mut *self;
                m.irq_latch = m.irq_latch & 0xff0f | ((u16::from(data) & 0xf) << 4);
            }
            40960 => {
                let m = &mut *self;
                m.irq_latch = m.irq_latch & 0xf0ff | ((u16::from(data) & 0xf) << 8);
            }
            45056 => {
                let m = &mut *self;
                m.irq_latch = m.irq_latch & 0xfff | ((u16::from(data) & 0xf) << 12);
            }
            49152 => {
                let m = &mut *self;
                m.irq_enable_after_ack = data & 0x1;
                m.irq_mode = (data >> 2) & 1;
                if data & 0x2 != 0 {
                    let m = &mut *self;
                    m.irq_enable = 1_u8;
                    m.irq_counter = m.irq_latch;
                } else {
                    self.irq_enable = 0_u8;
                }
            }
            53248 => {
                let m = &mut *self;
                m.irq_enable = m.irq_enable_after_ack;
                v.cpu.irq_pending = 0_u8;
                if self.irq_enable_after_ack != 0 {
                    let m = &mut *self;
                    m.irq_counter = m.irq_latch;
                }
            }
            61440 => {
                v.load_prgrom_16k(0_u8, u16::from(data & 0xf));
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        if self.irq_mode == 0 {
            let lo: u8 = self.irq_counter as u8;
            if u16::from(lo) <= cycles {
                let m = &mut *self;
                m.irq_counter = m.irq_latch;
                m.irq_enable = m.irq_enable_after_ack;
                v.irq();
            } else {
                let m = &mut *self;
                m.irq_counter = (m.irq_counter & 0xff00) | u16::from(lo.wrapping_sub(cycles as u8));
            }
        } else if self.irq_counter <= cycles {
            let m = &mut *self;
            m.irq_counter = m.irq_latch;
            m.irq_enable = m.irq_enable_after_ack;
            v.irq();
        } else {
            self.irq_counter = self.irq_counter.wrapping_sub(cycles);
        };
    }
}
pub fn nes_mapper73_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
