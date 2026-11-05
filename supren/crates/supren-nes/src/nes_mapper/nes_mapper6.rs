/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper6_register_t {
    // SAFETY: see above.
    unsafe { s.mapper6() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper6_register_t {
    // SAFETY: see above.
    unsafe { s.mapper6_ref() }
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
pub struct mapper6_register_t {
    pub latch: u8,
    pub mirroring: u8,
    pub irq_enabled: u8,
    pub ffe_alt_mode: u8,
    pub irq_counter: u16,
    pub chr_ram: [u8; 32768],
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper6_update_mirroring(nes: &mut nes) {
    unsafe {
        match state_ref(&nes.nes_mapper.state).mirroring {
            0 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
            }
            1 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
            }
            2 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
            }
            _ => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
            }
        };
    }
}
unsafe fn mapper6_update_prg(nes: &mut nes) {
    let prg_bank_count = nes.nes_rom.prg_rom_size.max(1);
    let switch_bank = u16::from(state_ref(&nes.nes_mapper.state).latch >> 2) % prg_bank_count;
    let fixed_bank = prg_bank_count.wrapping_sub(1);
    nes_load_prgrom_16k(0_u8, switch_bank, nes);
    nes_load_prgrom_16k(1_u8, fixed_bank, nes);
}
unsafe fn mapper6_update_chr(nes: &mut nes) {
    let chr_bank = state_ref(&nes.nes_mapper.state).latch & 0x03;
    if nes.nes_rom.chr_rom_size != 0 {
        nes_load_chrrom_8k(0_u8, u16::from(chr_bank) % nes.nes_rom.chr_rom_size, nes);
        return;
    }
    for i in 0..8_usize {
        nes.chr_offsets[i] = u32::from(chr_bank) * 0x2000 + (i as u32) * 1024;
        nes.nes_ppu.banks.pattern[i] = crate::nes::PpuPatternBank::Delegated;
    }
}
pub(crate) unsafe fn mapper6_state_reapply(nes: &mut nes) {
    unsafe {
        mapper6_update_mirroring(nes);
        mapper6_update_prg(nes);
        mapper6_update_chr(nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper6_register_t {
            latch: 0,
            mirroring: 0,
            irq_enabled: 0,
            ffe_alt_mode: 0,
            irq_counter: 0,
            chr_ram: [0; 32768],
        };
        state(&mut nes.nes_mapper.state).ffe_alt_mode = 1_u8;
        state(&mut nes.nes_mapper.state).mirroring = if nes.nes_rom.mirroring_type != 0 {
            2
        } else {
            3
        };
        state(&mut nes.nes_mapper.state).latch = 0_u8;
        mapper6_update_prg(nes);
        mapper6_update_chr(nes);
        mapper6_update_mirroring(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        state(&mut nes.nes_mapper.state).latch = data;
        mapper6_update_prg(nes);
        mapper6_update_chr(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address {
            17150 => {
                state(&mut nes.nes_mapper.state).ffe_alt_mode = u8::from(data & 0x80 == 0);
                state(&mut nes.nes_mapper.state).mirroring = if data & 0x10 != 0 { 1 } else { 0 };
                mapper6_update_mirroring(nes);
            }
            17151 => {
                state(&mut nes.nes_mapper.state).mirroring = if data & 0x10 != 0 { 3 } else { 2 };
                mapper6_update_mirroring(nes);
            }
            17665 => {
                state(&mut nes.nes_mapper.state).irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            17666 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = m.irq_counter & 0xff00 | u16::from(data);
                nes.nes_cpu.irq_pending = 0_u8;
            }
            17667 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = m.irq_counter & 0x00ff | (u16::from(data) << 8);
                m.irq_enabled = 1_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).irq_enabled == 0 {
            return;
        }
        if nes
            .nes_mapper
            .state
            .mapper6_ref()
            .irq_counter
            .overflowing_add(cycles)
            .1
        {
            state(&mut nes.nes_mapper.state).irq_counter = nes
                .nes_mapper
                .state
                .mapper6()
                .irq_counter
                .wrapping_add(cycles);
            state(&mut nes.nes_mapper.state).irq_enabled = 0_u8;
            nes_cpu_irq(nes);
            return;
        }
        state(&mut nes.nes_mapper.state).irq_counter = nes
            .nes_mapper
            .state
            .mapper6()
            .irq_counter
            .wrapping_add(cycles);
    }
}
pub unsafe fn nes_mapper6_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M6Init);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M6StateReapply);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M6Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M6Apu);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M6CpuClock);
    0_i32
}
