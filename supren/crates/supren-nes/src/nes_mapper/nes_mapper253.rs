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
pub struct Mapper253 {
    pub prg: [u8; 2],
    pub chrlo: [u8; 8],
    pub chrhi: [u8; 8],
    pub mirror: u8,
    pub vlock: u8,
    pub irq_enable: u8,
    pub irq_latch: u8,
    pub irq_counter: u16,
    pub irq_clock: u32,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
static MAPPER253_MIRROR_TBL: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
impl Mapper253 {
    fn sync(&self, v: &mut MapperView<'_>) {
        let prg_banks: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        if prg_banks == 0 {
            return;
        }
        v.load_prgrom_8k(0_u8, u16::from(self.prg[0_usize]) % prg_banks);
        v.load_prgrom_8k(1_u8, u16::from(self.prg[1_usize]) % prg_banks);
        v.load_prgrom_8k(2_u8, prg_banks.wrapping_sub(2));
        v.load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1));
        let chr_banks: u16 = v.rom.chr_rom_size.wrapping_mul(8);
        let mut i: u8 = 0_u8;
        while i < 8 {
            let m = &*self;
            let chr: u16 = u16::from(m.chrlo[i as usize]) | (m.chrhi[i as usize] as u16) << 8;
            if (m.chrlo[i as usize] == 4 || m.chrlo[i as usize] == 5) && m.vlock == 0 {
                let slot = usize::from(i);
                v.chr_offsets[slot] = u32::from(chr & 1) * 1024;
                v.ppu.banks.pattern[i as usize] = crate::nes::PpuPatternBank::Delegated;
            } else if chr_banks > 0 {
                v.load_chrrom_1k(i, chr % chr_banks);
            }
            i = i.wrapping_add(1);
        }
        if v.rom.four_screen == 0 {
            let mirror_type = MAPPER253_MIRROR_TBL[usize::from(self.mirror & 3)];
            v.screen_mirrors(mirror_type);
        }
    }
}
impl MapperHooks for Mapper253 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper253 {
            prg: [0; 2],
            chrlo: [0; 8],
            chrhi: [0; 8],
            mirror: 0,
            vlock: 0,
            irq_enable: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_clock: 0,
        };
        self.sync(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        if (0xb000..=0xe00c).contains(&address) {
            let ind: u8 = (((address & 8 | (address >> 8)) >> 3).wrapping_add(2) & 7) as u8;
            let sar: u8 = (address & 4) as u8;
            let clo: u8;
            if sar != 0 {
                clo = m.chrlo[ind as usize] & 0xf | (data & 0xf) << 4;
                m.chrhi[ind as usize] = data >> 4;
            } else {
                clo = m.chrlo[ind as usize] & 0xf0 | data & 0xf;
            }
            m.chrlo[ind as usize] = clo;
            if ind == 0 {
                if clo == 0xc8 {
                    m.vlock = 0_u8;
                } else if clo == 0x88 {
                    m.vlock = 1_u8;
                }
            }
            self.sync(v);
            return;
        }
        match address {
            32784 => {
                m.prg[0_usize] = data;
                self.sync(v);
            }
            40976 => {
                m.prg[1_usize] = data;
                self.sync(v);
            }
            37888 => {
                m.mirror = data & 3;
                self.sync(v);
            }
            61440 => {
                v.cpu.irq_pending = 0_u8;
                m.irq_latch = m.irq_latch & 0xf0 | data & 0xf;
            }
            61444 => {
                v.cpu.irq_pending = 0_u8;
                m.irq_latch = m.irq_latch & 0xf | (data & 0xf) << 4;
            }
            61448 => {
                v.cpu.irq_pending = 0_u8;
                m.irq_clock = 0_u32;
                m.irq_counter = m.irq_latch as u16;
                m.irq_enable = (if data & 2 != 0 { 1_u32 } else { 0_u32 }) as u8;
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        self.irq_clock = self
            .irq_clock
            .wrapping_add((cycles as u32).wrapping_mul(3_u32));
        while self.irq_clock >= 341_u32 {
            self.irq_clock = self.irq_clock.wrapping_sub(341_u32);
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_add(1);
            if self.irq_counter & 0x100 != 0 {
                v.irq();
                let m = &mut *self;
                m.irq_counter = m.irq_latch as u16;
            }
        }
    }
}
pub fn nes_mapper253_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
