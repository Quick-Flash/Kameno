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
pub struct Mapper9 {
    pub prg: u8,
    pub creg: [u8; 4],
    pub latch0: u8,
    pub latch1: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper9 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let num_8k = v.rom.prg_rom_size.wrapping_mul(2);
        if num_8k < 4 {
            return;
        }
        v.load_prgrom_8k(0_u8, u16::from(self.prg) % num_8k);
        v.load_prgrom_8k(1_u8, num_8k.wrapping_sub(3) % num_8k);
        v.load_prgrom_8k(2_u8, num_8k.wrapping_sub(2) % num_8k);
        v.load_prgrom_8k(3_u8, num_8k.wrapping_sub(1));
    }
}
impl MapperHooks for Mapper9 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper9 {
            prg: 0,
            creg: [0; 4],
            latch0: 1,
            latch1: 1,
        };
        if v.rom.prg_rom_size.wrapping_mul(2) < 4 {
            return;
        }
        self.update_prg(v);
        let m = &*self;
        v.load_chrrom_4k(0_u8, u16::from(m.creg[usize::from(m.latch0 & 1)]));
        let m = &*self;
        v.load_chrrom_4k(1_u8, m.creg[2 + usize::from(m.latch1 & 1)] as u16);
        let mirror_type = if v.rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        };
        v.screen_mirrors(mirror_type);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf000 {
            40960 => {
                self.prg = data & 0x0f;
                self.update_prg(v);
            }
            45056 => {
                self.creg[0] = data & 0x1f;
                let m = &*self;
                v.load_chrrom_4k(0_u8, u16::from(m.creg[usize::from(m.latch0 & 1)]));
            }
            49152 => {
                self.creg[1] = data & 0x1f;
                let m = &*self;
                v.load_chrrom_4k(0_u8, m.creg[usize::from(m.latch0)] as u16);
            }
            53248 => {
                self.creg[2] = data & 0x1f;
                let m = &*self;
                v.load_chrrom_4k(1_u8, m.creg[2 + usize::from(m.latch1 & 1)] as u16);
            }
            57344 => {
                self.creg[3] = data & 0x1f;
                let m = &*self;
                v.load_chrrom_4k(1_u8, m.creg[2 + usize::from(m.latch1 & 1)] as u16);
            }
            61440 => {
                v.screen_mirrors(if data & 1 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                });
            }
            _ => {}
        };
    }

    #[inline(never)]
    fn ppu(&mut self, v: &mut MapperView<'_>, address: u16) {
        if address == 0x0fd8 {
            self.latch0 = 0_u8;
            v.load_chrrom_4k(0_u8, self.creg[0_usize] as u16);
        } else if address == 0x0fe8 {
            self.latch0 = 1_u8;
            v.load_chrrom_4k(0_u8, self.creg[1_usize] as u16);
        } else if (0x1fd8..=0x1fdf).contains(&address) {
            self.latch1 = 0_u8;
            v.load_chrrom_4k(1_u8, self.creg[2_usize] as u16);
        } else if (0x1fe8..=0x1fef).contains(&address) {
            self.latch1 = 1_u8;
            v.load_chrrom_4k(1_u8, self.creg[3_usize] as u16);
        }
    }
}
pub fn nes_mapper9_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_ppu = Some(crate::hooks::PpuHook::Typed);
    nes.mapper.mapper_ppu_tile_min = 0xfd_u8;
    nes.mapper.mapper_ppu_tile_max = 0xfe_u8;
    NES_OK
}
