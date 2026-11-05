/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper133 {
    pub reg: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper133 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let reg = self.reg;
        v.load_prgrom_32k(0_u8, u16::from((reg >> 2) & 1));
        v.load_chrrom_8k(0_u8, u16::from(reg & 0x3));
    }
    fn apply(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address & 0x6100 != 0x4100 {
            return;
        }
        self.reg = data;
        self.update_banks(v);
    }
}
impl MapperHooks for Mapper133 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper133 {
            reg: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.apply(v, address, data);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.apply(v, address, data);
    }
}
pub fn nes_mapper133_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    NES_OK
}
