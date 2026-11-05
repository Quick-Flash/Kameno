/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper151_t {
    // SAFETY: see above.
    unsafe { s.mapper151() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper151_t {
    // SAFETY: see above.
    unsafe { s.mapper151_ref() }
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
pub struct mapper151_t {
    pub prg: [u8; 3],
    pub chr: [u8; 2],
    pub mirror: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper151_update_banks(nes: &mut nes) {
    unsafe {
        let m = *state_ref(&nes.nes_mapper.state);
        let last: u8 = (m.prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        nes_load_prgrom_8k(
            0_u8,
            (m.prg[0_usize] as i32 % m.prg_bank_count as i32) as u16,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            (m.prg[1_usize] as i32 % m.prg_bank_count as i32) as u16,
            nes,
        );
        nes_load_prgrom_8k(
            2_u8,
            (m.prg[2_usize] as i32 % m.prg_bank_count as i32) as u16,
            nes,
        );
        nes_load_prgrom_8k(3_u8, last as u16, nes);
        if m.chr_bank_count as u32 > 0_u32 {
            let mut c4: u8 = (m.chr_bank_count as u32).wrapping_div(4_u32) as u8;
            if c4 as u32 == 0_u32 {
                c4 = 1_u8;
            }
            nes_load_chrrom_4k(0_u8, (m.chr[0_usize] as i32 % c4 as i32) as u8 as u16, nes);
            nes_load_chrrom_4k(1_u8, (m.chr[1_usize] as i32 % c4 as i32) as u8 as u16, nes);
        }
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(
                nes,
                (if m.mirror as i32 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper151_t {
            prg: [0; 3],
            chr: [0; 2],
            mirror: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        if state_ref(&nes.nes_mapper.state).chr_bank_count as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper151_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xf000_u32 {
            32768 => {
                let m = state(&mut nes.nes_mapper.state);
                m.prg[0_usize] = (data as u32 & 0xf_u32) as u8;
                m.mirror = (data as u32 & 0x1_u32) as u8;
                mapper151_update_banks(nes);
            }
            40960 => {
                state(&mut nes.nes_mapper.state).prg[1_usize] = (data as u32 & 0xf_u32) as u8;
                mapper151_update_banks(nes);
            }
            49152 => {
                state(&mut nes.nes_mapper.state).prg[2_usize] = (data as u32 & 0xf_u32) as u8;
                mapper151_update_banks(nes);
            }
            57344 => {
                state(&mut nes.nes_mapper.state).chr[0_usize] = (data as u32 & 0xf_u32) as u8;
                mapper151_update_banks(nes);
            }
            61440 => {
                state(&mut nes.nes_mapper.state).chr[1_usize] = (data as u32 & 0xf_u32) as u8;
                mapper151_update_banks(nes);
            }
            _ => {}
        };
    }
}
pub unsafe fn nes_mapper151_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M151Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M151Write);
    NES_OK
}
