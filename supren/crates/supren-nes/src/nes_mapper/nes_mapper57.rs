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
fn state(s: &mut MapperState) -> &mut mapper57_register_t {
    // SAFETY: see above.
    unsafe { s.mapper57() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper57_register_t {
    // SAFETY: see above.
    unsafe { s.mapper57_ref() }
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
pub struct mapper57_register_t {
    pub reg: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper57_update(nes: &mut nes) {
    unsafe {
        let [reg0, reg1] = state_ref(&nes.nes_mapper.state).reg;
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(
                nes,
                if reg1 & 0x8 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                },
            );
        }
        if nes.nes_rom.chr_rom_size > 0 {
            nes_load_chrrom_8k(
                0_u8,
                u16::from((reg0 & 0x40) >> 3) | (u16::from(reg0 | reg1) & 0x7),
                nes,
            );
        }
        if reg1 & 0x10 != 0 {
            let bank: u16 = u16::from((reg1 >> 5) & 0x6);
            nes_load_prgrom_16k(0_u8, bank, nes);
            nes_load_prgrom_16k(1_u8, (bank as u32).wrapping_add(1_u32) as u16, nes);
        } else {
            let bank_0: u16 = u16::from((reg1 >> 5) & 0x7);
            nes_load_prgrom_16k(0_u8, bank_0, nes);
            nes_load_prgrom_16k(1_u8, bank_0, nes);
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper57_register_t { reg: [0; 2] };
        mapper57_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0x8800_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).reg[0_usize] = data;
            }
            34816 => {
                state(&mut nes.nes_mapper.state).reg[1_usize] = data;
            }
            _ => return,
        }
        mapper57_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper57_update(nes);
    }
}
pub unsafe fn nes_mapper57_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M57Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M57Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M57StateReapply);
    NES_OK
}
