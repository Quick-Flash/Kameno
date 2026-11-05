/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_prg_bank_byte;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut nes_mapper77_t {
    // SAFETY: see above.
    unsafe { s.mapper77() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &nes_mapper77_t {
    // SAFETY: see above.
    unsafe { s.mapper77_ref() }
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
pub struct nes_mapper77_t {
    pub latch: u8,
    pub chr_ram: [u8; 6144],
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER77_CHR_PAGE_SIZE: u32 = 0x800_u32;
unsafe fn mapper77_map_chr_ram(nes: &mut nes) {
    let mut page: u8 = 0_u8;
    while (page as u32) < 3_u32 {
        let slot: u8 = (page as u32).wrapping_add(1_u32).wrapping_mul(2_u32) as u8;
        let offset = u32::from(page) * MAPPER77_CHR_PAGE_SIZE;
        nes.chr_offsets[slot as usize] = offset;
        nes.nes_ppu.banks.pattern[slot as usize] = crate::nes::PpuPatternBank::Delegated;
        nes.chr_offsets[(slot + 1) as usize] = offset + 0x400;
        nes.nes_ppu.banks.pattern[(slot + 1) as usize] = crate::nes::PpuPatternBank::Delegated;
        page = page.wrapping_add(1);
    }
}
unsafe fn mapper77_sync(nes: &mut nes) {
    unsafe {
        nes_load_prgrom_32k(
            0_u8,
            (state_ref(&nes.nes_mapper.state).latch as u32 & 0xf_u32) as u16,
            nes,
        );
        if nes.nes_rom.chr_rom_size as u32 > 0_u32 {
            let chr_bank: u16 =
                u16::from(state_ref(&nes.nes_mapper.state).latch >> 4).wrapping_mul(2);
            nes_load_chrrom_1k(0_u8, chr_bank, nes);
            nes_load_chrrom_1k(1_u8, (chr_bank as u32).wrapping_add(1_u32) as u16, nes);
        } else {
            nes.chr_offsets[0] = 0;
            nes.nes_ppu.banks.pattern[0] = crate::nes::PpuPatternBank::Delegated;
            nes.chr_offsets[1] = 0x400;
            nes.nes_ppu.banks.pattern[1] = crate::nes::PpuPatternBank::Delegated;
        }
        mapper77_map_chr_ram(nes);
    }
}
pub(crate) unsafe fn mapper77_state_reapply(nes: &mut nes) {
    unsafe {
        mapper77_sync(nes);
        nes_ppu_screen_mirrors(nes, NES_MIRROR_FOUR_SCREEN);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = nes_mapper77_t {
            latch: 0,
            chr_ram: [0; 6144],
        };
        mapper77_sync(nes);
        nes_ppu_screen_mirrors(nes, NES_MIRROR_FOUR_SCREEN);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, mut data: u8) {
    unsafe {
        if let Some(byte) = nes_prg_bank_byte(
            nes,
            ((address >> 13) - 4) as usize,
            (address & 0x1fff) as usize,
        ) {
            data &= byte;
        }
        state(&mut nes.nes_mapper.state).latch = data;
        mapper77_sync(nes);
    }
}
pub unsafe fn nes_mapper77_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M77Init);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M77StateReapply);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M77Write);
    NES_OK
}
