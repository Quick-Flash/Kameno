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
pub struct Mapper75 {
    pub prg: [u8; 3],
    pub chr_lo: [u8; 2],
    pub chr_hi: [u8; 2],
}

pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper75 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper75 {
            prg: [0; 3],
            chr_lo: [0; 2],
            chr_hi: [0; 2],
        };
        let prg_banks: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 0_u16);
        v.load_prgrom_8k(2_u8, 0_u16);
        v.load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1));
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        } else {
            v.load_chrrom_4k(0_u8, 0_u16);
            v.load_chrrom_4k(1_u8, 0_u16);
        }
        let mirror_type = if v.rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        };
        v.screen_mirrors(mirror_type);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf000 {
            32768 => {
                self.prg[0] = data & 0xf;
                v.load_prgrom_8k(0_u8, u16::from(self.prg[0]));
            }
            36864 => {
                v.screen_mirrors(if data & 1 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                });
                let m = &mut *self;
                m.chr_hi[0] = (data >> 1) & 1;
                m.chr_hi[1] = (data >> 2) & 1;
                if v.rom.chr_rom_size > 0 {
                    let m = &*self;
                    v.load_chrrom_4k(0_u8, u16::from((m.chr_hi[0] << 4) | m.chr_lo[0]));
                    let m = &*self;
                    v.load_chrrom_4k(1_u8, u16::from((m.chr_hi[1] << 4) | m.chr_lo[1]));
                }
            }
            40960 => {
                self.prg[1] = data & 0xf;
                v.load_prgrom_8k(1_u8, u16::from(self.prg[1]));
            }
            49152 => {
                self.prg[2] = data & 0xf;
                v.load_prgrom_8k(2_u8, u16::from(self.prg[2]));
            }
            57344 => {
                self.chr_lo[0] = data & 0xf;
                if v.rom.chr_rom_size > 0 {
                    let m = &*self;
                    v.load_chrrom_4k(0_u8, u16::from((m.chr_hi[0] << 4) | m.chr_lo[0]));
                }
            }
            61440 => {
                self.chr_lo[1] = data & 0xf;
                if v.rom.chr_rom_size > 0 {
                    let m = &*self;
                    v.load_chrrom_4k(1_u8, u16::from((m.chr_hi[1] << 4) | m.chr_lo[1]));
                }
            }
            _ => {}
        };
    }
}
pub fn nes_mapper75_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
