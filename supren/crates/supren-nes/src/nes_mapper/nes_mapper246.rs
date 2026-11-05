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
pub struct Mapper246 {
    pub prg: [u8; 4],
    pub chr: [u8; 4],
}

pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper246 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper246 {
            prg: [0; 4],
            chr: [0; 4],
        };
        let last_prg: u16 = v.rom.prg_rom_size.wrapping_mul(2).wrapping_sub(1);
        v.load_prgrom_8k(0_u8, last_prg);
        v.load_prgrom_8k(1_u8, last_prg);
        v.load_prgrom_8k(2_u8, last_prg);
        v.load_prgrom_8k(3_u8, last_prg);
        if v.rom.chr_rom_size > 0 {
            let mut i: u8 = 0_u8;
            while i < 4 {
                v.load_chrrom_1k(i.wrapping_mul(2), 0_u16);
                v.load_chrrom_1k(i.wrapping_mul(2).wrapping_add(1), 1_u16);
                i = i.wrapping_add(1);
            }
        } else {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        v.screen_mirrors(NES_MIRROR_HORIZONTAL);
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address > 0x67ff {
            return;
        }
        let reg: u8 = (address & 7) as u8;
        let m = &mut *self;
        if reg <= 3 {
            m.prg[reg as usize] = data;
            v.load_prgrom_8k(reg, data as u16);
        } else {
            let slot: u8 = reg.wrapping_sub(4);
            m.chr[slot as usize] = data;
            if v.rom.chr_rom_size > 0 {
                v.load_chrrom_1k(slot.wrapping_mul(2), (data as u16).wrapping_mul(2));
                v.load_chrrom_1k(
                    slot.wrapping_mul(2).wrapping_add(1),
                    (data as u16).wrapping_mul(2).wrapping_add(1),
                );
            }
        };
    }
}
pub fn nes_mapper246_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    NES_OK
}
