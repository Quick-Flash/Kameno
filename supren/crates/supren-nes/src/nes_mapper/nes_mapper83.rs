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
pub struct Mapper83 {
    pub ctrl: u8,
    pub prg: [u8; 5],
    pub pr8: u8,
    pub irq_counter: u16,
    pub irq_enabled: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper83 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let prg_count: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        if self.ctrl & 0x10 != 0 {
            v.load_prgrom_8k(0_u8, u16::from(self.prg[0_usize]) % prg_count);
            v.load_prgrom_8k(1_u8, u16::from(self.prg[1_usize]) % prg_count);
            v.load_prgrom_8k(2_u8, u16::from(self.prg[2_usize]) % prg_count);
        } else {
            let m = &*self;
            let inner16: u16 = u16::from(m.prg[4_usize] & 0x3f);
            let fixed16: u16 = u16::from(m.prg[4_usize] & 0x30 | 0xf);
            v.load_prgrom_8k(0_u8, inner16.wrapping_mul(2) % prg_count);
            v.load_prgrom_8k(1_u8, inner16.wrapping_mul(2).wrapping_add(1) % prg_count);
            v.load_prgrom_8k(2_u8, fixed16.wrapping_mul(2) % prg_count);
            v.load_prgrom_8k(3_u8, fixed16.wrapping_mul(2).wrapping_add(1) % prg_count);
        };
    }
    fn write_chr(&self, v: &mut MapperView<'_>, slot: u8, data: u8) {
        if v.rom.chr_rom_size == 0 {
            return;
        }

        let chr_count: u16 = v.rom.chr_rom_size.wrapping_mul(8);
        let bank = ((u16::from(self.prg[4_usize]) << 4) & 0x300 | u16::from(data)) % chr_count;
        v.load_chrrom_1k(slot, bank);
    }
    fn set_mirroring(&self, v: &mut MapperView<'_>, ctrl_lo2: u8) {
        match ctrl_lo2 & 3 {
            0 => {
                v.screen_mirrors(NES_MIRROR_VERTICAL);
            }
            1 => {
                v.screen_mirrors(NES_MIRROR_HORIZONTAL);
            }
            2 => {
                v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
            }
            _ => {
                v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
            }
        };
    }
}
impl MapperHooks for Mapper83 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper83 {
            ctrl: 0,
            prg: [0; 5],
            pr8: 0,
            irq_counter: 0,
            irq_enabled: 0,
        };
        self.update_prg(v);
        for slot in 0..8 {
            self.write_chr(v, slot, 0);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address == 0xb000 || address == 0xb0ff || address == 0xb100 {
            self.prg[4_usize] = data;
            self.update_prg(v);
            return;
        }
        if address < 0x9000 {
            let offset: u16 = address & 0x3ff;
            if offset < 0x100 {
                self.prg[4_usize] = data;
                self.update_prg(v);
            } else if offset < 0x200 {
                let m = &mut *self;
                let diff = m.ctrl ^ data;
                m.ctrl = data;
                if diff & 0x10 != 0 {
                    self.update_prg(v);
                }
                if diff & 0x3 != 0 {
                    self.set_mirroring(v, data);
                }
            } else if offset < 0x300 {
                if address & 1 == 0 {
                    let m = &mut *self;
                    m.irq_counter = m.irq_counter & 0xff00 | data as u16;
                    v.cpu.irq_pending = 0_u8;
                } else {
                    let m = &mut *self;
                    m.irq_counter = (m.irq_counter & 0xff) | (u16::from(data) << 8);
                    self.irq_enabled = (if self.ctrl & 0x80 != 0 { 1_u32 } else { 0_u32 }) as u8;
                    v.cpu.irq_pending = 0_u8;
                }
            } else {
                let sub: u16 = offset.wrapping_sub(0x300);
                if sub & 0x10 == 0 {
                    let slot: u8 = (address & 0x3) as u8;
                    self.prg[slot as usize] = data & 0x1f;
                    if self.ctrl & 0x10 != 0 {
                        self.update_prg(v);
                    }
                } else if sub & 0x8 == 0 {
                    self.write_chr(v, (address & 0x7) as u8, data);
                }
            }
        }
    }

    fn apu(&mut self, _v: &mut MapperView<'_>, address: u16, data: u8) {
        if address >= 0x5100 {
            self.pr8 = data;
        }
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        if address >= 0x5100 {
            return self.pr8;
        }
        0xff_u8
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        let m = &*self;
        if m.irq_enabled == 0 || m.irq_counter == 0 {
            return;
        }
        if self.ctrl & 0x40 != 0 {
            if cycles >= self.irq_counter {
                let m = &mut *self;
                m.irq_counter = 0_u16;
                m.irq_enabled = 0_u8;
                v.cpu.irq_pending = 1_u8;
            } else {
                self.irq_counter -= cycles;
            }
        } else {
            let next: u32 = (self.irq_counter as u32).wrapping_add(cycles as u32);
            if next >= 0x10000_u32 {
                let m = &mut *self;
                m.irq_counter = 0_u16;
                m.irq_enabled = 0_u8;
                v.cpu.irq_pending = 1_u8;
            } else {
                self.irq_counter = next as u16;
            }
        };
    }
}
pub fn nes_mapper83_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
