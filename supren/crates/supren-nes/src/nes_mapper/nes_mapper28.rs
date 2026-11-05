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
pub struct Mapper28 {
    pub regs: [u8; 4],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper28 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let prg_mode = (m.regs[3] >> 2) & 0x3;
        let outer = m.regs[1].wrapping_mul(2);
        let inner = m.regs[3] & 0x0f;
        let prg16 = (m.prg_bank_count / 2).max(1);
        let prg32 = (prg16 / 2).max(1);
        match prg_mode {
            0 | 1 => {
                let bank = u16::from((outer | (inner >> 1)) % prg32);
                v.load_prgrom_32k(0_u8, bank);
            }
            2 => {
                v.load_prgrom_16k(0_u8, u16::from(outer % prg16));
                v.load_prgrom_16k(1_u8, u16::from((outer | prg16.wrapping_sub(1)) % prg16));
            }
            3 => {
                v.load_prgrom_16k(0_u8, u16::from((outer | inner) % prg16));
                v.load_prgrom_16k(1_u8, u16::from((outer | 0x0f) % prg16));
            }
            _ => {}
        }
        if m.chr_bank_count != 0 {
            let chr8 = (m.chr_bank_count / 8).max(1);
            v.load_chrrom_8k(0_u8, u16::from(m.regs[0] & 0x3) % u16::from(chr8));
        }
        if v.rom.four_screen == 0 {
            match m.regs[2] & 0x3 {
                0 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
                }
                1 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
                }
                2 => {
                    v.screen_mirrors(NES_MIRROR_VERTICAL);
                }
                _ => {
                    v.screen_mirrors(NES_MIRROR_HORIZONTAL);
                }
            }
        }
    }
}
impl MapperHooks for Mapper28 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper28 {
            regs: [0, 0, 0, 0xc],
            reg_sel: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        if m.chr_bank_count == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_banks(v);
    }

    fn apu(&mut self, _v: &mut MapperView<'_>, address: u16, data: u8) {
        if address == 0x5100 {
            self.reg_sel = data & 0x3;
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let m = &mut *self;
        let reg_sel = usize::from(m.reg_sel);
        m.regs[reg_sel] = data;
        self.update_banks(v);
    }
}
pub fn nes_mapper28_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
