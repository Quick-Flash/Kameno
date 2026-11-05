/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper46 {
    pub outer_prg: u8,
    pub outer_chr: u8,
    pub inner_prg: u8,
    pub inner_chr: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper46 {
    fn update(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let prg: u16 = (u16::from(state.outer_prg) << 1) | (u16::from(state.inner_prg) & 1);
        let chr: u8 = (state.outer_chr << 1) | (state.inner_chr & 1);
        v.load_prgrom_32k(0_u8, prg);
        if v.rom.chr_rom_size != 0 {
            v.load_chrrom_8k(0_u8, chr as u16);
        }
    }
}
impl MapperHooks for Mapper46 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper46 {
            outer_prg: 0,
            outer_chr: 0,
            inner_prg: 0,
            inner_chr: 0,
        };
        self.update(v);
    }

    fn sram(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let m = &mut *self;
        m.outer_prg = data & 0xf;
        m.outer_chr = (data >> 4) & 0xf;
        self.update(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let m = &mut *self;
        m.inner_prg = data & 0x1;
        m.inner_chr = (data >> 4) & 1;
        self.update(v);
    }
}
pub fn nes_mapper46_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
