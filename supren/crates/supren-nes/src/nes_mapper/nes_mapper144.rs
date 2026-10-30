/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper144_t {
    pub reg: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper144_sync(nes: &mut nes) {
    unsafe {
        let prg_count32: u16 = (nes.nes_rom.prg_rom_size as i32 >> 1_u32) as u16;
        if prg_count32 as u32 > 0_u32 {
            nes_load_prgrom_32k(
                0_u8,
                (nes.nes_mapper.state.mapper144_ref().reg as u32 & 0xf_u32)
                    .wrapping_rem(prg_count32 as u32) as u8 as u16,
                nes,
            );
        }
        if nes.nes_rom.chr_rom_size as u32 > 0_u32 {
            let chr_count: u16 = nes.nes_rom.chr_rom_size;
            nes_load_chrrom_8k(
                0_u8,
                (((nes.nes_mapper.state.mapper144_ref().reg as u32 >> 4) & 0xf)
                    .wrapping_rem(chr_count as u32) as u8) as u16,
                nes,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper144() = mapper144_t { reg: 0 };
        nes_load_prgrom_32k(0_u8, 0_u16, nes);
        if nes.nes_rom.chr_rom_size as u32 > 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if (address as u32) < 0xc000_u32 {
            return;
        }
        nes.nes_mapper.state.mapper144().reg = data;
        mapper144_sync(nes);
    }
}
pub unsafe fn nes_mapper144_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M144Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M144Write);
    NES_OK
}
