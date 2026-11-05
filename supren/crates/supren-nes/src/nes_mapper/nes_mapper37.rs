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
pub struct Mapper37 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub outer: u8,
    pub wram_enable: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper37 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let ex: u8 = m.outer;
        let prg_mode = (m.bank_select >> 6) & 1;
        let chr_mode = (m.bank_select >> 7) & 1;
        let prg_base = (ex.wrapping_shl(2) & 0x10) | (if ex & 3 == 3 { 8 } else { 0 });
        let prg_mask = ex.wrapping_shl(1) | 7;
        let total_prg = v.rom.prg_rom_size.wrapping_mul(2);
        let last = total_prg.wrapping_sub(1) as u8;
        let slast = total_prg.wrapping_sub(2) as u8;
        if prg_mode == 0 {
            v.load_prgrom_8k(0_u8, u16::from(prg_base | (self.bank_values[6] & prg_mask)));
            v.load_prgrom_8k(1_u8, u16::from(prg_base | (self.bank_values[7] & prg_mask)));
            v.load_prgrom_8k(2_u8, u16::from(prg_base | (slast & prg_mask)));
            v.load_prgrom_8k(3_u8, u16::from(prg_base | (last & prg_mask)));
        } else {
            v.load_prgrom_8k(0_u8, u16::from(prg_base | (slast & prg_mask)));
            v.load_prgrom_8k(1_u8, u16::from(prg_base | (self.bank_values[7] & prg_mask)));
            v.load_prgrom_8k(2_u8, u16::from(prg_base | (self.bank_values[6] & prg_mask)));
            v.load_prgrom_8k(3_u8, u16::from(prg_base | (last & prg_mask)));
        }
        if v.rom.chr_rom_size == 0 {
            return;
        }
        let chr_hi = u16::from(ex.wrapping_shl(5) & 0x80);
        if chr_mode == 0 {
            v.load_chrrom_1k(0_u8, chr_hi | u16::from(self.bank_values[0] & 0xfe));
            v.load_chrrom_1k(1_u8, chr_hi | u16::from(self.bank_values[0] | 1));
            v.load_chrrom_1k(2_u8, chr_hi | u16::from(self.bank_values[1] & 0xfe));
            v.load_chrrom_1k(3_u8, chr_hi | u16::from(self.bank_values[1] | 1));
            v.load_chrrom_1k(4_u8, chr_hi | u16::from(self.bank_values[2]));
            v.load_chrrom_1k(5_u8, chr_hi | u16::from(self.bank_values[3]));
            v.load_chrrom_1k(6_u8, chr_hi | u16::from(self.bank_values[4]));
            v.load_chrrom_1k(7_u8, chr_hi | u16::from(self.bank_values[5]));
        } else {
            v.load_chrrom_1k(0_u8, chr_hi | u16::from(self.bank_values[2]));
            v.load_chrrom_1k(1_u8, chr_hi | u16::from(self.bank_values[3]));
            v.load_chrrom_1k(2_u8, chr_hi | u16::from(self.bank_values[4]));
            v.load_chrrom_1k(3_u8, chr_hi | u16::from(self.bank_values[5]));
            v.load_chrrom_1k(4_u8, chr_hi | u16::from(self.bank_values[0] & 0xfe));
            v.load_chrrom_1k(5_u8, chr_hi | u16::from(self.bank_values[0] | 1));
            v.load_chrrom_1k(6_u8, chr_hi | u16::from(self.bank_values[1] & 0xfe));
            v.load_chrrom_1k(7_u8, chr_hi | u16::from(self.bank_values[1] | 1));
        };
    }
}
impl MapperHooks for Mapper37 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper37 {
            bank_select: 0,
            bank_values: [0, 0, 0, 0, 0, 0, 0, 1],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            outer: 0,
            wram_enable: 0,
        };
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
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
                let reg = m.bank_select & 0x7;
                m.bank_values[usize::from(reg)] = data;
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
                self.wram_enable = u8::from(data & 0x80 != 0);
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
        if self.wram_enable == 0 {
            return;
        }
        self.outer = data & 0x7;
        self.update_banks(v);
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        let m = &*self;
        if m.irq_counter == 0 || m.irq_reload != 0 {
            let m = &mut *self;
            m.irq_reload = 0_u8;
            m.irq_counter = m.irq_latch;
        } else {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        }
        let m = &*self;
        if m.irq_counter == 0 && m.irq_enabled != 0 {
            v.irq();
        }
    }
}
pub fn nes_mapper37_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
