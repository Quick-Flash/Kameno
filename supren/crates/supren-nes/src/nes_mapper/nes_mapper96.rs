/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper96 {
    pub prg_bank: u8,
    pub outer_chr: u8,
    pub inner_chr: u8,
    pub last_addr: u16,
}
pub const NES_STATE_ERR_IO: i32 = -(3_i32);
pub const NES_OK: i32 = 0_i32;
pub const MAPPER96_CHR_RAM_SIZE: i32 = 0x8000_i32;
impl Mapper96 {
    fn update_chr(&self, v: &mut MapperView<'_>) {
        let register = &*self;
        let page0 = usize::from((register.outer_chr | register.inner_chr) & 0x7);
        let page1 = usize::from((register.outer_chr | 0x3) & 0x7);
        v.ppu
            .banks
            .pattern
            .fill(crate::nes::PpuPatternBank::Delegated);
        for index in 0..4 {
            let page_offset = index * 1024;
            v.chr_offsets[index] = (page0 * 4096 + page_offset) as u32;
            v.chr_offsets[index + 4] = (page1 * 4096 + page_offset) as u32;
        }
    }
}
impl MapperHooks for Mapper96 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper96 {
            prg_bank: 0,
            outer_chr: 0,
            inner_chr: 0,
            last_addr: 0,
        };
        v.load_prgrom_32k(0_u8, 0_u16);
        self.update_chr(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, mut data: u8) {
        data = (data as i32
            & v.prg_bank_byte(
                usize::from((address >> 13) & 0x3),
                usize::from(address & 0x1fff),
            )
            .unwrap_or(0xff) as i32) as u8;
        v.load_prgrom_32k(0_u8, u16::from(data & 0x3));
        let m = &mut *self;
        m.prg_bank = data & 0x3;
        m.outer_chr = data & 0x4;
        self.update_chr(v);
    }

    fn render_screen(&mut self, v: &mut MapperView<'_>, mode: u8) {
        if mode != 1 {
            return;
        }
        let addr: u16 = v.ppu.v.bits();
        let changed = {
            let register = &mut *self;
            let changed = if addr & 0x3000 == 0x2000 {
                let inner = ((addr >> 8) & 0x3) as u8;
                if inner != register.inner_chr {
                    register.inner_chr = inner;
                    true
                } else {
                    false
                }
            } else {
                false
            };
            register.last_addr = addr;
            changed
        };
        if changed {
            self.update_chr(v);
        }
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_chr(v);
    }
}

pub fn nes_mapper96_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_render_screen = Some(crate::hooks::RenderScreenHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
