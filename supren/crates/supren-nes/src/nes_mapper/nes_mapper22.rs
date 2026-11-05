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
pub struct Mapper22 {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper22 {
    #[inline]
    fn prg_bank(&self, v: &MapperView<'_>, bank: u8) -> u16 {
        let prg_banks = v.rom.prg_rom_size.wrapping_mul(2);
        if prg_banks == 0 {
            0
        } else {
            u16::from(bank) % prg_banks
        }
    }
    fn write_chr(&mut self, v: &mut MapperView<'_>, addr: u16, data: u8) {
        let m = &mut *self;
        if v.rom.chr_rom_size == 0 {
            return;
        }
        let nibble = (addr >> 1) & 1;
        let sub = addr & 1;
        let block = (addr >> 12).wrapping_sub(0xb);
        let idx = usize::from(block * 2 + sub);
        let ndata = (data >> 1) & 0x0f;
        if nibble == 0 {
            m.chr[idx] = (m.chr[idx] & 0xf0) | ndata;
        } else {
            m.chr[idx] = (m.chr[idx] & 0x0f) | (ndata << 4);
        }
        let chr_banks = v.rom.chr_rom_size.wrapping_mul(8);
        v.load_chrrom_1k(idx as u8, u16::from(self.chr[idx]) % chr_banks);
    }
}
impl MapperHooks for Mapper22 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper22 {
            prg: [0, 1],
            chr: [0; 8],
            mirror: 0,
        };
        let prg_banks = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0, self.prg_bank(v, self.prg[0]));
        v.load_prgrom_8k(1, self.prg_bank(v, self.prg[1]));
        v.load_prgrom_8k(2, prg_banks.wrapping_sub(2));
        v.load_prgrom_8k(3, prg_banks.wrapping_sub(1));
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0, 0);
        } else {
            for i in 0..8 {
                v.load_chrrom_1k(i, 0);
            }
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf000 {
            32768 => {
                self.prg[0] = data & 0x1f;
                v.load_prgrom_8k(0_u8, self.prg_bank(v, self.prg[0_usize]));
            }
            36864 => {
                self.mirror = data & 1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(if self.mirror != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    });
                }
            }
            40960 => {
                self.prg[1] = data & 0x1f;
                v.load_prgrom_8k(1_u8, self.prg_bank(v, self.prg[1_usize]));
            }
            45056 | 49152 | 53248 | 57344 => {
                self.write_chr(v, address, data);
            }
            _ => {}
        };
    }
}
pub fn nes_mapper22_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
