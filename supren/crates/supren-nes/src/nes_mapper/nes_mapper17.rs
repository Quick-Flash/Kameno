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
pub struct Mapper17 {
    pub prg: [u8; 4],
    pub chr: [u8; 8],
    pub mirr: u8,
    pub irq_count: u32,
    pub irq_enable: u8,
    pub shadow: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
impl Mapper17 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let n = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0_u8, u16::from(self.prg[0]) % n);
        v.load_prgrom_8k(1_u8, u16::from(self.prg[1]) % n);
        v.load_prgrom_8k(2_u8, u16::from(self.prg[2]) % n);
        v.load_prgrom_8k(3_u8, u16::from(self.prg[3]) % n);
    }
    fn update_chr(&self, v: &mut MapperView<'_>) {
        if v.rom.chr_rom_size == 0 {
            return;
        }
        let nc = v.rom.chr_rom_size.wrapping_mul(8);
        for i in 0..8_u8 {
            v.load_chrrom_1k(i, u16::from(self.chr[usize::from(i)]) % nc);
        }
    }
    fn update_mirr(&self, v: &mut MapperView<'_>) {
        match self.mirr {
            0 => {
                v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
            }
            1 => {
                v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
            }
            2 => {
                v.screen_mirrors(NES_MIRROR_VERTICAL);
            }
            3 => {
                v.screen_mirrors(NES_MIRROR_HORIZONTAL);
            }
            _ => {}
        };
    }
}
impl MapperHooks for Mapper17 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let n = v.rom.prg_rom_size.wrapping_mul(2);
        *self = Mapper17 {
            prg: [0, 1, n.saturating_sub(2) as u8, n.wrapping_sub(1) as u8],
            chr: [0; 8],
            mirr: if v.rom.mirroring_type != 0 { 2 } else { 3 },
            irq_count: 0,
            irq_enable: 0,
            shadow: [0; 2],
        };
        self.update_prg(v);
        self.update_chr(v);
        self.update_mirr(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address {
            17150 => {
                self.mirr = (data >> 4) & 1;
                self.update_mirr(v);
            }
            17151 => {
                self.mirr = 2 | ((data >> 4) & 1);
                self.update_mirr(v);
            }
            17665 => {
                self.irq_enable = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            17666 => {
                let m = &mut *self;
                m.irq_count = m.irq_count & 0xff00 | u32::from(data);
                v.cpu.irq_pending = 0_u8;
            }
            17667 => {
                let m = &mut *self;
                m.irq_count = m.irq_count & 0xff | (u32::from(data) << 8);
                m.irq_enable = 1_u8;
                v.cpu.irq_pending = 0_u8;
            }
            17668 => {
                self.prg[0_usize] = data;
                self.update_prg(v);
            }
            17669 => {
                self.prg[1_usize] = data;
                self.update_prg(v);
            }
            17670 => {
                self.prg[2_usize] = data;
                self.update_prg(v);
            }
            17671 => {
                self.prg[3_usize] = data;
                self.update_prg(v);
            }
            17680..=17687 => {
                self.chr[usize::from(address & 0x7)] = data;
                self.update_chr(v);
            }
            23808 => {
                self.shadow[0_usize] = data;
            }
            23809 => {
                self.shadow[1_usize] = data;
            }
            _ => {}
        };
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        let m = &*self;
        if address == 0x5d00 {
            return m.shadow[0_usize];
        }
        if address == 0x5d01 {
            return m.shadow[1_usize];
        }
        0_u8
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        self.irq_count = self.irq_count.wrapping_add(u32::from(cycles));
        if self.irq_count >= 0x10000_u32 {
            let m = &mut *self;
            m.irq_enable = 0_u8;
            m.irq_count = 0_u32;
            v.irq();
        }
    }
}
pub fn nes_mapper17_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
