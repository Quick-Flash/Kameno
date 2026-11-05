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
fn state(s: &mut MapperState) -> &mut mapper246_register_t {
    // SAFETY: see above.
    unsafe { s.mapper246() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper246_register_t {
    // SAFETY: see above.
    unsafe { s.mapper246_ref() }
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
pub struct mapper246_register_t {
    pub prg: [u8; 4],
    pub chr: [u8; 4],
}

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper246_register_t {
            prg: [0; 4],
            chr: [0; 4],
        };
        let last_prg: u16 = (nes.nes_rom.prg_rom_size as u32)
            .wrapping_mul(2_u32)
            .wrapping_sub(1_u32) as u16;
        nes_load_prgrom_8k(0_u8, last_prg, nes);
        nes_load_prgrom_8k(1_u8, last_prg, nes);
        nes_load_prgrom_8k(2_u8, last_prg, nes);
        nes_load_prgrom_8k(3_u8, last_prg, nes);
        if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
            let mut i: u8 = 0_u8;
            while (i as u32) < 4_u32 {
                nes_load_chrrom_1k((i as u32).wrapping_mul(2_u32) as u8, 0_u16, nes);
                nes_load_chrrom_1k(
                    (i as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
                    1_u16,
                    nes,
                );
                i = i.wrapping_add(1);
            }
        } else {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    if address as u32 > 0x67ff_u32 {
        return;
    }
    let reg: u8 = (address as u32 & 7_u32) as u8;
    let m = state(&mut nes.nes_mapper.state);
    if reg as u32 <= 3_u32 {
        m.prg[reg as usize] = data;
        nes_load_prgrom_8k(reg, data as u16, nes);
    } else {
        let slot: u8 = (reg as u32).wrapping_sub(4_u32) as u8;
        m.chr[slot as usize] = data;
        if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
            nes_load_chrrom_1k(
                (slot as u32).wrapping_mul(2_u32) as u8,
                (data as u16 as u32).wrapping_mul(2_u32) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                (slot as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
                (data as u16 as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u16,
                nes,
            );
        }
    };
}
pub(crate) unsafe fn nes_mapper_write(_nes: &mut nes, _address: u16, _data: u8) {}
pub unsafe fn nes_mapper246_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M246Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M246Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M246Sram);
    NES_OK
}
