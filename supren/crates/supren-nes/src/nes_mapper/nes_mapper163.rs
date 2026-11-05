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
pub struct Mapper163 {
    pub reg: [u8; 5],
    pub toggle: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper163 {
    fn sync_prg(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let prg: u8 = m.reg[0_usize] & 0xf | (m.reg[2_usize] & 0xf) << 4;
        let mut prg_count: u16 = v.rom.prg_rom_size / 2;
        if prg_count == 0 {
            prg_count = 1_u16;
        }
        v.load_prgrom_32k(0_u8, prg as u16 % prg_count);
    }
    fn select_chr_page(&self, v: &mut MapperView<'_>, des: u8, bank: u8) {
        let mut i: u8 = 0_u8;
        while i < 4 {
            let slot = (des as u32).wrapping_mul(4_u32).wrapping_add(i as u32) as usize;
            v.chr_offsets[slot] = (u32::from(bank) * 4096) + u32::from(i) * 1024;
            v.ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
            i = i.wrapping_add(1);
        }
    }
}
impl MapperHooks for Mapper163 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper163 {
            reg: [0; 5],
            toggle: 1,
        };
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_4k(0_u8, 0_u16);
            v.load_chrrom_4k(1_u8, 0_u16);
        } else {
            self.select_chr_page(v, 0_u8, 0_u8);
            self.select_chr_page(v, 1_u8, 0_u8);
        }
        self.sync_prg(v);
        v.screen_mirrors(NES_MIRROR_AUTO);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address < 0x5000 {
            return;
        }
        let m = &mut *self;
        if address == 0x5101 {
            if m.reg[4_usize] != 0 && data == 0 {
                m.toggle ^= 1;
            }
            m.reg[4_usize] = data;
            return;
        }
        if address == 0x5100 && data == 6 {
            let mut prg_count: u16 = v.rom.prg_rom_size / 2;
            if prg_count == 0 {
                prg_count = 1_u16;
            }
            v.load_prgrom_32k(0_u8, 3 % prg_count);
            return;
        }
        match address & 0x7300 {
            20480 => {
                self.reg[0_usize] = data;
                if data & 0x80 == 0 && v.scanline < 128 {
                    if v.rom.chr_rom_size > 0 {
                        v.load_chrrom_4k(0_u8, 0_u16);
                        v.load_chrrom_4k(1_u8, 1_u16);
                    } else {
                        self.select_chr_page(v, 0_u8, 0_u8);
                        self.select_chr_page(v, 1_u8, 1_u8);
                    }
                }
                self.sync_prg(v);
            }
            20736 => {
                self.reg[1_usize] = data;
                if data == 6 {
                    let mut prg_count_0: u16 = v.rom.prg_rom_size / 2;
                    if prg_count_0 == 0 {
                        prg_count_0 = 1_u16;
                    }
                    v.load_prgrom_32k(0_u8, 3 % prg_count_0);
                }
            }
            20992 => {
                self.reg[2_usize] = data;
                self.sync_prg(v);
            }
            21248 => {
                self.reg[3_usize] = data;
            }
            _ => {}
        };
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        let m = &*self;
        match address & 0x7700 {
            20736 => (m.reg[3_usize] | m.reg[1_usize] | m.reg[0_usize]) | m.reg[2_usize] ^ 0xff,
            21760 => {
                (if m.toggle != 0 {
                    (m.reg[3_usize] | m.reg[0_usize]) as u32
                } else {
                    0_u32
                }) as u8
            }
            _ => 4_u8,
        }
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if self.reg[0_usize] & 0x80 == 0 {
            return;
        }
        if v.scanline == 127 {
            if v.rom.chr_rom_size > 0 {
                v.load_chrrom_4k(0_u8, 1_u16);
                v.load_chrrom_4k(1_u8, 1_u16);
            } else {
                self.select_chr_page(v, 0_u8, 1_u8);
                self.select_chr_page(v, 1_u8, 1_u8);
            }
        } else if v.scanline == 239 {
            if v.rom.chr_rom_size > 0 {
                v.load_chrrom_4k(0_u8, 0_u16);
                v.load_chrrom_4k(1_u8, 0_u16);
            } else {
                self.select_chr_page(v, 0_u8, 0_u8);
                self.select_chr_page(v, 1_u8, 0_u8);
            }
        }
    }
}
pub fn nes_mapper163_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
