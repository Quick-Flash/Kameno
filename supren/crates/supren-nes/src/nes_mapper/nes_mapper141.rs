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
pub struct Mapper141 {
    pub regs: [u8; 8],
    pub reg_sel: u8,
    pub prg_bank_count32: u8,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper141 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        if m.prg_bank_count32 > 0 {
            let prg32: u8 = m.regs[5_usize] % m.prg_bank_count32;
            v.load_prgrom_32k(0_u8, prg32 as u16);
        }
        if m.chr_bank_count > 0 {
            let mut total_2k: u16 = m.chr_bank_count / 2;
            if total_2k == 0 {
                total_2k = 1_u16;
            }
            let chr_high: u8 = (m.regs[4_usize] & 0x7) << 3;
            let mut p: u8 = 0_u8;
            while p < 4 {
                let mut page: u16 =
                    (u16::from(chr_high | m.regs[p as usize] & 0x7) << 1) | u16::from(p) & 1;
                page %= total_2k;
                v.load_chrrom_1k(p.wrapping_mul(2), page.wrapping_mul(2));
                v.load_chrrom_1k(
                    p.wrapping_mul(2).wrapping_add(1),
                    page.wrapping_mul(2).wrapping_add(1),
                );
                p = p.wrapping_add(1);
            }
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if m.regs[4_usize] & 1 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
impl MapperHooks for Mapper141 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let prg_bank_count32 = (v.rom.prg_rom_size / 2) as u8;
        *self = Mapper141 {
            regs: [0; 8],
            reg_sel: 0,
            prg_bank_count32: if prg_bank_count32 == 0 {
                1
            } else {
                prg_bank_count32
            },
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
        };
        self.update_banks(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address & 0xff == 0 {
            self.reg_sel = data & 0x7;
        } else if address & 0xff == 0x1 {
            let m = &mut *self;
            m.regs[m.reg_sel as usize] = data;
            self.update_banks(v);
        }
    }
}
pub fn nes_mapper141_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    NES_OK
}
