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
pub struct Mapper33 {
    pub tc0690: u8,
}
pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper33 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper33 { tc0690: 0 };
        let prg_banks = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 1_u16);
        v.load_prgrom_8k(2_u8, prg_banks.wrapping_sub(2));
        v.load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1));
        v.load_chrrom_8k(0_u8, 0_u16);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xe003 {
            32768 => {
                v.load_prgrom_8k(0_u8, u16::from(data & 0x3f));
                if self.tc0690 == 0 && v.rom.four_screen == 0 {
                    let mt = if data & 0x40 != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    v.screen_mirrors(mt);
                }
            }
            32769 => {
                v.load_prgrom_8k(1_u8, u16::from(data & 0x3f));
            }
            32770 => {
                v.load_chrrom_1k(0_u8, u16::from(data).wrapping_mul(2));
                v.load_chrrom_1k(1_u8, u16::from(data).wrapping_mul(2).wrapping_add(1));
            }
            32771 => {
                v.load_chrrom_1k(2_u8, u16::from(data).wrapping_mul(2));
                v.load_chrrom_1k(3_u8, u16::from(data).wrapping_mul(2).wrapping_add(1));
            }
            40960 => {
                v.load_chrrom_1k(4_u8, u16::from(data));
            }
            40961 => {
                v.load_chrrom_1k(5_u8, u16::from(data));
            }
            40962 => {
                v.load_chrrom_1k(6_u8, u16::from(data));
            }
            40963 => {
                v.load_chrrom_1k(7_u8, u16::from(data));
            }
            57344 => {
                self.tc0690 = 1_u8;
                if v.rom.four_screen == 0 {
                    let mt_0 = if data & 0x40 != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    v.screen_mirrors(mt_0);
                }
            }
            _ => {}
        };
    }
}
pub fn nes_mapper33_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
