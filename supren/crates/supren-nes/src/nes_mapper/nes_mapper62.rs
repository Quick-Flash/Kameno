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
pub struct Mapper62 {
    pub bank: u8,
    pub mode: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper62 {
    fn sync(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let prg_page: u8 = ((state.mode & 0x3f00) >> 8 | state.mode & 0x40) as u8;
        let chr_page: u8 = ((state.mode & 0x1f) << 2 | u16::from(state.bank & 0x3)) as u8;
        if state.mode & 0x20 != 0 {
            v.load_prgrom_16k(0_u8, prg_page as u16);
            v.load_prgrom_16k(1_u8, prg_page as u16);
        } else {
            v.load_prgrom_16k(0_u8, u16::from(prg_page & 0xfe));
            v.load_prgrom_16k(1_u8, u16::from(prg_page & 0xfe).wrapping_add(1));
        }
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, chr_page as u16);
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(if state.mode & 0x80 != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            });
        }
    }
}
impl MapperHooks for Mapper62 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper62 { bank: 0, mode: 0 };
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, 1_u16);
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(NES_MIRROR_VERTICAL);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        m.mode = address & 0x3fff;
        m.bank = data & 0x3;
        self.sync(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.sync(v);
    }
}
pub fn nes_mapper62_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
