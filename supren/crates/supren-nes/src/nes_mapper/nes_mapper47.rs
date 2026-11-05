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
pub struct Mapper47 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub outer: u8,
    pub wram_enable: u8,
    pub wram_write_protect: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper47 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let prg_mode: u8 = (m.bank_select >> 6) & 1;
        let chr_mode: u8 = (m.bank_select >> 7) & 1;
        let mut half_prg: u16 = m.prg_bank_count / 2;
        let mut half_chr: u16 = m.chr_bank_count / 2;
        if half_prg == 0 {
            half_prg = 1_u16;
        }
        if half_chr == 0 {
            half_chr = 1_u16;
        }
        let m = &*self;
        let prg_off: u16 = (u16::from(m.outer) & 1).wrapping_mul(half_prg);
        let chr_off: u16 = (u16::from(m.outer) & 1).wrapping_mul(half_chr);
        let last: u16 = prg_off.wrapping_add(half_prg).wrapping_sub(1);
        let slast: u16 = prg_off.wrapping_add(half_prg).wrapping_sub(2);
        if prg_mode == 0 {
            v.load_prgrom_8k(
                0_u8,
                prg_off.wrapping_add(u16::from(self.bank_values[6_usize]) & 0xf),
            );
            v.load_prgrom_8k(
                1_u8,
                prg_off.wrapping_add(u16::from(self.bank_values[7_usize]) & 0xf),
            );
            v.load_prgrom_8k(2_u8, slast);
            v.load_prgrom_8k(3_u8, last);
        } else {
            v.load_prgrom_8k(0_u8, slast);
            v.load_prgrom_8k(
                1_u8,
                prg_off.wrapping_add(u16::from(self.bank_values[7_usize]) & 0xf),
            );
            v.load_prgrom_8k(
                2_u8,
                prg_off.wrapping_add(u16::from(self.bank_values[6_usize]) & 0xf),
            );
            v.load_prgrom_8k(3_u8, last);
        }
        if self.chr_bank_count == 0 {
            return;
        }
        if chr_mode == 0 {
            v.load_chrrom_1k(
                0_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[0_usize]) & 0x7e),
            );
            v.load_chrrom_1k(
                1_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[0_usize]) | 0x1),
            );
            v.load_chrrom_1k(
                2_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[1_usize]) & 0x7e),
            );
            v.load_chrrom_1k(
                3_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[1_usize]) | 0x1),
            );
            v.load_chrrom_1k(
                4_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[2_usize]) & 0x7f),
            );
            v.load_chrrom_1k(
                5_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[3_usize]) & 0x7f),
            );
            v.load_chrrom_1k(
                6_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[4_usize]) & 0x7f),
            );
            v.load_chrrom_1k(
                7_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[5_usize]) & 0x7f),
            );
        } else {
            v.load_chrrom_1k(
                0_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[2_usize]) & 0x7f),
            );
            v.load_chrrom_1k(
                1_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[3_usize]) & 0x7f),
            );
            v.load_chrrom_1k(
                2_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[4_usize]) & 0x7f),
            );
            v.load_chrrom_1k(
                3_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[5_usize]) & 0x7f),
            );
            v.load_chrrom_1k(
                4_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[0_usize]) & 0x7e),
            );
            v.load_chrrom_1k(
                5_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[0_usize]) | 0x1),
            );
            v.load_chrrom_1k(
                6_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[1_usize]) & 0x7e),
            );
            v.load_chrrom_1k(
                7_u8,
                chr_off.wrapping_add(u16::from(self.bank_values[1_usize]) | 0x1),
            );
        };
    }
}
impl MapperHooks for Mapper47 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper47 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
            outer: 0,
            wram_enable: 0,
            wram_write_protect: 0,
        };
        self.bank_values[7] = 1;
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0, 0);
        }
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xe001 {
            32768 => {
                self.bank_select = data;
                self.update_banks(v);
            }
            32769 => {
                let m = &mut *self;
                let reg: u8 = m.bank_select & 0x7;
                m.bank_values[reg as usize] = data;
                self.update_banks(v);
            }
            40960 => {
                self.mirroring = data & 1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(if self.mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    });
                }
            }
            40961 => {
                self.wram_enable = (if data & 0x80 != 0 { 1_u32 } else { 0_u32 }) as u8;
                self.wram_write_protect = (if data & 0x40 != 0 { 1_u32 } else { 0_u32 }) as u8;
            }
            49152 => {
                self.irq_latch = data;
            }
            49153 => {
                self.irq_reload = 1_u8;
            }
            57344 => {
                self.irq_enabled = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            57345 => {
                self.irq_enabled = 1_u8;
            }
            _ => {}
        };
    }

    fn sram(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let m = &*self;
        if m.wram_enable != 0 && m.wram_write_protect == 0 {
            self.outer = data & 0x1;
            self.update_banks(v);
        }
    }

    fn read_sram(&mut self, _v: &mut MapperView<'_>, _address: u16) -> u8 {
        self.outer
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        let m = &*self;
        if m.irq_counter == 0 || m.irq_reload != 0 {
            let m = &mut *self;
            m.irq_counter = m.irq_latch;
        } else {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        }
        let m = &*self;
        if m.irq_counter == 0 && m.irq_enabled != 0 {
            v.irq();
        }
        self.irq_reload = 0_u8;
    }
}
pub fn nes_mapper47_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
