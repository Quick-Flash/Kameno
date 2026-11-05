/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k, nes_load_prgrom_32k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper99_t {
    // SAFETY: see above.
    unsafe { s.mapper99() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper99_t {
    // SAFETY: see above.
    unsafe { s.mapper99_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper99_t {
    pub latch: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper99_update(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let prg_bank = if state.prg_bank_count > 0 {
        Some((u16::from(state.latch & 0x4)).wrapping_rem(u16::from(state.prg_bank_count)))
    } else {
        None
    };
    let chr_bank = if state.chr_bank_count > 0 {
        Some((u16::from((state.latch >> 2) & 0x1)).wrapping_rem(u16::from(state.chr_bank_count)))
    } else {
        None
    };
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    if let Some(bank) = prg_bank {
        nes_load_prgrom_8k(0_u8, bank, nes);
    }
    if let Some(bank) = chr_bank {
        nes_load_chrrom_8k(0_u8, bank, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper99_t {
            latch: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: nes.nes_rom.chr_rom_size as u8,
        };
        if state_ref(&nes.nes_mapper.state).chr_bank_count == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper99_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_io_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 != 0x4016_u32 {
            return;
        }
        let m = state(&mut nes.nes_mapper.state);
        let changed = m.latch != data;
        m.latch = data;
        if changed {
            mapper99_update(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper99_update(nes);
    }
}
pub unsafe fn nes_mapper99_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M99Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_io_write = Some(crate::hooks::IoWriteHook::M99IoWrite);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M99StateReapply);
    NES_OK
}
