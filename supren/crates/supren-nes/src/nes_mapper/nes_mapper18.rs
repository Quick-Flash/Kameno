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
pub struct Mapper18 {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub irq_enable: u8,
    pub irq_counter: u16,
    pub irq_latch: u16,
    pub irq_mask: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper18 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let prg_count = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0_u8, u16::from(m.prg[0]) % prg_count);
        v.load_prgrom_8k(1_u8, u16::from(m.prg[1]) % prg_count);
        v.load_prgrom_8k(2_u8, u16::from(m.prg[2]) % prg_count);
        v.load_prgrom_8k(3_u8, prg_count.wrapping_sub(1));
    }
    fn update_chr(&self, v: &mut MapperView<'_>) {
        if v.rom.chr_rom_size == 0 {
            return;
        }
        let chr_count = v.rom.chr_rom_size.wrapping_mul(8);
        for i in 0..8_u8 {
            v.load_chrrom_1k(i, u16::from(self.chr[usize::from(i)]) % chr_count);
        }
    }
    fn reload_irq(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        v.cpu.irq_pending = 0_u8;
        m.irq_counter = m.irq_latch;
    }
}
impl MapperHooks for Mapper18 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper18 {
            prg: [0, 1, 2],
            chr: [0, 1, 2, 3, 4, 5, 6, 7],
            irq_enable: 0,
            irq_counter: 0,
            irq_latch: 0,
            irq_mask: 0xffff,
        };
        self.update_prg(v);
        self.update_chr(v);
        v.screen_mirrors(if v.rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        });
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        let nibble_sel = address & 1;
        match address & 0xf000 {
            32768 => {
                let idx = usize::from((address >> 1) & 1);
                if nibble_sel == 0 {
                    m.prg[idx] = (m.prg[idx] & 0xf0) | (data & 0x0f);
                } else {
                    m.prg[idx] = (m.prg[idx] & 0x0f) | ((data & 0x0f) << 4);
                }
                self.update_prg(v);
            }
            36864 => {
                if address & 0x3 <= 1 {
                    if nibble_sel == 0 {
                        m.prg[2] = (m.prg[2] & 0xf0) | (data & 0x0f);
                    } else {
                        m.prg[2] = (m.prg[2] & 0x0f) | ((data & 0x0f) << 4);
                    }
                    self.update_prg(v);
                }
            }
            40960 | 45056 | 49152 | 53248 => {
                let chr_idx =
                    usize::from(((address.wrapping_sub(0xa000) >> 11) | (address >> 1)) & 7);
                if nibble_sel == 0 {
                    m.chr[chr_idx] = (m.chr[chr_idx] & 0xf0) | (data & 0x0f);
                } else {
                    m.chr[chr_idx] = (m.chr[chr_idx] & 0x0f) | ((data & 0x0f) << 4);
                }
                self.update_chr(v);
            }
            57344 => {
                let shift = (address & 0x3) * 4;
                let mask = !(0x000f_u16 << shift);
                m.irq_latch = (m.irq_latch & mask) | (u16::from(data & 0x0f) << shift);
            }
            61440 => match address & 0x3 {
                0 => {
                    self.reload_irq(v);
                }
                1 => {
                    v.cpu.irq_pending = 0_u8;
                    if data & 0x8 != 0 {
                        m.irq_mask = 0xf_u16;
                    } else if data & 0x4 != 0 {
                        m.irq_mask = 0xff_u16;
                    } else if data & 0x2 != 0 {
                        m.irq_mask = 0xfff_u16;
                    } else {
                        m.irq_mask = 0xffff_u16;
                    }
                    m.irq_enable = data & 1;
                }
                2 => match data & 0x3 {
                    0 => {
                        v.screen_mirrors(NES_MIRROR_HORIZONTAL);
                    }
                    1 => {
                        v.screen_mirrors(NES_MIRROR_VERTICAL);
                    }
                    2 => {
                        v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
                    }
                    3 => {
                        v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
                    }
                    _ => {}
                },
                3 | _ => {}
            },
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        let m = &*self;
        if m.irq_enable == 0 || cycles == 0 {
            return;
        }
        let masked = m.irq_counter & m.irq_mask;
        if masked == 0 {
            return;
        }
        if cycles >= masked {
            self.irq_counter = self.irq_counter.wrapping_sub(masked);
            v.irq();
        } else {
            self.irq_counter -= cycles;
        };
    }
}
pub fn nes_mapper18_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
