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
fn state(s: &mut MapperState) -> &mut mapper230_register_t {
    // SAFETY: see above.
    unsafe { s.mapper230() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper230_register_t {
    // SAFETY: see above.
    unsafe { s.mapper230_ref() }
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
pub struct mapper230_register_t {
    pub contra_mode: u8,
}
pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper230_register_t { contra_mode: 0 };
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        state(&mut nes.nes_mapper.state).contra_mode = 1_u8;
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_16k(1_u8, 7_u16, nes);
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).contra_mode != 0 {
            nes_load_prgrom_16k(0_u8, (data as u32 & 0x7_u32) as u16, nes);
            return;
        }
        if data as u32 & 0x20_u32 != 0 {
            let bank: u16 = (data as u32 & 0x1f_u32).wrapping_add(8_u32) as u16;
            nes_load_prgrom_16k(0_u8, bank, nes);
            nes_load_prgrom_16k(1_u8, bank, nes);
        } else {
            let bank_0: u16 = (data as u32 & 0x1e_u32).wrapping_add(8_u32) as u16;
            nes_load_prgrom_16k(0_u8, bank_0, nes);
            nes_load_prgrom_16k(1_u8, (bank_0 as u32).wrapping_add(1_u32) as u16, nes);
        }
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(
                nes,
                (if data as u32 & 0x40_u32 != 0 {
                    NES_MIRROR_VERTICAL as i32
                } else {
                    NES_MIRROR_HORIZONTAL as i32
                }) as u32,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(_nes: &mut nes) {}
pub unsafe fn nes_mapper230_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M230Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M230Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M230StateReapply);
    NES_OK
}
