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
fn state(s: &mut MapperState) -> &mut mapper32_register_t {
    // SAFETY: see above.
    unsafe { s.mapper32() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper32_register_t {
    // SAFETY: see above.
    unsafe { s.mapper32_ref() }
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
pub struct mapper32_register_t {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub prg_mode: u8,
    pub prg_bank_count: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper32_update_prg(nes: &mut nes) {
    unsafe {
        let last = nes
            .nes_mapper
            .state
            .mapper32_ref()
            .prg_bank_count
            .wrapping_sub(1);
        let slast = nes
            .nes_mapper
            .state
            .mapper32_ref()
            .prg_bank_count
            .wrapping_sub(2);
        if state_ref(&nes.nes_mapper.state).prg_mode == 0 {
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(0_u8, u16::from(m.prg[0]) % u16::from(m.prg_bank_count), nes);
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(1_u8, u16::from(m.prg[1]) % u16::from(m.prg_bank_count), nes);
            nes_load_prgrom_8k(2_u8, u16::from(slast), nes);
            nes_load_prgrom_8k(3_u8, u16::from(last), nes);
        } else {
            nes_load_prgrom_8k(0_u8, u16::from(slast), nes);
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(1_u8, u16::from(m.prg[1]) % u16::from(m.prg_bank_count), nes);
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(2_u8, u16::from(m.prg[0]) % u16::from(m.prg_bank_count), nes);
            nes_load_prgrom_8k(3_u8, u16::from(last), nes);
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper32_register_t {
            prg: [0; 2],
            chr: [0; 8],
            mirror: 0,
            prg_mode: 0,
            prg_bank_count: 0,
        };
        state(&mut nes.nes_mapper.state).prg_bank_count =
            nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8;
        let last = nes
            .nes_mapper
            .state
            .mapper32_ref()
            .prg_bank_count
            .wrapping_sub(1);
        let slast = nes
            .nes_mapper
            .state
            .mapper32_ref()
            .prg_bank_count
            .wrapping_sub(2);
        nes_load_prgrom_8k(0_u8, 0_u16, nes);
        nes_load_prgrom_8k(1_u8, 0_u16, nes);
        nes_load_prgrom_8k(2_u8, u16::from(slast), nes);
        nes_load_prgrom_8k(3_u8, u16::from(last), nes);
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        } else {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0xf000 {
            32768 => {
                state(&mut nes.nes_mapper.state).prg[0] = data & 0x1f;
                mapper32_update_prg(nes);
            }
            36864 => {
                let m = state(&mut nes.nes_mapper.state);
                m.mirror = data & 1;
                m.prg_mode = (data >> 1) & 1;
                if nes.nes_rom.four_screen == 0 {
                    let mirroring = if state_ref(&nes.nes_mapper.state).mirror != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    nes_ppu_screen_mirrors(nes, mirroring);
                }
                mapper32_update_prg(nes);
            }
            40960 => {
                state(&mut nes.nes_mapper.state).prg[1] = data & 0x1f;
                mapper32_update_prg(nes);
            }
            45056 => {
                let slot = (address & 0x7) as u8;
                state(&mut nes.nes_mapper.state).chr[slot as usize] = data;
                if nes.nes_rom.chr_rom_size != 0 {
                    let chr_banks = nes.nes_rom.chr_rom_size.wrapping_mul(8);
                    nes_load_chrrom_1k(
                        slot,
                        u16::from(state_ref(&nes.nes_mapper.state).chr[usize::from(slot)])
                            % chr_banks,
                        nes,
                    );
                }
            }
            _ => {}
        };
    }
}
pub unsafe fn nes_mapper32_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M32Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M32Write);
    NES_OK
}
