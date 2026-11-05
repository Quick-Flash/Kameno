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
pub struct Mapper69 {
    pub reg_select: u8,
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub prg6_bank: u8,
    pub prg6_ram_en: u8,
    pub irq_timer_en: u8,
    pub irq_counter_en: u8,
    pub irq_counter: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_S5B: i32 = 2_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper69 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let prg_banks: u16 = u16::from(v.rom.prg_rom_size).wrapping_mul(2);
        v.load_prgrom_8k(0_u8, u16::from(self.prg[0]) % prg_banks);
        v.load_prgrom_8k(1_u8, u16::from(self.prg[1]) % prg_banks);
        v.load_prgrom_8k(2_u8, u16::from(self.prg[2]) % prg_banks);
        v.load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1));
    }
    fn update_chr(&self, v: &mut MapperView<'_>) {
        if v.rom.chr_rom_size == 0 {
            return;
        }
        let chr_banks: u16 = u16::from(v.rom.chr_rom_size).wrapping_mul(8);
        let mut i: u8 = 0;
        while i < 8 {
            v.load_chrrom_1k(i, u16::from(self.chr[i as usize]) % chr_banks);
            i += 1;
        }
    }
}
impl MapperHooks for Mapper69 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper69 {
            reg_select: 0,
            prg: [0, 1, 2],
            chr: [0, 1, 2, 3, 4, 5, 6, 7],
            prg6_bank: 0,
            prg6_ram_en: 0,
            irq_timer_en: 0,
            irq_counter_en: 0,
            irq_counter: 0,
        };
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0, 0);
        }
        self.update_prg(v);
        self.update_chr(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        v.expansion_write(address, data);
        if address < 0xa000 {
            self.reg_select = data & 0xf;
            return;
        }
        if address >= 0xc000 {
            return;
        }
        match self.reg_select {
            0..=7 => {
                let m = &mut *self;
                m.chr[m.reg_select as usize] = data;
                self.update_chr(v);
            }
            8 => {
                let m = &mut *self;
                m.prg6_bank = data & 0x3f;
                m.prg6_ram_en = (data >> 6) & 1;
            }
            9 => {
                self.prg[0] = data & 0x3f;
                self.update_prg(v);
            }
            10 => {
                self.prg[1] = data & 0x3f;
                self.update_prg(v);
            }
            11 => {
                self.prg[2] = data & 0x3f;
                self.update_prg(v);
            }
            12 => match data & 0x3 {
                0 => {
                    v.screen_mirrors(NES_MIRROR_VERTICAL);
                }
                1 => {
                    v.screen_mirrors(NES_MIRROR_HORIZONTAL);
                }
                2 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
                }
                3 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
                }
                _ => {}
            },
            13 => {
                let m = &mut *self;
                m.irq_timer_en = (data >> 7) & 1;
                m.irq_counter_en = data & 1;
                v.cpu.irq_pending = 0_u8;
            }
            14 => {
                let m = &mut *self;
                m.irq_counter = (m.irq_counter & 0xff00) | u16::from(data);
            }
            15 => {
                let m = &mut *self;
                m.irq_counter = (m.irq_counter & 0x00ff) | (u16::from(data) << 8);
            }
            _ => {}
        };
    }

    fn read_sram(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        if self.prg6_ram_en != 0 {
            return v.host.ram_read(address & 0x1fff);
        }
        let prg_8k_count = u32::from(v.rom.prg_rom_size).wrapping_mul(2);
        if prg_8k_count != 0 {
            let bank = u32::from(self.prg6_bank) % prg_8k_count;
            return v
                .prg_rom_byte((bank as usize) * 8192 + usize::from(address & 0x1fff))
                .unwrap_or(0xff);
        }
        0xff_u8
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_timer_en == 0 {
            return;
        }
        let prev: u16 = self.irq_counter;
        self.irq_counter = self.irq_counter.wrapping_sub(cycles);
        let m = &*self;
        if m.irq_counter_en != 0 && m.irq_counter > prev {
            v.irq();
        }
    }
}
pub fn nes_mapper69_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    nes.mapper.mapper_audio = NES_APU_EXP_S5B as u8;
    NES_OK
}
