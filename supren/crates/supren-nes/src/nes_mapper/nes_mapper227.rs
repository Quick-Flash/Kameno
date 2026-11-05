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
pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper227;
impl Mapper227 {
    fn nes_mapper_apply(&self, v: &mut MapperView<'_>, addr: u16) {
        let prg_bank: u16 = (addr >> 2) & 0x1f | (addr & 0x100) >> 3;
        let s_flag: u8 = (addr & 0x1) as u8;
        let l_flag: u8 = ((addr >> 9) & 0x1) as u8;
        let prg_mode: u8 = ((addr >> 7) & 0x1) as u8;
        if prg_mode != 0 {
            if s_flag != 0 {
                v.load_prgrom_32k(0_u8, (prg_bank & 0xfe) >> 1);
            } else {
                v.load_prgrom_16k(0_u8, prg_bank);
                v.load_prgrom_16k(1_u8, prg_bank);
            }
        } else {
            v.load_prgrom_16k(
                0_u8,
                (if s_flag != 0 {
                    prg_bank as u32 & 0x3e_u32
                } else {
                    prg_bank as u32
                }) as u16,
            );
            v.load_prgrom_16k(
                1_u8,
                (if l_flag != 0 {
                    prg_bank as u32 | 0x7_u32
                } else {
                    prg_bank as u32 & 0x38_u32
                }) as u16,
            );
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if addr & 0x2 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
impl MapperHooks for Mapper227 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_chrrom_8k(0_u8, 0_u16);
        self.nes_mapper_apply(v, 0x8000_u16);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, _data: u8) {
        self.nes_mapper_apply(v, address);
    }
}
pub fn nes_mapper227_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
