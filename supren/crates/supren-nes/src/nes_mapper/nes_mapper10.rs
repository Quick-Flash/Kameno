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
pub struct Mapper10 {
    pub prg_bank: u8,
    pub chr_bank: [[u8; 2]; 2],
    pub latch: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
impl Mapper10 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let num_16k = v.rom.prg_rom_size;
        let bank = self.prg_bank;
        v.load_prgrom_16k(0_u8, u16::from(bank) % num_16k);
        v.load_prgrom_16k(1_u8, num_16k.wrapping_sub(1));
    }
}
impl MapperHooks for Mapper10 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper10 {
            prg_bank: 0,
            chr_bank: [[0; 2]; 2],
            latch: [1; 2],
        };
        self.update_prg(v);
        v.load_chrrom_4k(
            0_u8,
            u16::from(self.chr_bank[0][usize::from(self.latch[0])]),
        );
        v.load_chrrom_4k(
            1_u8,
            u16::from(self.chr_bank[1][usize::from(self.latch[1])]),
        );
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
                self.prg_bank = data & 0x0f;
                self.update_prg(v);
            }
            45056 => {
                self.chr_bank[0][0] = data & 0x1f;
                if self.latch[0] == 0 {
                    v.load_chrrom_4k(0_u8, u16::from(self.chr_bank[0][0]));
                }
            }
            49152 => {
                self.chr_bank[0][1] = data & 0x1f;
                if self.latch[0] == 1 {
                    v.load_chrrom_4k(0_u8, u16::from(self.chr_bank[0][1]));
                }
            }
            53248 => {
                self.chr_bank[1][0] = data & 0x1f;
                if self.latch[1] == 0 {
                    v.load_chrrom_4k(1_u8, u16::from(self.chr_bank[1][0]));
                }
            }
            57344 => {
                self.chr_bank[1][1] = data & 0x1f;
                if self.latch[1] == 1 {
                    v.load_chrrom_4k(1_u8, u16::from(self.chr_bank[1][1]));
                }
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
        if (0x0fd8..=0x0fdf).contains(&address) {
            self.latch[0] = 0;
            v.load_chrrom_4k(0_u8, u16::from(self.chr_bank[0][0]));
        } else if (0x0fe8..=0x0fef).contains(&address) {
            self.latch[0] = 1;
            v.load_chrrom_4k(0_u8, u16::from(self.chr_bank[0][1]));
        } else if (0x1fd8..=0x1fdf).contains(&address) {
            self.latch[1] = 0;
            v.load_chrrom_4k(1_u8, u16::from(self.chr_bank[1][0]));
        } else if (0x1fe8..=0x1fef).contains(&address) {
            self.latch[1] = 1;
            v.load_chrrom_4k(1_u8, u16::from(self.chr_bank[1][1]));
        }
    }
}
pub fn nes_mapper10_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_ppu = Some(crate::hooks::PpuHook::Typed);
    nes.mapper.mapper_ppu_tile_min = 0xfd_u8;
    nes.mapper.mapper_ppu_tile_max = 0xfe_u8;
    NES_OK
}
