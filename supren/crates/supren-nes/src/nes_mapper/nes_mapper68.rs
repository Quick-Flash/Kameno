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
pub struct Mapper68 {
    pub chr: [u8; 4],
    pub nt_bank: [u8; 2],
    pub prg: u8,
    pub nt_from_rom: u8,
    pub mirror_mode: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper68 {
    #[inline]
    fn load_chr2k(&self, v: &mut MapperView<'_>, slot: u8, bank: u8) {
        let num_1k: u16 = v.rom.chr_rom_size.wrapping_mul(8);
        if num_1k == 0 {
            return;
        }
        v.load_chrrom_1k(
            slot.wrapping_mul(2),
            (bank as u32)
                .wrapping_mul(2_u32)
                .wrapping_rem(num_1k as u32) as u16,
        );
        v.load_chrrom_1k(
            slot.wrapping_mul(2).wrapping_add(1),
            (bank as u32)
                .wrapping_mul(2_u32)
                .wrapping_add(1_u32)
                .wrapping_rem(num_1k as u32) as u16,
        );
    }
    fn update_nt(&self, v: &mut MapperView<'_>) {
        if self.nt_from_rom == 0 {
            match self.mirror_mode {
                0 => {
                    v.screen_mirrors(NES_MIRROR_HORIZONTAL);
                }
                1 => {
                    v.screen_mirrors(NES_MIRROR_VERTICAL);
                }
                2 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
                }
                3 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
                }
                _ => {}
            }
            return;
        }
        let num_1k: u16 = u16::from(v.rom.chr_rom_size).wrapping_mul(8);
        if num_1k == 0 {
            return;
        }
        let m = &*self;
        let p0 = u32::from(u16::from(m.nt_bank[0] & 0x7f) % num_1k) * 0x400;
        let p1 = u32::from(u16::from(m.nt_bank[1] & 0x7f) % num_1k) * 0x400;
        match self.mirror_mode {
            0 => {
                v.ppu.banks.nametable[1] = crate::nes::PpuNameBank::ChrRom(p0);
                v.ppu.banks.nametable[0] = crate::nes::PpuNameBank::ChrRom(p0);
                v.ppu.banks.nametable[3] = crate::nes::PpuNameBank::ChrRom(p1);
                v.ppu.banks.nametable[2] = crate::nes::PpuNameBank::ChrRom(p1);
            }
            1 => {
                v.ppu.banks.nametable[2] = crate::nes::PpuNameBank::ChrRom(p0);
                v.ppu.banks.nametable[0] = crate::nes::PpuNameBank::ChrRom(p0);
                v.ppu.banks.nametable[3] = crate::nes::PpuNameBank::ChrRom(p1);
                v.ppu.banks.nametable[1] = crate::nes::PpuNameBank::ChrRom(p1);
            }
            2 => {
                v.ppu
                    .banks
                    .nametable
                    .fill(crate::nes::PpuNameBank::ChrRom(p0));
            }
            3 => {
                v.ppu
                    .banks
                    .nametable
                    .fill(crate::nes::PpuNameBank::ChrRom(p1));
            }
            _ => {}
        }
    }
}
impl MapperHooks for Mapper68 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper68 {
            chr: [0; 4],
            nt_bank: [0; 2],
            prg: 0,
            nt_from_rom: 0,
            mirror_mode: 0,
        };
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, u16::from(v.rom.prg_rom_size).wrapping_sub(1));
        let mut i: u8 = 0_u8;
        while i < 4 {
            self.chr[i as usize] = i;
            self.load_chr2k(v, i, i);
            i = i.wrapping_add(1);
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
                self.chr[0_usize] = data;
                self.load_chr2k(v, 0_u8, data);
            }
            36864 => {
                self.chr[1_usize] = data;
                self.load_chr2k(v, 1_u8, data);
            }
            40960 => {
                self.chr[2_usize] = data;
                self.load_chr2k(v, 2_u8, data);
            }
            45056 => {
                self.chr[3_usize] = data;
                self.load_chr2k(v, 3_u8, data);
            }
            49152 => {
                self.nt_bank[0] = data | 0x80;
                if self.nt_from_rom != 0 {
                    self.update_nt(v);
                }
            }
            53248 => {
                self.nt_bank[1] = data | 0x80;
                if self.nt_from_rom != 0 {
                    self.update_nt(v);
                }
            }
            57344 => {
                let m = &mut *self;
                m.mirror_mode = data & 0x3;
                m.nt_from_rom = (data >> 4) & 1;
                self.update_nt(v);
            }
            61440 => {
                self.prg = data & 0xf;
                v.load_prgrom_16k(0_u8, (u16::from(self.prg) % v.rom.prg_rom_size) as u16);
            }
            _ => {}
        };
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_nt(v);
    }
}
pub fn nes_mapper68_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
