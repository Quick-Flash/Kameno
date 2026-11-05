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
pub struct Mapper112 {
    pub reg_select: u8,
    pub prg: [u8; 2],
    pub chr: [u8; 6],
}
pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper112 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper112 {
            reg_select: 0,
            prg: [0; 2],
            chr: [0; 6],
        };
        let prg_banks: u16 = u16::from(v.rom.prg_rom_size).wrapping_mul(2);
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 1_u16);
        v.load_prgrom_8k(2_u8, prg_banks.wrapping_sub(2));
        v.load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1));
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        } else {
            v.load_chrrom_1k(0_u8, 0_u16);
            v.load_chrrom_1k(1_u8, 1_u16);
            v.load_chrrom_1k(2_u8, 0_u16);
            v.load_chrrom_1k(3_u8, 1_u16);
            let mut i: i32 = 4_i32;
            while i < 8_i32 {
                v.load_chrrom_1k(i as u8, 0_u16);
                i += 1;
            }
        };
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xe000 {
            32768 => {
                self.reg_select = data & 0x7;
            }
            40960 => match self.reg_select {
                0 => {
                    self.prg[0_usize] = data;
                    v.load_prgrom_8k(0_u8, self.prg[0_usize] as u16);
                }
                1 => {
                    self.prg[1_usize] = data;
                    v.load_prgrom_8k(1_u8, self.prg[1_usize] as u16);
                }
                2 => {
                    self.chr[0_usize] = data;
                    v.load_chrrom_1k(0_u8, u16::from(self.chr[0_usize].wrapping_mul(2)));
                    v.load_chrrom_1k(
                        1_u8,
                        u16::from(self.chr[0_usize].wrapping_mul(2).wrapping_add(1)),
                    );
                }
                3 => {
                    self.chr[1_usize] = data;
                    v.load_chrrom_1k(2_u8, u16::from(self.chr[1_usize].wrapping_mul(2)));
                    v.load_chrrom_1k(
                        3_u8,
                        u16::from(self.chr[1_usize].wrapping_mul(2).wrapping_add(1)),
                    );
                }
                4 => {
                    self.chr[2_usize] = data;
                    v.load_chrrom_1k(4_u8, self.chr[2_usize] as u16);
                }
                5 => {
                    self.chr[3_usize] = data;
                    v.load_chrrom_1k(5_u8, self.chr[3_usize] as u16);
                }
                6 => {
                    self.chr[4_usize] = data;
                    v.load_chrrom_1k(6_u8, self.chr[4_usize] as u16);
                }
                7 => {
                    self.chr[5_usize] = data;
                    v.load_chrrom_1k(7_u8, self.chr[5_usize] as u16);
                }
                _ => {}
            },
            57344 if v.rom.four_screen == 0 => {
                v.screen_mirrors(if data & 1 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                });
            }
            _ => {}
        };
    }
}
pub fn nes_mapper112_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
