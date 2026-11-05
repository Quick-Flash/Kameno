/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::{nes_apu_expansion_read, nes_apu_expansion_write};

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper210_t {
    // SAFETY: see above.
    unsafe { s.mapper210() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper210_t {
    // SAFETY: see above.
    unsafe { s.mapper210_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper210_t {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_APU_EXP_N163: i32 = 3_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper210_update_banks(nes: &mut nes) {
    let m = *state_ref(&nes.nes_mapper.state);
    let last: u16 = (m.prg_bank_count as u32).wrapping_sub(1_u32) as u16;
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
    nes_load_prgrom_8k(3_u8, last, nes);
    if m.chr_bank_count as u32 > 0_u32 {
        let mut i: u8 = 0_u8;
        while (i as u32) < 8_u32 {
            nes_load_chrrom_1k(
                i,
                (m.chr[i as usize] as i32 % m.chr_bank_count as i32) as u16,
                nes,
            );
            i = i.wrapping_add(1);
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        *m = mapper210_t {
            prg: [0; 3],
            chr: [0; 8],
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16,
        };
        if m.chr_bank_count as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper210_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        nes_apu_expansion_write(nes, address, data);
        let m = state(&mut nes.nes_mapper.state);
        if (address as u32) < 0xc000_u32 {
            let slot: u8 = ((address as u32 & 0x3800_u32) >> 11_u32) as u8;
            m.chr[slot as usize] = data;
        } else {
            match address as u32 & 0xf800_u32 {
                57344 => {
                    m.prg[0_usize] = (data as u32 & 0x3f_u32) as u8;
                }
                59392 => {
                    m.prg[1_usize] = (data as u32 & 0x3f_u32) as u8;
                }
                61440 => {
                    m.prg[2_usize] = (data as u32 & 0x3f_u32) as u8;
                }
                _ => return,
            }
        }
        mapper210_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    nes_apu_expansion_write(nes, address, data);
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    nes_apu_expansion_read(nes, address)
}
pub unsafe fn nes_mapper210_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M210Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M210Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M210Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M210ReadApu);
    nes.nes_mapper.mapper_audio = NES_APU_EXP_N163 as u8;
    NES_OK
}
