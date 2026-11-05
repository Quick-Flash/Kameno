/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::nes_apu_expansion_write;

use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper85_register_t {
    // SAFETY: see above.
    unsafe { s.mapper85() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper85_register_t {
    // SAFETY: see above.
    unsafe { s.mapper85_ref() }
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
pub struct mapper85_register_t {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub irq_latch: u8,
    pub irq_counter: u16,
    pub irq_enable: u8,
    pub irq_enable_ack: u8,
    pub irq_cycle_mode: u8,
    pub irq_cycle_accum: u16,
    pub chr_ram: [u8; 8192],
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_VRC7: i32 = 5_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper85_set_chr_bank(nes: &mut nes, slot: u8, bank: u8) {
    if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_1k(slot, bank as u16, nes);
    } else {
        nes.chr_offsets[slot as usize] = u32::from(bank & 7) * 1024;
        nes.nes_ppu.banks.pattern[slot as usize] = crate::nes::PpuPatternBank::Delegated;
    };
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper85_register_t {
            prg: [0; 3],
            chr: [0; 8],
            mirror: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_enable: 0,
            irq_enable_ack: 0,
            irq_cycle_mode: 0,
            irq_cycle_accum: 0,
            chr_ram: [0; 8192],
        };
        let prg_banks = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        for slot in 0..3 {
            nes_load_prgrom_8k(slot, 0, nes);
        }
        nes_load_prgrom_8k(3, prg_banks.wrapping_sub(1), nes);
        for slot in 0..8 {
            mapper85_set_chr_bank(nes, slot, 0);
        }
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
    }
}
static mut vrc7_mirror_table: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, mut address: u16, data: u8) {
    unsafe {
        if address as u32 & 0x10_u32 != 0 && address as u32 & 0xf010_u32 != 0x9010_u32 {
            address = ((address as u32 | 0x8_u32) & !(0x10_u32)) as u16;
        }
        if address as u32 >= 0xa000_u32 && address as u32 <= 0xdfff_u32 {
            let idx: u8 = ((address as i32 >> 14_u32) as u32 & 1_u32)
                .wrapping_mul(2_u32)
                .wrapping_add((address as i32 >> 12_u32) as u32 & 1_u32)
                .wrapping_mul(2_u32)
                .wrapping_add((address as i32 >> 3_u32) as u32 & 1_u32)
                as u8;
            state(&mut nes.nes_mapper.state).chr[idx as usize] = data;
            mapper85_set_chr_bank(nes, idx, state_ref(&nes.nes_mapper.state).chr[idx as usize]);
            return;
        }
        match address as u32 & 0xf038_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).prg[0_usize] = data;
                nes_load_prgrom_8k(
                    0_u8,
                    state_ref(&nes.nes_mapper.state).prg[0_usize] as u16,
                    nes,
                );
            }
            32776 => {
                state(&mut nes.nes_mapper.state).prg[1_usize] = data;
                nes_load_prgrom_8k(
                    1_u8,
                    state_ref(&nes.nes_mapper.state).prg[1_usize] as u16,
                    nes,
                );
            }
            36864 => {
                state(&mut nes.nes_mapper.state).prg[2_usize] = data;
                nes_load_prgrom_8k(
                    2_u8,
                    state_ref(&nes.nes_mapper.state).prg[2_usize] as u16,
                    nes,
                );
            }
            36880 | 36912 => {
                nes_apu_expansion_write(nes, address, data);
            }
            57344 => {
                nes_apu_expansion_write(nes, address, data);
                state(&mut nes.nes_mapper.state).mirror = (data as u32 & 0x3_u32) as u8;
                if nes.nes_rom.four_screen as i32 == 0_i32 {
                    nes_ppu_screen_mirrors(
                        nes,
                        vrc7_mirror_table[state_ref(&nes.nes_mapper.state).mirror as usize],
                    );
                }
            }
            57352 => {
                state(&mut nes.nes_mapper.state).irq_latch = data;
            }
            61440 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_cycle_accum = 0_u16;
                m.irq_cycle_mode = (data as u32 & 0x4_u32) as u8;
                m.irq_enable = (data as u32 & 0x2_u32) as u8;
                m.irq_enable_ack = (data as u32 & 0x1_u32) as u8;
                if data as u32 & 0x2_u32 != 0 {
                    let m = state(&mut nes.nes_mapper.state);
                    m.irq_counter = m.irq_latch as u16;
                }
                nes.nes_cpu.irq_pending = 0_u8;
            }
            61448 => {
                nes.nes_cpu.irq_pending = 0_u8;
                let m = state(&mut nes.nes_mapper.state);
                m.irq_enable = m.irq_enable_ack;
            }
            _ => {}
        };
    }
}
unsafe fn mapper85_irq_tick(nes: &mut nes) {
    let m = state(&mut nes.nes_mapper.state);
    m.irq_counter = m.irq_counter.wrapping_add(1);
    if state_ref(&nes.nes_mapper.state).irq_counter as u32 & 0x100_u32 != 0 {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_latch as u16;
        nes_cpu_irq(nes);
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, mut cycles: u16) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).irq_enable == 0 {
            return;
        }
        if state_ref(&nes.nes_mapper.state).irq_cycle_mode != 0 {
            loop {
                let fresh0 = cycles;
                cycles = cycles.wrapping_sub(1);
                if !(fresh0 != 0) {
                    break;
                }
                mapper85_irq_tick(nes);
            }
            return;
        }
        let m = state(&mut nes.nes_mapper.state);
        m.irq_cycle_accum =
            (m.irq_cycle_accum as u32).wrapping_add((cycles as u32).wrapping_mul(3_u32)) as u16;
        while state_ref(&nes.nes_mapper.state).irq_cycle_accum as u32 >= 341_u32 {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_cycle_accum = (m.irq_cycle_accum as u32).wrapping_sub(341_u32) as u16;
            mapper85_irq_tick(nes);
        }
    }
}
pub unsafe fn nes_mapper85_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_audio = NES_APU_EXP_VRC7 as u8;
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M85Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M85Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M85CpuClock);
    NES_OK
}
