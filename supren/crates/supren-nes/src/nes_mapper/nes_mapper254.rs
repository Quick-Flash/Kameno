/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::nes_load_prgrom_8k;

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper254_t {
    // SAFETY: see above.
    unsafe { s.mapper254() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper254_t {
    // SAFETY: see above.
    unsafe { s.mapper254_ref() }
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
pub struct mapper254_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub security_reg: u8,
    pub chr_ram: [u8; 8192],
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper254_map_chr_ram(nes: &mut nes, slot: usize, bank: u32) {
    nes.chr_offsets[slot] = bank * 1024;
    nes.nes_ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
}
unsafe fn mapper254_update_banks(nes: &mut nes) {
    unsafe {
        let m = state_ref(&nes.nes_mapper.state);
        let prg_mode = m.bank_select >> 6 & 1;
        let last: u8 = (m.prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        let slast: u8 = (m.prg_bank_count as u32).wrapping_sub(2_u32) as u8;
        if prg_mode as u32 == 0_u32 {
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(
                0_u8,
                u16::from(m.bank_values[6_usize]) % u16::from(m.prg_bank_count),
                nes,
            );
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(
                1_u8,
                u16::from(m.bank_values[7_usize]) % u16::from(m.prg_bank_count),
                nes,
            );
            nes_load_prgrom_8k(2_u8, slast as u16, nes);
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        } else {
            nes_load_prgrom_8k(0_u8, slast as u16, nes);
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(
                1_u8,
                u16::from(m.bank_values[7_usize]) % u16::from(m.prg_bank_count),
                nes,
            );
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(
                2_u8,
                u16::from(m.bank_values[6_usize]) % u16::from(m.prg_bank_count),
                nes,
            );
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        }
        let chr_mode = state_ref(&nes.nes_mapper.state).bank_select >> 7;
        if chr_mode as u32 == 0_u32 {
            let m = state_ref(&nes.nes_mapper.state);
            let bank0 = u32::from(m.bank_values[0]);
            let bank1 = u32::from(m.bank_values[1]);
            mapper254_map_chr_ram(nes, 0, bank0 & 0x6);
            mapper254_map_chr_ram(nes, 1, (bank0 | 1) & 7);
            mapper254_map_chr_ram(nes, 2, bank1 & 0x6);
            mapper254_map_chr_ram(nes, 3, (bank1 | 1) & 7);
            let mut i = 0_usize;
            while i < 4 {
                mapper254_map_chr_ram(
                    nes,
                    4 + i,
                    u32::from(state_ref(&nes.nes_mapper.state).bank_values[2 + i]) & 7,
                );
                i += 1;
            }
        } else {
            let mut i_0 = 0_usize;
            while i_0 < 4 {
                mapper254_map_chr_ram(
                    nes,
                    i_0,
                    u32::from(state_ref(&nes.nes_mapper.state).bank_values[2 + i_0]) & 7,
                );
                i_0 += 1;
            }
            let m = state_ref(&nes.nes_mapper.state);
            let bank0 = u32::from(m.bank_values[0]);
            let bank1 = u32::from(m.bank_values[1]);
            mapper254_map_chr_ram(nes, 4, bank0 & 0x6);
            mapper254_map_chr_ram(nes, 5, (bank0 | 1) & 7);
            mapper254_map_chr_ram(nes, 6, bank1 & 0x6);
            mapper254_map_chr_ram(nes, 7, (bank1 | 1) & 7);
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        *m = mapper254_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8,
            security_reg: 0,
            chr_ram: [0; 8192],
        };
        m.bank_values[7] = 1;
        mapper254_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).bank_select = data;
                mapper254_update_banks(nes);
            }
            32769 => {
                let m = state(&mut nes.nes_mapper.state);
                let reg: u8 = (m.bank_select as u32 & 0x7_u32) as u8;
                m.bank_values[reg as usize] = data;
                mapper254_update_banks(nes);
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
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    if address as u32 == 0x6001_u32 {
        state(&mut nes.nes_mapper.state).security_reg = data;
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
pub(crate) unsafe fn mapper254_state_reapply(nes: &mut nes) {
    unsafe {
        mapper254_update_banks(nes);
    }
}
pub unsafe fn nes_mapper254_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M254Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M254Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M254Sram);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M254Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M254StateReapply);
    NES_OK
}
