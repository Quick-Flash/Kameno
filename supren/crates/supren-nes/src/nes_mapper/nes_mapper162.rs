/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper162 {
    pub regs: [u8; 4],
    pub prg_page_count: u16,
    pub chr_page_count: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper162 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let mut page: u16;
        let m = &*self;
        match m.regs[3_usize] & 0x5 {
            0 => {
                page = u16::from(m.regs[0_usize]) & 0xc
                    | u16::from(m.regs[1_usize]) & 0x2
                    | (u16::from(m.regs[2_usize]) & 0xf) << 4;
            }
            1 => {
                page = u16::from(m.regs[0_usize]) & 0xc | (u16::from(m.regs[2_usize]) & 0xf) << 4;
            }
            4 => {
                page = u16::from(m.regs[0_usize]) & 0xe
                    | (u16::from(m.regs[1_usize]) >> 1) & 0x1
                    | (u16::from(m.regs[2_usize]) & 0xf) << 4;
            }
            _ => {
                page = u16::from(m.regs[0_usize]) & 0xf | (u16::from(m.regs[2_usize]) & 0xf) << 4;
            }
        }
        if m.prg_page_count != 0 {
            page %= m.prg_page_count;
        }
        v.load_prgrom_16k(0_u8, page.wrapping_mul(2));
        v.load_prgrom_16k(1_u8, page.wrapping_mul(2).wrapping_add(1));
        v.load_chrrom_8k(0_u8, 0_u16);
    }
}
impl MapperHooks for Mapper162 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper162 {
            regs: [0; 4],
            prg_page_count: 0,
            chr_page_count: 0,
        };
        self.prg_page_count = v.rom.prg_rom_size / 2;
        self.chr_page_count = v.rom.chr_rom_size;
        let m = &mut *self;
        m.regs[0_usize] = 3_u8;
        m.regs[1_usize] = 0_u8;
        m.regs[2_usize] = 0_u8;
        m.regs[3_usize] = 7_u8;
        self.update_banks(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.regs[usize::from((address >> 8) & 0x3)] = data;
        self.update_banks(v);
    }
}
pub fn nes_mapper162_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    NES_OK
}
