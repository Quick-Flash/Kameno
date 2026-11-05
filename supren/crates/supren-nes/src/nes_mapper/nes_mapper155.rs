/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{
    nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k,
};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper155_t {
    // SAFETY: see above.
    unsafe { s.mapper155() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper155_t {
    // SAFETY: see above.
    unsafe { s.mapper155_ref() }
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
pub struct mapper155_t {
    pub shift_reg: u8,
    pub shift_count: u8,
    pub control: u8,
    pub chr0: u8,
    pub chr1: u8,
    pub prg: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
fn mapper155_apply(nes: &mut nes) {
    let m = *state_ref(&nes.nes_mapper.state);
    let mirror: u8 = m.control & 0x3;
    match mirror {
        0 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
        }
        1 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
        }
        2 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
        _ => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
        }
    }
    let prg_mode: u8 = (m.control >> 2) & 0x3;
    if m.prg_bank_count > 0 {
        let mut prg_banks16: u8 = m.prg_bank_count / 2;
        if prg_banks16 == 0 {
            prg_banks16 = 1_u8;
        }
        match prg_mode {
            0 | 1 => {
                nes_load_prgrom_32k(
                    0_u8,
                    ((m.prg as i32 >> 1_u32) as u32).wrapping_rem(if prg_banks16 / 2 > 0 {
                        (prg_banks16 as u32).wrapping_div(2_u32)
                    } else {
                        1_u32
                    }) as u16,
                    nes,
                );
            }
            2 => {
                nes_load_prgrom_16k(0_u8, 0_u16, nes);
                nes_load_prgrom_16k(1_u8, u16::from(m.prg % prg_banks16), nes);
            }
            3 => {
                nes_load_prgrom_16k(0_u8, u16::from(m.prg % prg_banks16), nes);
                nes_load_prgrom_16k(1_u8, u16::from(prg_banks16).wrapping_sub(1), nes);
            }
            _ => {}
        }
    }
    if m.chr_bank_count > 0 {
        let chr_mode: u8 = (m.control >> 4) & 1;
        let mut chr4: u8 = m.chr_bank_count / 4;
        let mut chr8: u8 = m.chr_bank_count / 8;
        if chr4 == 0 {
            chr4 = 1_u8;
        }
        if chr8 == 0 {
            chr8 = 1_u8;
        }
        if chr_mode != 0 {
            nes_load_chrrom_4k(0_u8, u16::from(m.chr0 % chr4), nes);
            nes_load_chrrom_4k(1_u8, u16::from(m.chr1 % chr4), nes);
        } else {
            nes_load_chrrom_8k(0_u8, u16::from((m.chr0 >> 1) % chr8), nes);
        }
    }
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper155_t {
        shift_reg: 0,
        shift_count: 0,
        control: 0xc,
        chr0: 0,
        chr1: 0,
        prg: 0,
        prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8,
        chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8) as u8,
    };
    if state_ref(&nes.nes_mapper.state).chr_bank_count == 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
    mapper155_apply(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    let m = state(&mut nes.nes_mapper.state);
    if data & 0x80 != 0 {
        m.shift_reg = 0_u8;
        m.shift_count = 0_u8;
        m.control |= 0xc;
        mapper155_apply(nes);
        return;
    }
    m.shift_reg = (m.shift_reg as u32 | (data as u32 & 1_u32) << m.shift_count as i32) as u8;
    m.shift_count = m.shift_count.wrapping_add(1);
    if m.shift_count < 5 {
        return;
    }
    let val: u8 = m.shift_reg & 0x1f;
    m.shift_reg = 0_u8;
    m.shift_count = 0_u8;
    match (address >> 13) & 0x3 {
        0 => {
            m.control = val;
        }
        1 => {
            m.chr0 = val;
        }
        2 => {
            m.chr1 = val;
        }
        3 => {
            m.prg = val & 0xf;
        }
        _ => {}
    }
    mapper155_apply(nes);
}
pub fn nes_mapper155_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M155Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M155Write);
    NES_OK
}
