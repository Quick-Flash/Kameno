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
pub struct Mapper80 {
    pub chr: [u8; 6],
    pub prg: [u8; 3],
    pub mirror: u8,
}
pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper80 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper80 {
            chr: [0; 6],
            prg: [0; 3],
            mirror: 0,
        };
        let prg_banks: u8 = v.rom.prg_rom_size.wrapping_mul(2) as u8;
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 0_u16);
        v.load_prgrom_8k(2_u8, 0_u16);
        v.load_prgrom_8k(3_u8, u16::from(prg_banks.wrapping_sub(1)));
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address {
            32496 => {
                self.chr[0_usize] = data & 0x7f;
                if v.rom.chr_rom_size > 0 {
                    v.load_chrrom_1k(0_u8, self.chr[0_usize] as u16);
                    v.load_chrrom_1k(1_u8, u16::from(self.chr[0_usize].wrapping_add(1)));
                }
            }
            32497 => {
                self.chr[1_usize] = data & 0x7f;
                if v.rom.chr_rom_size > 0 {
                    v.load_chrrom_1k(2_u8, self.chr[1_usize] as u16);
                    v.load_chrrom_1k(3_u8, u16::from(self.chr[1_usize].wrapping_add(1)));
                }
            }
            32498 => {
                self.chr[2_usize] = data;
                if v.rom.chr_rom_size > 0 {
                    v.load_chrrom_1k(4_u8, self.chr[2_usize] as u16);
                }
            }
            32499 => {
                self.chr[3_usize] = data;
                if v.rom.chr_rom_size > 0 {
                    v.load_chrrom_1k(5_u8, self.chr[3_usize] as u16);
                }
            }
            32500 => {
                self.chr[4_usize] = data;
                if v.rom.chr_rom_size > 0 {
                    v.load_chrrom_1k(6_u8, self.chr[4_usize] as u16);
                }
            }
            32501 => {
                self.chr[5_usize] = data;
                if v.rom.chr_rom_size > 0 {
                    v.load_chrrom_1k(7_u8, self.chr[5_usize] as u16);
                }
            }
            32502 | 32503 => {
                self.mirror = data & 0x1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(
                        (if self.mirror != 0 {
                            NES_MIRROR_VERTICAL as i32
                        } else {
                            NES_MIRROR_HORIZONTAL as i32
                        }) as u32,
                    );
                }
            }
            32506 | 32507 => {
                self.prg[0_usize] = data & 0x3f;
                v.load_prgrom_8k(0_u8, self.prg[0_usize] as u16);
            }
            32508 | 32509 => {
                self.prg[1_usize] = data & 0x3f;
                v.load_prgrom_8k(1_u8, self.prg[1_usize] as u16);
            }
            32510 | 32511 => {
                self.prg[2_usize] = data & 0x3f;
                v.load_prgrom_8k(2_u8, self.prg[2_usize] as u16);
            }
            _ => {}
        };
    }
}
pub fn nes_mapper80_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    NES_OK
}
