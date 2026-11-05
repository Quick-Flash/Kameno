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
pub struct Mapper32 {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub prg_mode: u8,
    pub prg_bank_count: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper32 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let last = self.prg_bank_count.wrapping_sub(1);
        let slast = self.prg_bank_count.wrapping_sub(2);
        if self.prg_mode == 0 {
            let m = &*self;
            v.load_prgrom_8k(0_u8, u16::from(m.prg[0]) % u16::from(m.prg_bank_count));
            let m = &*self;
            v.load_prgrom_8k(1_u8, u16::from(m.prg[1]) % u16::from(m.prg_bank_count));
            v.load_prgrom_8k(2_u8, u16::from(slast));
            v.load_prgrom_8k(3_u8, u16::from(last));
        } else {
            v.load_prgrom_8k(0_u8, u16::from(slast));
            let m = &*self;
            v.load_prgrom_8k(1_u8, u16::from(m.prg[1]) % u16::from(m.prg_bank_count));
            let m = &*self;
            v.load_prgrom_8k(2_u8, u16::from(m.prg[0]) % u16::from(m.prg_bank_count));
            v.load_prgrom_8k(3_u8, u16::from(last));
        };
    }
}
impl MapperHooks for Mapper32 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper32 {
            prg: [0; 2],
            chr: [0; 8],
            mirror: 0,
            prg_mode: 0,
            prg_bank_count: 0,
        };
        self.prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2) as u8;
        let last = self.prg_bank_count.wrapping_sub(1);
        let slast = self.prg_bank_count.wrapping_sub(2);
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 0_u16);
        v.load_prgrom_8k(2_u8, u16::from(slast));
        v.load_prgrom_8k(3_u8, u16::from(last));
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        } else {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf000 {
            32768 => {
                self.prg[0] = data & 0x1f;
                self.update_prg(v);
            }
            36864 => {
                let m = &mut *self;
                m.mirror = data & 1;
                m.prg_mode = (data >> 1) & 1;
                if v.rom.four_screen == 0 {
                    let mirroring = if self.mirror != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    v.screen_mirrors(mirroring);
                }
                self.update_prg(v);
            }
            40960 => {
                self.prg[1] = data & 0x1f;
                self.update_prg(v);
            }
            45056 => {
                let slot = (address & 0x7) as u8;
                self.chr[slot as usize] = data;
                if v.rom.chr_rom_size != 0 {
                    let chr_banks = v.rom.chr_rom_size.wrapping_mul(8);
                    v.load_chrrom_1k(slot, u16::from(self.chr[usize::from(slot)]) % chr_banks);
                }
            }
            _ => {}
        };
    }
}
pub fn nes_mapper32_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
