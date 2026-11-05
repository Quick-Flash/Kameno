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
pub struct Mapper230 {
    pub contra_mode: u8,
}
pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper230 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper230 { contra_mode: 0 };
        v.load_chrrom_8k(0_u8, 0_u16);
        self.contra_mode = 1_u8;
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, 7_u16);
        if v.rom.four_screen == 0 {
            v.screen_mirrors(NES_MIRROR_VERTICAL);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        if self.contra_mode != 0 {
            v.load_prgrom_16k(0_u8, u16::from(data & 0x7));
            return;
        }
        if data & 0x20 != 0 {
            let bank: u16 = (u16::from(data) & 0x1f).wrapping_add(8);
            v.load_prgrom_16k(0_u8, bank);
            v.load_prgrom_16k(1_u8, bank);
        } else {
            let bank_0: u16 = (u16::from(data) & 0x1e).wrapping_add(8);
            v.load_prgrom_16k(0_u8, bank_0);
            v.load_prgrom_16k(1_u8, bank_0.wrapping_add(1));
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if data & 0x40 != 0 {
                    NES_MIRROR_VERTICAL as i32
                } else {
                    NES_MIRROR_HORIZONTAL as i32
                }) as u32,
            );
        }
    }
}
pub fn nes_mapper230_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
