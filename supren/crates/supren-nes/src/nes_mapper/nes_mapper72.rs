/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper72 {
    pub prg: u8,
    pub chr: u8,
}
pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper72 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper72 { prg: 0, chr: 0 };
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, u16::from(v.rom.prg_rom_size).wrapping_sub(1));
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        if data & 0x80 != 0 {
            self.prg = data & 0xf;
            v.load_prgrom_16k(0_u8, self.prg as u16);
        }
        if data & 0x40 != 0 {
            self.chr = data & 0xf;
            if v.rom.chr_rom_size > 0 {
                v.load_chrrom_8k(0_u8, self.chr as u16);
            }
        }
    }
}
pub fn nes_mapper72_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
