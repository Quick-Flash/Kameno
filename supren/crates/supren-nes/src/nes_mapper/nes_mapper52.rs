/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper52_t {
    // SAFETY: see above.
    unsafe { s.mapper52() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper52_t {
    // SAFETY: see above.
    unsafe { s.mapper52_ref() }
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
pub struct mapper52_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub outer: u8,
    pub locked: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper52_update_banks(nes: &mut nes) {
    unsafe {
        let m = state_ref(&nes.nes_mapper.state);
        let prg_mode = (m.bank_select >> 6) & 1;
        let chr_mode = (m.bank_select >> 7) & 1;
        let outer_prg = m.outer & 0x7;
        let outer_chr = (m.outer >> 3) & 0x7;
        let mut prg_off = outer_prg.wrapping_mul(16);
        let mut chr_off = outer_chr.wrapping_mul(8);
        if prg_off >= state_ref(&nes.nes_mapper.state).prg_bank_count {
            prg_off = 0_u8;
        }
        if chr_off >= state_ref(&nes.nes_mapper.state).chr_bank_count {
            chr_off = 0_u8;
        }
        let mut last = prg_off.wrapping_add(15);
        let mut slast = prg_off.wrapping_add(14);
        if last >= state_ref(&nes.nes_mapper.state).prg_bank_count {
            last = nes
                .nes_mapper
                .state
                .mapper52_ref()
                .prg_bank_count
                .wrapping_sub(1);
        }
        if slast >= state_ref(&nes.nes_mapper.state).prg_bank_count {
            slast = nes
                .nes_mapper
                .state
                .mapper52_ref()
                .prg_bank_count
                .wrapping_sub(2);
        }
        if prg_mode as u32 == 0_u32 {
            nes_load_prgrom_8k(
                0_u8,
                (prg_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[6_usize] as u32)
                        .wrapping_rem(16_u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                (prg_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[7_usize] as u32)
                        .wrapping_rem(16_u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_prgrom_8k(2_u8, slast as u16, nes);
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        } else {
            nes_load_prgrom_8k(0_u8, slast as u16, nes);
            nes_load_prgrom_8k(
                1_u8,
                (prg_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[7_usize] as u32)
                        .wrapping_rem(16_u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                (prg_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[6_usize] as u32)
                        .wrapping_rem(16_u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        }
        if state_ref(&nes.nes_mapper.state).chr_bank_count as u32 == 0_u32 {
            return;
        }
        let mut cs: u8 = 8_u8;
        chr_off = (outer_chr as u32).wrapping_mul(64_u32) as u8;
        if chr_off >= state_ref(&nes.nes_mapper.state).chr_bank_count {
            chr_off = 0_u8;
        }
        cs = 64_u8;
        if chr_mode as u32 == 0_u32 {
            nes_load_chrrom_1k(
                0_u8,
                (chr_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[0_usize] as u32 & 0xfe_u32)
                        .wrapping_rem(cs as u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                (chr_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[0_usize] as u32 | 0x1_u32)
                        .wrapping_rem(cs as u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                (chr_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[1_usize] as u32 & 0xfe_u32)
                        .wrapping_rem(cs as u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                (chr_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[1_usize] as u32 | 0x1_u32)
                        .wrapping_rem(cs as u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                u16::from(
                    chr_off.wrapping_add(state_ref(&nes.nes_mapper.state).bank_values[2] % cs),
                ),
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                u16::from(
                    chr_off.wrapping_add(state_ref(&nes.nes_mapper.state).bank_values[3] % cs),
                ),
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                u16::from(
                    chr_off.wrapping_add(state_ref(&nes.nes_mapper.state).bank_values[4] % cs),
                ),
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                u16::from(
                    chr_off.wrapping_add(state_ref(&nes.nes_mapper.state).bank_values[5] % cs),
                ),
                nes,
            );
        } else {
            nes_load_chrrom_1k(
                0_u8,
                u16::from(
                    chr_off.wrapping_add(state_ref(&nes.nes_mapper.state).bank_values[2] % cs),
                ),
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                u16::from(
                    chr_off.wrapping_add(state_ref(&nes.nes_mapper.state).bank_values[3] % cs),
                ),
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                u16::from(
                    chr_off.wrapping_add(state_ref(&nes.nes_mapper.state).bank_values[4] % cs),
                ),
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                u16::from(
                    chr_off.wrapping_add(state_ref(&nes.nes_mapper.state).bank_values[5] % cs),
                ),
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                (chr_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[0_usize] as u32 & 0xfe_u32)
                        .wrapping_rem(cs as u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                (chr_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[0_usize] as u32 | 0x1_u32)
                        .wrapping_rem(cs as u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                (chr_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[1_usize] as u32 & 0xfe_u32)
                        .wrapping_rem(cs as u32),
                ) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                (chr_off as u32).wrapping_add(
                    (state_ref(&nes.nes_mapper.state).bank_values[1_usize] as u32 | 0x1_u32)
                        .wrapping_rem(cs as u32),
                ) as u8 as u16,
                nes,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper52_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8) as u8,
            outer: 0,
            locked: 0,
        };
        let m = state(&mut nes.nes_mapper.state);
        m.bank_values[6] = 0;
        m.bank_values[7] = 1;
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper52_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).bank_select = data;
                mapper52_update_banks(nes);
            }
            32769 => {
                let m = state(&mut nes.nes_mapper.state);
                let reg: u8 = (m.bank_select as u32 & 0x7_u32) as u8;
                m.bank_values[reg as usize] = data;
                mapper52_update_banks(nes);
            }
            40960 => {
                state(&mut nes.nes_mapper.state).mirroring = (data as u32 & 1_u32) as u8;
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
            40961 | _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).locked != 0 {
            return;
        }
        if data as u32 & 0x40_u32 != 0 {
            state(&mut nes.nes_mapper.state).locked = 1_u8;
        }
        state(&mut nes.nes_mapper.state).outer = (data as u32 & 0x3f_u32) as u8;
        mapper52_update_banks(nes);
    }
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
pub unsafe fn nes_mapper52_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M52Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M52Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M52Sram);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M52Hsync);
    NES_OK
}
