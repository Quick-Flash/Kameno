/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper107;
impl MapperHooks for Mapper107 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let has_chr_rom = v.rom.chr_rom_size > 0;
        v.load_prgrom_32k(0_u8, 0_u16);
        if has_chr_rom {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let has_chr_rom = v.rom.chr_rom_size > 0;
        v.load_prgrom_32k(0_u8, u16::from(data & 0x3));
        if has_chr_rom {
            v.load_chrrom_8k(0_u8, u16::from((data >> 2) & 0x3));
        }
    }
}
pub fn nes_mapper107_init(nes: &mut Machine) -> i32 {
    let core = nes;
    core.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    core.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
