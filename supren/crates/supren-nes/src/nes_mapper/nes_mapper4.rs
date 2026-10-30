/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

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
pub struct mapper4_register_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub prg_ram_protect: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub a12_high: u8,
    pub a12_low_cycles: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub prot_ram_enabled: u8,
    pub prot_ram: [u8; MAPPER4_PROTECT_RAM_SIZE as usize],
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER4_PROTECT_RAM_SIZE: u32 = 2048_u32;
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_update_banks")
)]
unsafe fn mapper4_update_banks(nes: &mut nes) {
    unsafe {
        let prg_mode = nes.nes_mapper.state.mapper4_ref().bank_select & 0x40 != 0;
        let chr_mode = nes.nes_mapper.state.mapper4_ref().bank_select & 0x80 != 0;
        let last_bank = nes
            .nes_mapper
            .state
            .mapper4_ref()
            .prg_bank_count
            .wrapping_sub(1);
        let second_last = nes
            .nes_mapper
            .state
            .mapper4_ref()
            .prg_bank_count
            .wrapping_sub(2);
        if !prg_mode {
            nes_load_prgrom_8k(
                0_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[6])
                    % nes.nes_mapper.state.mapper4_ref().prg_bank_count,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[7])
                    % nes.nes_mapper.state.mapper4_ref().prg_bank_count,
                nes,
            );
            nes_load_prgrom_8k(2_u8, second_last, nes);
            nes_load_prgrom_8k(3_u8, last_bank, nes);
        } else {
            nes_load_prgrom_8k(0_u8, second_last, nes);
            nes_load_prgrom_8k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[7])
                    % nes.nes_mapper.state.mapper4_ref().prg_bank_count,
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[6])
                    % nes.nes_mapper.state.mapper4_ref().prg_bank_count,
                nes,
            );
            nes_load_prgrom_8k(3_u8, last_bank, nes);
        }
        if nes.nes_rom.chr_rom_size == 0 {
            return;
        }
        let chr_bank_count = nes.nes_mapper.state.mapper4_ref().chr_bank_count;
        if !chr_mode {
            nes_load_chrrom_1k(
                0_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[0] & 0xfe)
                    % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[0] | 1) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[1] & 0xfe)
                    % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[1] | 1) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[2]) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[3]) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[4]) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[5]) % chr_bank_count,
                nes,
            );
        } else {
            nes_load_chrrom_1k(
                0_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[2]) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[3]) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[4]) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[5]) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[0] & 0xfe)
                    % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[0] | 1) % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[1] & 0xfe)
                    % chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                u16::from(nes.nes_mapper.state.mapper4_ref().bank_values[1] | 1) % chr_bank_count,
                nes,
            );
        }
        if nes.nes_mapper.state.mapper4_ref().prot_ram_enabled != 0
            && nes.nes_mapper.state.mapper4_ref().bank_values[1] == 0
            && !chr_mode
        {
            nes.chr_offsets[2] = 0;
            nes.chr_offsets[3] = 1024;
            nes.nes_ppu.banks.pattern[2] = crate::nes::PpuPatternBank::Delegated;
            nes.nes_ppu.banks.pattern[3] = crate::nes::PpuPatternBank::Delegated;
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_init")
)]
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper4() = mapper4_register_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            prg_ram_protect: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            a12_high: 0,
            a12_low_cycles: 3,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32 * 2) as u16,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32 * 8) as u16,
            prot_ram_enabled: 0,
            prot_ram: [0; MAPPER4_PROTECT_RAM_SIZE as usize],
        };
        nes.nes_mapper.state.mapper4().bank_values[6] = 0;
        nes.nes_mapper.state.mapper4().bank_values[7] = 1;
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper4_update_banks(nes);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_apu_write")
)]
pub(crate) unsafe fn nes_mapper_apu_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address != 0x5010 {
            return;
        }
        if data == 0x8c && nes.nes_mapper.state.mapper4_ref().prot_ram_enabled == 0 {
            nes.nes_mapper.state.mapper4().prot_ram.fill(0);
            nes.nes_mapper.state.mapper4().prot_ram_enabled = 1;
            mapper4_update_banks(nes);
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_write")
)]
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0xe001 {
            32768 => {
                nes.nes_mapper.state.mapper4().bank_select = data;
                mapper4_update_banks(nes);
            }
            32769 => {
                let reg = nes.nes_mapper.state.mapper4_ref().bank_select & 0x07;
                nes.nes_mapper.state.mapper4().bank_values[usize::from(reg)] = data;
                mapper4_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper4().mirroring = data & 1;
                let mirroring = nes.nes_mapper.state.mapper4_ref().mirroring;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            40961 => {
                nes.nes_mapper.state.mapper4().prg_ram_protect = data;
            }
            49152 => {
                nes.nes_mapper.state.mapper4().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper4().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper4().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper4().irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_clock_irq")
)]
unsafe fn mapper4_clock_irq(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper4_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper4_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper4().irq_counter = nes.nes_mapper.state.mapper4().irq_latch;
            nes.nes_mapper.state.mapper4().irq_reload = 0_u8;
        } else {
            nes.nes_mapper.state.mapper4().irq_counter =
                nes.nes_mapper.state.mapper4().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper4_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper4_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_hsync")
)]
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        mapper4_clock_irq(nes);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper4_cpu_clock")
)]
pub(crate) unsafe fn nes_mapper4_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper4_ref().a12_high == 0 {
            // Instruction-level cycle callback approximates the MMC3 eight-dot low filter.
            let low = nes.nes_mapper.state.mapper4_ref().a12_low_cycles as u32 + cycles as u32;
            nes.nes_mapper.state.mapper4().a12_low_cycles = if low > 3 { 3 } else { low as u8 };
            if low >= 3 {
                // No further CPU clocks can change the saturated low filter.
                // The next A12 falling edge rearms this callback.
                nes.nes_mapper.mapper_cpu_clock = None;
            }
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper4_ppu_address")
)]
pub(crate) fn nes_mapper4_ppu_address_state(
    state: &mut mapper4_register_t,
    irq_pending: &mut u8,
    mapper_cpu_clock: &mut Option<crate::hooks::CpuClockHook>,
    address: u16,
) {
    let high = ((address & 0x1000) != 0) as u8;
    if high != 0 && state.a12_high == 0 && state.a12_low_cycles >= 3 {
        mapper4_clock_irq_state(state, irq_pending);
    }
    if high == 0 && state.a12_high != 0 {
        state.a12_low_cycles = 0;
        *mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M4CpuClock);
    } else if high != 0 {
        *mapper_cpu_clock = None;
    }
    state.a12_high = high;
}

