/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper28_t {
    // SAFETY: see above.
    unsafe { s.mapper28() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper28_t {
    // SAFETY: see above.
    unsafe { s.mapper28_ref() }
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
pub struct mapper28_t {
    pub regs: [u8; 4],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper28_update_banks(nes: &mut nes) {
    unsafe {
        let m = *state_ref(&nes.nes_mapper.state);
        let prg_mode = (m.regs[3] >> 2) & 0x3;
        let outer = m.regs[1].wrapping_mul(2);
        let inner = m.regs[3] & 0x0f;
        let prg16 = (m.prg_bank_count / 2).max(1);
        let prg32 = (prg16 / 2).max(1);
        match prg_mode {
            0 | 1 => {
                let bank = u16::from((outer | (inner >> 1)) % prg32);
                nes_load_prgrom_32k(0_u8, bank, nes);
            }
            2 => {
                nes_load_prgrom_16k(0_u8, u16::from(outer % prg16), nes);
                nes_load_prgrom_16k(
                    1_u8,
                    u16::from((outer | prg16.wrapping_sub(1)) % prg16),
                    nes,
                );
            }
            3 => {
                nes_load_prgrom_16k(0_u8, u16::from((outer | inner) % prg16), nes);
                nes_load_prgrom_16k(1_u8, u16::from((outer | 0x0f) % prg16), nes);
            }
            _ => {}
        }
        if m.chr_bank_count != 0 {
            let chr8 = (m.chr_bank_count / 8).max(1);
            nes_load_chrrom_8k(0_u8, u16::from(m.regs[0] & 0x3) % u16::from(chr8), nes);
        }
        if nes.nes_rom.four_screen == 0 {
            match m.regs[2] & 0x3 {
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
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        *m = mapper28_t {
            regs: [0, 0, 0, 0xc],
            reg_sel: 0,
            prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        if m.chr_bank_count == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper28_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    if address == 0x5100 {
        state(&mut nes.nes_mapper.state).reg_sel = data & 0x3;
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        let reg_sel = usize::from(m.reg_sel);
        m.regs[reg_sel] = data;
        mapper28_update_banks(nes);
    }
}
pub unsafe fn nes_mapper28_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M28Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M28Apu);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M28Write);
    NES_OK
}
