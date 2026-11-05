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
pub struct Mapper226 {
    pub reg0: u8,
    pub reg1: u8,
}
pub const NES_OK: i32 = 0_i32;
fn mapper226_prg_page(state: Mapper226) -> u16 {
    u16::from(state.reg0 & 0x1f)
        | (u16::from(state.reg0 & 0x80) >> 2)
        | (u16::from(state.reg1 & 1) << 6)
}
impl Mapper226 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let total: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        let page: u16 = mapper226_prg_page(state);
        if state.reg0 & 0x20 != 0 {
            let bank: u16 = page % total;
            v.load_prgrom_16k(0_u8, bank);
            v.load_prgrom_16k(1_u8, bank);
        } else {
            let bank_0: u16 = (page & 0xfe) % total;
            v.load_prgrom_16k(0_u8, bank_0);
            v.load_prgrom_16k(
                1_u8,
                (bank_0 as u32)
                    .wrapping_add(1_u32)
                    .wrapping_rem(total as u32) as u16,
            );
        };
    }
}
impl MapperHooks for Mapper226 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper226 { reg0: 0, reg1: 0 };
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, 1_u16);
        v.load_chrrom_8k(0_u8, 0_u16);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        if address & 0x1 != 0 {
            m.reg1 = data;
        } else {
            m.reg0 = data;
        }
        self.update_prg(v);
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if self.reg0 & 0x40 != 0 {
                    NES_MIRROR_VERTICAL as i32
                } else {
                    NES_MIRROR_HORIZONTAL as i32
                }) as u32,
            );
        }
    }
}
pub fn nes_mapper226_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
