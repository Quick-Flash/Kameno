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
pub struct Mapper154 {
    pub reg_select: u8,
    pub chr: [u8; 6],
    pub prg: [u8; 2],
    pub mirror: u8,
}
pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper154 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper154 {
            reg_select: 0,
            chr: [0; 6],
            prg: [0; 2],
            mirror: 0,
        };
        let last: u8 = v.rom.prg_rom_size.wrapping_mul(2).wrapping_sub(1) as u8;
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 0_u16);
        v.load_prgrom_8k(2_u8, u16::from(last.wrapping_sub(1)));
        v.load_prgrom_8k(3_u8, last as u16);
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
        v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let reg_select = self.reg_select;
        if address & 1 != 0 {
            match reg_select {
                0 => {
                    self.chr[0] = data;
                    v.load_chrrom_1k(0_u8, u16::from(data & 0xfe));
                    v.load_chrrom_1k(1_u8, (u16::from(data) & 0xfe).wrapping_add(1));
                }
                1 => {
                    self.chr[1] = data;
                    v.load_chrrom_1k(2_u8, u16::from(data & 0xfe));
                    v.load_chrrom_1k(3_u8, (u16::from(data) & 0xfe).wrapping_add(1));
                }
                2 => {
                    self.chr[2] = data;
                    v.load_chrrom_1k(4_u8, u16::from(data | 0x40));
                }
                3 => {
                    self.chr[3] = data;
                    v.load_chrrom_1k(5_u8, u16::from(data | 0x40));
                }
                4 => {
                    self.chr[4] = data;
                    v.load_chrrom_1k(6_u8, u16::from(data | 0x40));
                }
                5 => {
                    self.chr[5] = data;
                    v.load_chrrom_1k(7_u8, u16::from(data | 0x40));
                }
                6 => {
                    self.prg[0] = data;
                    v.load_prgrom_8k(0_u8, data as u16);
                }
                7 => {
                    self.prg[1] = data;
                    v.load_prgrom_8k(1_u8, data as u16);
                }
                _ => {}
            }
        } else {
            let m = &mut *self;
            m.reg_select = data & 0x7;
            m.mirror = (data >> 6) & 1;
            v.screen_mirrors(
                (if self.mirror != 0 {
                    NES_MIRROR_ONE_SCREEN1 as i32
                } else {
                    NES_MIRROR_ONE_SCREEN0 as i32
                }) as u32,
            );
        };
    }
}
pub fn nes_mapper154_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
