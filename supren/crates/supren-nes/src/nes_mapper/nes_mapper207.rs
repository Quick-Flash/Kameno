/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper207 {
    pub chr: [u8; 6],
    pub prg: [u8; 3],
    pub ram_permission: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper207 {
    fn update_chr(&self, v: &mut MapperView<'_>) {
        v.load_chrrom_1k(0_u8, self.chr[0_usize] as u16);
        v.load_chrrom_1k(1_u8, u16::from(self.chr[0_usize]).wrapping_add(1));
        v.load_chrrom_1k(2_u8, self.chr[1_usize] as u16);
        v.load_chrrom_1k(3_u8, u16::from(self.chr[1_usize]).wrapping_add(1));
        v.load_chrrom_1k(4_u8, self.chr[2_usize] as u16);
        v.load_chrrom_1k(5_u8, self.chr[3_usize] as u16);
        v.load_chrrom_1k(6_u8, self.chr[4_usize] as u16);
        v.load_chrrom_1k(7_u8, self.chr[5_usize] as u16);
    }
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let total_8k: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0_u8, self.prg[0_usize] as u16);
        v.load_prgrom_8k(1_u8, self.prg[1_usize] as u16);
        v.load_prgrom_8k(2_u8, self.prg[2_usize] as u16);
        v.load_prgrom_8k(
            3_u8,
            (if total_8k != 0 {
                total_8k.wrapping_sub(1) as u32
            } else {
                0_u32
            }) as u16,
        );
    }
    fn update_nt(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        if v.rom.four_screen != 0 {
            return;
        }
        let upper_page = usize::from(m.chr[0] >> 7);
        let lower_page = usize::from(m.chr[1] >> 7);
        let ppu = &mut v.ppu;
        ppu.banks.nametable[0] = crate::nes::PpuNameBank::Vram(upper_page as u8);
        ppu.banks.nametable[1] = crate::nes::PpuNameBank::Vram(upper_page as u8);
        ppu.banks.nametable[2] = crate::nes::PpuNameBank::Vram(lower_page as u8);
        ppu.banks.nametable[3] = crate::nes::PpuNameBank::Vram(lower_page as u8);
    }
}
impl MapperHooks for Mapper207 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper207 {
            chr: [0; 6],
            prg: [0, 1, 2],
            ram_permission: 0,
        };
        self.update_chr(v);
        self.update_prg(v);
        self.update_nt(v);
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        match address {
            32496 => {
                m.chr[0_usize] = data;
                self.update_chr(v);
                self.update_nt(v);
            }
            32497 => {
                m.chr[1_usize] = data;
                self.update_chr(v);
                self.update_nt(v);
            }
            32498 => {
                m.chr[2_usize] = data;
                self.update_chr(v);
            }
            32499 => {
                m.chr[3_usize] = data;
                self.update_chr(v);
            }
            32500 => {
                m.chr[4_usize] = data;
                self.update_chr(v);
            }
            32501 => {
                m.chr[5_usize] = data;
                self.update_chr(v);
            }
            32504 | 32505 => {
                m.ram_permission = data;
            }
            32506 | 32507 => {
                m.prg[0_usize] = data;
                self.update_prg(v);
            }
            32508 | 32509 => {
                m.prg[1_usize] = data;
                self.update_prg(v);
            }
            32510 | 32511 => {
                m.prg[2_usize] = data;
                self.update_prg(v);
            }
            32502 | 32503 | _ => {}
        };
    }

    fn read_sram(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        if address & 0xff00 != 0x7f00 || self.ram_permission != 0xa3 {
            return 0_u8;
        }
        v.host.ram_read(mapper207_ram_index(address))
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_chr(v);
        self.update_prg(v);
        self.update_nt(v);
    }
}
fn mapper207_ram_index(address: u16) -> u16 {
    0x1f00_u16.wrapping_add(address & 0x7f)
}
pub fn nes_mapper207_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
