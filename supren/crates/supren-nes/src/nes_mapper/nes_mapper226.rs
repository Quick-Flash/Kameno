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
fn state(s: &mut MapperState) -> &mut mapper226_reg_t {
    // SAFETY: see above.
    unsafe { s.mapper226() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper226_reg_t {
    // SAFETY: see above.
    unsafe { s.mapper226_ref() }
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
pub struct mapper226_reg_t {
    pub reg0: u8,
    pub reg1: u8,
}
pub const NES_OK: i32 = 0_i32;
fn mapper226_prg_page(state: mapper226_reg_t) -> u16 {
    u16::from(state.reg0 & 0x1f)
        | (u16::from(state.reg0 & 0x80) >> 2)
        | (u16::from(state.reg1 & 1) << 6)
}
unsafe fn mapper226_update_prg(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let total: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    let page: u16 = mapper226_prg_page(state);
    if state.reg0 as u32 & 0x20_u32 != 0 {
        let bank: u16 = (page as i32 % total as i32) as u16;
        nes_load_prgrom_16k(0_u8, bank, nes);
        nes_load_prgrom_16k(1_u8, bank, nes);
    } else {
        let bank_0: u16 = (page as u32 & 0xfe_u32).wrapping_rem(total as u32) as u16;
        nes_load_prgrom_16k(0_u8, bank_0, nes);
        nes_load_prgrom_16k(
            1_u8,
            (bank_0 as u32)
                .wrapping_add(1_u32)
                .wrapping_rem(total as u32) as u16,
            nes,
        );
    };
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper226_reg_t { reg0: 0, reg1: 0 };
    nes_load_prgrom_16k(0_u8, 0_u16, nes);
    nes_load_prgrom_16k(1_u8, 1_u16, nes);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let m = state(&mut nes.nes_mapper.state);
        if address as u32 & 0x1_u32 != 0 {
            m.reg1 = data;
        } else {
            m.reg0 = data;
        }
        mapper226_update_prg(nes);
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(
                nes,
                (if state_ref(&nes.nes_mapper.state).reg0 as u32 & 0x40_u32 != 0 {
                    NES_MIRROR_VERTICAL as i32
                } else {
                    NES_MIRROR_HORIZONTAL as i32
                }) as u32,
            );
        }
    }
}
pub unsafe fn nes_mapper226_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M226Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M226Write);
    NES_OK
}
