/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;
use crate::nes_rom::nes_prg_rom_byte;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper51_t {
    // SAFETY: see above.
    unsafe { s.mapper51() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper51_t {
    // SAFETY: see above.
    unsafe { s.mapper51_ref() }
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
pub struct mapper51_t {
    pub bank: u8,
    pub mode: u8,
    pub window_page: u16,
}
pub const NES_OK: i32 = 0_i32;
fn mapper51_apply(nes: &mut nes) {
    if state_ref(&nes.nes_mapper.state).mode & 0x1 != 0 {
        nes_load_prgrom_32k(0_u8, state_ref(&nes.nes_mapper.state).bank as u16, nes);
        let m = state(&mut nes.nes_mapper.state);
        m.window_page = 0x23 | ((m.bank as u16) << 2);
    } else {
        let m = state_ref(&nes.nes_mapper.state);
        nes_load_prgrom_16k(0_u8, (m.bank as u16) << 1 | u16::from(m.mode) >> 1, nes);
        nes_load_prgrom_16k(
            1_u8,
            ((state_ref(&nes.nes_mapper.state).bank as u16) << 1) | 0x7,
            nes,
        );
        let m = state(&mut nes.nes_mapper.state);
        m.window_page = 0x2f | ((m.bank as u16) << 2);
    }
    nes_ppu_screen_mirrors(
        nes,
        (if state_ref(&nes.nes_mapper.state).mode == 0x3 {
            NES_MIRROR_HORIZONTAL as i32
        } else {
            NES_MIRROR_VERTICAL as i32
        }) as u32,
    );
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper51_t {
        bank: 0,
        mode: 1,
        window_page: 0,
    };
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
    mapper51_apply(nes);
}
fn mapper51_write_register(nes: &mut nes, address: u16, data: u8) {
    if address < 0x8000 {
        state(&mut nes.nes_mapper.state).mode = (data >> 3) & 0x2 | (data >> 1) & 0x1;
    } else if (0xc000..=0xdfff).contains(&address) {
        let m = state(&mut nes.nes_mapper.state);
        m.bank = data & 0xf;
        m.mode = (data >> 3) & 0x2 | m.mode & 0x1;
    } else {
        state(&mut nes.nes_mapper.state).bank = data & 0xf;
    }
    mapper51_apply(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    mapper51_write_register(nes, address, data);
}
pub(crate) fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    mapper51_write_register(nes, address, data);
}
pub(crate) fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    let offset: u16 = address & 0x1fff;
    let total_8k: u16 = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    let mut page: u16 = state_ref(&nes.nes_mapper.state).window_page;
    if total_8k != 0 && page >= total_8k {
        page %= total_8k;
    }
    nes_prg_rom_byte(
        nes,
        (usize::from(page) * 8192).wrapping_add(usize::from(offset)),
    )
    .unwrap_or(0)
}
pub(crate) fn nes_mapper_state_reapply(nes: &mut nes) {
    mapper51_apply(nes);
}
pub fn nes_mapper51_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M51Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M51Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M51Sram);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M51ReadSram);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M51StateReapply);
    NES_OK
}
