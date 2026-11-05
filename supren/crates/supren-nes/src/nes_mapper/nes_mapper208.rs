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
pub struct Mapper208 {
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
static MAPPER208_PROTECTION_LUT: [u8; 256] = [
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
impl Mapper208 {
    fn load_chr1k(&self, v: &mut MapperView<'_>, slot: u8, page: u16) {
        let chr_bank_count = self.chr_bank_count;
        if chr_bank_count > 0 {
            v.load_chrrom_1k(slot, page % chr_bank_count);
        }
    }
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let chr_mode = self.bank_select >> 7;
        v.load_prgrom_32k(0, self.ex_regs[5] as u16);
        if self.chr_bank_count == 0 {
            return;
        }
        if chr_mode == 0 {
            self.load_chr1k(v, 0, (self.bank_values[0] & 0xfe) as u16);
            self.load_chr1k(v, 1, (self.bank_values[0] | 1) as u16);
            self.load_chr1k(v, 2, (self.bank_values[1] & 0xfe) as u16);
            self.load_chr1k(v, 3, (self.bank_values[1] | 1) as u16);
            for (slot, reg) in [(4, 2), (5, 3), (6, 4), (7, 5)] {
                self.load_chr1k(v, slot, self.bank_values[reg] as u16);
            }
        } else {
            for (slot, reg) in [(0, 2), (1, 3), (2, 4), (3, 5)] {
                self.load_chr1k(v, slot, self.bank_values[reg] as u16);
            }
            self.load_chr1k(v, 4, (self.bank_values[0] & 0xfe) as u16);
            self.load_chr1k(v, 5, (self.bank_values[0] | 1) as u16);
            self.load_chr1k(v, 6, (self.bank_values[1] & 0xfe) as u16);
            self.load_chr1k(v, 7, (self.bank_values[1] | 1) as u16);
        }
    }
    fn set_prg_block(&mut self, v: &mut MapperView<'_>, value: u8) {
        self.ex_regs[5_usize] = value & 0x1 | (value >> 3) & 0x2;
        self.update_banks(v);
    }
}
impl MapperHooks for Mapper208 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper208 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
            ex_regs: [0, 0, 0, 0, 0, 3],
        };
        m.bank_values[7] = 1;
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0, 0);
        }
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xe001 {
            32768 => {
                self.bank_select = data;
                self.update_banks(v);
            }
            32769 => {
                let m = &mut *self;
                let reg: u8 = m.bank_select & 0x7;
                m.bank_values[reg as usize] = data;
                self.update_banks(v);
            }
            40960 => {
                self.mirroring = data & 1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(
                        (if self.mirroring != 0 {
                            NES_MIRROR_HORIZONTAL as i32
                        } else {
                            NES_MIRROR_VERTICAL as i32
                        }) as u32,
                    );
                }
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

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        if (0x5000..=0x5fff).contains(&address) {
            if address <= 0x57ff {
                m.ex_regs[4_usize] = data;
            } else {
                m.ex_regs[usize::from(address & 0x3)] =
                    data ^ MAPPER208_PROTECTION_LUT[m.ex_regs[4_usize] as usize];
            }
            return;
        }
        if (0x4800..=0x4fff).contains(&address) {
            self.set_prg_block(v, data);
        }
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        if (0x5800..=0x5fff).contains(&address) {
            return self.ex_regs[usize::from(address & 0x3)];
        }
        0_u8
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if (0x6800..=0x6fff).contains(&address) {
            self.set_prg_block(v, data);
        }
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if v.ppu.mask.show_background() as i32 == 0_i32 && v.ppu.mask.show_sprites() as i32 == 0_i32
        {
            return;
        }
        let m = &*self;
        if m.irq_counter == 0 || m.irq_reload != 0 {
            let m = &mut *self;
            m.irq_counter = m.irq_latch;
        } else {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        }
        let m = &*self;
        if m.irq_counter == 0 && m.irq_enabled != 0 {
            v.irq();
        }
        self.irq_reload = 0_u8;
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_banks(v);
    }
}
pub fn nes_mapper208_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
