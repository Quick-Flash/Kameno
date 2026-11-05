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
pub struct Mapper6 {
    pub latch: u8,
    pub mirroring: u8,
    pub irq_enabled: u8,
    pub ffe_alt_mode: u8,
    pub irq_counter: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper6 {
    fn update_mirroring(&self, v: &mut MapperView<'_>) {
        match self.mirroring {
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
        };
    }
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let prg_bank_count = v.rom.prg_rom_size.max(1);
        let switch_bank = u16::from(self.latch >> 2) % prg_bank_count;
        let fixed_bank = prg_bank_count.wrapping_sub(1);
        v.load_prgrom_16k(0_u8, switch_bank);
        v.load_prgrom_16k(1_u8, fixed_bank);
    }
    fn update_chr(&self, v: &mut MapperView<'_>) {
        let chr_bank = self.latch & 0x03;
        if v.rom.chr_rom_size != 0 {
            v.load_chrrom_8k(0_u8, u16::from(chr_bank) % v.rom.chr_rom_size);
            return;
        }
        for i in 0..8_usize {
            v.chr_offsets[i] = u32::from(chr_bank) * 0x2000 + (i as u32) * 1024;
            v.ppu.banks.pattern[i] = crate::nes::PpuPatternBank::Delegated;
        }
    }
}
impl MapperHooks for Mapper6 {
    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_mirroring(v);
        self.update_prg(v);
        self.update_chr(v);
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper6 {
            latch: 0,
            mirroring: 0,
            irq_enabled: 0,
            ffe_alt_mode: 0,
            irq_counter: 0,
        };
        self.ffe_alt_mode = 1_u8;
        self.mirroring = if v.rom.mirroring_type != 0 { 2 } else { 3 };
        self.latch = 0_u8;
        self.update_prg(v);
        self.update_chr(v);
        self.update_mirroring(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.latch = data;
        self.update_prg(v);
        self.update_chr(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address {
            17150 => {
                self.ffe_alt_mode = u8::from(data & 0x80 == 0);
                self.mirroring = if data & 0x10 != 0 { 1 } else { 0 };
                self.update_mirroring(v);
            }
            17151 => {
                self.mirroring = if data & 0x10 != 0 { 3 } else { 2 };
                self.update_mirroring(v);
            }
            17665 => {
                self.irq_enabled = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            17666 => {
                let m = &mut *self;
                m.irq_counter = m.irq_counter & 0xff00 | u16::from(data);
                v.cpu.irq_pending = 0_u8;
            }
            17667 => {
                let m = &mut *self;
                m.irq_counter = m.irq_counter & 0x00ff | (u16::from(data) << 8);
                m.irq_enabled = 1_u8;
                v.cpu.irq_pending = 0_u8;
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enabled == 0 {
            return;
        }
        if self.irq_counter.overflowing_add(cycles).1 {
            self.irq_counter = self.irq_counter.wrapping_add(cycles);
            self.irq_enabled = 0_u8;
            v.irq();
            return;
        }
        self.irq_counter = self.irq_counter.wrapping_add(cycles);
    }
}
pub fn nes_mapper6_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    0_i32
}
