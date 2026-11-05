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
pub struct Mapper51 {
    pub bank: u8,
    pub mode: u8,
    pub window_page: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper51 {
    fn apply(&mut self, v: &mut MapperView<'_>) {
        if self.mode & 0x1 != 0 {
            v.load_prgrom_32k(0_u8, self.bank as u16);
            let m = &mut *self;
            m.window_page = 0x23 | ((m.bank as u16) << 2);
        } else {
            let m = &*self;
            v.load_prgrom_16k(0_u8, (m.bank as u16) << 1 | u16::from(m.mode) >> 1);
            v.load_prgrom_16k(1_u8, ((self.bank as u16) << 1) | 0x7);
            let m = &mut *self;
            m.window_page = 0x2f | ((m.bank as u16) << 2);
        }
        v.screen_mirrors(
            (if self.mode == 0x3 {
                NES_MIRROR_HORIZONTAL as i32
            } else {
                NES_MIRROR_VERTICAL as i32
            }) as u32,
        );
    }
    fn write_register(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address < 0x8000 {
            self.mode = (data >> 3) & 0x2 | (data >> 1) & 0x1;
        } else if (0xc000..=0xdfff).contains(&address) {
            let m = &mut *self;
            m.bank = data & 0xf;
            m.mode = (data >> 3) & 0x2 | m.mode & 0x1;
        } else {
            self.bank = data & 0xf;
        }
        self.apply(v);
    }
}
impl MapperHooks for Mapper51 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper51 {
            bank: 0,
            mode: 1,
            window_page: 0,
        };
        v.load_chrrom_8k(0_u8, 0_u16);
        self.apply(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.write_register(v, address, data);
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.write_register(v, address, data);
    }

    fn read_sram(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        let offset: u16 = address & 0x1fff;
        let total_8k: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        let mut page: u16 = self.window_page;
        if total_8k != 0 && page >= total_8k {
            page %= total_8k;
        }
        v.prg_rom_byte((usize::from(page) * 8192).wrapping_add(usize::from(offset)))
            .unwrap_or(0)
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.apply(v);
    }
}
pub fn nes_mapper51_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
