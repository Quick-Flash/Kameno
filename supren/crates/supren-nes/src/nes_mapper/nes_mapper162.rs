/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper162_t {
    pub regs: [u8; 4],
    pub prg_page_count: u16,
    pub chr_page_count: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper162_update_banks(nes: &mut nes) {
    unsafe {
        let mut page: u16 = 0;
        match nes.nes_mapper.state.mapper162_ref().regs[3_usize] as u32 & 0x5_u32 {
            0 => {
                page = (nes.nes_mapper.state.mapper162_ref().regs[0_usize] as u32 & 0xc_u32
                    | nes.nes_mapper.state.mapper162_ref().regs[1_usize] as u32 & 0x2_u32
                    | (nes.nes_mapper.state.mapper162_ref().regs[2_usize] as u32 & 0xf_u32)
                        << 4_i32) as u16;
            }
            1 => {
                page = (nes.nes_mapper.state.mapper162_ref().regs[0_usize] as u32 & 0xc_u32
                    | (nes.nes_mapper.state.mapper162_ref().regs[2_usize] as u32 & 0xf_u32)
                        << 4_i32) as u16;
            }
            4 => {
                page = (nes.nes_mapper.state.mapper162_ref().regs[0_usize] as u32 & 0xe_u32
                    | (nes.nes_mapper.state.mapper162_ref().regs[1_usize] as i32 >> 1_i32) as u32
                        & 0x1_u32
                    | (nes.nes_mapper.state.mapper162_ref().regs[2_usize] as u32 & 0xf_u32)
                        << 4_i32) as u16;
            }
            _ => {
                page = (nes.nes_mapper.state.mapper162_ref().regs[0_usize] as u32 & 0xf_u32
                    | (nes.nes_mapper.state.mapper162_ref().regs[2_usize] as u32 & 0xf_u32)
                        << 4_i32) as u16;
            }
        }
        if nes.nes_mapper.state.mapper162_ref().prg_page_count as u32 != 0_u32 {
            page =
                (page as i32 % nes.nes_mapper.state.mapper162_ref().prg_page_count as i32) as u16;
        }
        nes_load_prgrom_16k(0_u8, (page as u32).wrapping_mul(2_u32) as u16, nes);
        nes_load_prgrom_16k(
            1_u8,
            (page as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u16,
            nes,
        );
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper162() = mapper162_t {
            regs: [0; 4],
            prg_page_count: 0,
            chr_page_count: 0,
        };
        nes.nes_mapper.state.mapper162().prg_page_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u16;
        nes.nes_mapper.state.mapper162().chr_page_count = nes.nes_rom.chr_rom_size;
        nes.nes_mapper.state.mapper162().regs[0_usize] = 3_u8;
        nes.nes_mapper.state.mapper162().regs[1_usize] = 0_u8;
        nes.nes_mapper.state.mapper162().regs[2_usize] = 0_u8;
        nes.nes_mapper.state.mapper162().regs[3_usize] = 7_u8;
        mapper162_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        nes.nes_mapper.state.mapper162().regs
            [((address as i32 >> 8_i32) as u32 & 0x3_u32) as usize] = data;
        mapper162_update_banks(nes);
    }
}
pub unsafe fn nes_mapper162_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M162Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M162Apu);
    NES_OK
}
