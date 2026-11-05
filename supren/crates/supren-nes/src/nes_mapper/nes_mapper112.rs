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
fn state(s: &mut MapperState) -> &mut mapper112_register_t {
    // SAFETY: see above.
    unsafe { s.mapper112() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper112_register_t {
    // SAFETY: see above.
    unsafe { s.mapper112_ref() }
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
pub struct mapper112_register_t {
    pub reg_select: u8,
    pub prg: [u8; 2],
    pub chr: [u8; 6],
}
pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper112_register_t {
        reg_select: 0,
        prg: [0; 2],
        chr: [0; 6],
    };
    let prg_banks: u16 = u16::from(nes.nes_rom.prg_rom_size).wrapping_mul(2);
    nes_load_prgrom_8k(0_u8, 0_u16, nes);
    nes_load_prgrom_8k(1_u8, 1_u16, nes);
    nes_load_prgrom_8k(2_u8, prg_banks.wrapping_sub(2), nes);
    nes_load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1), nes);
    if nes.nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    } else {
        nes_load_chrrom_1k(0_u8, 0_u16, nes);
        nes_load_chrrom_1k(1_u8, 1_u16, nes);
        nes_load_chrrom_1k(2_u8, 0_u16, nes);
        nes_load_chrrom_1k(3_u8, 1_u16, nes);
        let mut i: i32 = 4_i32;
        while i < 8_i32 {
            nes_load_chrrom_1k(i as u8, 0_u16, nes);
            i += 1;
        }
    };
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe000_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).reg_select = (data as u32 & 0x7_u32) as u8;
            }
            40960 => match state_ref(&nes.nes_mapper.state).reg_select {
                0 => {
                    state(&mut nes.nes_mapper.state).prg[0_usize] = data;
                    nes_load_prgrom_8k(
                        0_u8,
                        state_ref(&nes.nes_mapper.state).prg[0_usize] as u16,
                        nes,
                    );
                }
                1 => {
                    state(&mut nes.nes_mapper.state).prg[1_usize] = data;
                    nes_load_prgrom_8k(
                        1_u8,
                        state_ref(&nes.nes_mapper.state).prg[1_usize] as u16,
                        nes,
                    );
                }
                2 => {
                    state(&mut nes.nes_mapper.state).chr[0_usize] = data;
                    nes_load_chrrom_1k(
                        0_u8,
                        (state_ref(&nes.nes_mapper.state).chr[0_usize] as u32).wrapping_mul(2_u32)
                            as u8 as u16,
                        nes,
                    );
                    nes_load_chrrom_1k(
                        1_u8,
                        (state_ref(&nes.nes_mapper.state).chr[0_usize] as u32)
                            .wrapping_mul(2_u32)
                            .wrapping_add(1_u32) as u8 as u16,
                        nes,
                    );
                }
                3 => {
                    state(&mut nes.nes_mapper.state).chr[1_usize] = data;
                    nes_load_chrrom_1k(
                        2_u8,
                        (state_ref(&nes.nes_mapper.state).chr[1_usize] as u32).wrapping_mul(2_u32)
                            as u8 as u16,
                        nes,
                    );
                    nes_load_chrrom_1k(
                        3_u8,
                        (state_ref(&nes.nes_mapper.state).chr[1_usize] as u32)
                            .wrapping_mul(2_u32)
                            .wrapping_add(1_u32) as u8 as u16,
                        nes,
                    );
                }
                4 => {
                    state(&mut nes.nes_mapper.state).chr[2_usize] = data;
                    nes_load_chrrom_1k(
                        4_u8,
                        state_ref(&nes.nes_mapper.state).chr[2_usize] as u16,
                        nes,
                    );
                }
                5 => {
                    state(&mut nes.nes_mapper.state).chr[3_usize] = data;
                    nes_load_chrrom_1k(
                        5_u8,
                        state_ref(&nes.nes_mapper.state).chr[3_usize] as u16,
                        nes,
                    );
                }
                6 => {
                    state(&mut nes.nes_mapper.state).chr[4_usize] = data;
                    nes_load_chrrom_1k(
                        6_u8,
                        state_ref(&nes.nes_mapper.state).chr[4_usize] as u16,
                        nes,
                    );
                }
                7 => {
                    state(&mut nes.nes_mapper.state).chr[5_usize] = data;
                    nes_load_chrrom_1k(
                        7_u8,
                        state_ref(&nes.nes_mapper.state).chr[5_usize] as u16,
                        nes,
                    );
                }
                _ => {}
            },
            57344 if nes.nes_rom.four_screen == 0 => {
                nes_ppu_screen_mirrors(
                    nes,
                    if data & 1 != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    },
                );
            }
            _ => {}
        };
    }
}
pub unsafe fn nes_mapper112_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M112Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M112Write);
    NES_OK
}
