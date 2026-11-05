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
pub struct Mapper93;
impl Mapper93 {
    fn bus_conflict(&self, v: &MapperView<'_>, address: u16, mut data: u8) -> u8 {
        if let Some(byte) = v.prg_bank_byte(
            usize::from(address >> 13).wrapping_sub(4),
            usize::from(address & 0x1fff),
        ) {
            data &= byte;
        }
        data
    }
}
impl MapperHooks for Mapper93 {
    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        v.screen_mirrors(NES_MIRROR_AUTO);
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, v.rom.prg_rom_size.wrapping_sub(1));
        v.load_chrrom_8k(0_u8, 0_u16);
        v.screen_mirrors(NES_MIRROR_AUTO);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, mut data: u8) {
        data = self.bus_conflict(v, address, data);
        v.load_prgrom_16k(0_u8, u16::from((data >> 4) & 0x7));
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address == 0x6000 {
            v.load_prgrom_16k(0_u8, data as u16);
        }
    }
}
pub fn nes_mapper93_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    NES_OK
}
