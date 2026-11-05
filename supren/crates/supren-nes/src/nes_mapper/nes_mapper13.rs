/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_32k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper13_state_t {
    // SAFETY: see above.
    unsafe { s.mapper13() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper13_state_t {
    // SAFETY: see above.
    unsafe { s.mapper13_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper13_state_t {
    pub chr_bank: u8,
}
pub const CHR_ROM_UNIT_SIZE: usize = 0x2000;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER13_CHR_RAM_SIZE: usize = CHR_ROM_UNIT_SIZE * 2;
pub const MAPPER13_CHR_BANK_SIZE: usize = 0x1000;
pub const MAPPER13_CHR_RAM_4K_BANKS: usize =
    MAPPER13_CHR_RAM_SIZE.wrapping_div(MAPPER13_CHR_BANK_SIZE);
fn mapper13_map_chr_ram(nes: &mut Machine, mut bank: u8) {
    bank %= MAPPER13_CHR_RAM_4K_BANKS as u8;
    for i in 0..4_usize {
        nes.chr_offsets[i] = (1024 * i) as u32;
        nes.chr_offsets[4 + i] = (1024 * (usize::from(bank) * 4 + i)) as u32;
        nes.ppu.banks.pattern[i] = crate::nes::PpuPatternBank::Delegated;
        nes.ppu.banks.pattern[4 + i] = crate::nes::PpuPatternBank::Delegated;
    }
}
fn mapper13_select_chr(nes: &mut Machine, mut bank: u8) {
    bank &= 0x03;
    if nes.rom.chr_rom_size != 0 {
        nes_load_chrrom_4k(0, 0, nes);
        nes_load_chrrom_4k(1, u16::from(bank), nes);
    } else {
        mapper13_map_chr_ram(nes, bank);
    }
}
pub(crate) fn mapper13_state_reapply(nes: &mut Machine) {
    mapper13_select_chr(nes, state_ref(&nes.mapper.state).chr_bank);
}
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    nes_load_prgrom_32k(0, 0, nes);
    mapper13_select_chr(nes, 0_u8);
}
pub(crate) fn nes_mapper_write(nes: &mut Machine, _address: u16, data: u8) {
    mapper13_select_chr(nes, data);
    state(&mut nes.mapper.state).chr_bank = data;
}
pub fn nes_mapper13_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M13Init);
    *state(&mut nes.mapper.state) = mapper13_state_t { chr_bank: 0 };
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M13StateReapply);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::M13Write);
    NES_OK
}
