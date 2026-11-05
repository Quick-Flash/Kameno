/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper104 {
    pub outer: u8,
    pub inner: u8,
    pub prg_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper104 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let mut prg16: u8 = m.prg_bank_count / 2;
        if prg16 == 0 {
            prg16 = 1_u8;
        }
        let base: u8 = (m.outer & 0x7) << 2;
        let bank0: u8 = (base | m.inner & 0x3) % prg16;
        let bank1: u8 = (base | 0x3) % prg16;
        v.load_prgrom_16k(0_u8, bank0 as u16);
        v.load_prgrom_16k(1_u8, bank1 as u16);
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }
}
impl MapperHooks for Mapper104 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper104 {
            outer: 0,
            inner: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
        };
        self.update_banks(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address == 0x5000 {
            self.outer = (data >> 4) & 0x7;
            self.update_banks(v);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.inner = data & 0x3;
        self.update_banks(v);
    }
}
pub fn nes_mapper104_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
