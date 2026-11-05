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
fn state(s: &mut MapperState) -> &mut mapper242_t {
    // SAFETY: see above.
    unsafe { s.mapper242() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper242_t {
    // SAFETY: see above.
    unsafe { s.mapper242_ref() }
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
pub struct mapper242_t {
    pub page: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper242_apply(nes: &mut nes) {
    let page = state_ref(&nes.nes_mapper.state).page;
    nes_load_prgrom_16k(0_u8, ((page as i32) << 1_i32) as u16, nes);
    nes_load_prgrom_16k(
        1_u8,
        (((page as i32) << 1_i32) as u32).wrapping_add(1_u32) as u16,
        nes,
    );
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper242_t { page: 0 };
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        mapper242_apply(nes);
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, _data: u8) {
    unsafe {
        state(&mut nes.nes_mapper.state).page = ((address as i32 >> 3_i32) as u32 & 0xf_u32) as u8;
        mapper242_apply(nes);
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(
                nes,
                (if address as u32 & 0x2_u32 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper242_apply(nes);
    }
}
pub unsafe fn nes_mapper242_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M242Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M242Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M242StateReapply);
    NES_OK
}
