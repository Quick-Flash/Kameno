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
pub struct Mapper26 {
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
impl Mapper26 {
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
impl MapperHooks for Mapper26 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper26 {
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
        let prg_banks = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_8k(2_u8, 0_u16);
        v.load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1));
        if v.rom.chr_rom_size != 0 {
            for i in 0..8_u8 {
                v.load_chrrom_1k(i, 0_u16);
            }
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        v.expansion_write(address, data);
        let addr = vrc6b_normalize(address);
        let m = &mut *self;
        match addr & 0xf000 {
            32768 => {
                m.prg16 = data & 0x0f;
                v.load_prgrom_16k(0_u8, m.prg16 as u16);
            }
            45056 => {
                if addr & 0x3 == 3 {
                    m.mirror = (data >> 2) & 0x3;
                    if v.rom.four_screen == 0 {
                        let mirror_type = VRC6B_MIRROR_TABLE[m.mirror as usize];
                        v.screen_mirrors(mirror_type);
                    }
                }
            }
            49152 => {
                if addr & 0x3 == 0 {
                    m.prg8 = data & 0x1f;
                    v.load_prgrom_8k(2_u8, m.prg8 as u16);
                }
            }
            53248 | 57344 => {
                if v.rom.chr_rom_size != 0 {
                    let idx = usize::from(((addr >> 12).wrapping_sub(0xd) * 4) | (addr & 3));
                    m.chr[idx] = data;
                    let chr_banks = v.rom.chr_rom_size.wrapping_mul(8);
                    v.load_chrrom_1k(idx as u8, u16::from(m.chr[idx]) % chr_banks);
                }
            }
            61440 => match addr & 0x3 {
                0 => {
                    m.irq_latch = data;
                    v.cpu.irq_pending = 0_u8;
                }
                1 => {
                    m.irq_cycle_accum = 0_u16;
                    m.irq_cycle_mode = data & 0x4;
                    m.irq_enable = data & 0x2;
                    m.irq_enable_ack = data & 1;
                    if data & 0x2 != 0 {
                        m.irq_counter = m.irq_latch;
                    }
                    v.cpu.irq_pending = 0_u8;
                }
                2 => {
                    v.cpu.irq_pending = 0_u8;
                    m.irq_enable = m.irq_enable_ack;
                }
                _ => {}
            },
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
static VRC6B_MIRROR_TABLE: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
#[inline]
fn vrc6b_normalize(addr: u16) -> u16 {
    (addr & 0xfffc) | ((addr & 1) << 1) | ((addr >> 1) & 1)
}
pub fn nes_mapper26_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    nes.mapper.mapper_audio = NES_APU_EXP_VRC6 as u8;
    NES_OK
}
