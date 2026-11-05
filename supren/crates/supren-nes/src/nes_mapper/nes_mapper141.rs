/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper141_t {
    // SAFETY: see above.
    unsafe { s.mapper141() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper141_t {
    // SAFETY: see above.
    unsafe { s.mapper141_ref() }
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
pub struct mapper141_t {
    pub regs: [u8; 8],
    pub reg_sel: u8,
    pub prg_bank_count32: u8,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
fn mapper141_update_banks(nes: &mut nes) {
    let m = *state_ref(&nes.nes_mapper.state);
    if m.prg_bank_count32 > 0 {
        let prg32: u8 = m.regs[5_usize] % m.prg_bank_count32;
        nes_load_prgrom_32k(0_u8, prg32 as u16, nes);
    }
    if m.chr_bank_count > 0 {
        let mut total_2k: u16 = m.chr_bank_count / 2;
        if total_2k == 0 {
            total_2k = 1_u16;
        }
        let chrHigh: u8 = (m.regs[4_usize] & 0x7) << 3;
        let mut p: u8 = 0_u8;
        while p < 4 {
            let mut page: u16 =
                (u16::from(chrHigh | m.regs[p as usize] & 0x7) << 1) | u16::from(p) & 1;
            page %= total_2k;
            nes_load_chrrom_1k(p.wrapping_mul(2), page.wrapping_mul(2), nes);
            nes_load_chrrom_1k(
                (p as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
                (page as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u16,
                nes,
            );
            p = p.wrapping_add(1);
        }
    }
    if nes.nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            (if m.regs[4_usize] & 1 != 0 {
                NES_MIRROR_HORIZONTAL as i32
            } else {
                NES_MIRROR_VERTICAL as i32
            }) as u32,
        );
    }
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    let prg_bank_count32 = (nes.nes_rom.prg_rom_size / 2) as u8;
    *state(&mut nes.nes_mapper.state) = mapper141_t {
        regs: [0; 8],
        reg_sel: 0,
        prg_bank_count32: if prg_bank_count32 == 0 {
            1
        } else {
            prg_bank_count32
        },
        chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8),
    };
    mapper141_update_banks(nes);
}
pub(crate) fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    if address & 0xff == 0 {
        state(&mut nes.nes_mapper.state).reg_sel = data & 0x7;
    } else if address & 0xff == 0x1 {
        let m = state(&mut nes.nes_mapper.state);
        m.regs[m.reg_sel as usize] = data;
        mapper141_update_banks(nes);
    }
}
pub fn nes_mapper141_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M141Init);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M141Apu);
    NES_OK
}
