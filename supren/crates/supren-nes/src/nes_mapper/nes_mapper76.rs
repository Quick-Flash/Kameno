/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper76 {
    pub reg_select: u8,
    pub chr: [u8; 6],
    pub prg: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
impl Mapper76 {
    #[inline]
    fn load_chr_2k(&self, v: &mut MapperView<'_>, slot: u8, bank: u8) {
        let base: u16 = (bank as u16).wrapping_mul(2);
        v.load_chrrom_1k(slot.wrapping_mul(2), base);
        v.load_chrrom_1k(slot.wrapping_mul(2).wrapping_add(1), base.wrapping_add(1));
    }
}
impl MapperHooks for Mapper76 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper76 {
            reg_select: 0,
            chr: [0; 6],
            prg: [0; 2],
        };
        let last: u8 = v.rom.prg_rom_size.wrapping_mul(2).wrapping_sub(1) as u8;
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 1_u16);
        v.load_prgrom_8k(2_u8, u16::from(last.wrapping_sub(1)));
        v.load_prgrom_8k(3_u8, last as u16);
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        } else {
            let mut i: i32 = 0_i32;
            while i < 8_i32 {
                v.load_chrrom_1k(i as u8, 0_u16);
                i += 1;
            }
        };
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address & 1 != 0 {
            let bank: u8 = data & 0x3f;
            match self.reg_select {
                2 => {
                    self.chr[2_usize] = bank;
                    self.load_chr_2k(v, 0_u8, bank);
                }
                3 => {
                    self.chr[3_usize] = bank;
                    self.load_chr_2k(v, 1_u8, bank);
                }
                4 => {
                    self.chr[4_usize] = bank;
                    self.load_chr_2k(v, 2_u8, bank);
                }
                5 => {
                    self.chr[5_usize] = bank;
                    self.load_chr_2k(v, 3_u8, bank);
                }
                6 => {
                    self.prg[0_usize] = bank;
                    v.load_prgrom_8k(0_u8, bank as u16);
                }
                7 => {
                    self.prg[1_usize] = bank;
                    v.load_prgrom_8k(1_u8, bank as u16);
                }
                _ => {}
            }
        } else {
            self.reg_select = data & 0x7;
        };
    }
}
pub fn nes_mapper76_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
