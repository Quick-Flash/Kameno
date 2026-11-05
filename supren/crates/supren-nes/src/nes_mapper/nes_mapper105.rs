/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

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
pub struct Mapper105 {
    pub shift: u8,
    pub shift_count: u8,
    pub regs: [u8; 4],
    pub irq_counter: u32,
    pub irq_enabled: u8,
    pub init_state: u8,
    pub prg16_count: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER105_IRQ_PERIOD: u32 = 0x20000000_u32;
impl Mapper105 {
    fn update_banks(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        if m.init_state == 0 && m.regs[1] & 0x10 == 0 {
            m.init_state = 1_u8;
        } else if m.init_state == 1 && m.regs[1] & 0x10 != 0 {
            m.init_state = 2_u8;
        }
        if self.regs[1_usize] & 0x10 != 0 {
            let m = &mut *self;
            m.irq_enabled = 0_u8;
            m.irq_counter = 0_u32;
            v.cpu.irq_pending = 0_u8;
        } else {
            self.irq_enabled = 1_u8;
        }
        if self.init_state < 2 {
            v.load_prgrom_32k(0_u8, 0_u16);
        } else if self.regs[1_usize] & 0x8 != 0 {
            let m = &*self;
            let prg_reg: u8 = m.regs[3_usize] & 0x7 | 0x8;
            let prg_mode = (m.regs[0] >> 2) & 0x3;
            match prg_mode {
                0 | 1 => {
                    v.load_prgrom_32k(0_u8, u16::from((prg_reg & 0xe) >> 1));
                }
                2 => {
                    v.load_prgrom_16k(0_u8, 0x8 % self.prg16_count);
                    v.load_prgrom_16k(1, u16::from(prg_reg) % self.prg16_count);
                }
                _ => {
                    v.load_prgrom_16k(0, u16::from(prg_reg) % self.prg16_count);
                    v.load_prgrom_16k(1_u8, self.prg16_count.wrapping_sub(1));
                }
            }
        } else {
            v.load_prgrom_32k(0_u8, u16::from((self.regs[1_usize] & 0x6) >> 1));
        }
        if v.rom.four_screen == 0 {
            match self.regs[0_usize] & 0x3 {
                0 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
                }
                1 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
                }
                2 => {
                    v.screen_mirrors(NES_MIRROR_VERTICAL);
                }
                _ => {
                    v.screen_mirrors(NES_MIRROR_HORIZONTAL);
                }
            }
        }
        v.load_chrrom_8k(0_u8, 0_u16);
    }
}
impl MapperHooks for Mapper105 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper105 {
            shift: 0,
            shift_count: 0,
            regs: [0xc, 0x10, 0, 0],
            irq_counter: 0,
            irq_enabled: 0,
            init_state: 0,
            prg16_count: v.rom.prg_rom_size.max(1),
        };
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if data & 0x80 != 0 {
            let m = &mut *self;
            m.shift = 0_u8;
            m.shift_count = 0_u8;
            m.regs[0_usize] |= 0xc;
            self.update_banks(v);
            return;
        }
        let m = &mut *self;
        m.shift = (m.shift >> 1) | ((data & 1) << 4);
        m.shift_count = m.shift_count.wrapping_add(1);
        if self.shift_count == 5 {
            let reg = ((address >> 13) & 0x3) as u8;
            let m = &mut *self;
            m.regs[reg as usize] = m.shift & 0x1f;
            m.shift = 0_u8;
            m.shift_count = 0_u8;
            self.update_banks(v);
        }
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enabled == 0 {
            return;
        }
        self.irq_counter = self.irq_counter.wrapping_add(cycles as u32);
        if self.irq_counter >= MAPPER105_IRQ_PERIOD {
            self.irq_enabled = 0_u8;
            v.irq();
        }
    }
}
pub fn nes_mapper105_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = Some(crate::hooks::DeinitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
