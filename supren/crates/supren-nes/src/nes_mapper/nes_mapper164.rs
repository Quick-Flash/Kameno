/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut nes_mapper164_t {
    // SAFETY: see above.
    unsafe { s.mapper164() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &nes_mapper164_t {
    // SAFETY: see above.
    unsafe { s.mapper164_ref() }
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
pub struct nes_mapper164_t {
    pub prg_bank: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper164_update_prg(nes: &mut nes) {
    let prg_bank = state_ref(&nes.nes_mapper.state).prg_bank;
    let mut prg_32k_banks: u16 = (nes.nes_rom.prg_rom_size as i32 / 2_i32) as u16;
    if prg_32k_banks as i32 == 0_i32 {
        prg_32k_banks = 1_u16;
    }
    nes_load_prgrom_32k(0_u8, (prg_bank as i32 % prg_32k_banks as i32) as u16, nes);
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = nes_mapper164_t { prg_bank: 0xf };
        nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
        if nes.nes_rom.chr_rom_size as i32 == 0_i32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        } else {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper164_update_prg(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0x7300_u32 {
            20480 => {
                let m = state(&mut nes.nes_mapper.state);
                m.prg_bank = (m.prg_bank as u32 & 0xf0_u32 | data as u32 & 0xf_u32) as u8;
                mapper164_update_prg(nes);
            }
            20736 => {
                let m = state(&mut nes.nes_mapper.state);
                m.prg_bank = (m.prg_bank as u32 & 0xf_u32 | (data as u32 & 0xf_u32) << 4_i32) as u8;
                mapper164_update_prg(nes);
            }
            _ => {}
        };
    }
}
pub unsafe fn nes_mapper164_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M164Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M164Apu);
    NES_OK
}
