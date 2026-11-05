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
pub struct Mapper158 {
    pub bank_select: u8,
    pub bank_values: [u8; 12],
    pub prg_bank_f: u8,
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper158 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let mut prg8: u8 = m.prg_bank_count;
        if prg8 == 0 {
            prg8 = 1_u8;
        }
        let mut chr: u8 = m.chr_bank_count;
        if chr == 0 {
            chr = 1_u8;
        }
        let prg_mode = (m.bank_select >> 6) & 1;
        if prg_mode == 0 {
            v.load_prgrom_8k(0_u8, u16::from(m.bank_values[6] % prg8));
            v.load_prgrom_8k(1_u8, u16::from(m.bank_values[7] % prg8));
            v.load_prgrom_8k(2_u8, u16::from(m.prg_bank_f % prg8));
            v.load_prgrom_8k(
                3_u8,
                (prg8 as u32).wrapping_sub(1_u32).wrapping_rem(prg8 as u32) as u8 as u16,
            );
        } else {
            v.load_prgrom_8k(0_u8, u16::from(m.prg_bank_f % prg8));
            v.load_prgrom_8k(1_u8, u16::from(m.bank_values[7] % prg8));
            v.load_prgrom_8k(2_u8, u16::from(m.bank_values[6] % prg8));
            v.load_prgrom_8k(
                3_u8,
                (prg8 as u32).wrapping_sub(1_u32).wrapping_rem(prg8 as u32) as u8 as u16,
            );
        }
        let chr_mode = (m.bank_select >> 7) & 1;
        if chr_mode == 0 {
            v.load_chrrom_1k(0_u8, u16::from((m.bank_values[0_usize] & 0xfe) % chr));
            v.load_chrrom_1k(1_u8, u16::from((m.bank_values[0_usize] | 0x1) % chr));
            v.load_chrrom_1k(2_u8, u16::from((m.bank_values[1_usize] & 0xfe) % chr));
            v.load_chrrom_1k(3_u8, u16::from((m.bank_values[1_usize] | 0x1) % chr));
            v.load_chrrom_1k(4_u8, u16::from(m.bank_values[2] % chr));
            v.load_chrrom_1k(5_u8, u16::from(m.bank_values[3] % chr));
            v.load_chrrom_1k(6_u8, u16::from(m.bank_values[4] % chr));
            v.load_chrrom_1k(7_u8, u16::from(m.bank_values[5] % chr));
        } else {
            v.load_chrrom_1k(0_u8, u16::from(m.bank_values[2] % chr));
            v.load_chrrom_1k(1_u8, u16::from(m.bank_values[3] % chr));
            v.load_chrrom_1k(2_u8, u16::from(m.bank_values[4] % chr));
            v.load_chrrom_1k(3_u8, u16::from(m.bank_values[5] % chr));
            v.load_chrrom_1k(4_u8, u16::from((m.bank_values[0_usize] & 0xfe) % chr));
            v.load_chrrom_1k(5_u8, u16::from((m.bank_values[0_usize] | 0x1) % chr));
            v.load_chrrom_1k(6_u8, u16::from((m.bank_values[1_usize] & 0xfe) % chr));
            v.load_chrrom_1k(7_u8, u16::from((m.bank_values[1_usize] | 0x1) % chr));
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(if m.mirroring != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            });
        }
    }
}
impl MapperHooks for Mapper158 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper158 {
            bank_select: 0,
            bank_values: [0; 12],
            prg_bank_f: 0,
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        self.prg_bank_f = self.prg_bank_count.wrapping_sub(2);
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        match address & 0xe001 {
            32768 => {
                m.bank_select = data;
                self.update_banks(v);
            }
            32769 => {
                if m.bank_select & 0xf == 0xf {
                    m.prg_bank_f = data;
                } else if (m.bank_select & 0xf) < 10 {
                    m.bank_values[usize::from(m.bank_select & 0xf)] = data;
                }
                self.update_banks(v);
            }
            40960 => {
                m.mirroring = data & 0x1;
                self.update_banks(v);
            }
            49152 => {
                m.irq_latch = data;
            }
            49153 => {
                m.irq_reload = 1_u8;
            }
            57344 => {
                m.irq_enabled = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            57345 => {
                m.irq_enabled = 1_u8;
            }
            _ => {}
        };
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        if m.irq_reload != 0 || m.irq_counter == 0 {
            m.irq_counter = m.irq_latch;
            m.irq_reload = 0_u8;
        } else {
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        }
        if m.irq_counter == 0 && m.irq_enabled != 0 {
            v.irq();
        }
    }
}
pub fn nes_mapper158_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
