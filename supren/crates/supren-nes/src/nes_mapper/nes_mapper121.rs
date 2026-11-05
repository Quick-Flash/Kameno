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
fn state(s: &mut MapperState) -> &mut mapper121_t {
    // SAFETY: see above.
    unsafe { s.mapper121() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper121_t {
    // SAFETY: see above.
    unsafe { s.mapper121_ref() }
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
pub struct mapper121_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub exp: [u8; 8],
}
pub const NES_OK: i32 = 0_i32;
static mapper121_prot_array: [u8; 4] = [0x83_u8, 0x83_u8, 0x42_u8, 0_u8];
fn mapper121_reverse5(v: u8) -> u8 {
    (v & 0x1) << 5
        | (v & 0x2) << 3
        | (v & 0x4) << 1
        | (v & 0x8) >> 1
        | (v & 0x10) >> 3
        | (v & 0x20) >> 5
}
fn mapper121_sync(m: &mut mapper121_t) {
    match m.exp[5_usize] & 0x3f {
        32 | 41 | 43 | 60 | 63 => {
            m.exp[7_usize] = 1_u8;
            m.exp[0_usize] = m.exp[6_usize];
        }
        38 => {
            m.exp[7_usize] = 0_u8;
            m.exp[0_usize] = m.exp[6_usize];
        }
        44 => {
            m.exp[7_usize] = 1_u8;
            if m.exp[6_usize] != 0 {
                m.exp[0_usize] = m.exp[6_usize];
            }
        }
        40 => {
            m.exp[7_usize] = 0_u8;
            m.exp[1_usize] = m.exp[6_usize];
        }
        42 => {
            m.exp[7_usize] = 0_u8;
            m.exp[2_usize] = m.exp[6_usize];
        }
        47 => {}
        _ => {
            m.exp[5_usize] = 0_u8;
        }
    };
}
fn mapper121_update_banks(nes: &mut nes) {
    let m = *state_ref(&nes.nes_mapper.state);
    let outer: u16 = u16::from((m.exp[3_usize] & 0x80) >> 2);
    let prg_mode = (m.bank_select >> 6) & 1;
    let chr_mode = (m.bank_select >> 7) & 1;
    let last: u16 = m.prg_bank_count.wrapping_sub(1);
    let slast: u16 = m.prg_bank_count.wrapping_sub(2);
    let mut slot: [u16; 4] = [0; 4];
    if prg_mode == 0 {
        slot[0_usize] = u16::from(m.bank_values[6_usize] & 0x1f);
        slot[1_usize] = u16::from(m.bank_values[7_usize] & 0x1f);
        slot[2_usize] = slast;
        slot[3_usize] = last;
    } else {
        slot[0_usize] = slast;
        slot[1_usize] = u16::from(m.bank_values[7_usize] & 0x1f);
        slot[2_usize] = u16::from(m.bank_values[6_usize] & 0x1f);
        slot[3_usize] = last;
    }
    if m.exp[5_usize] & 0x3f != 0 {
        slot[1_usize] = m.exp[2_usize] as u16;
        slot[2_usize] = m.exp[1_usize] as u16;
        slot[3_usize] = m.exp[0_usize] as u16;
    }
    let mut i: u8 = 0_u8;
    while i < 4 {
        nes_load_prgrom_8k(i, slot[usize::from(i)] | outer, nes);
        i = i.wrapping_add(1);
    }
    if m.chr_bank_count == 0 {
        return;
    }
    let chr_hi = u16::from(m.bank_select & 0x80) << 5;
    let mut v: [u8; 8] = [0; 8];
    if chr_mode == 0 {
        v[0_usize] = m.bank_values[0_usize] & 0xfe;
        v[1_usize] = m.bank_values[0_usize] | 0x1;
        v[2_usize] = m.bank_values[1_usize] & 0xfe;
        v[3_usize] = m.bank_values[1_usize] | 0x1;
        v[4_usize] = m.bank_values[2_usize];
        v[5_usize] = m.bank_values[3_usize];
        v[6_usize] = m.bank_values[4_usize];
        v[7_usize] = m.bank_values[5_usize];
    } else {
        v[0_usize] = m.bank_values[2_usize];
        v[1_usize] = m.bank_values[3_usize];
        v[2_usize] = m.bank_values[4_usize];
        v[3_usize] = m.bank_values[5_usize];
        v[4_usize] = m.bank_values[0_usize] & 0xfe;
        v[5_usize] = m.bank_values[0_usize] | 0x1;
        v[6_usize] = m.bank_values[1_usize] & 0xfe;
        v[7_usize] = m.bank_values[1_usize] | 0x1;
    }
    let mut i_0: u8 = 0_u8;
    while i_0 < 8 {
        let mut bank: u16 = v[i_0 as usize] as u16;
        if (i_0 as u16).wrapping_mul(0x400) & 0x1000 == chr_hi {
            bank |= 0x100;
        }
        nes_load_chrrom_1k(i_0, bank, nes);
        i_0 = i_0.wrapping_add(1);
    }
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper121_t {
        bank_select: 0,
        bank_values: [0; 8],
        mirroring: 0,
        irq_latch: 0,
        irq_counter: 0,
        irq_reload: 0,
        irq_enabled: 0,
        prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2),
        chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8),
        exp: [0; 8],
    };
    let m = state(&mut nes.nes_mapper.state);
    m.bank_values[6] = 0;
    m.bank_values[7] = 1;
    mapper121_update_banks(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    if address & 0xe000 == 0x8000 {
        match address & 0xe003 {
            32768 => {
                state(&mut nes.nes_mapper.state).bank_select = data;
                mapper121_update_banks(nes);
                return;
            }
            32771 => {
                let m = state(&mut nes.nes_mapper.state);
                m.exp[5_usize] = data;
                mapper121_sync(m);
                m.bank_select = data;
                mapper121_update_banks(nes);
                return;
            }
            32769 => {
                let m = state(&mut nes.nes_mapper.state);
                m.exp[6_usize] = mapper121_reverse5(data);
                if m.exp[7_usize] == 0 {
                    mapper121_sync(m);
                }
                m.bank_values[usize::from(m.bank_select & 0x7)] = data;
                mapper121_update_banks(nes);
                return;
            }
            _ => return,
        }
    }
    match address & 0xe001 {
        40960 => {
            state(&mut nes.nes_mapper.state).mirroring = data & 1;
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
        _ => {}
    };
}
pub(crate) fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    if !(0x5000..=0x5fff).contains(&address) {
        return;
    }
    state(&mut nes.nes_mapper.state).exp[4_usize] = mapper121_prot_array[usize::from(data & 0x3)];
}
pub(crate) fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    if !(0x5000..=0x5fff).contains(&address) {
        return 0_u8;
    }
    state_ref(&nes.nes_mapper.state).exp[4_usize]
}
pub(crate) fn nes_mapper_hsync(nes: &mut nes) {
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
    state(&mut nes.nes_mapper.state).irq_reload = 0_u8;
}
pub fn nes_mapper121_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M121Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M121Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M121Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M121ReadApu);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M121Hsync);
    NES_OK
}
