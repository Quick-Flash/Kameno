/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper165_t {
    // SAFETY: see above.
    unsafe { s.mapper165() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper165_t {
    // SAFETY: see above.
    unsafe { s.mapper165_ref() }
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
pub struct mapper165_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub chr_latch: [u8; 2],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub chr_ram: [u8; 4096],
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper165_set_chr_slot(nes: &mut nes, slot: u8, page: u8) {
    let chr_bank_count = state_ref(&nes.nes_mapper.state).chr_bank_count;
    if page == 0 && nes.nes_rom.chr_rom_size != 0 {
        for page_offset in 0..4 {
            let index = usize::from(slot) * 4 + page_offset;
            nes.chr_offsets[index] = (page_offset * 1024) as u32;
            nes.nes_ppu.banks.pattern[index] = crate::nes::PpuPatternBank::Delegated;
        }
        return;
    }
    let mut p4 = u16::from(page >> 2);
    if chr_bank_count as u32 != 0_u32 {
        p4 = (p4 as u32).wrapping_rem(if (chr_bank_count as u32).wrapping_div(4_u32) != 0 {
            (chr_bank_count as u32).wrapping_div(4_u32)
        } else {
            1_u32
        }) as u16;
    }
    nes_load_chrrom_4k(slot, p4, nes);
}
unsafe fn mapper165_update_banks(nes: &mut nes) {
    unsafe {
        let m = state_ref(&nes.nes_mapper.state);
        let prg_mode = m.bank_select >> 6 & 1;
        let last: u16 = (m.prg_bank_count as u32).wrapping_sub(1_u32) as u16;
        let slast: u16 = (m.prg_bank_count as u32).wrapping_sub(2_u32) as u16;
        let mut prg: [u16; 4] = [0; 4];
        if prg_mode as u32 == 0_u32 {
            prg[0_usize] = u16::from(m.bank_values[6_usize]) % m.prg_bank_count;
            prg[1_usize] = u16::from(m.bank_values[7_usize]) % m.prg_bank_count;
            prg[2_usize] = slast;
            prg[3_usize] = last;
        } else {
            prg[0_usize] = slast;
            prg[1_usize] = u16::from(m.bank_values[7_usize]) % m.prg_bank_count;
            prg[2_usize] = u16::from(m.bank_values[6_usize]) % m.prg_bank_count;
            prg[3_usize] = last;
        }
        let mut i: u8 = 0_u8;
        while (i as u32) < 4_u32 {
            nes_load_prgrom_8k(i, prg[i as usize], nes);
            i = i.wrapping_add(1);
        }
        mapper165_set_chr_slot(
            nes,
            0_u8,
            state_ref(&nes.nes_mapper.state).bank_values[(if nes
                .nes_mapper
                .state
                .mapper165_ref()
                .chr_latch[0_usize]
                != 0
            {
                1_u32
            } else {
                0_u32
            }) as usize],
        );
        mapper165_set_chr_slot(
            nes,
            1_u8,
            state_ref(&nes.nes_mapper.state).bank_values[(if nes
                .nes_mapper
                .state
                .mapper165_ref()
                .chr_latch[1_usize]
                != 0
            {
                4_u32
            } else {
                2_u32
            }) as usize],
        );
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper165_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            chr_latch: [0; 2],
            prg_bank_count: 0,
            chr_bank_count: 0,
            chr_ram: [0; 4096],
        };
        state(&mut nes.nes_mapper.state).prg_bank_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        state(&mut nes.nes_mapper.state).chr_bank_count =
            (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        let m = state(&mut nes.nes_mapper.state);
        m.bank_values[6] = 0;
        m.bank_values[7] = 1;
        mapper165_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).bank_select = data;
                mapper165_update_banks(nes);
            }
            32769 => {
                let m = state(&mut nes.nes_mapper.state);
                let selected = usize::from(m.bank_select & 7);
                m.bank_values[selected] = data;
                mapper165_update_banks(nes);
            }
            40960 => {
                state(&mut nes.nes_mapper.state).mirroring = data & 1;
                if nes.nes_rom.four_screen == 0 {
                    let mirror = if state_ref(&nes.nes_mapper.state).mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    nes_ppu_screen_mirrors(nes, mirror);
                }
            }
            49152 => {
                state(&mut nes.nes_mapper.state).irq_latch = data;
            }
            49153 => {
                state(&mut nes.nes_mapper.state).irq_reload = 1;
            }
            57344 => {
                state(&mut nes.nes_mapper.state).irq_enabled = 0;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                state(&mut nes.nes_mapper.state).irq_enabled = 1;
            }
            40961 | _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
        return;
    }
    let m = state(&mut nes.nes_mapper.state);
    if m.irq_counter == 0 || m.irq_reload != 0 {
        m.irq_counter = m.irq_latch;
    } else {
        m.irq_counter = m.irq_counter.wrapping_sub(1);
    }
    if state_ref(&nes.nes_mapper.state).irq_counter == 0
        && state_ref(&nes.nes_mapper.state).irq_enabled != 0
    {
        nes_cpu_irq(nes);
    }
    state(&mut nes.nes_mapper.state).irq_reload = 0;
}
pub(crate) unsafe fn nes_mapper_ppu(nes: &mut nes, address: u16) {
    unsafe {
        match address as u32 & 0x1ff8_u32 {
            4048 | 4072 => {
                state(&mut nes.nes_mapper.state).chr_latch[((address >> 12) & 1) as usize] =
                    (if address as u32 & 0x8_u32 == 0x8_u32 {
                        1_u32
                    } else {
                        0_u32
                    }) as u8;
                mapper165_update_banks(nes);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper165_update_banks(nes);
    }
}
pub unsafe fn nes_mapper165_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M165Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M165Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M165Hsync);
    nes.nes_mapper.mapper_ppu = Some(crate::hooks::PpuHook::M165Ppu);
    nes.nes_mapper.mapper_ppu_tile_min = 0xfd_u8;
    nes.nes_mapper.mapper_ppu_tile_max = 0xfe_u8;
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M165StateReapply);
    NES_OK
}
