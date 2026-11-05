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
pub struct Mapper189 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub prg_ram_protect: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub expreg: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper189 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let mut prg32_count = m.prg_bank_count / 4;
        if prg32_count == 0 {
            prg32_count = 1_u16;
        }
        v.load_prgrom_32k(0_u8, (u16::from(m.expreg) & 7) % prg32_count);
        if v.rom.chr_rom_size == 0 {
            return;
        }
        let chr_mode = (m.bank_select >> 7) & 1;
        if chr_mode == 0 {
            v.load_chrrom_1k(
                0_u8,
                (u16::from(m.bank_values[0_usize]) & 0xfe) % m.chr_bank_count,
            );
            v.load_chrrom_1k(
                1_u8,
                (u16::from(m.bank_values[0_usize]) | 0x1) % m.chr_bank_count,
            );
            v.load_chrrom_1k(
                2_u8,
                (u16::from(m.bank_values[1_usize]) & 0xfe) % m.chr_bank_count,
            );
            v.load_chrrom_1k(
                3_u8,
                (u16::from(m.bank_values[1_usize]) | 0x1) % m.chr_bank_count,
            );
            v.load_chrrom_1k(4_u8, u16::from(m.bank_values[2]) % m.chr_bank_count);
            v.load_chrrom_1k(5_u8, u16::from(m.bank_values[3]) % m.chr_bank_count);
            v.load_chrrom_1k(6_u8, u16::from(m.bank_values[4]) % m.chr_bank_count);
            v.load_chrrom_1k(7_u8, u16::from(m.bank_values[5]) % m.chr_bank_count);
        } else {
            v.load_chrrom_1k(0_u8, u16::from(m.bank_values[2]) % m.chr_bank_count);
            v.load_chrrom_1k(1_u8, u16::from(m.bank_values[3]) % m.chr_bank_count);
            v.load_chrrom_1k(2_u8, u16::from(m.bank_values[4]) % m.chr_bank_count);
            v.load_chrrom_1k(3_u8, u16::from(m.bank_values[5]) % m.chr_bank_count);
            v.load_chrrom_1k(
                4_u8,
                (u16::from(m.bank_values[0_usize]) & 0xfe) % m.chr_bank_count,
            );
            v.load_chrrom_1k(
                5_u8,
                (u16::from(m.bank_values[0_usize]) | 0x1) % m.chr_bank_count,
            );
            v.load_chrrom_1k(
                6_u8,
                (u16::from(m.bank_values[1_usize]) & 0xfe) % m.chr_bank_count,
            );
            v.load_chrrom_1k(
                7_u8,
                (u16::from(m.bank_values[1_usize]) | 0x1) % m.chr_bank_count,
            );
        };
    }
}
impl MapperHooks for Mapper189 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper189 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            prg_ram_protect: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
            expreg: 0,
        };
        m.bank_values[6] = 0;
        m.bank_values[7] = 1;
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
                m.bank_values[usize::from(m.bank_select & 0x7)] = data;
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
                self.prg_ram_protect = data;
            }
            49152 => {
                self.irq_latch = data;
            }
            49153 => {
                let m = &mut *self;
                m.irq_counter = 0_u8;
                m.irq_reload = 1_u8;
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

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address < 0x4120 {
            return;
        }
        self.expreg = data | (data >> 4);
        self.update_banks(v);
    }

    fn sram(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.expreg = data | (data >> 4);
        self.update_banks(v);
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        let m = &*self;
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        if m.irq_counter == 0 || m.irq_reload != 0 {
            let m = &mut *self;
            m.irq_counter = m.irq_latch;
            m.irq_reload = 0_u8;
        } else {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_sub(1);
            if m.irq_counter == 0 && m.irq_enabled != 0 {
                v.irq();
            }
        };
    }
}
pub fn nes_mapper189_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