pub(crate) unsafe fn nes_mapper4_ppu_address(nes: &mut nes, address: u16) {
    unsafe {
        nes_mapper4_ppu_address_state(
            nes.nes_mapper.state.mapper4(),
            &mut nes.nes_cpu.irq_pending,
            &mut nes.nes_mapper.mapper_cpu_clock,
            address,
        );
    }
}

fn mapper4_clock_irq_state(state: &mut mapper4_register_t, irq_pending: &mut u8) {
    if state.irq_counter == 0 || state.irq_reload != 0 {
        state.irq_counter = state.irq_latch;
        state.irq_reload = 0;
    } else {
        state.irq_counter = state.irq_counter.wrapping_sub(1);
    }
    if state.irq_counter == 0 && state.irq_enabled != 0 {
        *irq_pending = 1;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_state_reapply")
)]
pub(crate) unsafe fn mapper4_state_reapply(nes: &mut nes) {
    unsafe {
        mapper4_update_banks(nes);
        let state = *nes.nes_mapper.state.mapper4_ref();
        nes.nes_mapper.mapper_cpu_clock = if state.a12_high == 0 && state.a12_low_cycles < 3 {
            Some(crate::hooks::CpuClockHook::M4CpuClock)
        } else {
            None
        };
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper4_init")
)]
pub unsafe fn nes_mapper4_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M4Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M4Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M4ApuWrite);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M4Hsync);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M4CpuClock);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M4StateReapply);
    NES_OK
}
