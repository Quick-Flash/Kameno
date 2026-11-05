/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper208_t {
    // SAFETY: see above.
    unsafe { s.mapper208() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper208_t {
    // SAFETY: see above.
    unsafe { s.mapper208_ref() }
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
pub struct mapper208_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub ex_regs: [u8; 6],
}
pub const NES_OK: i32 = 0_i32;
static mut mapper208_protection_lut: [u8; 256] = [
    0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x49_u8,
    0x19_u8, 0x9_u8, 0x59_u8, 0x49_u8, 0x19_u8, 0x9_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8,
    0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x51_u8, 0x41_u8, 0x11_u8, 0x1_u8, 0x51_u8, 0x41_u8,
    0x11_u8, 0x1_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8,
    0x59_u8, 0x49_u8, 0x19_u8, 0x9_u8, 0x59_u8, 0x49_u8, 0x19_u8, 0x9_u8, 0x59_u8, 0x59_u8,
    0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x51_u8, 0x41_u8, 0x11_u8, 0x1_u8,
    0x51_u8, 0x41_u8, 0x11_u8, 0x1_u8, 0_u8, 0x10_u8, 0x40_u8, 0x50_u8, 0_u8, 0x10_u8, 0x40_u8,
    0x50_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0x8_u8, 0x18_u8, 0x48_u8, 0x58_u8,
    0x8_u8, 0x18_u8, 0x48_u8, 0x58_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8,
    0x10_u8, 0x40_u8, 0x50_u8, 0_u8, 0x10_u8, 0x40_u8, 0x50_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8,
    0_u8, 0_u8, 0x8_u8, 0x18_u8, 0x48_u8, 0x58_u8, 0x8_u8, 0x18_u8, 0x48_u8, 0x58_u8, 0_u8, 0_u8,
    0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8,
    0x59_u8, 0x59_u8, 0x58_u8, 0x48_u8, 0x18_u8, 0x8_u8, 0x58_u8, 0x48_u8, 0x18_u8, 0x8_u8,
    0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x50_u8, 0x40_u8,
    0x10_u8, 0_u8, 0x50_u8, 0x40_u8, 0x10_u8, 0_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8,
    0x59_u8, 0x59_u8, 0x59_u8, 0x58_u8, 0x48_u8, 0x18_u8, 0x8_u8, 0x58_u8, 0x48_u8, 0x18_u8,
    0x8_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x59_u8, 0x50_u8,
    0x40_u8, 0x10_u8, 0_u8, 0x50_u8, 0x40_u8, 0x10_u8, 0_u8, 0x1_u8, 0x11_u8, 0x41_u8, 0x51_u8,
    0x1_u8, 0x11_u8, 0x41_u8, 0x51_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0x9_u8,
    0x19_u8, 0x49_u8, 0x59_u8, 0x9_u8, 0x19_u8, 0x49_u8, 0x59_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8,
    0_u8, 0_u8, 0_u8, 0x1_u8, 0x11_u8, 0x41_u8, 0x51_u8, 0x1_u8, 0x11_u8, 0x41_u8, 0x51_u8, 0_u8,
    0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0x9_u8, 0x19_u8, 0x49_u8, 0x59_u8, 0x9_u8, 0x19_u8,
    0x49_u8, 0x59_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8,
];
unsafe fn mapper208_load_chr1k(nes: &mut nes, slot: u8, page: u16) {
    let chr_bank_count = state_ref(&nes.nes_mapper.state).chr_bank_count;
    if chr_bank_count > 0 {
        nes_load_chrrom_1k(slot, (page as i32 % chr_bank_count as i32) as u16, nes);
    }
}
unsafe fn mapper208_update_banks(nes: &mut nes) {
    unsafe {
        let chr_mode = state_ref(&nes.nes_mapper.state).bank_select >> 7;
        nes_load_prgrom_32k(0, state_ref(&nes.nes_mapper.state).ex_regs[5] as u16, nes);
        if state_ref(&nes.nes_mapper.state).chr_bank_count == 0 {
            return;
        }
        if chr_mode == 0 {
            mapper208_load_chr1k(
                nes,
                0,
                (state_ref(&nes.nes_mapper.state).bank_values[0] & 0xfe) as u16,
            );
            mapper208_load_chr1k(
                nes,
                1,
                (state_ref(&nes.nes_mapper.state).bank_values[0] | 1) as u16,
            );
            mapper208_load_chr1k(
                nes,
                2,
                (state_ref(&nes.nes_mapper.state).bank_values[1] & 0xfe) as u16,
            );
            mapper208_load_chr1k(
                nes,
                3,
                (state_ref(&nes.nes_mapper.state).bank_values[1] | 1) as u16,
            );
            for (slot, reg) in [(4, 2), (5, 3), (6, 4), (7, 5)] {
                mapper208_load_chr1k(
                    nes,
                    slot,
                    state_ref(&nes.nes_mapper.state).bank_values[reg] as u16,
                );
            }
        } else {
            for (slot, reg) in [(0, 2), (1, 3), (2, 4), (3, 5)] {
                mapper208_load_chr1k(
                    nes,
                    slot,
                    state_ref(&nes.nes_mapper.state).bank_values[reg] as u16,
                );
            }
            mapper208_load_chr1k(
                nes,
                4,
                (state_ref(&nes.nes_mapper.state).bank_values[0] & 0xfe) as u16,
            );
            mapper208_load_chr1k(
                nes,
                5,
                (state_ref(&nes.nes_mapper.state).bank_values[0] | 1) as u16,
            );
            mapper208_load_chr1k(
                nes,
                6,
                (state_ref(&nes.nes_mapper.state).bank_values[1] & 0xfe) as u16,
            );
            mapper208_load_chr1k(
                nes,
                7,
                (state_ref(&nes.nes_mapper.state).bank_values[1] | 1) as u16,
            );
        }
    }
}
unsafe fn mapper208_set_prg_block(nes: &mut nes, value: u8) {
    unsafe {
        state(&mut nes.nes_mapper.state).ex_regs[5_usize] =
            (value as u32 & 0x1_u32 | (value as i32 >> 3_i32) as u32 & 0x2_u32) as u8;
        mapper208_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        *m = mapper208_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2) as u16,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8) as u16,
            ex_regs: [0, 0, 0, 0, 0, 3],
        };
        m.bank_values[7] = 1;
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0, 0, nes);
        }
        mapper208_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).bank_select = data;
                mapper208_update_banks(nes);
            }
            32769 => {
                let m = state(&mut nes.nes_mapper.state);
                let reg: u8 = (m.bank_select as u32 & 0x7_u32) as u8;
                m.bank_values[reg as usize] = data;
                mapper208_update_banks(nes);
            }
            40960 => {
                state(&mut nes.nes_mapper.state).mirroring = (data as u32 & 1_u32) as u8;
                if nes.nes_rom.four_screen as i32 == 0_i32 {
                    nes_ppu_screen_mirrors(
                        nes,
                        (if state_ref(&nes.nes_mapper.state).mirroring as i32 != 0 {
                            NES_MIRROR_HORIZONTAL as i32
                        } else {
                            NES_MIRROR_VERTICAL as i32
                        }) as u32,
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
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        if address as u32 >= 0x5000_u32 && address as u32 <= 0x5fff_u32 {
            if address as u32 <= 0x57ff_u32 {
                m.ex_regs[4_usize] = data;
            } else {
                m.ex_regs[(address as u32 & 0x3_u32) as usize] = (data as i32
                    ^ mapper208_protection_lut[m.ex_regs[4_usize] as usize] as i32)
                    as u8;
            }
            return;
        }
        if address as u32 >= 0x4800_u32 && address as u32 <= 0x4fff_u32 {
            mapper208_set_prg_block(nes, data);
        }
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    if address as u32 >= 0x5800_u32 && address as u32 <= 0x5fff_u32 {
        return state_ref(&nes.nes_mapper.state).ex_regs[(address as u32 & 0x3_u32) as usize];
    }
    0_u8
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 >= 0x6800_u32 && address as u32 <= 0x6fff_u32 {
            mapper208_set_prg_block(nes, data);
        }
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    if nes.nes_ppu.mask.show_background() as i32 == 0_i32
        && nes.nes_ppu.mask.show_sprites() as i32 == 0_i32
    {
        return;
    }
    let m = state_ref(&nes.nes_mapper.state);
    if m.irq_counter as u32 == 0_u32 || m.irq_reload as i32 != 0 {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_latch;
    } else {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_counter.wrapping_sub(1);
    }
    let m = state_ref(&nes.nes_mapper.state);
    if m.irq_counter as u32 == 0_u32 && m.irq_enabled as i32 != 0 {
        nes_cpu_irq(nes);
    }
    state(&mut nes.nes_mapper.state).irq_reload = 0_u8;
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper208_update_banks(nes);
    }
}
pub unsafe fn nes_mapper208_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M208Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M208Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M208Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M208ReadApu);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M208Sram);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M208Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M208StateReapply);
    NES_OK
}
