/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_VERTICAL: u32 = 2;

/// MMC3: its registers.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper4 {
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

impl Mapper4 {
    // MMC3 (the most common board) rebanks on many register writes; it fits the
    // NES RAM image at no extra RAM.
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_update_banks")
    )]
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let prg_mode = self.bank_select & 0x40 != 0;
        let chr_mode = self.bank_select & 0x80 != 0;
        let last_bank = self.prg_bank_count.wrapping_sub(1);
        let second_last = self.prg_bank_count.wrapping_sub(2);
        let bank6 = u16::from(self.bank_values[6]);
        let bank7 = u16::from(self.bank_values[7]);
        if !prg_mode {
            v.load_prgrom_8k(0_u8, bank6 % self.prg_bank_count);
            v.load_prgrom_8k(1_u8, bank7 % self.prg_bank_count);
            v.load_prgrom_8k(2_u8, second_last);
            v.load_prgrom_8k(3_u8, last_bank);
        } else {
            v.load_prgrom_8k(0_u8, second_last);
            v.load_prgrom_8k(1_u8, bank7 % self.prg_bank_count);
            v.load_prgrom_8k(2_u8, bank6 % self.prg_bank_count);
            v.load_prgrom_8k(3_u8, last_bank);
        }
        if v.rom.chr_rom_size == 0 {
            return;
        }
        let count = self.chr_bank_count;
        let values = &self.bank_values;
        // The two 2 KiB registers cover the first or last four 1 KiB slots.
        let (pair_base, single_base) = if !chr_mode {
            (0_u8, 4_u8)
        } else {
            (4_u8, 0_u8)
        };
        v.load_chrrom_1k(pair_base, u16::from(values[0] & 0xfe) % count);
        v.load_chrrom_1k(pair_base + 1, u16::from(values[0] | 1) % count);
        v.load_chrrom_1k(pair_base + 2, u16::from(values[1] & 0xfe) % count);
        v.load_chrrom_1k(pair_base + 3, u16::from(values[1] | 1) % count);
        v.load_chrrom_1k(single_base, u16::from(values[2]) % count);
        v.load_chrrom_1k(single_base + 1, u16::from(values[3]) % count);
        v.load_chrrom_1k(single_base + 2, u16::from(values[4]) % count);
        v.load_chrrom_1k(single_base + 3, u16::from(values[5]) % count);
        if self.prot_ram_enabled != 0 && self.bank_values[1] == 0 && !chr_mode {
            v.chr_offsets[2] = 0;
            v.chr_offsets[3] = 1024;
            v.ppu.banks.pattern[2] = crate::nes::PpuPatternBank::Delegated;
            v.ppu.banks.pattern[3] = crate::nes::PpuPatternBank::Delegated;
        }
    }

    fn clock_irq(&mut self, irq_pending: &mut u8) {
        if self.irq_counter == 0 || self.irq_reload != 0 {
            self.irq_counter = self.irq_latch;
            self.irq_reload = 0;
        } else {
            self.irq_counter = self.irq_counter.wrapping_sub(1);
        }
        if self.irq_counter == 0 && self.irq_enabled != 0 {
            *irq_pending = 1;
        }
    }

    /// The PPU address bus changed to `address`: clocks the IRQ counter on a
    /// filtered A12 rise and arms or disarms the CPU clock hook that times the
    /// low filter.
    pub(crate) fn ppu_address(
        &mut self,
        irq_pending: &mut u8,
        cpu_clock: &mut Option<crate::hooks::CpuClockHook>,
        address: u16,
    ) {
        let high = ((address & 0x1000) != 0) as u8;
        if high != 0 && self.a12_high == 0 && self.a12_low_cycles >= 3 {
            self.clock_irq(irq_pending);
        }
        if high == 0 && self.a12_high != 0 {
            self.a12_low_cycles = 0;
            *cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
        } else if high != 0 {
            *cpu_clock = None;
        }
        self.a12_high = high;
    }
}

impl MapperHooks for Mapper4 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Self {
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
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
            prot_ram_enabled: 0,
            prot_ram: [0; MAPPER4_PROTECT_RAM_SIZE as usize],
        };
        self.bank_values[6] = 0;
        self.bank_values[7] = 1;
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_banks(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address != 0x5010 {
            return;
        }
        if data == 0x8c && self.prot_ram_enabled == 0 {
            self.prot_ram.fill(0);
            self.prot_ram_enabled = 1;
            self.update_banks(v);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xe001 {
            32768 => {
                self.bank_select = data;
                self.update_banks(v);
            }
            32769 => {
                let reg = self.bank_select & 0x07;
                self.bank_values[usize::from(reg)] = data;
                self.update_banks(v);
            }
            40960 => {
                self.mirroring = data & 1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(if self.mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    });
                }
            }
            40961 => {
                self.prg_ram_protect = data;
            }
            49152 => {
                self.irq_latch = data;
            }
            49153 => {
                self.irq_reload = 1_u8;
            }
            57344 => {
                self.irq_enabled = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            57345 => {
                self.irq_enabled = 1_u8;
            }
            _ => {}
        };
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        self.clock_irq(&mut v.cpu.irq_pending);
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.a12_high == 0 {
            // Instruction-level cycle callback approximates the MMC3 eight-dot low filter.
            let low = self.a12_low_cycles as u32 + cycles as u32;
            self.a12_low_cycles = if low > 3 { 3 } else { low as u8 };
            if low >= 3 {
                // No further CPU clocks can change the saturated low filter.
                // The next A12 falling edge rearms this callback.
                *v.cpu_clock = None;
            }
        }
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_banks(v);
        *v.cpu_clock = if self.a12_high == 0 && self.a12_low_cycles < 3 {
            Some(crate::hooks::CpuClockHook::Typed)
        } else {
            None
        };
    }
}

#[cfg(test)]
pub(crate) fn nes_mapper4_ppu_address(nes: &mut Machine, address: u16) {
    let (state, v) = nes.mapper_parts();
    if let crate::mapper_state::MapperState::Mapper4(m) = state {
        m.ppu_address(&mut v.cpu.irq_pending, v.cpu_clock, address);
    }
}

pub fn nes_mapper4_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
