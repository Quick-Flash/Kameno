/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper136 {
    pub regs: [u8; 8],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper136 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let mut prg32: u8 = m.prg_bank_count / 4;
        let mut chr8: u8 = m.chr_bank_count / 8;
        if prg32 == 0 {
            prg32 = 1_u8;
        }
        if chr8 == 0 {
            chr8 = 1_u8;
        }
        v.load_prgrom_32k(0_u8, u16::from((m.regs[4_usize] & 0x3) % prg32));
        v.load_chrrom_8k(0_u8, u16::from((m.regs[0_usize] & 0x7) % chr8));
    }
}
impl MapperHooks for Mapper136 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper136 {
            regs: [0; 8],
            reg_sel: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        self.update_banks(v);
    }

    fn apu(&mut self, _v: &mut MapperView<'_>, address: u16, _data: u8) {
        self.reg_sel = (address & 0x7) as u8;
    }

    fn sram(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let m = &mut *self;
        m.regs[m.reg_sel as usize] = data;
        self.update_banks(v);
    }
}
pub fn nes_mapper136_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    NES_OK
}
