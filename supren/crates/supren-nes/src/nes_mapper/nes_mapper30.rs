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
fn state(s: &mut MapperState) -> &mut mapper30_t {
    // SAFETY: see above.
    unsafe { s.mapper30() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper30_t {
    // SAFETY: see above.
    unsafe { s.mapper30_ref() }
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
pub struct mapper30_t {
    pub prg_bank: u8,
    pub chr_bank: u8,
    pub mirror: u8,
    pub prg_bank_count: u8,
    pub chr_ram: [u8; MAPPER30_CHR_RAM_SIZE],
}
pub const CHR_ROM_UNIT_SIZE: usize = 0x2000;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER30_CHR_RAM_SIZE: usize = CHR_ROM_UNIT_SIZE * 4;
pub const MAPPER30_CHR_BANK_SIZE: usize = CHR_ROM_UNIT_SIZE;
pub const MAPPER30_CHR_BANKS: usize = MAPPER30_CHR_RAM_SIZE / MAPPER30_CHR_BANK_SIZE;
unsafe fn mapper30_map_chr_ram(nes: &mut nes, bank: u8) {
    let bank = usize::from(bank % MAPPER30_CHR_BANKS as u8);
    for i in 0..8 {
        nes.chr_offsets[i] = (1024 * (bank * 8 + i)) as u32;
        nes.nes_ppu.banks.pattern[i] = crate::nes::PpuPatternBank::Delegated;
    }
}
unsafe fn mapper30_update_banks(nes: &mut nes) {
    unsafe {
        let prg16 = (state_ref(&nes.nes_mapper.state).prg_bank_count / 2).max(1);
        nes_load_prgrom_16k(
            0_u8,
            u16::from(state_ref(&nes.nes_mapper.state).prg_bank) % u16::from(prg16),
            nes,
        );
        nes_load_prgrom_16k(1_u8, u16::from(prg16.wrapping_sub(1)), nes);
        if nes.nes_rom.chr_rom_size == 0 {
            mapper30_map_chr_ram(nes, state_ref(&nes.nes_mapper.state).chr_bank);
        } else {
            nes_load_chrrom_8k(0_u8, state_ref(&nes.nes_mapper.state).chr_bank as u16, nes);
        }
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(
                nes,
                if state_ref(&nes.nes_mapper.state).mirror != 0 {
                    NES_MIRROR_ONE_SCREEN1
                } else {
                    NES_MIRROR_ONE_SCREEN0
                },
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper30_t {
            prg_bank: 0,
            chr_bank: 0,
            mirror: 0,
            prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_ram: [0; MAPPER30_CHR_RAM_SIZE],
        };
        mapper30_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        state(&mut nes.nes_mapper.state).prg_bank = data & 0x1f;
        state(&mut nes.nes_mapper.state).chr_bank = (data >> 5) & 0x3;
        state(&mut nes.nes_mapper.state).mirror = data >> 7;
        mapper30_update_banks(nes);
    }
}
pub(crate) unsafe fn mapper30_state_reapply(nes: &mut nes) {
    unsafe {
        mapper30_update_banks(nes);
    }
}
pub unsafe fn nes_mapper30_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M30Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M30Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M30StateReapply);
    NES_OK
}
