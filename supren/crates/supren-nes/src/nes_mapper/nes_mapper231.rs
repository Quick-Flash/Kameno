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
pub struct Mapper231 {
    pub last_addr: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper231 {
    fn update(&self, v: &mut MapperView<'_>) {
        let address = self.last_addr;
        let prg_bank: u8 = ((address >> 5) & 0x1 | address & 0x1e) as u8;
        v.load_prgrom_16k(0_u8, u16::from(prg_bank & 0x1e));
        v.load_prgrom_16k(1_u8, prg_bank as u16);
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if address & 0x80 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
impl MapperHooks for Mapper231 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper231 { last_addr: 0 };
        v.load_chrrom_8k(0_u8, 0_u16);
        self.update(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, _data: u8) {
        self.last_addr = address;
        self.update(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update(v);
    }
}
pub fn nes_mapper231_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
