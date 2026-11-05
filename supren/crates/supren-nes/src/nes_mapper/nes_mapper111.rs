/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper111_t {
    // SAFETY: see above.
    unsafe { s.mapper111() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper111_t {
    // SAFETY: see above.
    unsafe { s.mapper111_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper111_t {
    pub reg: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper111_update_banks(nes: &mut nes) {
    let m = *state_ref(&nes.nes_mapper.state);
    let mut prg4: u8 = (m.prg_bank_count as u32).wrapping_div(4_u32) as u8;
    let mut chr4: u8 = (m.chr_bank_count as u32).wrapping_div(4_u32) as u8;
    if prg4 as u32 == 0_u32 {
        prg4 = 1_u8;
    }
    if chr4 as u32 == 0_u32 {
        chr4 = 1_u8;
    }
    nes_load_prgrom_32k(
        0_u8,
        (m.reg as u32 & 0x1_u32).wrapping_rem(prg4 as u32) as u16,
        nes,
    );
    if m.chr_bank_count as u32 > 0_u32 {
        nes_load_chrrom_8k(
            0_u8,
            (u32::from(m.reg >> 4) & 0x1).wrapping_rem((chr4 as u32).wrapping_mul(2_u32)) as u8
                as u16,
            nes,
        );
    } else {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    };
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper111_t {
            reg: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        mapper111_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 == 0x5000_u32 {
            state(&mut nes.nes_mapper.state).reg = data;
            mapper111_update_banks(nes);
        }
    }
}
pub unsafe fn nes_mapper111_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M111Init);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M111Apu);
    NES_OK
}
