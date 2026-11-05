/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper210 {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_APU_EXP_N163: i32 = 3_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper210 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let last: u16 = m.prg_bank_count.wrapping_sub(1);
        v.load_prgrom_8k(0_u8, u16::from(m.prg[0_usize]) % m.prg_bank_count);
        v.load_prgrom_8k(1_u8, u16::from(m.prg[1_usize]) % m.prg_bank_count);
        v.load_prgrom_8k(2_u8, u16::from(m.prg[2_usize]) % m.prg_bank_count);
        v.load_prgrom_8k(3_u8, last);
        if m.chr_bank_count > 0 {
            let mut i: u8 = 0_u8;
            while i < 8 {
                v.load_chrrom_1k(i, u16::from(m.chr[i as usize]) % m.chr_bank_count);
                i = i.wrapping_add(1);
            }
        }
    }
}
impl MapperHooks for Mapper210 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper210 {
            prg: [0; 3],
            chr: [0; 8],
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
        };
        if m.chr_bank_count == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        v.expansion_write(address, data);
        let m = &mut *self;
        if address < 0xc000 {
            let slot: u8 = ((address & 0x3800) >> 11) as u8;
            m.chr[slot as usize] = data;
        } else {
            match address & 0xf800 {
                57344 => {
                    m.prg[0_usize] = data & 0x3f;
                }
                59392 => {
                    m.prg[1_usize] = data & 0x3f;
                }
                61440 => {
                    m.prg[2_usize] = data & 0x3f;
                }
                _ => return,
            }
        }
        self.update_banks(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        v.expansion_write(address, data);
    }

    fn read_apu(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        v.expansion_read(address)
    }
}
pub fn nes_mapper210_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_audio = NES_APU_EXP_N163 as u8;
    NES_OK
}
