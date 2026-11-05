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
fn state(s: &mut MapperState) -> &mut mapper62_t {
    // SAFETY: see above.
    unsafe { s.mapper62() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper62_t {
    // SAFETY: see above.
    unsafe { s.mapper62_ref() }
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
pub struct mapper62_t {
    pub bank: u8,
    pub mode: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper62_sync(nes: &mut nes) {
    unsafe {
        let state = *state_ref(&nes.nes_mapper.state);
        let prg_page: u8 = ((state.mode & 0x3f00) >> 8 | state.mode & 0x40) as u8;
        let chr_page: u8 = ((state.mode & 0x1f) << 2 | u16::from(state.bank & 0x3)) as u8;
        if state.mode & 0x20 != 0 {
            nes_load_prgrom_16k(0_u8, prg_page as u16, nes);
            nes_load_prgrom_16k(1_u8, prg_page as u16, nes);
        } else {
            nes_load_prgrom_16k(0_u8, u16::from(prg_page & 0xfe), nes);
            nes_load_prgrom_16k(1_u8, u16::from(prg_page & 0xfe).wrapping_add(1), nes);
        }
        if nes.nes_rom.chr_rom_size > 0 {
            nes_load_chrrom_8k(0_u8, chr_page as u16, nes);
        }
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(
                nes,
                if state.mode & 0x80 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                },
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper62_t { bank: 0, mode: 0 };
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_16k(1_u8, 1_u16, nes);
        if nes.nes_rom.chr_rom_size > 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let m = state(&mut nes.nes_mapper.state);
        m.mode = (address as u32 & 0x3fff_u32) as u16;
        m.bank = (data as u32 & 0x3_u32) as u8;
        mapper62_sync(nes);
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper62_sync(nes);
    }
}
pub unsafe fn nes_mapper62_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M62Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M62Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M62StateReapply);
    NES_OK
}
