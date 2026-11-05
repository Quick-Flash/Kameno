/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper137_t {
    // SAFETY: see above.
    unsafe { s.mapper137() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper137_t {
    // SAFETY: see above.
    unsafe { s.mapper137_ref() }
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
pub struct mapper137_t {
    pub regs: [u8; 8],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper137_update_banks(nes: &mut nes) {
    unsafe {
        let m = *state_ref(&nes.nes_mapper.state);
        if m.prg_bank_count != 0 {
            let prg = m.regs[5] % m.prg_bank_count;
            let last: u8 = (m.prg_bank_count as u32).wrapping_sub(1_u32) as u8;
            nes_load_prgrom_8k(0_u8, prg as u16, nes);
            nes_load_prgrom_8k(1_u8, prg as u16, nes);
            nes_load_prgrom_8k(2_u8, last as u16, nes);
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        }
        if m.chr_bank_count as u32 > 0_u32 {
            let mut c: u8 = (m.chr_bank_count as u32).wrapping_div(2_u32) as u8;
            if c as u32 == 0_u32 {
                c = 1_u8;
            }
            let mut i: u8 = 0_u8;
            while (i as u32) < 4_u32 {
                let b: u8 = (m.regs[i as usize] as u32)
                    .wrapping_mul(2_u32)
                    .wrapping_rem(m.chr_bank_count as u32) as u8;
                nes_load_chrrom_1k((i as u32).wrapping_mul(2_u32) as u8, b as u16, nes);
                nes_load_chrrom_1k(
                    (i as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
                    (b as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem(m.chr_bank_count as u32) as u8 as u16,
                    nes,
                );
                i = i.wrapping_add(1);
            }
        }
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(
                nes,
                (if m.regs[4_usize] as u32 & 1_u32 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                }) as u32,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper137_t {
            regs: [0; 8],
            reg_sel: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        mapper137_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 & 0xff_u32 == 0_u32 {
            state(&mut nes.nes_mapper.state).reg_sel = (data as u32 & 0x7_u32) as u8;
        } else if address as u32 & 0xff_u32 == 0x1_u32 {
            let m = state(&mut nes.nes_mapper.state);
            m.regs[m.reg_sel as usize] = data;
            mapper137_update_banks(nes);
        }
    }
}
pub unsafe fn nes_mapper137_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M137Init);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M137Apu);
    NES_OK
}
