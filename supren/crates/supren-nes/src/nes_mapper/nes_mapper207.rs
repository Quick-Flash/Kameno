/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper207_register_t {
    pub chr: [u8; 6],
    pub prg: [u8; 3],
    pub ram_permission: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper207_update_chr(nes: &mut nes) {
    unsafe {
        nes_load_chrrom_1k(
            0_u8,
            nes.nes_mapper.state.mapper207_ref().chr[0_usize] as u16,
            nes,
        );
        nes_load_chrrom_1k(
            1_u8,
            (nes.nes_mapper.state.mapper207_ref().chr[0_usize] as u32).wrapping_add(1_u32) as u16,
            nes,
        );
        nes_load_chrrom_1k(
            2_u8,
            nes.nes_mapper.state.mapper207_ref().chr[1_usize] as u16,
            nes,
        );
        nes_load_chrrom_1k(
            3_u8,
            (nes.nes_mapper.state.mapper207_ref().chr[1_usize] as u32).wrapping_add(1_u32) as u16,
            nes,
        );
        nes_load_chrrom_1k(
            4_u8,
            nes.nes_mapper.state.mapper207_ref().chr[2_usize] as u16,
            nes,
        );
        nes_load_chrrom_1k(
            5_u8,
            nes.nes_mapper.state.mapper207_ref().chr[3_usize] as u16,
            nes,
        );
        nes_load_chrrom_1k(
            6_u8,
            nes.nes_mapper.state.mapper207_ref().chr[4_usize] as u16,
            nes,
        );
        nes_load_chrrom_1k(
            7_u8,
            nes.nes_mapper.state.mapper207_ref().chr[5_usize] as u16,
            nes,
        );
    }
}
unsafe fn mapper207_update_prg(nes: &mut nes) {
    unsafe {
        let total_8k: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        nes_load_prgrom_8k(
            0_u8,
            nes.nes_mapper.state.mapper207_ref().prg[0_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            nes.nes_mapper.state.mapper207_ref().prg[1_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            2_u8,
            nes.nes_mapper.state.mapper207_ref().prg[2_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            3_u8,
            (if total_8k as u32 != 0_u32 {
                (total_8k as u32).wrapping_sub(1_u32) as u16 as u32
            } else {
                0_u32
            }) as u16,
            nes,
        );
    }
}
unsafe fn mapper207_update_nt(nes: &mut nes) {
    unsafe {
        if nes.nes_rom.four_screen != 0 {
            return;
        }
        let upper_page = usize::from(nes.nes_mapper.state.mapper207_ref().chr[0] >> 7);
        let lower_page = usize::from(nes.nes_mapper.state.mapper207_ref().chr[1] >> 7);
        let ppu = &mut nes.nes_ppu;
        ppu.banks.nametable[0] = crate::nes::PpuNameBank::Vram(upper_page as u8);
        ppu.banks.nametable[1] = crate::nes::PpuNameBank::Vram(upper_page as u8);
        ppu.banks.nametable[2] = crate::nes::PpuNameBank::Vram(lower_page as u8);
        ppu.banks.nametable[3] = crate::nes::PpuNameBank::Vram(lower_page as u8);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper207() = mapper207_register_t {
            chr: [0; 6],
            prg: [0, 1, 2],
            ram_permission: 0,
        };
        mapper207_update_chr(nes);
        mapper207_update_prg(nes);
        mapper207_update_nt(nes);
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as i32 {
            32496 => {
                nes.nes_mapper.state.mapper207().chr[0_usize] = data;
                mapper207_update_chr(nes);
                mapper207_update_nt(nes);
            }
            32497 => {
                nes.nes_mapper.state.mapper207().chr[1_usize] = data;
                mapper207_update_chr(nes);
                mapper207_update_nt(nes);
            }
            32498 => {
                nes.nes_mapper.state.mapper207().chr[2_usize] = data;
                mapper207_update_chr(nes);
            }
            32499 => {
                nes.nes_mapper.state.mapper207().chr[3_usize] = data;
                mapper207_update_chr(nes);
            }
            32500 => {
                nes.nes_mapper.state.mapper207().chr[4_usize] = data;
                mapper207_update_chr(nes);
            }
            32501 => {
                nes.nes_mapper.state.mapper207().chr[5_usize] = data;
                mapper207_update_chr(nes);
            }
            32504 | 32505 => {
                nes.nes_mapper.state.mapper207().ram_permission = data;
            }
            32506 | 32507 => {
                nes.nes_mapper.state.mapper207().prg[0_usize] = data;
                mapper207_update_prg(nes);
            }
            32508 | 32509 => {
                nes.nes_mapper.state.mapper207().prg[1_usize] = data;
                mapper207_update_prg(nes);
            }
            32510 | 32511 => {
                nes.nes_mapper.state.mapper207().prg[2_usize] = data;
                mapper207_update_prg(nes);
            }
            32502 | 32503 | _ => {}
        };
    }
}
fn mapper207_ram_index(address: u16) -> u16 {
    (0x1f00_u32).wrapping_add(address as u32 & 0x7f_u32) as u16
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if address as u32 & 0xff00_u32 != 0x7f00_u32
            || nes.nes_mapper.state.mapper207_ref().ram_permission as u32 != 0xa3_u32
        {
            return 0_u8;
        }
        let sram = &nes.nes_rom.sram;
        sram[usize::from(mapper207_ram_index(address))]
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper207_update_chr(nes);
        mapper207_update_prg(nes);
        mapper207_update_nt(nes);
    }
}
pub unsafe fn nes_mapper207_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M207Init);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M207Sram);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M207ReadSram);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M207StateReapply);
    NES_OK
}
