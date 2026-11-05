/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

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
pub struct Mapper176 {
    pub mmc3_regs: [u8; 12],
    pub prg_banking_mode: u8,
    pub outer_chr_bank_size: u8,
    pub select_chr_ram: u8,
    pub mmc3_chr_mode: u8,
    pub cnrom_chr_mode: u8,
    pub prg_base_bits: u16,
    pub chr_base_bits: u8,
    pub extended_mmc3_mode: u8,
    pub wram_bank_select: u8,
    pub ram_in_first_chr_bank: u8,
    pub allow_single_screen_mirroring: u8,
    pub fk23_registers_enabled: u8,
    pub wram_config_enabled: u8,
    pub wram_enabled: u8,
    pub wram_write_protected: u8,
    pub invert_prg_a14: u8,
    pub invert_chr_a12: u8,
    pub current_register: u8,
    pub irq_reload_value: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub irq_delay_cycles: u16,
    pub mirroring_reg: u8,
    pub cnrom_chr_reg: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub wram: [u8; MAPPER176_WRAM_SIZE as usize],
}

impl Mapper176 {
    pub fn reset(&mut self) {
        // SAFETY: every field is an integer or integer array; byte zero is a
        // valid register value and this type owns no resources.
        unsafe { core::ptr::write_bytes(self, 0, 1) };
    }
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER176_WRAM_SIZE: u32 = 0x8000_u32;
impl Mapper176 {
    fn load_chr1k(&self, v: &mut MapperView<'_>, slot: u8, page: u16) {
        if self.wram_config_enabled != 0 && self.ram_in_first_chr_bank != 0 && page <= 7 {
            v.chr_offsets[slot as usize] = u32::from(page) << 10;
            v.ppu.banks.pattern[slot as usize] = crate::nes::PpuPatternBank::Delegated;
            return;
        }
        if self.chr_bank_count != 0 {
            v.load_chrrom_1k(slot, page % self.chr_bank_count);
        }
    }
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let swap: u8 = (if m.invert_prg_a14 != 0 { 2_u32 } else { 0_u32 }) as u8;
        let outer = m.prg_base_bits << 1;
        match self.prg_banking_mode {
            0..=2 => {
                if self.extended_mmc3_mode != 0 {
                    v.load_prgrom_8k(swap, u16::from(self.mmc3_regs[6]) | outer);
                    v.load_prgrom_8k(1_u8, u16::from(self.mmc3_regs[7]) | outer);
                    v.load_prgrom_8k(2 ^ swap, u16::from(self.mmc3_regs[8]) | outer);
                    v.load_prgrom_8k(3_u8, u16::from(self.mmc3_regs[9]) | outer);
                } else {
                    let inner_mask = 0x3f_u16 >> self.prg_banking_mode;
                    let masked_outer = outer & !inner_mask;
                    v.load_prgrom_8k(
                        swap,
                        u16::from(self.mmc3_regs[6]) & inner_mask | masked_outer,
                    );
                    v.load_prgrom_8k(
                        1_u8,
                        u16::from(self.mmc3_regs[7]) & inner_mask | masked_outer,
                    );
                    v.load_prgrom_8k(
                        2 ^ swap,
                        (0xfe_u32 & inner_mask as u32 | masked_outer as u32) as u16,
                    );
                    v.load_prgrom_8k(
                        3_u8,
                        (0xff_u32 & inner_mask as u32 | masked_outer as u32) as u16,
                    );
                }
            }
            3 => {
                v.load_prgrom_16k(0_u8, self.prg_base_bits);
                v.load_prgrom_16k(1_u8, self.prg_base_bits);
            }
            4 => {
                let page32 = (self.prg_base_bits & 0x0ffe) >> 1;
                v.load_prgrom_32k(0_u8, page32);
            }
            _ => {}
        };
    }
    fn update_chr(&self, v: &mut MapperView<'_>) {
        if self.mmc3_chr_mode == 0 {
            let m = &*self;
            let inner_mask: u16 = if m.cnrom_chr_mode != 0 {
                if m.outer_chr_bank_size != 0 {
                    1_u16
                } else {
                    3_u16
                }
            } else {
                0_u16
            };
            let base = (u16::from(m.cnrom_chr_reg) & inner_mask | u16::from(m.chr_base_bits)) << 3;
            let mut i: u8 = 0_u8;
            while i < 8 {
                self.load_chr1k(v, i, base.wrapping_add(u16::from(i)));
                i = i.wrapping_add(1);
            }
            return;
        }
        let swap: u8 = (if self.invert_chr_a12 != 0 {
            4_u32
        } else {
            0_u32
        }) as u8;
        if self.extended_mmc3_mode != 0 {
            let outer = u16::from(self.chr_base_bits) << 3;
            self.load_chr1k(v, swap, u16::from(self.mmc3_regs[0]) | outer);
            self.load_chr1k(v, 1 ^ swap, u16::from(self.mmc3_regs[10]) | outer);
            self.load_chr1k(v, 2 ^ swap, u16::from(self.mmc3_regs[1]) | outer);
            self.load_chr1k(v, 3 ^ swap, u16::from(self.mmc3_regs[11]) | outer);
            self.load_chr1k(v, 4 ^ swap, u16::from(self.mmc3_regs[2]) | outer);
            self.load_chr1k(v, 5 ^ swap, u16::from(self.mmc3_regs[3]) | outer);
            self.load_chr1k(v, 6 ^ swap, u16::from(self.mmc3_regs[4]) | outer);
            self.load_chr1k(v, 7 ^ swap, u16::from(self.mmc3_regs[5]) | outer);
        } else {
            let m = &*self;
            let inner_mask_0: u16 = if m.outer_chr_bank_size != 0 {
                0x7f_u16
            } else {
                0xff_u16
            };
            let outer_0 = (u16::from(m.chr_base_bits) << 3) & !inner_mask_0;
            self.load_chr1k(
                v,
                swap,
                u16::from(self.mmc3_regs[0_usize]) & 0xfe & inner_mask_0 | outer_0,
            );
            self.load_chr1k(
                v,
                1 ^ swap,
                (u16::from(self.mmc3_regs[0_usize]) | 0x1) & inner_mask_0 | outer_0,
            );
            self.load_chr1k(
                v,
                2 ^ swap,
                u16::from(self.mmc3_regs[1_usize]) & 0xfe & inner_mask_0 | outer_0,
            );
            self.load_chr1k(
                v,
                3 ^ swap,
                (u16::from(self.mmc3_regs[1_usize]) | 0x1) & inner_mask_0 | outer_0,
            );
            self.load_chr1k(
                v,
                4 ^ swap,
                u16::from(self.mmc3_regs[2]) & inner_mask_0 | outer_0,
            );
            self.load_chr1k(
                v,
                5 ^ swap,
                u16::from(self.mmc3_regs[3]) & inner_mask_0 | outer_0,
            );
            self.load_chr1k(
                v,
                6 ^ swap,
                u16::from(self.mmc3_regs[4]) & inner_mask_0 | outer_0,
            );
            self.load_chr1k(
                v,
                7 ^ swap,
                u16::from(self.mmc3_regs[5]) & inner_mask_0 | outer_0,
            );
        };
    }
    fn update_mirroring(&self, v: &mut MapperView<'_>) {
        if v.rom.four_screen != 0 {
            return;
        }
        match self.mirroring_reg
            & (if self.allow_single_screen_mirroring != 0 {
                0x3
            } else {
                0x1_u8
            }) {
            0 => {
                v.screen_mirrors(NES_MIRROR_VERTICAL);
            }
            1 => {
                v.screen_mirrors(NES_MIRROR_HORIZONTAL);
            }
            2 => {
                v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
            }
            _ => {
                v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
            }
        };
    }
    fn update_state(&self, v: &mut MapperView<'_>) {
        self.update_mirroring(v);
        self.update_prg(v);
        self.update_chr(v);
    }
}
impl MapperHooks for Mapper176 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        static INIT_VALUES: [u8; 12] = [
            0_u8, 2_u8, 4_u8, 5_u8, 6_u8, 7_u8, 0_u8, 1_u8, 0xfe_u8, 0xff_u8, 0xff_u8, 0xff_u8,
        ];
        let m = &mut *self;
        m.reset();
        let mut i: u8 = 0_u8;
        while i < 12 {
            m.mmc3_regs[i as usize] = INIT_VALUES[i as usize];
            i = i.wrapping_add(1);
        }
        m.mmc3_chr_mode = 1_u8;
        if v.rom.prg_rom_size == 64 && v.rom.chr_rom_size == 128 {
            self.prg_base_bits = 0x20_u16;
        }
        self.prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2);
        self.chr_bank_count = v.rom.chr_rom_size.wrapping_mul(8);
        self.wram = [0; MAPPER176_WRAM_SIZE as usize];
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_state(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        if m.wram_config_enabled != 0 && m.fk23_registers_enabled == 0 {
            {
                let bank: u8 = m.wram_bank_select.wrapping_add(1) & 0x3;
                m.wram[(usize::from(bank) << 13) | usize::from(address & 0x1fff)] = data;
            }
            return;
        }
        if address & 0x5010 != 0x5010 {
            return;
        }
        match address & 0x3 {
            0 => {
                m.prg_banking_mode = data & 0x7;
                m.outer_chr_bank_size = (data & 0x10) >> 4;
                m.select_chr_ram = (data & 0x20 != 0) as u8;
                m.mmc3_chr_mode = (data & 0x40 == 0) as u8;
                m.prg_base_bits = (m.prg_base_bits & 0xfe7f)
                    | (u16::from(data & 0x80) << 1)
                    | (u16::from(data & 0x08) << 4);
            }
            1 => {
                m.prg_base_bits = m.prg_base_bits & 0xff80 | u16::from(data) & 0x7f;
            }
            2 => {
                m.prg_base_bits = (m.prg_base_bits & 0xfdff) | (u16::from(data & 0x40) << 3);
                m.chr_base_bits = data;
                m.cnrom_chr_reg = 0_u8;
            }
            _ => {
                m.extended_mmc3_mode = (data & 0x2 != 0) as u8;
                m.cnrom_chr_mode = (data & 0x44 != 0) as u8;
            }
        }
        self.update_state(v);
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        let m = &*self;
        if m.wram_config_enabled != 0 {
            let bank: u8 = m.wram_bank_select.wrapping_add(1) & 0x3;
            return m.wram[(usize::from(bank) << 13) | usize::from(address & 0x1fff)];
        }
        0_u8
    }

    fn read_sram(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        let m = &*self;
        if m.wram_enabled == 0 {
            return 0_u8;
        }
        m.wram[(usize::from(mapper176_wram_bank(
            m.wram_config_enabled,
            m.wram_bank_select,
        )) << 13)
            | usize::from(address & 0x1fff)]
    }

    fn sram(&mut self, _v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        if m.wram_enabled == 0 || m.wram_write_protected != 0 {
            return;
        }
        m.wram[(usize::from(mapper176_wram_bank(
            m.wram_config_enabled,
            m.wram_bank_select,
        )) << 13)
            | usize::from(address & 0x1fff)] = data;
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, mut data: u8) {
        if self.cnrom_chr_mode != 0 && (address <= 0x9fff || address >= 0xc000) {
            self.cnrom_chr_reg = data & 0x3;
            self.update_chr(v);
        }
        match address & 0xe001 {
            32768 => {
                if v.rom.prg_rom_size == 1024 && (data == 0x46 || data == 0x47) {
                    data ^= 0x1;
                }
                let m = &mut *self;
                m.invert_prg_a14 = (data & 0x40 != 0) as u8;
                m.invert_chr_a12 = (data & 0x80 != 0) as u8;
                m.current_register = data & 0xf;
                self.update_state(v);
            }
            32769 => {
                let m = &*self;
                let reg: u8 = (m.current_register as u32
                    & (if m.extended_mmc3_mode != 0 {
                        0xf_u32
                    } else {
                        0x7_u32
                    })) as u8;
                if reg < 12 {
                    self.mmc3_regs[reg as usize] = data;
                    self.update_state(v);
                }
            }
            40960 => {
                self.mirroring_reg = data & 0x3;
                self.update_state(v);
            }
            40961 => {
                let mut value: u8 = data;
                if value & 0x20 == 0 {
                    value &= 0xc0;
                }
                let m = &mut *self;
                m.wram_bank_select = value & 0x3;
                m.ram_in_first_chr_bank = (value & 0x4 != 0) as u8;
                (self).allow_single_screen_mirroring = (value & 0x8 != 0) as u8;
                let m = &mut *self;
                m.wram_config_enabled = (value & 0x20 != 0) as u8;
                m.fk23_registers_enabled = (value & 0x40 != 0) as u8;
                m.wram_write_protected = (value & 0x40 != 0) as u8;
                m.wram_enabled = (value & 0x80 != 0) as u8;
                self.update_state(v);
            }
            49152 => {
                self.irq_reload_value = data;
            }
            49153 => {
                let m = &mut *self;
                m.irq_counter = 0_u8;
                m.irq_reload = 1_u8;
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
        let m = &mut *self;
        if m.irq_counter == 0 || m.irq_reload != 0 {
            m.irq_counter = m.irq_reload_value;
        } else {
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        }
        if m.irq_counter == 0 && m.irq_enabled != 0 {
            m.irq_delay_cycles = 2_u16;
        }
        m.irq_reload = 0_u8;
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        let m = &mut *self;
        if m.irq_delay_cycles == 0 {
            return;
        }
        if m.irq_delay_cycles > cycles {
            m.irq_delay_cycles -= cycles;
            return;
        }
        m.irq_delay_cycles = 0_u16;
        v.irq();
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_state(v);
    }
}
fn mapper176_wram_bank(wram_config_enabled: u8, wram_bank_select: u8) -> u8 {
    if wram_config_enabled != 0 {
        wram_bank_select & 0x3
    } else {
        0
    }
}
pub fn nes_mapper176_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
