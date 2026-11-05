/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper231_register_t {
    // SAFETY: see above.
    unsafe { s.mapper231() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper231_register_t {
    // SAFETY: see above.
    unsafe { s.mapper231_ref() }
}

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
pub struct mapper231_register_t {
    pub last_addr: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper231_update(nes: &mut nes) {
    unsafe {
        let address = state_ref(&nes.nes_mapper.state).last_addr;
        let prg_bank: u8 =
            ((address as i32 >> 5_i32) as u32 & 0x1_u32 | address as u32 & 0x1e_u32) as u8;
        nes_load_prgrom_16k(0_u8, (prg_bank as u32 & 0x1e_u32) as u16, nes);
        nes_load_prgrom_16k(1_u8, prg_bank as u16, nes);
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(
                nes,
                (if address as u32 & 0x80_u32 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper231_register_t { last_addr: 0 };
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        mapper231_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, _data: u8) {
    unsafe {
        state(&mut nes.nes_mapper.state).last_addr = address;
        mapper231_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper231_update(nes);
    }
}
pub unsafe fn nes_mapper231_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M231Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M231Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M231StateReapply);
    NES_OK
}
