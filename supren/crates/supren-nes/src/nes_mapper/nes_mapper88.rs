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
pub struct Mapper88 {
    pub reg_select: u8,
    pub chr: [u8; 6],
    pub prg: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper88 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper88 {
            reg_select: 0,
            chr: [0; 6],
            prg: [0; 2],
        };
        let prg_banks: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 0_u16);
        v.load_prgrom_8k(2_u8, u16::from(prg_banks.wrapping_sub(2) as u8));
        v.load_prgrom_8k(3_u8, u16::from(prg_banks.wrapping_sub(1) as u8));
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        } else {
            v.load_chrrom_1k(0_u8, 0_u16);
            v.load_chrrom_1k(1_u8, 1_u16);
            v.load_chrrom_1k(2_u8, 0_u16);
            v.load_chrrom_1k(3_u8, 1_u16);
            let mut i: i32 = 4_i32;
            while i < 8_i32 {
                v.load_chrrom_1k(i as u8, 0x40_u16);
                i += 1;
            }
        }
        let mirror_type = if v.rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        };
        v.screen_mirrors(mirror_type);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address & 1 != 0 {
            match self.reg_select {
                0 => {
                    self.chr[0_usize] = data;
                    v.load_chrrom_1k(0_u8, u16::from(self.chr[0_usize] & 0xfe));
                    v.load_chrrom_1k(1_u8, (u16::from(self.chr[0_usize]) & 0xfe).wrapping_add(1));
                }
                1 => {
                    self.chr[1_usize] = data;
                    v.load_chrrom_1k(2_u8, u16::from(self.chr[1_usize] & 0xfe));
                    v.load_chrrom_1k(3_u8, (u16::from(self.chr[1_usize]) & 0xfe).wrapping_add(1));
                }
                2 => {
                    self.chr[2_usize] = data;
                    v.load_chrrom_1k(4_u8, u16::from(self.chr[2_usize] | 0x40));
                }
                3 => {
                    self.chr[3_usize] = data;
                    v.load_chrrom_1k(5_u8, u16::from(self.chr[3_usize] | 0x40));
                }
                4 => {
                    self.chr[4_usize] = data;
                    v.load_chrrom_1k(6_u8, u16::from(self.chr[4_usize] | 0x40));
                }
                5 => {
                    self.chr[5_usize] = data;
                    v.load_chrrom_1k(7_u8, u16::from(self.chr[5_usize] | 0x40));
                }
                6 => {
                    self.prg[0_usize] = data;
                    v.load_prgrom_8k(0_u8, self.prg[0_usize] as u16);
                }
                7 => {
                    self.prg[1_usize] = data;
                    v.load_prgrom_8k(1_u8, self.prg[1_usize] as u16);
                }
                _ => {}
            }
        } else {
            self.reg_select = data & 0x7;
        };
    }
}
pub fn nes_mapper88_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
