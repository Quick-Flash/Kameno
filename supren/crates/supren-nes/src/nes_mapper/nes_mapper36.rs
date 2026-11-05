/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper36 {
    pub reg: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper36 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let prg32 = (state.prg_bank_count / 4).max(1);
        let chr8 = (state.chr_bank_count / 8).max(1);
        v.load_prgrom_32k(0_u8, u16::from((state.reg >> 6) & 1) % u16::from(prg32));
        v.load_chrrom_8k(0_u8, u16::from((state.reg >> 4) & 1) % u16::from(chr8));
    }
}
impl MapperHooks for Mapper36 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper36 {
            reg: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.reg = data;
        self.update_banks(v);
    }
}
pub fn nes_mapper36_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
