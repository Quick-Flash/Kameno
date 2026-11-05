/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper22_register_t {
    // SAFETY: see above.
    unsafe { s.mapper22() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper22_register_t {
    // SAFETY: see above.
    unsafe { s.mapper22_ref() }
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
pub struct mapper22_register_t {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
}
pub const NES_OK: i32 = 0_i32;
#[inline]
fn mapper22_prg_bank(nes: &nes, bank: u8) -> u16 {
    let prg_banks = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    if prg_banks == 0 {
        0
    } else {
        u16::from(bank) % prg_banks
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper22_register_t {
        prg: [0, 1],
        chr: [0; 8],
        mirror: 0,
    };
    let prg_banks = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    nes_load_prgrom_8k(
        0,
        mapper22_prg_bank(nes, state_ref(&nes.nes_mapper.state).prg[0]),
        nes,
    );
    nes_load_prgrom_8k(
        1,
        mapper22_prg_bank(nes, state_ref(&nes.nes_mapper.state).prg[1]),
        nes,
    );
    nes_load_prgrom_8k(2, prg_banks.wrapping_sub(2), nes);
    nes_load_prgrom_8k(3, prg_banks.wrapping_sub(1), nes);
    if nes.nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(0, 0, nes);
    } else {
        for i in 0..8 {
            nes_load_chrrom_1k(i, 0, nes);
        }
    }
}
unsafe fn mapper22_write_chr(nes: &mut nes, addr: u16, data: u8) {
    let m = state(&mut nes.nes_mapper.state);
    if nes.nes_rom.chr_rom_size == 0 {
        return;
    }
    let nibble = (addr >> 1) & 1;
    let sub = addr & 1;
    let block = (addr >> 12).wrapping_sub(0xb);
    let idx = usize::from(block * 2 + sub);
    let ndata = (data >> 1) & 0x0f;
    if nibble == 0 {
        m.chr[idx] = (m.chr[idx] & 0xf0) | ndata;
    } else {
        m.chr[idx] = (m.chr[idx] & 0x0f) | (ndata << 4);
    }
    let chr_banks = nes.nes_rom.chr_rom_size.wrapping_mul(8);
    nes_load_chrrom_1k(
        idx as u8,
        u16::from(state_ref(&nes.nes_mapper.state).chr[idx]) % chr_banks,
        nes,
    );
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0xf000 {
            32768 => {
                state(&mut nes.nes_mapper.state).prg[0] = data & 0x1f;
                nes_load_prgrom_8k(
                    0_u8,
                    mapper22_prg_bank(nes, state_ref(&nes.nes_mapper.state).prg[0_usize]),
                    nes,
                );
            }
            36864 => {
                state(&mut nes.nes_mapper.state).mirror = data & 1;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if state_ref(&nes.nes_mapper.state).mirror != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            40960 => {
                state(&mut nes.nes_mapper.state).prg[1] = data & 0x1f;
                nes_load_prgrom_8k(
                    1_u8,
                    mapper22_prg_bank(nes, state_ref(&nes.nes_mapper.state).prg[1_usize]),
                    nes,
                );
            }
            45056 | 49152 | 53248 | 57344 => {
                mapper22_write_chr(nes, address, data);
            }
            _ => {}
        };
    }
}
pub unsafe fn nes_mapper22_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M22Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M22Write);
    NES_OK
}
