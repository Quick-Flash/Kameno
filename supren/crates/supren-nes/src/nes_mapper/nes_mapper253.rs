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
fn state(s: &mut MapperState) -> &mut mapper253_t {
    // SAFETY: see above.
    unsafe { s.mapper253() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper253_t {
    // SAFETY: see above.
    unsafe { s.mapper253_ref() }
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
pub struct mapper253_t {
    pub prg: [u8; 2],
    pub chrlo: [u8; 8],
    pub chrhi: [u8; 8],
    pub mirror: u8,
    pub vlock: u8,
    pub irq_enable: u8,
    pub irq_latch: u8,
    pub irq_counter: u16,
    pub irq_clock: u32,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
static mapper253_mirror_tbl: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
fn mapper253_sync(nes: &mut nes) {
    let prg_banks: u16 = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    if prg_banks == 0 {
        return;
    }
    nes_load_prgrom_8k(
        0_u8,
        u16::from(state_ref(&nes.nes_mapper.state).prg[0_usize]) % prg_banks,
        nes,
    );
    nes_load_prgrom_8k(
        1_u8,
        u16::from(state_ref(&nes.nes_mapper.state).prg[1_usize]) % prg_banks,
        nes,
    );
    nes_load_prgrom_8k(2_u8, prg_banks.wrapping_sub(2), nes);
    nes_load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1), nes);
    let chr_banks: u16 = nes.nes_rom.chr_rom_size.wrapping_mul(8);
    let mut i: u8 = 0_u8;
    while i < 8 {
        let m = state_ref(&nes.nes_mapper.state);
        let chr: u16 = u16::from(m.chrlo[i as usize]) | (m.chrhi[i as usize] as u16) << 8;
        if (m.chrlo[i as usize] == 4 || m.chrlo[i as usize] == 5) && m.vlock == 0 {
            let slot = usize::from(i);
            nes.chr_offsets[slot] = u32::from(chr & 1) * 1024;
            nes.nes_ppu.banks.pattern[i as usize] = crate::nes::PpuPatternBank::Delegated;
        } else if chr_banks > 0 {
            nes_load_chrrom_1k(i, chr % chr_banks, nes);
        }
        i = i.wrapping_add(1);
    }
    if nes.nes_rom.four_screen == 0 {
        let mirror_type =
            mapper253_mirror_tbl[usize::from(state_ref(&nes.nes_mapper.state).mirror & 3)];
        nes_ppu_screen_mirrors(nes, mirror_type);
    }
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper253_t {
        prg: [0; 2],
        chrlo: [0; 8],
        chrhi: [0; 8],
        mirror: 0,
        vlock: 0,
        irq_enable: 0,
        irq_latch: 0,
        irq_counter: 0,
        irq_clock: 0,
    };
    mapper253_sync(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    let m = state(&mut nes.nes_mapper.state);
    if (0xb000..=0xe00c).contains(&address) {
        let ind: u8 = (((address & 8 | (address >> 8)) >> 3).wrapping_add(2) & 7) as u8;
        let sar: u8 = (address & 4) as u8;
        let clo: u8;
        if sar != 0 {
            clo = m.chrlo[ind as usize] & 0xf | (data & 0xf) << 4;
            m.chrhi[ind as usize] = data >> 4;
        } else {
            clo = m.chrlo[ind as usize] & 0xf0 | data & 0xf;
        }
        m.chrlo[ind as usize] = clo;
        if ind == 0 {
            if clo == 0xc8 {
                m.vlock = 0_u8;
            } else if clo == 0x88 {
                m.vlock = 1_u8;
            }
        }
        mapper253_sync(nes);
        return;
    }
    match address {
        32784 => {
            m.prg[0_usize] = data;
            mapper253_sync(nes);
        }
        40976 => {
            m.prg[1_usize] = data;
            mapper253_sync(nes);
        }
        37888 => {
            m.mirror = data & 3;
            mapper253_sync(nes);
        }
        61440 => {
            nes.nes_cpu.irq_pending = 0_u8;
            m.irq_latch = m.irq_latch & 0xf0 | data & 0xf;
        }
        61444 => {
            nes.nes_cpu.irq_pending = 0_u8;
            m.irq_latch = m.irq_latch & 0xf | (data & 0xf) << 4;
        }
        61448 => {
            nes.nes_cpu.irq_pending = 0_u8;
            m.irq_clock = 0_u32;
            m.irq_counter = m.irq_latch as u16;
            m.irq_enable = (if data & 2 != 0 { 1_u32 } else { 0_u32 }) as u8;
        }
        _ => {}
    };
}
pub(crate) fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    if state_ref(&nes.nes_mapper.state).irq_enable == 0 {
        return;
    }
    // SAFETY: this mapper is selected, so its state variant is active (see `state`).
    state(&mut nes.nes_mapper.state).irq_clock = unsafe { nes.nes_mapper.state.mapper253() }
        .irq_clock
        .wrapping_add((cycles as u32).wrapping_mul(3_u32));
    while state_ref(&nes.nes_mapper.state).irq_clock >= 341_u32 {
        // SAFETY: this mapper is selected, so its state variant is active (see `state`).
        state(&mut nes.nes_mapper.state).irq_clock = unsafe { nes.nes_mapper.state.mapper253() }
            .irq_clock
            .wrapping_sub(341_u32);
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_counter.wrapping_add(1);
        if state_ref(&nes.nes_mapper.state).irq_counter & 0x100 != 0 {
            nes_cpu_irq(nes);
            let m = state(&mut nes.nes_mapper.state);
            m.irq_counter = m.irq_latch as u16;
        }
    }
}
pub fn nes_mapper253_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M253Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M253Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M253CpuClock);
    NES_OK
}
