/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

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
pub struct mapper178_t {
    pub regs: [u8; 4],
    pub prg_bank_count: u16,
    pub wram: [u8; 0x8000],
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER178_WRAM_SIZE: u32 = 0x8000_u32;
unsafe fn mapper178_update(nes: &mut nes) {
    unsafe {
        let state = *nes.nes_mapper.state.mapper178_ref();
        let sbank: u16 = (state.regs[1_usize] as u32 & 0x7_u32) as u16;
        let bbank: u16 = state.regs[2_usize] as u16;
        if state.regs[0_usize] as u32 & 0x2_u32 != 0 {
            nes_load_prgrom_16k(0_u8, ((bbank as i32) << 3_i32 | sbank as i32) as u16, nes);
            if nes.nes_mapper.state.mapper178_ref().regs[0_usize] as u32 & 0x4_u32 != 0 {
                nes_load_prgrom_16k(
                    1_u8,
                    (((bbank as i32) << 3_i32) as u32
                        | 0x6_u32
                        | nes.nes_mapper.state.mapper178_ref().regs[1_usize] as u32 & 0x1_u32)
                        as u16,
                    nes,
                );
            } else {
                nes_load_prgrom_16k(
                    1_u8,
                    (((bbank as i32) << 3_i32) as u32 | 0x7_u32) as u16,
                    nes,
                );
            }
        } else {
            let bank: u16 = ((bbank as i32) << 3_i32 | sbank as i32) as u16;
            if nes.nes_mapper.state.mapper178_ref().regs[0_usize] as u32 & 0x4_u32 != 0 {
                nes_load_prgrom_16k(0_u8, bank, nes);
                nes_load_prgrom_16k(1_u8, bank, nes);
            } else {
                nes_load_prgrom_16k(0_u8, bank, nes);
                nes_load_prgrom_16k(1_u8, (bank as u32).wrapping_add(1_u32) as u16, nes);
            }
        }
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(
                nes,
                (if nes.nes_mapper.state.mapper178_ref().regs[0_usize] as u32 & 0x1_u32 != 0 {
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
        *nes.nes_mapper.state.mapper178() = mapper178_t {
            regs: [0; 4],
            prg_bank_count: nes.nes_rom.prg_rom_size,
            wram: [0; 0x8000],
        };
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        mapper178_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if (address as u32) < 0x4800_u32 || address as u32 > 0x4fff_u32 {
            return;
        }
        nes.nes_mapper.state.mapper178().regs[(address as u32 & 0x3_u32) as usize] = data;
        mapper178_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        nes.nes_mapper.state.mapper178_ref().wram[usize::from(
            nes.nes_mapper.state.mapper178_ref().regs[3] & 0x3,
        ) * 8192
            + usize::from(address & 0x1fff)]
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        {
            let m = nes.nes_mapper.state.mapper178();
            m.wram[usize::from(m.regs[3] & 0x3) * 8192 + usize::from(address & 0x1fff)] = data;
        }
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper178_update(nes);
    }
}
pub unsafe fn nes_mapper178_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M178Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M178Apu);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M178Sram);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M178ReadSram);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M178StateReapply);
    NES_OK
}
