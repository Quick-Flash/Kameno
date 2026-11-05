/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper144 {
    pub reg: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper144 {
    fn sync(&self, v: &mut MapperView<'_>) {
        let prg_count32: u16 = v.rom.prg_rom_size >> 1;
        if prg_count32 > 0 {
            v.load_prgrom_32k(
                0_u8,
                u16::from(((u16::from(self.reg) & 0xf) % prg_count32) as u8),
            );
        }
        if v.rom.chr_rom_size > 0 {
            let chr_count: u16 = v.rom.chr_rom_size;
            v.load_chrrom_8k(
                0_u8,
                ((((u16::from(self.reg) >> 4) & 0xf) % chr_count) as u8) as u16,
            );
        }
    }
}
impl MapperHooks for Mapper144 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper144 { reg: 0 };
        v.load_prgrom_32k(0_u8, 0_u16);
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address < 0xc000 {
            return;
        }
        self.reg = data;
        self.sync(v);
    }
}
pub fn nes_mapper144_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
