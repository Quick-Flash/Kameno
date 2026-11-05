/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper50 {
    pub prg_bank: u8,
    pub prg_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper50 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let last: u8 = state.prg_bank_count.wrapping_sub(1);
        v.load_prgrom_8k(0_u8, u16::from(state.prg_bank % state.prg_bank_count));
        v.load_prgrom_8k(1_u8, u16::from(8 % state.prg_bank_count));
        v.load_prgrom_8k(2_u8, u16::from(9 % state.prg_bank_count));
        v.load_prgrom_8k(3_u8, last as u16);
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }
}
impl MapperHooks for Mapper50 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let mut prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2) as u8;
        if prg_bank_count == 0 {
            prg_bank_count = 1_u8;
        }
        *self = Mapper50 {
            prg_bank: 0,
            prg_bank_count,
        };
        self.update_banks(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.prg_bank = (data & 0x8) >> 3 | (data & 0x20) >> 4;
        self.update_banks(v);
    }
}
pub fn nes_mapper50_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    NES_OK
}
