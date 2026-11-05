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
pub struct Mapper64 {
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
impl Mapper64 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let prg_count: u8 = v.rom.prg_rom_size.wrapping_mul(2) as u8;
        if self.cmd & 0x40 != 0 {
            v.load_prgrom_8k(0_u8, (self.regs[15] % prg_count) as u16);
            v.load_prgrom_8k(1_u8, (self.regs[6] % prg_count) as u16);
            v.load_prgrom_8k(2_u8, (self.regs[7] % prg_count) as u16);
        } else {
            v.load_prgrom_8k(0_u8, (self.regs[6] % prg_count) as u16);
            v.load_prgrom_8k(1_u8, (self.regs[7] % prg_count) as u16);
            v.load_prgrom_8k(2_u8, (self.regs[15] % prg_count) as u16);
        }
        v.load_prgrom_8k(3_u8, u16::from(prg_count).wrapping_sub(1));
        if v.rom.chr_rom_size == 0 {
            return;
        }
        let chr_count: u8 = v.rom.chr_rom_size.wrapping_mul(8) as u8;
        let inv: u8 = (if self.cmd & 0x80 != 0 { 4_u32 } else { 0_u32 }) as u8;
        v.load_chrrom_1k(inv, (self.regs[0] % chr_count) as u16);
        v.load_chrrom_1k(2 ^ inv, (self.regs[1] % chr_count) as u16);
        v.load_chrrom_1k(4 ^ inv, (self.regs[2] % chr_count) as u16);
        v.load_chrrom_1k(5 ^ inv, (self.regs[3] % chr_count) as u16);
        v.load_chrrom_1k(6 ^ inv, (self.regs[4] % chr_count) as u16);
        v.load_chrrom_1k(7 ^ inv, (self.regs[5] % chr_count) as u16);
        if self.cmd & 0x20 != 0 {
            v.load_chrrom_1k(1 ^ inv, (self.regs[8] % chr_count) as u16);
            v.load_chrrom_1k(3 ^ inv, (self.regs[9] % chr_count) as u16);
        } else {
            v.load_chrrom_1k(
                1 ^ inv,
                (self.regs[0_usize] as u32)
                    .wrapping_add(1_u32)
                    .wrapping_rem(chr_count as u32) as u8 as u16,
            );
            v.load_chrrom_1k(
                3 ^ inv,
                (self.regs[1_usize] as u32)
                    .wrapping_add(1_u32)
                    .wrapping_rem(chr_count as u32) as u8 as u16,
            );
        };
    }
    fn clock_irq(&mut self, _v: &mut MapperView<'_>, delay: u8) {
        if self.need_reload != 0 {
            self.irq_counter = (if self.irq_latch <= 1 {
                (self.irq_latch as u32).wrapping_add(1_u32)
            } else {
                (self.irq_latch as u32).wrapping_add(2_u32)
            }) as u8;
            self.need_reload = 0_u8;
        } else if self.irq_counter == 0 {
            let m = &mut *self;
            m.irq_counter = m.irq_latch.wrapping_add(1);
        }
        let m = &mut *self;
        m.irq_counter = m.irq_counter.wrapping_sub(1);
        let m = &*self;
        if m.irq_counter == 0 && m.irq_enable != 0 {
            self.irq_delay = delay;
        }
    }
}
impl MapperHooks for Mapper64 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper64 {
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
        self.update_banks(v);
        v.screen_mirrors(if v.rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        });
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf001 {
            32768 => {
                self.cmd = data;
            }
            32769 => {
                let m = &mut *self;
                let reg: u8 = m.cmd & 0xf;
                m.regs[reg as usize] = data;
                self.update_banks(v);
            }
            40960 => {
                v.screen_mirrors(if data & 1 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                });
            }
            49152 => {
                self.irq_latch = data;
            }
            49153 => {
                if self.irq_mode != 0 && data & 1 == 0 {
                    self.force_clock = 1_u8;
                }
                let m = &mut *self;
                m.irq_mode = data & 0x1;
                m.need_reload = 1_u8;
            }
            57344 => {
                self.irq_enable = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            57345 => {
                self.irq_enable = 1_u8;
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_delay != 0 {
            let m = &mut *self;
            m.irq_delay = m.irq_delay.wrapping_sub(1);
            if self.irq_delay == 0 {
                v.irq();
            }
        }
        let m = &*self;
        if m.irq_mode != 0 || m.force_clock != 0 {
            self.irq_cycle_accum = self.irq_cycle_accum.wrapping_add(cycles);
            while self.irq_cycle_accum >= 4 {
                let m = &mut *self;
                m.irq_cycle_accum = m.irq_cycle_accum.wrapping_sub(4);
                self.clock_irq(v, 1_u8);
                self.force_clock = 0_u8;
            }
        }
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if self.irq_delay != 0 {
            let m = &mut *self;
            m.irq_delay = m.irq_delay.wrapping_sub(1);
            if self.irq_delay == 0 {
                v.irq();
            }
        }
        if self.irq_mode != 0 {
            return;
        }
        self.clock_irq(v, 2_u8);
    }
}
pub fn nes_mapper64_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
