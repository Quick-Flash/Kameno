/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper99 {
    pub latch: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper99 {
    fn update(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let prg_bank = if state.prg_bank_count > 0 {
            Some((u16::from(state.latch & 0x4)).wrapping_rem(u16::from(state.prg_bank_count)))
        } else {
            None
        };
        let chr_bank = if state.chr_bank_count > 0 {
            Some(
                (u16::from((state.latch >> 2) & 0x1)).wrapping_rem(u16::from(state.chr_bank_count)),
            )
        } else {
            None
        };
        v.load_prgrom_32k(0_u8, 0_u16);
        if let Some(bank) = prg_bank {
            v.load_prgrom_8k(0_u8, bank);
        }
        if let Some(bank) = chr_bank {
            v.load_chrrom_8k(0_u8, bank);
        }
    }
}
impl MapperHooks for Mapper99 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper99 {
            latch: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size as u8,
        };
        if self.chr_bank_count == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update(v);
    }

    fn io_write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address != 0x4016 {
            return;
        }
        let m = &mut *self;
        let changed = m.latch != data;
        m.latch = data;
        if changed {
            self.update(v);
        }
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update(v);
    }
}
pub fn nes_mapper99_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_io_write = Some(crate::hooks::IoWriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
