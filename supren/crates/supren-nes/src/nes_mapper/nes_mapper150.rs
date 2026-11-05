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
pub struct Mapper150 {
    pub regs: [u8; 8],
    pub current: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper150 {
    fn update(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let chr_page: u8 = (m.regs[4_usize] & 0x1) << 2 | m.regs[6_usize] & 0x3;
        v.load_prgrom_32k(0_u8, u16::from(m.regs[5_usize] & 0x3));
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, chr_page as u16);
        }
        if v.rom.four_screen == 0 {
            match (m.regs[7_usize] >> 1) & 0x3 {
                0 => v.screen_mirrors(NES_MIRROR_MAPPER),
                1 => {
                    v.screen_mirrors(NES_MIRROR_HORIZONTAL);
                }
                2 => {
                    v.screen_mirrors(NES_MIRROR_VERTICAL);
                }
                _ => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
                }
            }
        }
    }
    fn mapper150_write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xc101 {
            16640 => {
                self.current = data & 0x7;
            }
            16641 => {
                let m = &mut *self;
                m.regs[m.current as usize] = data & 0x7;
                self.update(v);
            }
            _ => {}
        };
    }
    fn ns_mapper150_read(&self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        if address & 0xc101 == 0x4101 {
            let m = &*self;
            return 0xf8 | m.regs[m.current as usize] & 0x7;
        }
        0_u8
    }
}
impl MapperHooks for Mapper150 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper150 {
            regs: [0; 8],
            current: 0,
        };
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.mapper150_write(v, address, data);
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.mapper150_write(v, address, data);
    }

    fn read_apu(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        self.ns_mapper150_read(v, address)
    }

    fn read_sram(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        self.ns_mapper150_read(v, address)
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update(v);
    }
}
pub fn nes_mapper150_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
