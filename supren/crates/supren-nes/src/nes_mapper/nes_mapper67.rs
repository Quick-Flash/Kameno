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
pub struct Mapper67 {
    pub irq_enable: u8,
    pub irq_latch: u8,
    pub irq_counter: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper67 {
    #[inline]
    fn load_chr2k(&self, v: &mut MapperView<'_>, slot: u8, bank: u8) {
        let num_1k: u16 = v.rom.chr_rom_size.wrapping_mul(8);
        if num_1k == 0 {
            return;
        }
        v.load_chrrom_1k(
            slot.wrapping_mul(2),
            (bank as u32)
                .wrapping_mul(2_u32)
                .wrapping_rem(num_1k as u32) as u16,
        );
        v.load_chrrom_1k(
            slot.wrapping_mul(2).wrapping_add(1),
            (bank as u32)
                .wrapping_mul(2_u32)
                .wrapping_add(1_u32)
                .wrapping_rem(num_1k as u32) as u16,
        );
    }
}
impl MapperHooks for Mapper67 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper67 {
            irq_enable: 0,
            irq_latch: 0,
            irq_counter: 0,
        };
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, v.rom.prg_rom_size.wrapping_sub(1));
        let mut i: u8 = 0_u8;
        while i < 4 {
            self.load_chr2k(v, i, i);
            i = i.wrapping_add(1);
        }
        v.screen_mirrors(NES_MIRROR_AUTO);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf800 {
            34816 => {
                self.load_chr2k(v, 0_u8, data);
            }
            38912 => {
                self.load_chr2k(v, 1_u8, data);
            }
            43008 => {
                self.load_chr2k(v, 2_u8, data);
            }
            47104 => {
                self.load_chr2k(v, 3_u8, data);
            }
            51200 => {
                if self.irq_latch == 0 {
                    let m = &mut *self;
                    m.irq_counter = (m.irq_counter & 0x00ff) | (u16::from(data) << 8);
                } else {
                    let m = &mut *self;
                    m.irq_counter = (m.irq_counter & 0xff00) | u16::from(data);
                }
                let m = &mut *self;
                m.irq_latch = (m.irq_latch == 0) as u8;
            }
            55296 => {
                let m = &mut *self;
                m.irq_enable = (data >> 4) & 1;
                m.irq_latch = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            59392 => match data & 3 {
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
            63488 => {
                v.load_prgrom_16k(0_u8, (u16::from(data) % v.rom.prg_rom_size) as u16);
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        let old = self.irq_counter;
        self.irq_counter = self.irq_counter.wrapping_sub(cycles);
        if self.irq_counter > old {
            self.irq_enable = 0_u8;
            v.irq();
        }
    }
}
pub fn nes_mapper67_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
