/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper83_t {
    // SAFETY: see above.
    unsafe { s.mapper83() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper83_t {
    // SAFETY: see above.
    unsafe { s.mapper83_ref() }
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
pub struct mapper83_t {
    pub ctrl: u8,
    pub prg: [u8; 5],
    pub pr8: u8,
    pub irq_counter: u16,
    pub irq_enabled: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
fn mapper83_update_prg(nes: &mut nes) {
    let prg_count: u16 = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    if state_ref(&nes.nes_mapper.state).ctrl & 0x10 != 0 {
        nes_load_prgrom_8k(
            0_u8,
            u16::from(state_ref(&nes.nes_mapper.state).prg[0_usize]) % prg_count,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            u16::from(state_ref(&nes.nes_mapper.state).prg[1_usize]) % prg_count,
            nes,
        );
        nes_load_prgrom_8k(
            2_u8,
            u16::from(state_ref(&nes.nes_mapper.state).prg[2_usize]) % prg_count,
            nes,
        );
    } else {
        let m = state_ref(&nes.nes_mapper.state);
        let inner16: u16 = u16::from(m.prg[4_usize] & 0x3f);
        let fixed16: u16 = u16::from(m.prg[4_usize] & 0x30 | 0xf);
        nes_load_prgrom_8k(0_u8, inner16.wrapping_mul(2) % prg_count, nes);
        nes_load_prgrom_8k(
            1_u8,
            inner16.wrapping_mul(2).wrapping_add(1) % prg_count,
            nes,
        );
        nes_load_prgrom_8k(2_u8, fixed16.wrapping_mul(2) % prg_count, nes);
        nes_load_prgrom_8k(
            3_u8,
            fixed16.wrapping_mul(2).wrapping_add(1) % prg_count,
            nes,
        );
    };
}
fn mapper83_write_chr(nes: &mut nes, slot: u8, data: u8) {
    if nes.nes_rom.chr_rom_size == 0 {
        return;
    }

    let chr_count: u16 = nes.nes_rom.chr_rom_size.wrapping_mul(8);
    let bank = ((u16::from(state_ref(&nes.nes_mapper.state).prg[4_usize]) << 4) & 0x300
        | u16::from(data))
        % chr_count;
    nes_load_chrrom_1k(slot, bank, nes);
}
fn mapper83_set_mirroring(nes: &mut nes, ctrl_lo2: u8) {
    match ctrl_lo2 & 3 {
        0 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
        1 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
        }
        2 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
        }
        _ => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
        }
    };
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper83_t {
        ctrl: 0,
        prg: [0; 5],
        pr8: 0,
        irq_counter: 0,
        irq_enabled: 0,
    };
    mapper83_update_prg(nes);
    for slot in 0..8 {
        mapper83_write_chr(nes, slot, 0);
    }
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    if address == 0xb000 || address == 0xb0ff || address == 0xb100 {
        state(&mut nes.nes_mapper.state).prg[4_usize] = data;
        mapper83_update_prg(nes);
        return;
    }
    if address < 0x9000 {
        let offset: u16 = address & 0x3ff;
        if offset < 0x100 {
            state(&mut nes.nes_mapper.state).prg[4_usize] = data;
            mapper83_update_prg(nes);
        } else if offset < 0x200 {
            let m = state(&mut nes.nes_mapper.state);
            let diff = m.ctrl ^ data;
            m.ctrl = data;
            if diff & 0x10 != 0 {
                mapper83_update_prg(nes);
            }
            if diff & 0x3 != 0 {
                mapper83_set_mirroring(nes, data);
            }
        } else if offset < 0x300 {
            if address & 1 == 0 {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = m.irq_counter & 0xff00 | data as u16;
                nes.nes_cpu.irq_pending = 0_u8;
            } else {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = (m.irq_counter & 0xff) | (u16::from(data) << 8);
                state(&mut nes.nes_mapper.state).irq_enabled =
                    (if state(&mut nes.nes_mapper.state).ctrl & 0x80 != 0 {
                        1_u32
                    } else {
                        0_u32
                    }) as u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
        } else {
            let sub: u16 = offset.wrapping_sub(0x300);
            if sub & 0x10 == 0 {
                let slot: u8 = (address & 0x3) as u8;
                state(&mut nes.nes_mapper.state).prg[slot as usize] = data & 0x1f;
                if state_ref(&nes.nes_mapper.state).ctrl & 0x10 != 0 {
                    mapper83_update_prg(nes);
                }
            } else if sub & 0x8 == 0 {
                mapper83_write_chr(nes, (address & 0x7) as u8, data);
            }
        }
    }
}
pub(crate) fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    if address >= 0x5100 {
        state(&mut nes.nes_mapper.state).pr8 = data;
    }
}
pub(crate) fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    if address >= 0x5100 {
        return state_ref(&nes.nes_mapper.state).pr8;
    }
    0xff_u8
}
pub(crate) fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    let m = state_ref(&nes.nes_mapper.state);
    if m.irq_enabled == 0 || m.irq_counter == 0 {
        return;
    }
    if state_ref(&nes.nes_mapper.state).ctrl & 0x40 != 0 {
        if cycles >= state_ref(&nes.nes_mapper.state).irq_counter {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_counter = 0_u16;
            m.irq_enabled = 0_u8;
            nes.nes_cpu.irq_pending = 1_u8;
        } else {
            state(&mut nes.nes_mapper.state).irq_counter -= cycles;
        }
    } else {
        let next: u32 =
            (state_ref(&nes.nes_mapper.state).irq_counter as u32).wrapping_add(cycles as u32);
        if next >= 0x10000_u32 {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_counter = 0_u16;
            m.irq_enabled = 0_u8;
            nes.nes_cpu.irq_pending = 1_u8;
        } else {
            state(&mut nes.nes_mapper.state).irq_counter = next as u16;
        }
    };
}
pub fn nes_mapper83_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M83Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M83Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M83Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M83ReadApu);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M83CpuClock);
    NES_OK
}
