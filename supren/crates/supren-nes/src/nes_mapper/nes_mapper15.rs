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
pub struct Mapper15;
impl Mapper15 {
    fn apply(&self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let b = data & 0x3f;
        let s = data >> 7;
        let m = (data >> 6) & 1;
        match address & 3 {
            0 => {
                v.load_prgrom_16k(0_u8, u16::from(b));
                v.load_prgrom_16k(1_u8, u16::from(b).wrapping_add(1));
            }
            1 => {
                v.load_prgrom_16k(0_u8, u16::from(b));
                v.load_prgrom_16k(1_u8, u16::from(b | 7));
            }
            2 => {
                let bank8 = u16::from(b).wrapping_mul(2).wrapping_add(u16::from(s));
                v.load_prgrom_8k(0_u8, bank8);
                v.load_prgrom_8k(1_u8, bank8);
                v.load_prgrom_8k(2_u8, bank8);
                v.load_prgrom_8k(3_u8, bank8);
            }
            _ => {
                v.load_prgrom_16k(0_u8, u16::from(b));
                v.load_prgrom_16k(1_u8, u16::from(b));
            }
        }
        v.screen_mirrors(if m != 0 {
            NES_MIRROR_HORIZONTAL
        } else {
            NES_MIRROR_VERTICAL
        });
    }
}
impl MapperHooks for Mapper15 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, 1_u16);
        v.load_chrrom_8k(0_u8, 0_u16);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.apply(v, address, data);
    }
}
pub fn nes_mapper15_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
