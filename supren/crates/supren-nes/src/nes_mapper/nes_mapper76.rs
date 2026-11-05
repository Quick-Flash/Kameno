/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper76_t {
    // SAFETY: see above.
    unsafe { s.mapper76() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper76_t {
    // SAFETY: see above.
    unsafe { s.mapper76_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper76_t {
    pub reg_select: u8,
    pub chr: [u8; 6],
    pub prg: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper76_t {
        reg_select: 0,
        chr: [0; 6],
        prg: [0; 2],
    };
    let last: u8 = (nes.nes_rom.prg_rom_size as u32)
        .wrapping_mul(2_u32)
        .wrapping_sub(1_u32) as u8;
    nes_load_prgrom_8k(0_u8, 0_u16, nes);
    nes_load_prgrom_8k(1_u8, 1_u16, nes);
    nes_load_prgrom_8k(2_u8, (last as u32).wrapping_sub(1_u32) as u8 as u16, nes);
    nes_load_prgrom_8k(3_u8, last as u16, nes);
    if nes.nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    } else {
        let mut i: i32 = 0_i32;
        while i < 8_i32 {
            nes_load_chrrom_1k(i as u8, 0_u16, nes);
            i += 1;
        }
    };
}
#[inline]
unsafe fn mapper76_load_chr_2k(nes: &mut nes, slot: u8, bank: u8) {
    let base: u16 = (bank as u16 as u32).wrapping_mul(2_u32) as u16;
    nes_load_chrrom_1k((slot as u32).wrapping_mul(2_u32) as u8, base, nes);
    nes_load_chrrom_1k(
        (slot as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
        (base as u32).wrapping_add(1_u32) as u16,
        nes,
    );
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 & 1_u32 != 0 {
            let bank: u8 = (data as u32 & 0x3f_u32) as u8;
            match state_ref(&nes.nes_mapper.state).reg_select {
                2 => {
                    state(&mut nes.nes_mapper.state).chr[2_usize] = bank;
                    mapper76_load_chr_2k(nes, 0_u8, bank);
                }
                3 => {
                    state(&mut nes.nes_mapper.state).chr[3_usize] = bank;
                    mapper76_load_chr_2k(nes, 1_u8, bank);
                }
                4 => {
                    state(&mut nes.nes_mapper.state).chr[4_usize] = bank;
                    mapper76_load_chr_2k(nes, 2_u8, bank);
                }
                5 => {
                    state(&mut nes.nes_mapper.state).chr[5_usize] = bank;
                    mapper76_load_chr_2k(nes, 3_u8, bank);
                }
                6 => {
                    state(&mut nes.nes_mapper.state).prg[0_usize] = bank;
                    nes_load_prgrom_8k(0_u8, bank as u16, nes);
                }
                7 => {
                    state(&mut nes.nes_mapper.state).prg[1_usize] = bank;
                    nes_load_prgrom_8k(1_u8, bank as u16, nes);
                }
                _ => {}
            }
        } else {
            state(&mut nes.nes_mapper.state).reg_select = (data as u32 & 0x7_u32) as u8;
        };
    }
}
pub unsafe fn nes_mapper76_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M76Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M76Write);
    NES_OK
}
