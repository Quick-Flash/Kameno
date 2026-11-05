/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper173 {
    pub regs: [u8; 4],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper173 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let mut prg32: u8 = state.prg_bank_count / 4;
        let mut chr8: u8 = state.chr_bank_count / 8;
        if prg32 == 0 {
            prg32 = 1_u8;
        }
        if chr8 == 0 {
            chr8 = 1_u8;
        }
        v.load_prgrom_32k(0_u8, u16::from((state.regs[1_usize] >> 2) % prg32));
        v.load_chrrom_8k(0_u8, u16::from((state.regs[0_usize] >> 2) % chr8));
    }
}
impl MapperHooks for Mapper173 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper173 {
            regs: [0; 4],
            reg_sel: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        self.update_banks(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address & 0xff == 0 {
            self.reg_sel = data & 0x3;
        } else if address & 0xff == 0x1 {
            let d: u8 = data.rotate_right(1);
            let m = &mut *self;
            let reg_sel = m.reg_sel;
            m.regs[reg_sel as usize] = d;
            self.update_banks(v);
        }
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, _address: u16) -> u8 {
        let d: u8 = self.regs[0_usize];
        d.rotate_left(1)
    }
}
pub fn nes_mapper173_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    NES_OK
}
