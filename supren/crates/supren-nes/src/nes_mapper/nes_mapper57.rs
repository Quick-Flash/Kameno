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
pub struct Mapper57 {
    pub reg: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
impl Mapper57 {
    fn update(&self, v: &mut MapperView<'_>) {
        let [reg0, reg1] = self.reg;
        if v.rom.four_screen == 0 {
            v.screen_mirrors(if reg1 & 0x8 != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            });
        }
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(
                0_u8,
                u16::from((reg0 & 0x40) >> 3) | (u16::from(reg0 | reg1) & 0x7),
            );
        }
        if reg1 & 0x10 != 0 {
            let bank: u16 = u16::from((reg1 >> 5) & 0x6);
            v.load_prgrom_16k(0_u8, bank);
            v.load_prgrom_16k(1_u8, bank.wrapping_add(1));
        } else {
            let bank_0: u16 = u16::from((reg1 >> 5) & 0x7);
            v.load_prgrom_16k(0_u8, bank_0);
            v.load_prgrom_16k(1_u8, bank_0);
        };
    }
}
impl MapperHooks for Mapper57 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper57 { reg: [0; 2] };
        self.update(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0x8800 {
            32768 => {
                self.reg[0_usize] = data;
            }
            34816 => {
                self.reg[1_usize] = data;
            }
            _ => return,
        }
        self.update(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update(v);
    }
}
pub fn nes_mapper57_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
