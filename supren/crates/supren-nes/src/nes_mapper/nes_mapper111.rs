/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper111 {
    pub reg: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper111 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let mut prg4: u8 = m.prg_bank_count / 4;
        let mut chr4: u8 = m.chr_bank_count / 4;
        if prg4 == 0 {
            prg4 = 1_u8;
        }
        if chr4 == 0 {
            chr4 = 1_u8;
        }
        v.load_prgrom_32k(0_u8, u16::from((m.reg & 0x1) % prg4));
        if m.chr_bank_count > 0 {
            v.load_chrrom_8k(
                0_u8,
                (u32::from(m.reg >> 4) & 0x1).wrapping_rem((chr4 as u32).wrapping_mul(2_u32)) as u8
                    as u16,
            );
        } else {
            v.load_chrrom_8k(0_u8, 0_u16);
        };
    }
}
impl MapperHooks for Mapper111 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper111 {
            reg: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        self.update_banks(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address == 0x5000 {
            self.reg = data;
            self.update_banks(v);
        }
    }
}
pub fn nes_mapper111_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    NES_OK
}
