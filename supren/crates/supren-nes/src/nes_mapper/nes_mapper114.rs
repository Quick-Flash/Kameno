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
pub struct Mapper114 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub ex_regs: [u8; 2],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
static MAPPER114_SECURITY: [u8; 8] = [0_u8, 3_u8, 1_u8, 5_u8, 6_u8, 7_u8, 2_u8, 4_u8];
impl Mapper114 {
    fn load_chr1k(&self, v: &mut MapperView<'_>, chr_bank_count: u16, slot: u8, bank: u16) {
        if self.chr_bank_count > 0 {
            v.load_chrrom_1k(slot, bank % chr_bank_count);
        }
    }
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let prg_mode: u8 = (m.bank_select >> 6) & 1;
        let chr_mode: u8 = (m.bank_select >> 7) & 1;
        let count: u16 = (if m.prg_bank_count != 0 {
            m.prg_bank_count as u32
        } else {
            1_u32
        }) as u16;
        let last: u16 = count.wrapping_sub(1);
        let slast: u16 = (if count >= 2 {
            (count as u32).wrapping_sub(2_u32)
        } else {
            0_u32
        }) as u16;
        if self.ex_regs[0_usize] & 0x80 != 0 {
            let half: u16 = u16::from(self.ex_regs[0_usize] & 0xf);
            v.load_prgrom_16k(0_u8, half);
            v.load_prgrom_16k(1_u8, half);
        } else if prg_mode == 0 {
            v.load_prgrom_8k(0_u8, u16::from(self.bank_values[6]) % count);
            v.load_prgrom_8k(1_u8, u16::from(self.bank_values[7]) % count);
            v.load_prgrom_8k(2_u8, slast);
            v.load_prgrom_8k(3_u8, last);
        } else {
            v.load_prgrom_8k(0_u8, slast);
            v.load_prgrom_8k(1_u8, u16::from(self.bank_values[7]) % count);
            v.load_prgrom_8k(2_u8, u16::from(self.bank_values[6]) % count);
            v.load_prgrom_8k(3_u8, last);
        }
        if chr_mode == 0 {
            self.load_chr1k(
                v,
                self.chr_bank_count,
                0_u8,
                u16::from(self.bank_values[0_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                1_u8,
                u16::from(self.bank_values[0_usize] | 0x1),
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                2_u8,
                u16::from(self.bank_values[1_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                3_u8,
                u16::from(self.bank_values[1_usize] | 0x1),
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                4_u8,
                self.bank_values[2_usize] as u16,
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                5_u8,
                self.bank_values[3_usize] as u16,
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                6_u8,
                self.bank_values[4_usize] as u16,
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                7_u8,
                self.bank_values[5_usize] as u16,
            );
        } else {
            self.load_chr1k(
                v,
                self.chr_bank_count,
                0_u8,
                self.bank_values[2_usize] as u16,
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                1_u8,
                self.bank_values[3_usize] as u16,
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                2_u8,
                self.bank_values[4_usize] as u16,
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                3_u8,
                self.bank_values[5_usize] as u16,
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                4_u8,
                u16::from(self.bank_values[0_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                5_u8,
                u16::from(self.bank_values[0_usize] | 0x1),
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                6_u8,
                u16::from(self.bank_values[1_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                self.chr_bank_count,
                7_u8,
                u16::from(self.bank_values[1_usize] | 0x1),
            );
        };
    }
}
impl MapperHooks for Mapper114 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper114 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            ex_regs: [0; 2],
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
        };
        let m = &mut *self;
        m.bank_values[6] = 0;
        m.bank_values[7] = 1;
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address < 0x8000 {
            self.ex_regs[0_usize] = data;
            self.update_banks(v);
            return;
        }
        match address & 0xe001 {
            32769 => {
                self.mirroring = data & 0x1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(if self.mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    });
                }
            }
            40960 => {
                let m = &mut *self;
                m.bank_select = data & 0xc0 | MAPPER114_SECURITY[usize::from(data & 0x7)];
                m.ex_regs[1_usize] = 1_u8;
                self.update_banks(v);
            }
            40961 => {
                self.irq_latch = data;
            }
            49152 => {
                if self.ex_regs[1_usize] != 0 {
                    let m = &mut *self;
                    m.ex_regs[1_usize] = 0_u8;
                    m.bank_values[usize::from(m.bank_select & 0x7)] = data;
                    self.update_banks(v);
                }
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

    fn sram(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.ex_regs[0_usize] = data;
        self.update_banks(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.ex_regs[0_usize] = data;
        self.update_banks(v);
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        let m = &mut *self;
        if m.irq_counter == 0 || m.irq_reload != 0 {
            m.irq_counter = m.irq_latch;
        } else {
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        }
        if self.irq_counter == 0 && self.irq_enabled != 0 {
            v.irq();
        }
        self.irq_reload = 0_u8;
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_banks(v);
    }
}
pub fn nes_mapper114_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
