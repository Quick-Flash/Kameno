/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper193;
impl MapperHooks for Mapper193 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let prg8k: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, prg8k.wrapping_sub(3));
        v.load_prgrom_8k(2_u8, prg8k.wrapping_sub(2));
        v.load_prgrom_8k(3_u8, prg8k.wrapping_sub(1));
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_1k(0_u8, 0_u16);
            v.load_chrrom_1k(1_u8, 1_u16);
            v.load_chrrom_1k(2_u8, 2_u16);
            v.load_chrrom_1k(3_u8, 3_u16);
            v.load_chrrom_1k(4_u8, 0_u16);
            v.load_chrrom_1k(5_u8, 1_u16);
            v.load_chrrom_1k(6_u8, 0_u16);
            v.load_chrrom_1k(7_u8, 1_u16);
        }
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let base: u16;
        match address & 0x3 {
            0 => {
                if v.rom.chr_rom_size == 0 {
                    return;
                }
                base = (u16::from(data) >> 2).wrapping_mul(4);
                v.load_chrrom_1k(0_u8, base);
                v.load_chrrom_1k(1_u8, base.wrapping_add(1));
                v.load_chrrom_1k(2_u8, base.wrapping_add(2));
                v.load_chrrom_1k(3_u8, base.wrapping_add(3));
            }
            1 => {
                if v.rom.chr_rom_size == 0 {
                    return;
                }
                base = (u16::from(data) >> 1).wrapping_mul(2);
                v.load_chrrom_1k(4_u8, base);
                v.load_chrrom_1k(5_u8, base.wrapping_add(1));
            }
            2 => {
                if v.rom.chr_rom_size == 0 {
                    return;
                }
                base = (u16::from(data) >> 1).wrapping_mul(2);
                v.load_chrrom_1k(6_u8, base);
                v.load_chrrom_1k(7_u8, base.wrapping_add(1));
            }
            3 => {
                v.load_prgrom_8k(0_u8, data as u16);
            }
            _ => {}
        };
    }
}
pub fn nes_mapper193_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    NES_OK
}
