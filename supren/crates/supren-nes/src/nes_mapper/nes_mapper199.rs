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
pub struct Mapper199 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub ex_regs: [u8; 4],
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER199_CHR_RAM_SIZE: u32 = 0x2000_u32;
impl Mapper199 {
    fn load_chr1k(&self, v: &mut MapperView<'_>, chr_bank_count: u16, slot: u8, page: u16) {
        if page < 8 {
            let slot = usize::from(slot);
            v.chr_offsets[slot] = u32::from(page) * 1024;
            v.ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
            return;
        }
        if chr_bank_count > 0 {
            v.load_chrrom_1k(slot, page % chr_bank_count);
        }
    }
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let prg_mode: u8 = (m.bank_select >> 6) & 1;
        let chr_mode: u8 = (m.bank_select >> 7) & 1;
        let count: u16 = (if m.prg_bank_count != 0 {
            m.prg_bank_count as u32
        } else {
            1_u32
        }) as u16;
        let slast: u16 = (if count >= 2 {
            (count as u32).wrapping_sub(2_u32)
        } else {
            0_u32
        }) as u16;
        if prg_mode == 0 {
            v.load_prgrom_8k(0_u8, u16::from(m.bank_values[6_usize]) % count);
            v.load_prgrom_8k(1_u8, u16::from(m.bank_values[7_usize]) % count);
        } else {
            v.load_prgrom_8k(1_u8, u16::from(m.bank_values[7_usize]) % count);
            v.load_prgrom_8k(0_u8, slast);
        }
        v.load_prgrom_8k(2_u8, m.ex_regs[0_usize] as u16);
        v.load_prgrom_8k(3_u8, m.ex_regs[1_usize] as u16);
        if chr_mode == 0 {
            self.load_chr1k(
                v,
                m.chr_bank_count,
                0_u8,
                u16::from(m.bank_values[0_usize] & 0xfe),
            );
            self.load_chr1k(v, m.chr_bank_count, 1_u8, m.ex_regs[2_usize] as u16);
            self.load_chr1k(
                v,
                m.chr_bank_count,
                2_u8,
                u16::from(m.bank_values[1_usize] & 0xfe),
            );
            self.load_chr1k(v, m.chr_bank_count, 3_u8, m.ex_regs[3_usize] as u16);
            self.load_chr1k(v, m.chr_bank_count, 4_u8, m.bank_values[2_usize] as u16);
            self.load_chr1k(v, m.chr_bank_count, 5_u8, m.bank_values[3_usize] as u16);
            self.load_chr1k(v, m.chr_bank_count, 6_u8, m.bank_values[4_usize] as u16);
            self.load_chr1k(v, m.chr_bank_count, 7_u8, m.bank_values[5_usize] as u16);
        } else {
            self.load_chr1k(v, m.chr_bank_count, 0_u8, m.bank_values[2_usize] as u16);
            self.load_chr1k(v, m.chr_bank_count, 1_u8, m.ex_regs[2_usize] as u16);
            self.load_chr1k(v, m.chr_bank_count, 2_u8, m.bank_values[3_usize] as u16);
            self.load_chr1k(v, m.chr_bank_count, 3_u8, m.ex_regs[3_usize] as u16);
            self.load_chr1k(
                v,
                m.chr_bank_count,
                4_u8,
                u16::from(m.bank_values[0_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                m.chr_bank_count,
                5_u8,
                u16::from(m.bank_values[0_usize] | 0x1),
            );
            self.load_chr1k(
                v,
                m.chr_bank_count,
                6_u8,
                u16::from(m.bank_values[1_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                m.chr_bank_count,
                7_u8,
                u16::from(m.bank_values[1_usize] | 0x1),
            );
        };
    }
}
impl MapperHooks for Mapper199 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper199 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: 0,
            chr_bank_count: 0,
            ex_regs: [0; 4],
        };
        m.prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2);
        m.chr_bank_count = v.rom.chr_rom_size.wrapping_mul(8);
        m.bank_values[6_usize] = 0_u8;
        m.bank_values[7_usize] = 1_u8;
        m.ex_regs[0_usize] = 0xfe_u8;
        m.ex_regs[1_usize] = 0xff_u8;
        m.ex_regs[2_usize] = 1_u8;
        m.ex_regs[3_usize] = 3_u8;
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        match address & 0xe001 {
            32768 => {
                m.bank_select = data;
                self.update_banks(v);
            }
            32769 => {
                if m.bank_select & 0x8 != 0 {
                    m.ex_regs[usize::from(m.bank_select & 0x3)] = data;
                } else {
                    m.bank_values[usize::from(m.bank_select & 0x7)] = data;
                }
                self.update_banks(v);
            }
            40960 => {
                m.mirroring = data & 0x3;
                if v.rom.four_screen == 0 {
                    static TABLE: [u32; 4] = [
                        NES_MIRROR_VERTICAL,
                        NES_MIRROR_HORIZONTAL,
                        NES_MIRROR_ONE_SCREEN0,
                        NES_MIRROR_ONE_SCREEN1,
                    ];
                    let mirror_type = TABLE[m.mirroring as usize];
                    v.screen_mirrors(mirror_type);
                }
            }
            49152 => {
                m.irq_latch = data;
            }
            49153 => {
                m.irq_reload = 1_u8;
            }
            57344 => {
                m.irq_enabled = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            57345 => {
                m.irq_enabled = 1_u8;
            }
            _ => {}
        };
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
pub fn nes_mapper199_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
