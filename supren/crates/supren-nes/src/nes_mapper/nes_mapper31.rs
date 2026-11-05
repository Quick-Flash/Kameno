/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;
use crate::nes::PrgBank;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper31 {
    pub regs: [u8; 8],
    pub prg_buf: [u8; 32768],
}
impl Mapper31 {
    fn load_4k(&mut self, v: &mut MapperView<'_>, slot: u8, page: u8) {
        let host = v.host;
        let prg_4k_count = u32::from(v.rom.prg_rom_size).wrapping_mul(4);
        let idx = u32::from(page) % prg_4k_count;
        let base = v.prg_base.wrapping_add(idx.wrapping_mul(4096));
        let start = usize::from(slot) * 4096;
        let m = &mut *self;
        m.regs[usize::from(slot)] = page;
        for (i, byte) in m.prg_buf[start..start + 4096].iter_mut().enumerate() {
            *byte = host.prg_read(base.wrapping_add(i as u32));
        }
    }
    fn sync_banks(&self, v: &mut MapperView<'_>) {
        for (bank, source) in v.cpu.prg_banks.iter_mut().enumerate() {
            *source = PrgBank::Mapper31(bank as u8);
        }
    }
}
impl MapperHooks for Mapper31 {
    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        let regs = self.regs;
        for i in 0..8_u8 {
            self.load_4k(v, i, regs[usize::from(i)]);
        }
        v.load_chrrom_8k(0_u8, 0_u16);
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        m.regs = [0; 8];
        m.prg_buf.fill(0);
        let prg_4k_count = u32::from(v.rom.prg_rom_size).wrapping_mul(4);
        for i in 0..8_u32 {
            let page = prg_4k_count.wrapping_sub(8).wrapping_add(i) % prg_4k_count;
            self.load_4k(v, i as u8, page as u8);
        }
        self.sync_banks(v);
        v.load_chrrom_8k(0_u8, 0_u16);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if (0x5000..=0x5fff).contains(&address) {
            let slot = (address & 0x7) as u8;
            self.load_4k(v, slot, data);
            self.sync_banks(v);
        }
    }
}
pub fn nes_mapper31_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    0_i32
}
