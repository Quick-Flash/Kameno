/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper229_register_t {
    // SAFETY: see above.
    unsafe { s.mapper229() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper229_register_t {
    // SAFETY: see above.
    unsafe { s.mapper229_ref() }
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
pub struct mapper229_register_t {
    pub last_addr: u16,
}
pub const NES_OK: i32 = 0_i32;
fn mapper229_update(nes: &mut Machine) {
    let address = state_ref(&nes.mapper.state).last_addr;
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, address & 0xff, nes);
    }
    if address & 0x1e == 0 {
        nes_load_prgrom_32k(0_u8, 0_u16, nes);
    } else {
        let bank: u16 = address & 0x1f;
        nes_load_prgrom_16k(0_u8, bank, nes);
        nes_load_prgrom_16k(1_u8, bank, nes);
    }
    if nes.rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            (if address & 0x20 != 0 {
                NES_MIRROR_HORIZONTAL as i32
            } else {
                NES_MIRROR_VERTICAL as i32
            }) as u32,
        );
    }
}
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    *state(&mut nes.mapper.state) = mapper229_register_t { last_addr: 0x8000 };
    if nes.rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
    mapper229_update(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut Machine, address: u16, _data: u8) {
    state(&mut nes.mapper.state).last_addr = address;
    mapper229_update(nes);
}
pub(crate) fn nes_mapper_state_reapply(nes: &mut Machine) {
    mapper229_update(nes);
}
pub fn nes_mapper229_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M229Init);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::M229Write);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M229StateReapply);
    NES_OK
}
