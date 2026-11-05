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
pub struct Mapper70 {
    pub mirroring_control: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper70 {
    fn uses_mirroring_control(&self, v: &MapperView<'_>) -> u8 {
        u8::from(v.rom.prg_rom_size <= 8)
    }
}
impl MapperHooks for Mapper70 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper70 {
            mirroring_control: 0,
        };
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, v.rom.prg_rom_size.wrapping_sub(1));
        v.load_chrrom_8k(0_u8, 0_u16);
        let mirror_type = if self.uses_mirroring_control(v) != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_AUTO
        };
        v.screen_mirrors(mirror_type);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let mirror_control: u8 = self.uses_mirroring_control(v);
        if mirror_control != 0 {
            if data & 0x80 != 0 {
                self.mirroring_control = 1_u8;
            }
            if self.mirroring_control != 0 {
                v.screen_mirrors(if data & 0x80 != 0 {
                    NES_MIRROR_ONE_SCREEN1
                } else {
                    NES_MIRROR_ONE_SCREEN0
                });
            }
        }
        v.load_prgrom_16k(
            0_u8,
            u16::from(data >> 4) & if mirror_control != 0 { 0x7 } else { 0xf },
        );
        v.load_chrrom_8k(0_u8, u16::from(data & 0x0f));
    }
}
pub fn nes_mapper70_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
