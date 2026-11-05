/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper166 {
    pub regs: [u8; 4],
    pub accum: u8,
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper166 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let mut i: u8 = 0_u8;
        while i < 4 {
            v.load_prgrom_8k(
                i,
                (self.regs[i as usize] as u32).wrapping_rem(if self.prg_bank_count > 0 {
                    self.prg_bank_count as u32
                } else {
                    1_u32
                }) as u16,
            );
            i = i.wrapping_add(1);
        }
        if self.chr_bank_count > 0 {
            let mut chr8: u8 = self.chr_bank_count / 8;
            if chr8 == 0 {
                chr8 = 1_u8;
            }
            v.load_chrrom_8k(0_u8, u16::from(self.accum % chr8));
        }
    }
}
impl MapperHooks for Mapper166 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper166 {
            regs: [0; 4],
            accum: 0,
            reg_sel: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        if self.chr_bank_count == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xe000 {
            32768 => {
                let m = &mut *self;
                m.accum = (m.accum << 2) | data & 0x3;
                m.regs[0_usize] = m.accum & 0x1f;
                self.update_banks(v);
            }
            40960 => {
                let m = &mut *self;
                m.accum = (m.accum << 2) | data & 0x3;
                m.regs[1_usize] = m.accum & 0x1f;
                self.update_banks(v);
            }
            49152 => {
                self.regs[2_usize] = data & 0x1f;
                self.update_banks(v);
            }
            57344 => {
                self.regs[3_usize] = data & 0x1f;
                self.update_banks(v);
            }
            _ => {}
        };
    }
}
pub fn nes_mapper166_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
