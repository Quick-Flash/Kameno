/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper151 {
    pub prg: [u8; 3],
    pub chr: [u8; 2],
    pub mirror: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper151 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let last: u8 = m.prg_bank_count.wrapping_sub(1);
        v.load_prgrom_8k(0_u8, u16::from(m.prg[0_usize] % m.prg_bank_count));
        v.load_prgrom_8k(1_u8, u16::from(m.prg[1_usize] % m.prg_bank_count));
        v.load_prgrom_8k(2_u8, u16::from(m.prg[2_usize] % m.prg_bank_count));
        v.load_prgrom_8k(3_u8, last as u16);
        if m.chr_bank_count > 0 {
            let mut c4: u8 = m.chr_bank_count / 4;
            if c4 == 0 {
                c4 = 1_u8;
            }
            v.load_chrrom_4k(0_u8, u16::from(m.chr[0_usize] % c4));
            v.load_chrrom_4k(1_u8, u16::from(m.chr[1_usize] % c4));
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if m.mirror != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
impl MapperHooks for Mapper151 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper151 {
            prg: [0; 3],
            chr: [0; 2],
            mirror: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        if self.chr_bank_count == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf000 {
            32768 => {
                let m = &mut *self;
                m.prg[0_usize] = data & 0xf;
                m.mirror = data & 0x1;
                self.update_banks(v);
            }
            40960 => {
                self.prg[1_usize] = data & 0xf;
                self.update_banks(v);
            }
            49152 => {
                self.prg[2_usize] = data & 0xf;
                self.update_banks(v);
            }
            57344 => {
                self.chr[0_usize] = data & 0xf;
                self.update_banks(v);
            }
            61440 => {
                self.chr[1_usize] = data & 0xf;
                self.update_banks(v);
            }
            _ => {}
        };
    }
}
pub fn nes_mapper151_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
