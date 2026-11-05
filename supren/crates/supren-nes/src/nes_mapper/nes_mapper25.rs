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
pub struct Mapper25 {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub prg_swap: u8,
    pub irq_enable: u8,
    pub irq_enable_ack: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_cycle_mode: u8,
    pub irq_cycle_accum: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
fn mapper25_decode_addr(address: u16) -> u16 {
    let mut reg = address & 0xf000;
    if address & 0x5 != 0 {
        reg |= 0x2;
    }
    if address & 0xa != 0 {
        reg |= 0x1;
    }
    reg
}
impl Mapper25 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let prg_banks = v.rom.prg_rom_size.wrapping_mul(2);
        if prg_banks == 0 {
            return;
        }
        let fixed_8k = if prg_banks > 1 {
            prg_banks.wrapping_sub(2)
        } else {
            0
        };
        if self.prg_swap & 0x2 != 0 {
            v.load_prgrom_8k(0_u8, fixed_8k);
            v.load_prgrom_8k(2_u8, u16::from(self.prg[0]) % prg_banks);
        } else {
            v.load_prgrom_8k(0_u8, u16::from(self.prg[0]) % prg_banks);
            v.load_prgrom_8k(2_u8, fixed_8k);
        }
        v.load_prgrom_8k(1_u8, u16::from(self.prg[1]) % prg_banks);
        v.load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1));
    }
    fn write_chr(&mut self, v: &mut MapperView<'_>, reg: u16, data: u8) {
        let m = &mut *self;
        if v.rom.chr_rom_size == 0 {
            return;
        }
        let nibble = reg & 1;
        let sub = (reg >> 1) & 1;
        let block = (reg >> 12).wrapping_sub(0xb);
        let idx = usize::from(block * 2 + sub);
        if nibble == 0 {
            m.chr[idx] = (m.chr[idx] & 0xf0) | (data & 0x0f);
        } else {
            m.chr[idx] = (m.chr[idx] & 0x0f) | ((data & 0x0f) << 4);
        }
        let chr_banks = v.rom.chr_rom_size.wrapping_mul(8);
        v.load_chrrom_1k(idx as u8, u16::from(self.chr[idx]) % chr_banks);
    }
    fn irq_tick(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        if m.irq_counter == 0xff {
            m.irq_counter = m.irq_latch;
            v.irq();
        } else {
            m.irq_counter = m.irq_counter.wrapping_add(1);
        };
    }
}
impl MapperHooks for Mapper25 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper25 {
            prg: [0; 2],
            chr: [0; 8],
            mirror: 0,
            prg_swap: 0,
            irq_enable: 0,
            irq_enable_ack: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_cycle_mode: 0,
            irq_cycle_accum: 0,
        };
        m.prg[0_usize] = 0_u8;
        m.prg[1_usize] = 1_u8;
        self.update_prg(v);
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        } else {
            for i in 0..8_u8 {
                v.load_chrrom_1k(i, 0_u16);
            }
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        let reg: u16 = mapper25_decode_addr(address);
        match reg & 0xf003 {
            32768..=32771 => {
                m.prg[0] = data & 0x1f;
                self.update_prg(v);
            }
            40960..=40963 => {
                m.prg[1] = data & 0x1f;
                self.update_prg(v);
            }
            36864 | 36865 => {
                m.mirror = data & 0x3;
                if data != 0xff && v.rom.four_screen == 0 {
                    let mirror_type = if v.rom.vrc4d != 0 {
                        VRC4D_MIRROR_TABLE[usize::from(m.mirror)]
                    } else {
                        VRC4_MIRROR_TABLE[usize::from(m.mirror)]
                    };
                    v.screen_mirrors(mirror_type);
                }
            }
            36866 | 36867 => {
                m.prg_swap = data & 0x2;
                self.update_prg(v);
            }
            45056 | 45057 | 45058 | 45059 | 49152 | 49153 | 49154 | 49155 | 53248 | 53249
            | 53250 | 53251 | 57344 | 57345 | 57346 | 57347 => {
                self.write_chr(v, reg, data);
            }
            61440 => {
                v.cpu.irq_pending = 0_u8;
                m.irq_latch = (m.irq_latch & 0xf0) | (data & 0x0f);
            }
            61441 => {
                v.cpu.irq_pending = 0_u8;
                m.irq_latch = (m.irq_latch & 0x0f) | ((data & 0x0f) << 4);
            }
            61442 => {
                v.cpu.irq_pending = 0_u8;
                m.irq_cycle_accum = 0_u16;
                m.irq_counter = m.irq_latch;
                m.irq_cycle_mode = data & 0x4;
                m.irq_enable = data & 0x2;
                m.irq_enable_ack = data & 1;
            }
            61443 => {
                v.cpu.irq_pending = 0_u8;
                m.irq_enable = m.irq_enable_ack;
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, mut cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        if self.irq_cycle_mode != 0 {
            loop {
                let fresh0 = cycles;
                cycles = cycles.wrapping_sub(1);
                if !(fresh0 != 0) {
                    break;
                }
                self.irq_tick(v);
            }
            return;
        }
        self.irq_cycle_accum = self.irq_cycle_accum.wrapping_add(cycles.wrapping_mul(3));
        while self.irq_cycle_accum >= 341 {
            self.irq_cycle_accum -= 341;
            self.irq_tick(v);
        }
    }
}
static VRC4_MIRROR_TABLE: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
static VRC4D_MIRROR_TABLE: [u32; 4] = [
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_VERTICAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
pub fn nes_mapper25_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
