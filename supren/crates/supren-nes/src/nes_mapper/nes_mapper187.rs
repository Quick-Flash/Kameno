/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper187_t {
    // SAFETY: see above.
    unsafe { s.mapper187() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper187_t {
    // SAFETY: see above.
    unsafe { s.mapper187_ref() }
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
pub struct mapper187_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub prg_ram_protect: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub ex_regs: [u8; 2],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper187_load_prg8k(nes: &mut nes, prg_bank_count: u16, slot: u8, page: u16) {
    if prg_bank_count as u32 == 0_u32 {
        return;
    }
    nes_load_prgrom_8k(slot, page % prg_bank_count, nes);
}
unsafe fn mapper187_load_chr1k(
    nes: &mut nes,
    bank_select: u8,
    chr_bank_count: u16,
    slot: u8,
    bank: u16,
) {
    let chr_mode = bank_select >> 7;
    let mut page: u16 = bank;
    if (chr_mode != 0 && slot >= 4) || (chr_mode == 0 && slot < 4) {
        page |= 0x100;
    }
    if chr_bank_count as u32 > 0_u32 {
        nes_load_chrrom_1k(slot, page % chr_bank_count, nes);
    }
}
unsafe fn mapper187_update_banks(nes: &mut nes) {
    unsafe {
        let m = *state_ref(&nes.nes_mapper.state);
        let prg_mode = m.bank_select >> 6 & 1;
        let chr_mode = m.bank_select >> 7;
        if m.ex_regs[0_usize] as u32 & 0x80_u32 != 0 {
            let mut ex_page: u16 = (m.ex_regs[0_usize] as u32 & 0x1f_u32) as u16;
            if m.ex_regs[0_usize] as u32 & 0x20_u32 != 0 {
                if m.ex_regs[0_usize] as u32 & 0x40_u32 != 0 {
                    ex_page = (ex_page as u32 & 0xfc_u32) as u16;
                    let mut slot: u8 = 0_u8;
                    while (slot as u32) < 4_u32 {
                        mapper187_load_prg8k(
                            nes,
                            m.prg_bank_count,
                            slot,
                            ex_page + u16::from(slot),
                        );
                        slot = slot.wrapping_add(1);
                    }
                } else {
                    ex_page = (ex_page as u32 & 0xfe_u32) as u16;
                    let mut slot_0: u8 = 0_u8;
                    while (slot_0 as u32) < 4_u32 {
                        mapper187_load_prg8k(
                            nes,
                            m.prg_bank_count,
                            slot_0,
                            (ex_page << 1) + u16::from(slot_0),
                        );
                        slot_0 = slot_0.wrapping_add(1);
                    }
                }
            } else {
                let half = ex_page << 1;
                mapper187_load_prg8k(nes, m.prg_bank_count, 0_u8, half);
                mapper187_load_prg8k(
                    nes,
                    m.prg_bank_count,
                    1_u8,
                    (half as u32).wrapping_add(1_u32) as u16,
                );
                mapper187_load_prg8k(nes, m.prg_bank_count, 2_u8, half);
                mapper187_load_prg8k(
                    nes,
                    m.prg_bank_count,
                    3_u8,
                    (half as u32).wrapping_add(1_u32) as u16,
                );
            }
        } else {
            let count: u16 = (if m.prg_bank_count as u32 != 0_u32 {
                m.prg_bank_count as u32
            } else {
                1_u32
            }) as u16;
            let last: u16 = (count as u32).wrapping_sub(1_u32) as u16;
            let slast: u16 = (if count as u32 >= 2_u32 {
                (count as u32).wrapping_sub(2_u32)
            } else {
                0_u32
            }) as u16;
            if prg_mode as u32 == 0_u32 {
                mapper187_load_prg8k(
                    nes,
                    m.prg_bank_count,
                    0_u8,
                    (m.bank_values[6_usize] as u32 & 0x3f_u32) as u16,
                );
                mapper187_load_prg8k(
                    nes,
                    m.prg_bank_count,
                    1_u8,
                    (m.bank_values[7_usize] as u32 & 0x3f_u32) as u16,
                );
                mapper187_load_prg8k(nes, m.prg_bank_count, 2_u8, slast);
                mapper187_load_prg8k(nes, m.prg_bank_count, 3_u8, last);
            } else {
                mapper187_load_prg8k(nes, m.prg_bank_count, 0_u8, slast);
                mapper187_load_prg8k(
                    nes,
                    m.prg_bank_count,
                    1_u8,
                    (m.bank_values[7_usize] as u32 & 0x3f_u32) as u16,
                );
                mapper187_load_prg8k(
                    nes,
                    m.prg_bank_count,
                    2_u8,
                    (m.bank_values[6_usize] as u32 & 0x3f_u32) as u16,
                );
                mapper187_load_prg8k(nes, m.prg_bank_count, 3_u8, last);
            }
        }
        if chr_mode as u32 == 0_u32 {
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                0_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                1_u8,
                (m.bank_values[0_usize] as u32 | 0x1_u32) as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                2_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                3_u8,
                (m.bank_values[1_usize] as u32 | 0x1_u32) as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                4_u8,
                m.bank_values[2_usize] as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                5_u8,
                m.bank_values[3_usize] as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                6_u8,
                m.bank_values[4_usize] as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                7_u8,
                m.bank_values[5_usize] as u16,
            );
        } else {
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                0_u8,
                m.bank_values[2_usize] as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                1_u8,
                m.bank_values[3_usize] as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                2_u8,
                m.bank_values[4_usize] as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                3_u8,
                m.bank_values[5_usize] as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                4_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                5_u8,
                (m.bank_values[0_usize] as u32 | 0x1_u32) as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                6_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper187_load_chr1k(
                nes,
                m.bank_select,
                m.chr_bank_count,
                7_u8,
                (m.bank_values[1_usize] as u32 | 0x1_u32) as u16,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        *m = mapper187_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            prg_ram_protect: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            ex_regs: [0; 2],
            prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8),
        };
        m.bank_values[6] = 0;
        m.bank_values[7] = 1;
        mapper187_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let m = state(&mut nes.nes_mapper.state);
        if address as u32 == 0x8000_u32 {
            m.ex_regs[1_usize] = 1_u8;
        } else if address as u32 == 0x8001_u32 && m.ex_regs[1_usize] as u32 != 1_u32 {
            return;
        }
        match address as u32 & 0xe001_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).bank_select = data;
                mapper187_update_banks(nes);
            }
            32769 => {
                let m = state(&mut nes.nes_mapper.state);
                let reg: u8 = (m.bank_select as u32 & 0x7_u32) as u8;
                m.bank_values[reg as usize] = data;
                mapper187_update_banks(nes);
            }
            40960 => {
                state(&mut nes.nes_mapper.state).mirroring = (data as u32 & 0x1_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if state_ref(&nes.nes_mapper.state).mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            40961 => {
                state(&mut nes.nes_mapper.state).prg_ram_protect = data;
            }
            49152 => {
                state(&mut nes.nes_mapper.state).irq_latch = data;
            }
            49153 => {
                state(&mut nes.nes_mapper.state).irq_reload = 1_u8;
            }
            57344 => {
                state(&mut nes.nes_mapper.state).irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                state(&mut nes.nes_mapper.state).irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
unsafe fn mapper187_write_outer(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 != 0x5000_u32 && address as u32 != 0x6000_u32 {
            return;
        }
        state(&mut nes.nes_mapper.state).ex_regs[0_usize] = data;
        mapper187_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper187_write_outer(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper187_write_outer(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        static mut security: [u8; 4] = [0x83_u8, 0x83_u8, 0x42_u8, 0_u8];
        if address as u32 >= 0x5000_u32 && address as u32 <= 0x5fff_u32 {
            return security
                [(state_ref(&nes.nes_mapper.state).ex_regs[1_usize] as u32 & 0x3_u32) as usize];
        }
        0_u8
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    unsafe { nes_mapper_read_apu(nes, address) }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
        return;
    }
    let m = state_ref(&nes.nes_mapper.state);
    if m.irq_counter == 0 || m.irq_reload != 0 {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_latch;
    } else {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_counter.wrapping_sub(1);
    }
    let m = state_ref(&nes.nes_mapper.state);
    if m.irq_counter == 0 && m.irq_enabled != 0 {
        nes_cpu_irq(nes);
    }
    state(&mut nes.nes_mapper.state).irq_reload = 0_u8;
}
pub(crate) unsafe fn mapper187_state_reapply(nes: &mut nes) {
    unsafe {
        mapper187_update_banks(nes);
    }
}
pub unsafe fn nes_mapper187_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M187Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M187Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M187Hsync);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M187Apu);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M187Sram);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M187ReadApu);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M187ReadSram);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M187StateReapply);
    NES_OK
}
