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
pub struct Mapper255 {
    pub prg: u8,
    pub chr: u8,
    pub mode: u8,
    pub mirr: u8,
    pub extra_ram: [u8; 4],
}
pub const NES_OK: i32 = 0_i32;
impl Mapper255 {
    fn sync(&self, v: &mut MapperView<'_>) {
        if self.mode != 0 {
            v.load_prgrom_16k(0_u8, self.prg as u16);
            v.load_prgrom_16k(1_u8, self.prg as u16);
        } else {
            v.load_prgrom_32k(0_u8, u16::from(self.prg >> 1));
        }
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, self.chr as u16);
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if self.mirr != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
impl MapperHooks for Mapper255 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper255 {
            prg: 0,
            chr: 0,
            mode: 0,
            mirr: 0,
            extra_ram: [0; 4],
        };
        self.sync(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, _data: u8) {
        let m = &mut *self;
        let bank: u8 = ((address >> 14) & 0x1) as u8;
        m.mirr = ((address >> 13) & 0x1) as u8;
        m.mode = ((address >> 12) & 0x1) as u8;
        m.chr = (address & 0x3f | u16::from(bank << 6)) as u8;
        m.prg = ((address >> 6) & 0x3f | u16::from(bank << 6)) as u8;
        self.sync(v);
    }

    fn apu(&mut self, _v: &mut MapperView<'_>, address: u16, data: u8) {
        if address & 0x800 != 0 {
            self.extra_ram[usize::from(address & 0x3)] = data & 0xf;
        }
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        if address & 0x800 != 0 {
            return self.extra_ram[usize::from(address & 0x3)];
        }
        0_u8
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.sync(v);
    }
}
pub fn nes_mapper255_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
