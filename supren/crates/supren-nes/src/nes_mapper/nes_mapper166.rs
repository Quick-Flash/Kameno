/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper166_t {
    pub regs: [u8; 4],
    pub accum: u8,
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper166_update_banks(nes: &mut nes) {
    unsafe {
        let mut i: u8 = 0_u8;
        while (i as u32) < 4_u32 {
            nes_load_prgrom_8k(
                i,
                (nes.nes_mapper.state.mapper166_ref().regs[i as usize] as u32).wrapping_rem(
                    if nes.nes_mapper.state.mapper166_ref().prg_bank_count as u32 > 0_u32 {
                        nes.nes_mapper.state.mapper166_ref().prg_bank_count as u32
                    } else {
                        1_u32
                    },
                ) as u16,
                nes,
            );
            i = i.wrapping_add(1);
        }
        if nes.nes_mapper.state.mapper166_ref().chr_bank_count as u32 > 0_u32 {
            let mut chr8: u8 = (nes.nes_mapper.state.mapper166_ref().chr_bank_count as u32)
                .wrapping_div(8_u32) as u8;
            if chr8 as u32 == 0_u32 {
                chr8 = 1_u8;
            }
            nes_load_chrrom_8k(
                0_u8,
                (nes.nes_mapper.state.mapper166_ref().accum as i32 % chr8 as i32) as u8 as u16,
                nes,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper166() = mapper166_t {
            regs: [0; 4],
            accum: 0,
            reg_sel: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        if nes.nes_mapper.state.mapper166_ref().chr_bank_count as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper166_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe000_u32 {
            32768 => {
                nes.nes_mapper.state.mapper166().accum =
                    (((nes.nes_mapper.state.mapper166().accum as i32) << 2_u32) as u32
                        | data as u32 & 0x3_u32) as u8;
                nes.nes_mapper.state.mapper166().regs[0_usize] =
                    (nes.nes_mapper.state.mapper166().accum as u32 & 0x1f_u32) as u8;
                mapper166_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper166().accum =
                    (((nes.nes_mapper.state.mapper166().accum as i32) << 2_u32) as u32
                        | data as u32 & 0x3_u32) as u8;
                nes.nes_mapper.state.mapper166().regs[1_usize] =
                    (nes.nes_mapper.state.mapper166().accum as u32 & 0x1f_u32) as u8;
                mapper166_update_banks(nes);
            }
            49152 => {
                nes.nes_mapper.state.mapper166().regs[2_usize] = (data as u32 & 0x1f_u32) as u8;
                mapper166_update_banks(nes);
            }
            57344 => {
                nes.nes_mapper.state.mapper166().regs[3_usize] = (data as u32 & 0x1f_u32) as u8;
                mapper166_update_banks(nes);
            }
            _ => {}
        };
    }
}
pub unsafe fn nes_mapper166_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M166Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M166Write);
    NES_OK
}
