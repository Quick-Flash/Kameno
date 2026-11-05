/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper11;
impl MapperHooks for Mapper11 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let prg_bank_count32 = v.rom.prg_rom_size / 2;
        let last = prg_bank_count32.saturating_sub(1);
        v.load_prgrom_32k(0_u8, last);
        if v.rom.chr_rom_size != 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let num_prg_banks = v.rom.prg_rom_size / 2;
        let num_chr_banks: u16 = v.rom.chr_rom_size;
        let prg = u16::from(data & 0x0f) % num_prg_banks.max(1);
        let chr = if num_chr_banks != 0 {
            u16::from((data >> 4) & 0x0f) % num_chr_banks
        } else {
            0
        };
        v.load_prgrom_32k(0_u8, prg);
        if num_chr_banks != 0 {
            v.load_chrrom_8k(0_u8, chr);
        }
    }
}
pub fn nes_mapper11_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
