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
pub struct Mapper235 {
    pub cmd: u16,
    pub unrom_data: u8,
    pub unrom: u8,
    pub open_bus: u8,
    pub last_data: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper235 {
    fn sync(&mut self, v: &mut MapperView<'_>) {
        let m = *self;
        let prg_16k_pages: u16 = v.rom.prg_rom_size;
        if m.unrom != 0 {
            v.load_prgrom_16k(
                0_u8,
                prg_16k_pages.wrapping_sub(1) & 0xf8 | u16::from(m.unrom_data) & 0x7,
            );
            v.load_prgrom_16k(1_u8, prg_16k_pages.wrapping_sub(1) & 0xf8 | 0x7);
            if v.rom.four_screen == 0 {
                v.screen_mirrors(NES_MIRROR_VERTICAL);
            }
            self.open_bus = 0_u8;
            return;
        }
        let bank: u16 = (m.cmd & 0x300) >> 3 | m.cmd & 0x1f;
        if bank >= (v.rom.prg_rom_size >> 1) {
            self.open_bus = 1_u8;
            return;
        }
        self.open_bus = 0_u8;
        if m.cmd & 0x800 != 0 {
            let page: u16 = (bank << 1) | (m.cmd >> 12) & 0x1;
            v.load_prgrom_16k(0_u8, page);
            v.load_prgrom_16k(1_u8, page);
        } else {
            v.load_prgrom_32k(0_u8, bank);
        }
        if v.rom.four_screen == 0 {
            if m.cmd & 0x400 != 0 {
                v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
            } else {
                v.screen_mirrors(
                    (if (m.cmd >> 13) & 0x1 != 0 {
                        NES_MIRROR_HORIZONTAL as i32
                    } else {
                        NES_MIRROR_VERTICAL as i32
                    }) as u32,
                );
            }
        }
    }
}
impl MapperHooks for Mapper235 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper235 {
            cmd: 0,
            unrom_data: 0,
            unrom: 0,
            open_bus: 0,
            last_data: 0,
        };
        v.load_chrrom_8k(0_u8, 0_u16);
        self.sync(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        m.cmd = address;
        m.unrom_data = data;
        m.last_data = data;
        self.sync(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.sync(v);
    }
}
/// PRG read override: open bus after a write. The CPU calls it while
/// mapper 235 is selected.
pub(crate) fn nes_mapper_read_prg(mapper: &mut Mapper235, _address: u16) -> Option<u8> {
    if mapper.open_bus != 0 {
        mapper.open_bus = 0;
        return Some(mapper.last_data);
    }
    None
}
pub fn nes_mapper235_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}

#[cfg(test)]
mod tests {
    use super::{Mapper235, nes_mapper_read_prg};

    #[test]
    fn prg_open_bus_consumes_last_data_once() {
        let mut mapper = Mapper235 {
            cmd: 0,
            unrom_data: 0,
            unrom: 0,
            open_bus: 1,
            last_data: 0xa6,
        };

        assert_eq!(nes_mapper_read_prg(&mut mapper, 0x8123), Some(0xa6));
        assert_eq!(mapper.open_bus, 0);
        assert_eq!(nes_mapper_read_prg(&mut mapper, 0x8123), None);
    }
}
